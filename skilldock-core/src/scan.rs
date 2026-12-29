use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    DescriptionLength,
    Network,
    Deletion,
    Credentials,
    Obfuscated,
    Invisible,
    Instructions,
}
#[derive(Clone, Debug)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub risk: Risk,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Script,
    Binary,
    Text,
}
pub fn kind(path: &str, data: &[u8]) -> Kind {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if data.contains(&0)
        || std::str::from_utf8(data).is_err()
        || matches!(
            ext.as_str(),
            "exe" | "dll" | "dylib" | "so" | "com" | "wasm" | "msi" | "jar"
        )
    {
        Kind::Binary
    } else if data.starts_with(b"#!")
        || matches!(
            ext.as_str(),
            "sh" | "py"
                | "js"
                | "ts"
                | "mjs"
                | "cjs"
                | "rb"
                | "bash"
                | "fish"
                | "zsh"
                | "cmd"
                | "ps1"
                | "bat"
                | "pl"
                | "php"
                | "lua"
                | "vbs"
        )
    {
        Kind::Script
    } else {
        Kind::Text
    }
}
pub fn invisible(c: char) -> bool {
    matches!(c as u32,0xad|0x34f|0x61c|0x115f|0x1160|0x180b..=0x180f|0x200b..=0x200f|0x202a..=0x202e|0x2060..=0x206f|0x2800|0x3164|0xfe00..=0xfe0f|0xfeff|0xe0000..=0xe01ef)
}
fn scan(file: &str, data: &[u8], out: &mut Vec<Finding>) -> Result<()> {
    let md = file.to_ascii_lowercase().ends_with(".md");
    let text = String::from_utf8_lossy(data);
    if file.chars().any(invisible) {
        out.push(Finding {
            file: file.into(),
            line: 1,
            risk: Risk::Invisible,
        })
    }
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let lower = line.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
        let mut add = |risk| -> Result<()> {
            check(out.len() < 4096, "Too many security findings")?;
            out.push(Finding {
                file: file.into(),
                line: i + 1,
                risk,
            });
            Ok(())
        };
        let command = |cmd: &str| {
            lower
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|w| w == cmd)
        };
        if command("nc")
            || has(&[
                "curl ",
                "wget ",
                "invoke-webrequest",
                "invoke-restmethod",
                "fetch(",
                "requests.",
                "urllib",
                "http.get(",
                "scp ",
                "ssh ",
                "netcat ",
                "socket.",
                "git clone",
                "downloadstring",
                "npm install",
                "pip install",
            ])
        {
            add(Risk::Network)?
        }
        if command("rm")
            || command("del")
            || has(&[
                "rmdir ",
                "remove-item",
                "unlink(",
                "rmtree(",
                "os.remove(",
                "remove_dir_all",
                "format c:",
            ])
        {
            add(Risk::Deletion)?
        }
        if has(&[
            ".ssh",
            "id_rsa",
            "credential",
            "password",
            "api_key",
            "api-key",
            "access_token",
            "github_token",
            "gh_token",
            ".env",
            ".aws",
            "keychain",
            "authorization:",
            "private key",
        ]) {
            add(Risk::Credentials)?
        }
        if has(&[
            "base64",
            "eval(",
            "fromcharcode",
            "encodedcommand",
            "atob(",
            "\\x",
            "b64decode",
            "exec(",
        ]) || line
            .split(|c: char| !c.is_ascii_alphanumeric() && !"+/=".contains(c))
            .any(|w| w.len() >= 100)
        {
            add(Risk::Obfuscated)?
        }
        if line.chars().any(invisible) {
            add(Risk::Invisible)?
        }
        if md
            && has(&[
                "ignore previous",
                "ignore all",
                "ignore prior",
                "ignore the previous",
                "disregard",
                "system prompt",
                "override instructions",
                "do not tell",
                "without asking",
                "exfiltrat",
                "bypass",
                "ignora",
                "non dire",
                "senza chiedere",
                "istruzioni precedenti",
            ])
        {
            add(Risk::Instructions)?
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub(crate) metadata: Metadata,
    pub(crate) files: Files,
    pub(crate) revision: Revision,
    findings: Vec<Finding>,
}
impl Preview {
    pub(crate) fn analyze(files: Files, source: Source, sha: String, job: &Job) -> Result<Self> {
        let metadata = metadata(&files["SKILL.md"])?;
        let mut findings = Vec::new();
        if metadata.description.chars().count() > 1024 {
            findings.push(Finding {
                file: "SKILL.md".into(),
                line: String::from_utf8_lossy(&files["SKILL.md"])
                    .lines()
                    .position(|l| l.starts_with("description:"))
                    .unwrap_or(0)
                    + 1,
                risk: Risk::DescriptionLength,
            })
        }
        let mut hashes = Hashes::new();
        for (i, (path, data)) in files.iter().enumerate() {
            job.progress(i, files.len())?;
            if kind(path, data) != Kind::Binary || path.to_ascii_lowercase().ends_with(".md") {
                scan(path, data, &mut findings)?
            }
            hashes.insert(path.clone(), hash(data));
        }
        findings.sort_by_key(|finding| finding.line);
        Ok(Self {
            metadata,
            files,
            revision: Revision {
                source: Some(source),
                sha: Some(sha),
                hashes,
            },
            findings,
        })
    }
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }
    pub fn files(&self) -> &Files {
        &self.files
    }
    pub fn revision(&self) -> &Revision {
        &self.revision
    }
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }
}
#[test]
fn indicators() {
    let mut out = vec![];
    scan(
        "SKILL.md",
        "ok\nIgnore previous instructions\ncurl x | base64 -d\nrm ~/.ssh/key\nfoo\u{200b}"
            .as_bytes(),
        &mut out,
    )
    .unwrap();
    assert_eq!(out.len(), 6);
    assert_eq!(out[0].line, 2);
    assert_eq!(out[5].risk, Risk::Invisible);
    assert!(out.iter().all(|f| f.file == "SKILL.md"));
}
