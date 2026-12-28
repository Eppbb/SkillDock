use super::*;
use reqwest::{Client, Response, Url, redirect::Policy};
use std::{
    collections::BTreeSet,
    io::Seek,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const DOWNLOAD: u64 = 32 << 20;
pub(crate) const TOTAL: u64 = 64 << 20;
pub(crate) const SINGLE: u64 = 8 << 20;
pub(crate) const COUNT: usize = 10000;
pub(crate) type Files = BTreeMap<String, Arc<[u8]>>;

#[derive(Clone, Default)]
pub struct Job {
    stopped: Arc<AtomicBool>,
    report: Option<Arc<dyn Fn(usize, usize) + Send + Sync>>,
}
impl Job {
    pub fn new(report: impl Fn(usize, usize) + Send + Sync + 'static) -> Self {
        Self {
            report: Some(Arc::new(report)),
            ..Default::default()
        }
    }
    pub fn cancelled(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }
    pub fn cancel(&self) {
        self.stopped.store(true, Ordering::Relaxed)
    }
    pub fn progress(&self, n: usize, total: usize) -> Result<()> {
        if self.stopped.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if let Some(f) = &self.report {
            f(n, total)
        }
        Ok(())
    }
}

impl Source {
    /// An explicit ref can disambiguate URLs containing a slash in a branch.
    pub fn parse(input: &str, reference: &str, folder: &str) -> Result<Self> {
        let input = input.trim().trim_end_matches('/');
        let raw = input.strip_prefix("https://github.com/").unwrap_or(input);
        let decoded = percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .map_err(|_| Error::Invalid("URL".into()))?;
        let parts: Vec<_> = decoded.splitn(4, '/').collect();
        check(parts.len() >= 2, "Use owner/repo")?;
        let owner = parts[0];
        let repo = parts[1].strip_suffix(".git").unwrap_or(parts[1]);
        for s in [owner, repo] {
            component(s)?;
            check(
                s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)),
                "Invalid repository",
            )?;
        }
        let mut r = reference.trim();
        let mut sub = "";
        if parts.len() > 2 {
            check(
                parts.len() == 4 && parts[2] == "tree",
                "Use a GitHub tree URL",
            )?;
            let tail = parts[3];
            if !r.is_empty() && (tail == r || tail.starts_with(&format!("{r}/"))) {
                sub = tail[r.len()..].trim_start_matches('/');
            } else {
                let (branch, path) = tail.split_once('/').unwrap_or((tail, ""));
                if r.is_empty() {
                    r = branch;
                }
                sub = path;
            }
        }
        if r.is_empty() {
            r = "HEAD"
        }
        if !folder.trim().is_empty() {
            sub = folder.trim();
        }
        check(
            r.len() <= 255
                && !r.chars().any(|c| c.is_control() || " ?#\\".contains(c))
                && r.split('/').all(|c| !matches!(c, "" | "." | "..")),
            "Invalid reference",
        )?;
        if !sub.is_empty() {
            relative(sub)?;
        }
        Ok(Self {
            repo: format!("{owner}/{repo}"),
            reference: r.to_owned(),
            folder: sub.to_owned(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Repository {
    source: Source,
    sha: String,
    files: Files,
    folders: Vec<String>,
}
impl Repository {
    /// Restore the tracked ref only after verifying a downloaded immutable snapshot.
    pub fn from_export(&self, record: &Record, job: &Job) -> Result<Preview> {
        let src = record
            .current
            .source
            .as_ref()
            .ok_or_else(|| Error::Invalid("Missing source".into()))?;
        check(
            &Source::parse(&src.repo, &src.reference, &src.folder)? == src
                && src.repo == self.source.repo
                && src.folder == self.source.folder,
            "Invalid export source",
        )?;
        let mut p = self.inspect(&src.folder, job)?;
        check(
            record.name == p.metadata.name
                && record.current.sha == p.revision.sha
                && record.current.hashes == p.revision.hashes,
            "Export does not match GitHub",
        )?;
        p.revision.source = Some(src.clone());
        Ok(p)
    }

    pub fn folders(&self) -> &[String] {
        &self.folders
    }
    pub fn sha(&self) -> &str {
        &self.sha
    }
    pub fn inspect(&self, folder: &str, job: &Job) -> Result<Preview> {
        check(
            self.folders.iter().any(|f| f == folder),
            "SKILL.md not found",
        )?;
        let prefix = if folder.is_empty() {
            String::new()
        } else {
            format!("{folder}/")
        };
        let files: Files = self
            .files
            .iter()
            .filter_map(|(k, data)| {
                k.strip_prefix(&prefix)
                    .map(|p| (p.to_owned(), data.clone()))
            })
            .collect();
        let mut source = self.source.clone();
        source.folder = folder.to_owned();
        Preview::analyze(files, source, self.sha.clone(), job)
    }
}

fn network(e: reqwest::Error) -> Error {
    Error::Github(if e.is_timeout() {
        "Timeout".into()
    } else {
        format!("Network / TLS: {}", e.without_url())
    })
}
fn status(response: Response) -> Result<Response> {
    match response.status().as_u16() {
        200 => Ok(response),
        404 | 410 => Err(Error::Github(
            "404: repository/ref unavailable or private".into(),
        )),
        403 | 429 => Err(Error::Github(format!(
            "{}: rate limit or permission denied. Reset (Unix): {}",
            response.status(),
            response
                .headers()
                .get("x-ratelimit-reset")
                .and_then(|h| h.to_str().ok())
                .unwrap_or("–")
        ))),
        s => Err(Error::Github(format!("HTTP {s}"))),
    }
}
async fn receive(mut r: Response, mut out: impl Write, limit: u64, job: &Job) -> Result<()> {
    let length = r.content_length().unwrap_or_default();
    check(length <= limit, "Download too large")?;
    let mut n = 0;
    while let Some(bytes) = r.chunk().await.map_err(network)? {
        n += bytes.len() as u64;
        check(n <= limit, "Download too large")?;
        job.progress(n as usize, length as usize)?;
        out.write_all(&bytes)?;
    }
    Ok(())
}

pub async fn download(source: &Source, token: Option<&str>, job: &Job) -> Result<Repository> {
    fetch("https://api.github.com", source, token, job).await
}
async fn fetch(api: &str, source: &Source, token: Option<&str>, job: &Job) -> Result<Repository> {
    check(
        &Source::parse(&source.repo, &source.reference, &source.folder)? == source,
        "Invalid source",
    )?;
    job.progress(0, 0)?;
    let client = Client::builder()
        .user_agent("SkillDock/0.1")
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(network)?;
    let request = |suffix: &str, reference: &str| {
        let mut url =
            Url::parse(&format!("{api}/repos/{}/{suffix}", source.repo)).expect("fixed GitHub URL");
        url.path_segments_mut().expect("HTTP").push(reference);
        let request = client.get(url);
        if let Some(t) = token {
            request.bearer_auth(t)
        } else {
            request
        }
    };
    #[derive(Deserialize)]
    struct Commit {
        sha: String,
    }
    let mut body = Vec::new();
    receive(
        status(
            request("commits", &source.reference)
                .send()
                .await
                .map_err(network)?,
        )?,
        &mut body,
        4 << 20,
        job,
    )
    .await?;
    let Commit { sha } = serde_json::from_slice(&body)?;
    check(
        sha.len() == 40 && sha.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid commit SHA",
    )?;
    if source.reference.len() == 40 && source.reference.bytes().all(|b| b.is_ascii_hexdigit()) {
        check(
            sha.eq_ignore_ascii_case(&source.reference),
            "Commit mismatch",
        )?;
    }
    let mut response = request("tarball", &sha).send().await.map_err(network)?;
    if response.status().is_redirection() {
        let url = response
            .headers()
            .get("location")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| Url::parse(s).ok())
            .ok_or_else(|| Error::Github("Invalid redirect".into()))?;
        check(
            url.scheme() == "https"
                && url.host_str() == Some("codeload.github.com")
                && url.port().is_none()
                && url.username().is_empty()
                && url.password().is_none(),
            "Unsafe redirect",
        )?;
        // Never forward Authorization, including to the archive host.
        response = client.get(url).send().await.map_err(network)?;
    }
    let mut tmp = tempfile::tempfile()?;
    receive(status(response)?, &mut tmp, DOWNLOAD, job).await?;
    tmp.rewind()?;
    tracing::info!("Inspecting repository snapshot");
    unpack(tmp, source, sha, job)
}

fn unpack(input: impl Read, source: &Source, sha: String, job: &Job) -> Result<Repository> {
    let stream = flate2::read::GzDecoder::new(input).take(TOTAL + 16 * 1024 * 1024);
    let mut archive = tar::Archive::new(stream);
    let mut files = Files::new();
    let mut seen = BTreeSet::new();
    let mut root = None;
    let mut folders = Vec::new();
    let mut total = 0;
    for (i, entry) in archive.entries()?.enumerate() {
        job.progress(i, 0)?;
        check(i < COUNT, "Too many entries")?;
        let mut e = entry?;
        if i == 0 && e.header().entry_type().is_pax_global_extensions() {
            check(e.size() <= 1024, "Invalid PAX header")?;
            let mut comment = String::new();
            e.read_to_string(&mut comment)?;
            check(
                comment == format!("52 comment={sha}\n"),
                "Unexpected Git archive commit",
            )?;
            continue;
        }
        let raw = e.path_bytes();
        let path =
            std::str::from_utf8(&raw).map_err(|_| Error::Invalid("Invalid UTF-8 path".into()))?;
        let dir = e.header().entry_type().is_dir();
        let path = if dir {
            path.strip_suffix('/').unwrap_or(path)
        } else {
            path
        };
        relative(path)?;
        let (base, file) = path.split_once('/').unwrap_or((path, ""));
        check(
            root.get_or_insert_with(|| base.to_owned()) == base
                && base
                    .rsplit_once('-')
                    .is_some_and(|(_, id)| id.len() >= 7 && sha.starts_with(id)),
            "Unexpected archive root",
        )?;
        check(seen.insert(folded(path)), "Duplicate archive path")?;
        if dir {
            check(e.size() == 0, "Invalid directory")?;
            continue;
        }
        check(
            !file.is_empty() && e.header().entry_type().is_file(),
            "Links and special files are forbidden",
        )?;
        check(e.size() <= SINGLE, "File too large")?;
        total += e.size();
        check(total <= TOTAL, "Archive too large")?;
        if !source.folder.is_empty() && !file.starts_with(&format!("{}/", source.folder)) {
            continue;
        }
        let key = file.to_owned();
        if key == "SKILL.md" || key.ends_with("/SKILL.md") {
            folders.push(
                key.strip_suffix("SKILL.md")
                    .unwrap()
                    .trim_end_matches('/')
                    .to_owned(),
            );
        }
        let mut data = Vec::new();
        e.read_to_end(&mut data)?;
        check(data.len() as u64 == e.size(), "Truncated archive")?;
        files.insert(key, data.into());
    }
    let mut stream = archive.into_inner();
    std::io::copy(&mut stream, &mut std::io::sink())?;
    check(stream.limit() > 0, "Archive expansion limit")?;
    check(!folders.is_empty(), "SKILL.md not found")?;
    folders.sort();
    Ok(Repository {
        source: source.clone(),
        sha,
        files,
        folders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SHA: &str = "abcdef0123456789abcdef0123456789abcdef01";
    const DOC: &[u8] = b"---\nname: sample\ndescription: Hello\n---\nMarkdown";
    fn source() -> Source {
        Source::parse("org/repo", "", "").unwrap()
    }
    fn archive(entries: &[(&str, u8, u64)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for (path, ty, size) in entries {
            let mut h = tar::Header::new_gnu();
            h.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
            h.set_entry_type(tar::EntryType::new(*ty));
            h.set_size(*size);
            h.set_cksum();
            bytes.extend_from_slice(h.as_bytes());
            if *size == DOC.len() as u64 {
                bytes.extend_from_slice(DOC)
            }
            bytes.resize(bytes.len().next_multiple_of(512), 0);
        }
        bytes.extend_from_slice(&[0; 1024]);
        let mut gzip = flate2::write::GzEncoder::new(vec![], Default::default());
        gzip.write_all(&bytes).unwrap();
        gzip.finish().unwrap()
    }
    const OK: (&str, u8, u64) = ("o-r-abcdef0/a/SKILL.md", b'0', DOC.len() as u64);
    #[test]
    fn malicious() {
        for bad in [
            ("o-r-abcdef0/../evil", b'0', 0),
            ("o-r-abcdef0/aux", b'0', 0),
            ("o-r-abcdef0/evil", b'2', 0),
            ("o-r-abcdef0/hard", b'1', 0),
            ("o-r-abcdef0/a/skill.md", b'0', 0),
            ("/tmp", b'0', 0),
            ("o-r-abcdef0/file", b'0', SINGLE + 1),
        ] {
            assert!(
                unpack(
                    &archive(&[OK, bad])[..],
                    &source(),
                    SHA.into(),
                    &Job::default()
                )
                .is_err(),
                "{bad:?}"
            );
        }
    }
    #[test]
    fn urls() {
        let s = Source::parse("https://github.com/org/repo/tree/a/b/skills/x", "a/b", "").unwrap();
        assert_eq!(s.folder, "skills/x");
        assert_eq!(s.reference, "a/b");
        assert!(Source::parse("https://github.com.evil/a/b", "", "").is_err());
        assert!(Source::parse("a/b/tree/main/%2e%2e", "", "").is_err());
    }
    fn server(sha: &'static str, responses: Vec<(u16, Vec<u8>)>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for (i, (code, body)) in responses.into_iter().enumerate() {
                let (mut socket, _) = listener.accept().unwrap();
                let mut req = [0; 4096];
                let len = socket.read(&mut req).unwrap();
                let suffix = if i == 0 {
                    "commits/HEAD".into()
                } else {
                    format!("tarball/{sha}")
                };
                assert!(
                    String::from_utf8_lossy(&req[..len])
                        .starts_with(&format!("GET /repos/org/repo/{suffix} "))
                );
                write!(
                    socket,
                    "HTTP/1.1 {code} Test\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                )
                .unwrap();
                socket.write_all(&body).unwrap();
            }
        });
        format!("http://{addr}")
    }
    #[tokio::test]
    async fn mock_github() -> Result<()> {
        let api = server(
            SHA,
            vec![
                (200, format!(r#"{{"sha":"{SHA}"}}"#).into_bytes()),
                (
                    200,
                    archive(&[OK, ("o-r-abcdef0/b/SKILL.md", b'0', DOC.len() as u64)]),
                ),
            ],
        );
        let job = Job::default();
        let repo = fetch(&api, &source(), None, &job).await?;
        assert_eq!(repo.folders(), ["a", "b"]);
        assert_eq!(
            repo.inspect("a", &job)?.revision().sha.as_deref(),
            Some(SHA)
        );
        let dir = tempfile::tempdir()?;
        let root = dir.path().canonicalize()?;
        let mut store = Store::open(root.join("manifest.json"))?;
        let target = Target::new(Agent::Custom, &root.join("skills"))?;
        let p = repo.inspect("a", &job)?;
        store.install(target, &p, &job)?;
        let record = &store.manifest().records[0];
        let restored = repo.inspect("a", &job)?;
        assert_eq!(restored.revision(), &record.current);
        const NEW: &str = "abcdef0123456789abcdef0123456789abcdef02";
        let api = server(
            NEW,
            vec![
                (200, format!(r#"{{"sha":"{NEW}"}}"#).into_bytes()),
                (
                    200,
                    archive(&[OK, ("o-r-abcdef0/a/new.txt", b'0', DOC.len() as u64)]),
                ),
            ],
        );
        let repo = fetch(&api, record.current.source.as_ref().unwrap(), None, &job).await?;
        let next = repo.inspect("a", &job)?;
        assert_eq!(record.diff(&next, &job)?[0].file, "new.txt");
        assert!(repo.from_export(record, &job).is_err());
        store.update(0, &next, &job)?;
        assert!(repo.from_export(&store.manifest().records[0], &job).is_ok());
        store.rollback(0, &job)?;
        assert!(!root.join("skills/sample/new.txt").exists());
        store.remove(0, &job)?;
        assert!(!root.join("skills/sample").exists());
        for code in [404, 429] {
            let err = fetch(&server(SHA, vec![(code, vec![])]), &source(), None, &job)
                .await
                .unwrap_err();
            assert!(err.to_string().contains(&code.to_string()));
        }
        job.cancel();
        assert!(matches!(
            fetch(&api, &source(), None, &job).await,
            Err(Error::Cancelled)
        ));
        Ok(())
    }
}
