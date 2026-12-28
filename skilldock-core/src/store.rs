use super::*;
use std::collections::BTreeSet;

fn safe_path(path: &Path) -> Result<()> {
    check(path.is_absolute(), "Expected absolute path")?;
    for p in path.ancestors() {
        match p.symlink_metadata() {
            Ok(m) => {
                check(!m.is_symlink(), "Symlink not allowed")?;
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    check(
                        m.file_attributes() & 0x400 == 0,
                        "Reparse point not allowed",
                    )?;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

fn read_files(root: &Path, job: &Job) -> Result<Files> {
    safe_path(root)?;
    let mut stack = vec![root.to_owned()];
    let mut files = Files::new();
    let mut total = 0;
    let mut seen = BTreeSet::new();
    while let Some(dir) = stack.pop() {
        for item in fs::read_dir(&dir)? {
            let path = item?.path();
            safe_path(&path)?;
            let key = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .ok_or_else(|| Error::Invalid("Non-UTF8 path".into()))?
                .replace(std::path::MAIN_SEPARATOR, "/");
            relative(&key)?;
            check(
                seen.insert(folded(&key)) && seen.len() <= COUNT,
                "Too many or conflicting entries",
            )?;
            job.progress(seen.len(), 0)?;
            let m = path.symlink_metadata()?;
            if m.is_dir() {
                stack.push(path);
                continue;
            }
            check(
                m.is_file() && m.len() <= SINGLE,
                "Special or oversized file",
            )?;
            let mut data = vec![];
            fs::File::open(&path)?
                .take(SINGLE + 1)
                .read_to_end(&mut data)?;
            total += data.len() as u64;
            check(
                total <= TOTAL && data.len() as u64 == m.len(),
                "Large or changing files",
            )?;
            files.insert(key, data.into());
        }
    }
    Ok(files)
}
fn hashes(files: &Files) -> Hashes {
    files.iter().map(|(k, v)| (k.to_owned(), hash(v))).collect()
}
fn verify(path: &Path, revision: &Revision, job: &Job) -> Result<Files> {
    let files = read_files(path, job)?;
    if hashes(&files) != revision.hashes {
        return Err(Error::Conflict(path.display().to_string()));
    }
    Ok(files)
}
impl Record {
    fn area(&self) -> PathBuf {
        let id = hash(
            self.target
                .root
                .join(&self.name)
                .to_string_lossy()
                .as_bytes(),
        );
        self.target
            .root
            .parent()
            .expect("validated root")
            .join(".skilldock")
            .join(id)
    }
    pub fn path(&self) -> PathBuf {
        if self.enabled {
            self.target.root.join(&self.name)
        } else {
            self.area().join("disabled")
        }
    }
    fn backup(&self) -> PathBuf {
        self.area().join("previous")
    }
    pub fn modified(&self, job: &Job) -> Result<bool> {
        Ok(hashes(&read_files(&self.path(), job)?) != self.current.hashes)
    }
    pub fn diff(&self, preview: &Preview, job: &Job) -> Result<Vec<Change>> {
        self.accepts(preview)?;
        let old = verify(&self.path(), &self.current, job)?;
        let names: BTreeSet<_> = old.keys().chain(preview.files.keys()).collect();
        let mut changes = vec![];
        for (n, path) in names.iter().enumerate() {
            job.progress(n, names.len())?;
            let (a, b) = (old.get(*path), preview.files.get(*path));
            if a == b {
                continue;
            }
            let mode = match (a, b) {
                (None, _) => '+',
                (_, None) => '-',
                _ => '~',
            };
            let before = a.map_or(&[][..], AsRef::as_ref);
            let after = b.map_or(&[][..], AsRef::as_ref);
            let text = if before.len() + after.len() <= 512 * 1024
                && kind(path, before) != Kind::Binary
                && kind(path, after) != Kind::Binary
            {
                similar::TextDiff::configure()
                    .timeout(std::time::Duration::from_millis(250))
                    .diff_lines(
                        std::str::from_utf8(before).unwrap(),
                        std::str::from_utf8(after).unwrap(),
                    )
                    .unified_diff()
                    .header("before", "after")
                    .to_string()
            } else {
                format!(
                    "SHA-256\n- {} ({} B)\n+ {} ({} B)",
                    hash(before),
                    before.len(),
                    hash(after),
                    after.len()
                )
            };
            changes.push(Change {
                file: (*path).clone(),
                mode,
                text,
            });
        }
        Ok(changes)
    }
    fn accepts(&self, p: &Preview) -> Result<()> {
        check(!self.pinned, "Pinned commit")?;
        check(
            self.name == p.metadata.name && self.current.source == p.revision.source,
            "Different skill or origin",
        )?;
        check(self.current.sha != p.revision.sha, "Already up to date")
    }
}
#[derive(Debug)]
pub struct Change {
    pub file: String,
    pub mode: char,
    pub text: String,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rename(a: &Path, b: &Path, exchange: bool) -> Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    let flags = if exchange {
        RenameFlags::EXCHANGE
    } else {
        RenameFlags::NOREPLACE
    };
    renameat_with(CWD, a, CWD, b, flags).map_err(std::io::Error::from)?;
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn rename(a: &Path, b: &Path, exchange: bool) -> Result<()> {
    if !exchange {
        check(!b.try_exists()?, "Destination occupied")?;
        fs::rename(a, b)?;
        return Ok(());
    }
    // Windows cannot exchange two populated directories in a single rename.
    let tmp = tempfile::tempdir_in(a.parent().unwrap())?.keep();
    let saved = tmp.join("saved");
    fs::rename(a, &saved)?;
    if let Err(e) = fs::rename(b, a) {
        fs::rename(&saved, a)?;
        return Err(e.into());
    }
    if let Err(e) = fs::rename(&saved, b) {
        fs::rename(a, b)?;
        fs::rename(&saved, a)?;
        return Err(e.into());
    }
    let _ = fs::remove_dir(tmp);
    Ok(())
}

// Keep the staging area on disk if recovery itself fails.
struct Transaction {
    scratch: PathBuf,
    undo: Vec<(PathBuf, PathBuf, bool)>,
    committed: bool,
}
impl Transaction {
    fn new(r: &Record) -> Result<Self> {
        let area = r.area();
        safe_path(&area)?;
        fs::create_dir_all(&area)?;
        Ok(Self {
            scratch: tempfile::tempdir_in(area)?.keep(),
            undo: vec![],
            committed: false,
        })
    }
    fn stage(&self, p: &Preview, job: &Job) -> Result<PathBuf> {
        let root = self.scratch.join("incoming");
        fs::create_dir(&root)?;
        for (i, (path, data)) in p.files.iter().enumerate() {
            job.progress(i, p.files.len())?;
            relative(path)?;
            let dest = root.join(path);
            fs::create_dir_all(dest.parent().unwrap())?;
            fs::File::create_new(dest)?.write_all(data)?;
        }
        verify(&root, &p.revision, job)?;
        Ok(root)
    }
    fn apply(&mut self, from: &Path, to: &Path, swap: bool) -> Result<()> {
        safe_path(from)?;
        safe_path(to)?;
        rename(from, to, swap)?;
        self.undo.push((to.into(), from.into(), swap));
        Ok(())
    }
}
impl Drop for Transaction {
    fn drop(&mut self) {
        if !self.committed {
            for (a, b, swap) in self.undo.iter().rev() {
                if rename(a, b, *swap).is_err() {
                    tracing::error!("Recovery needed in {}", self.scratch.display());
                    return;
                }
            }
        }
        if let Err(e) = fs::remove_dir_all(&self.scratch) {
            tracing::warn!("Staging cleanup: {e}")
        }
    }
}

pub struct Store {
    path: PathBuf,
    manifest: Manifest,
    _lock: fs::File,
}
impl Store {
    pub fn open(path: PathBuf) -> Result<Self> {
        let parent = path
            .parent()
            .ok_or_else(|| Error::Invalid("Missing parent".into()))?;
        fs::create_dir_all(parent)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock()
            .map_err(|_| Error::Invalid("SkillDock is already running".into()))?;
        let manifest = if path.try_exists()? {
            Manifest::load(&path)?
        } else {
            Manifest::default()
        };
        Ok(Self {
            path,
            manifest,
            _lock: lock,
        })
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    fn save(&mut self, next: Manifest) -> Result<()> {
        next.save(&self.path)?;
        self.manifest = next;
        Ok(())
    }
    fn commit(&mut self, next: Manifest, mut tx: Transaction) -> Result<()> {
        self.save(next)?;
        tx.committed = true;
        Ok(())
    }
    fn get(&self, i: usize) -> Result<Record> {
        self.manifest
            .records
            .get(i)
            .cloned()
            .ok_or_else(|| Error::Invalid("Missing record".into()))
    }
    fn unique(&self, target: &Target, name: &str) -> Result<()> {
        component(name)?;
        Target::new(Agent::Custom, &target.root)?;
        safe_path(&target.root)?;
        let dest = target.root.join(name);
        for r in &self.manifest.records {
            let other = r.target.root.join(&r.name);
            check(
                !dest.starts_with(&other) && !other.starts_with(&dest),
                "Duplicate or nested skill",
            )?;
        }
        Ok(())
    }
    pub fn install(&mut self, target: Target, p: &Preview, job: &Job) -> Result<()> {
        self.unique(&target, &p.metadata.name)?;
        let r = Record {
            target,
            name: p.metadata.name.clone(),
            current: p.revision.clone(),
            previous: None,
            enabled: true,
            pinned: false,
            tags: vec![],
        };
        safe_path(&r.path())?;
        check(!r.path().try_exists()?, "Destination occupied")?;
        fs::create_dir_all(&r.target.root)?;
        let mut tx = Transaction::new(&r)?;
        let dir = tx.stage(p, job)?;
        job.progress(1, 1)?;
        tx.apply(&dir, &r.path(), false)?;
        let mut m = self.manifest.clone();
        m.records.push(r);
        self.commit(m, tx)
    }
    pub fn update(&mut self, i: usize, p: &Preview, job: &Job) -> Result<()> {
        let r = self.get(i)?;
        r.accepts(p)?;
        let mut tx = Transaction::new(&r)?;
        let new = tx.stage(p, job)?;
        let dest = r.path();
        if let Some(prev) = &r.previous {
            verify(&r.backup(), prev, job)?;
        }
        verify(&dest, &r.current, job)?;
        job.progress(1, 1)?;
        if r.previous.is_some() {
            tx.apply(&r.backup(), &tx.scratch.join("retired"), false)?;
        }
        tx.apply(&dest, &new, true)?;
        tx.apply(&new, &r.backup(), false)?;
        let mut m = self.manifest.clone();
        m.records[i].previous = Some(r.current);
        m.records[i].current = p.revision.clone();
        self.commit(m, tx)
    }
    pub fn rollback(&mut self, i: usize, job: &Job) -> Result<()> {
        let r = self.get(i)?;
        check(!r.pinned, "Pinned commit")?;
        let prev = r
            .previous
            .as_ref()
            .ok_or_else(|| Error::Invalid("No previous version".into()))?;
        verify(&r.backup(), prev, job)?;
        verify(&r.path(), &r.current, job)?;
        let mut tx = Transaction::new(&r)?;
        tx.apply(&r.path(), &r.backup(), true)?;
        let mut m = self.manifest.clone();
        m.records[i].current = prev.clone();
        m.records[i].previous = Some(r.current);
        self.commit(m, tx)
    }
    pub fn toggle(&mut self, i: usize, job: &Job) -> Result<()> {
        let r = self.get(i)?;
        verify(&r.path(), &r.current, job)?;
        let mut m = self.manifest.clone();
        m.records[i].enabled = !r.enabled;
        let mut tx = Transaction::new(&r)?;
        tx.apply(&r.path(), &m.records[i].path(), false)?;
        self.commit(m, tx)
    }
    pub fn remove(&mut self, i: usize, job: &Job) -> Result<()> {
        let r = self.get(i)?;
        if let Some(prev) = &r.previous {
            verify(&r.backup(), prev, job)?;
        }
        verify(&r.path(), &r.current, job)?;
        let mut tx = Transaction::new(&r)?;
        tx.apply(&r.path(), &tx.scratch.join("removed"), false)?;
        if r.previous.is_some() {
            tx.apply(&r.backup(), &tx.scratch.join("previous"), false)?;
        }
        let mut m = self.manifest.clone();
        m.records.remove(i);
        self.commit(m, tx)
    }
    pub fn organize(&mut self, i: usize, tags: Vec<String>, pinned: bool) -> Result<()> {
        let r = self.get(i)?;
        check(!pinned || r.current.sha.is_some(), "No commit")?;
        let mut m = self.manifest.clone();
        m.records[i].tags = tags;
        m.records[i].pinned = pinned;
        self.save(m)
    }
    /// Register existing directories without writing into them.
    pub fn import_local(&mut self, target: Target, job: &Job) -> Result<usize> {
        Target::new(Agent::Custom, &target.root)?;
        safe_path(&target.root)?;
        let mut m = self.manifest.clone();
        let mut count = 0;
        for entry in fs::read_dir(&target.root)? {
            job.progress(count, 0)?;
            let path = entry?.path();
            safe_path(&path)?;
            if !path.is_dir()
                || !path.join("SKILL.md").try_exists()?
                || m.records
                    .iter()
                    .any(|r| r.target.root.join(&r.name) == path)
            {
                continue;
            }
            let files = read_files(&path, job)?;
            let meta = metadata(&files["SKILL.md"])?;
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            check(name == meta.name, "SKILL.md name must match local folder")?;
            self.unique(&target, &name)?;
            m.records.push(Record {
                target: target.clone(),
                name,
                enabled: true,
                pinned: false,
                tags: vec![],
                current: Revision {
                    source: None,
                    sha: None,
                    hashes: hashes(&files),
                },
                previous: None,
            });
            count += 1;
        }
        self.save(m)?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(version: u8) -> Preview {
        let mut files = Files::new();
        files.insert(
            "SKILL.md".into(),
            format!("---\nname: demo\ndescription: Hello\n---\nv{version}\n")
                .into_bytes()
                .into(),
        );
        files.insert(format!("assets/{version}"), vec![0, version].into());
        Preview::analyze(
            files,
            Source::parse("org/repo", "", "demo").unwrap(),
            version.to_string().repeat(40),
            &Job::default(),
        )
        .unwrap()
    }
    #[test]
    fn lifecycle() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().canonicalize()?;
        let path = base.join("manifest.json");
        let mut store = Store::open(path.clone())?;
        assert!(Store::open(path.clone()).is_err());
        let target = Target::new(Agent::Codex, &base)?;
        let dir = target.root.join("demo");
        let j = Job::default();
        let (one, two) = (sample(1), sample(2));
        store.install(target.clone(), &one, &j)?;
        assert!(store.install(target, &one, &j).is_err());
        let diff = store.get(0)?.diff(&two, &j)?;
        assert_eq!(diff.len(), 3);
        assert!(diff[0].text.contains("+v2"));
        store.organize(0, vec!["test".into()], true)?;
        assert!(store.update(0, &two, &j).is_err());
        store.organize(0, vec![], false)?;
        store.update(0, &two, &j)?;
        assert!(!dir.join("assets/1").exists());
        assert!(dir.join("assets/2").exists());
        drop(store);
        let mut store = Store::open(path)?;
        store.rollback(0, &j)?;
        assert_eq!(
            fs::read(dir.join("SKILL.md"))?,
            one.files["SKILL.md"].as_ref()
        );
        store.toggle(0, &j)?;
        assert!(!dir.exists());
        store.toggle(0, &j)?;
        store.update(0, &sample(3), &j)?;
        store.remove(0, &j)?;
        assert!(!dir.exists());
        assert!(store.manifest().records.is_empty());
        Ok(())
    }
    #[test]
    fn conflicts_cancel_and_import() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().canonicalize()?;
        let mut s = Store::open(base.join("manifest.json"))?;
        let t = Target::new(Agent::Claude, &base)?;
        let j = Job::default();
        let cancelled = Job::default();
        cancelled.cancel();
        assert!(s.install(t.clone(), &sample(1), &cancelled).is_err());
        assert!(!t.root.join("demo").exists());
        s.install(t.clone(), &sample(1), &j)?;
        fs::write(t.root.join("demo/extra"), b"preserve")?;
        assert!(s.get(0)?.modified(&j)?);
        assert!(s.update(0, &sample(2), &j).is_err());
        assert!(s.remove(0, &j).is_err());
        assert_eq!(fs::read(t.root.join("demo/extra"))?, b"preserve");
        drop(s);
        let mut s = Store::open(base.join("new.json"))?;
        assert_eq!(s.import_local(t.clone(), &j)?, 1);
        assert_eq!(s.import_local(t, &j)?, 0);
        assert!(s.get(0)?.current.source.is_none());
        Ok(())
    }
    #[test]
    fn failed_save_restores_directory() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().canonicalize()?;
        let mut store = Store::open(base.join("manifest.json"))?;
        let target = Target::new(Agent::Custom, &base.join("skills"))?;
        let j = Job::default();
        store.install(target, &sample(1), &j)?;
        store.path = base.join("occupied");
        fs::create_dir(&store.path)?;
        assert!(store.update(0, &sample(2), &j).is_err());
        assert!(!store.get(0)?.modified(&j)?);
        assert!(!store.get(0)?.backup().exists());
        Ok(())
    }
    #[cfg(unix)]
    #[test]
    fn symlink_in_destination() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().canonicalize()?;
        let mut store = Store::open(base.join("manifest.json"))?;
        std::os::unix::fs::symlink(&base, base.join(".agents"))?;
        assert!(
            store
                .install(
                    Target::new(Agent::Codex, &base)?,
                    &sample(1),
                    &Job::default()
                )
                .is_err()
        );
        assert!(!base.join("skills").exists());
        Ok(())
    }
}
