//! SkillDock domain types and local storage.
mod store;
pub use store::*;
mod github;
mod scan;
pub use github::*;
pub use scan::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("GitHub: {0}")]
    Github(String),
    #[error("{0}")]
    Invalid(String),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("YAML: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    #[error("Cancelled")]
    Cancelled,
    #[error("Local changes or destination conflict: {0}")]
    Conflict(String),
}
pub type Result<T> = std::result::Result<T, Error>;
fn check(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(message.to_owned()))
    }
}
pub type Hashes = BTreeMap<String, String>;
pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub fn component(s: &str) -> Result<()> {
    let base = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let reserved = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) || ["COM", "LPT"].iter().any(|p| {
        base.strip_prefix(p)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    });
    check(
        !s.is_empty()
            && s.len() <= 255
            && !reserved
            && !s.ends_with(['.', ' '])
            && !s.eq_ignore_ascii_case(".git")
            && !s
                .chars()
                .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)),
        "Unsafe file name",
    )
}
pub fn relative(s: &str) -> Result<()> {
    check(
        s.len() <= 1024 && s.split('/').count() <= 40,
        "Path too long",
    )?;
    s.split('/').try_for_each(component)
}
fn folded(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase()
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Metadata {
    pub name: String,
    pub description: String,
}
pub fn metadata(data: &[u8]) -> Result<Metadata> {
    let text = std::str::from_utf8(data).map_err(|_| Error::Invalid("SKILL.md: UTF-8".into()))?;
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    check(lines.next() == Some("---"), "SKILL.md: missing YAML")?;
    let mut yaml = String::new();
    loop {
        let line = lines
            .next()
            .ok_or_else(|| Error::Invalid("Unclosed YAML".into()))?;
        if line == "---" {
            break;
        }
        check(yaml.len() + line.len() <= 32768, "YAML too large")?;
        yaml.push_str(line);
        yaml.push('\n');
    }
    let meta: Metadata = serde_yaml_ng::from_str(&yaml)?;
    let n = &meta.name;
    component(n)?;
    check(
        n.len() <= 64
            && !n.starts_with('-')
            && !n.ends_with('-')
            && !n.contains("--")
            && n.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "Invalid skill name",
    )?;
    check(!meta.description.trim().is_empty(), "Invalid description")?;
    Ok(meta)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Agent {
    Codex,
    Claude,
    Custom,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub agent: Agent,
    pub root: PathBuf,
}
impl Target {
    pub fn new(agent: Agent, base: &Path) -> Result<Self> {
        check(
            base.is_absolute()
                && !base
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir)),
            "Use an absolute directory",
        )?;
        let root = match agent {
            Agent::Codex => base.join(".agents/skills"),
            Agent::Claude => base.join(".claude/skills"),
            Agent::Custom => base.to_owned(),
        };
        check(root.parent().is_some(), "Invalid root")?;
        Ok(Self { agent, root })
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Source {
    pub repo: String,
    pub reference: String,
    pub folder: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Revision {
    pub source: Option<Source>,
    pub sha: Option<String>,
    pub hashes: Hashes,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Record {
    pub target: Target,
    pub name: String,
    pub current: Revision,
    pub previous: Option<Revision>,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub enabled: bool,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub records: Vec<Record>,
}
impl Manifest {
    pub fn default_path() -> Result<PathBuf> {
        let dirs = directories::ProjectDirs::from("io", "SkillDock", "SkillDock")
            .ok_or_else(|| Error::Invalid("No data directory".into()))?;
        Ok(dirs.data_local_dir().join("manifest.json"))
    }
    pub fn load(path: &Path) -> Result<Self> {
        Self::read(path, false)
    }
    /// Exported destinations can refer to a different operating system. Never use
    /// these paths as local authority to write, update or remove a skill.
    pub fn import_plan(path: &Path) -> Result<Self> {
        Self::read(path, true)
    }
    fn read(path: &Path, portable: bool) -> Result<Self> {
        let bytes = fs::File::open(path)?;
        let mut data = vec![];
        bytes.take(16 * 1024 * 1024 + 1).read_to_end(&mut data)?;
        check(data.len() <= 16 * 1024 * 1024, "Manifest too large")?;
        let mut m: Self = serde_json::from_slice(&data)?;
        let mut seen = std::collections::BTreeSet::new();
        for r in &m.records {
            component(&r.name)?;
            if !portable {
                Target::new(Agent::Custom, &r.target.root)?;
            }
            check(
                seen.insert(folded(&r.target.root.join(&r.name).to_string_lossy())),
                "Duplicate destination",
            )?;
            for rev in std::iter::once(&r.current).chain(&r.previous) {
                for path in rev.hashes.keys() {
                    relative(path)?;
                }
            }
        }
        if portable {
            for r in &mut m.records {
                r.target.root.clear();
                r.previous = None;
            }
        }
        Ok(m)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| Error::Invalid("Missing parent".into()))?;
        fs::create_dir_all(parent)?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(&serde_json::to_vec_pretty(self)?)?;
        tmp.as_file().sync_all()?;
        Self::load(tmp.path())?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn front_matter() {
        let m = metadata(b"---\r\nname: read-me\r\ndescription: >\r\n  a test\r\n---\r\n# test")
            .unwrap();
        assert_eq!(m.name, "read-me");
        for bad in ["Bad", "../a", "a--b", "con", "-x", "x-", "x y"] {
            assert!(
                metadata(format!("---\nname: {bad}\ndescription: ok\n---").as_bytes()).is_err()
            );
        }
        assert!(metadata(b"---\nname: x\n---").is_err());
    }
    #[test]
    fn paths() {
        for bad in [
            "../a",
            "/etc",
            "x/./y",
            "C:/win",
            "a\\b",
            "app.exe:ads",
            "con.txt",
            "Lpt².md",
            "a./x",
            "a//b",
            "a ",
            ".GIT/config",
        ] {
            assert!(relative(bad).is_err(), "{bad}");
        }
        assert!(relative("scripts/hello.rs").is_ok());
    }
    #[test]
    fn adapters_and_manifest() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let base = tmp.path();
        for (a, dir) in [
            (Agent::Codex, ".agents/skills"),
            (Agent::Claude, ".claude/skills"),
            (Agent::Custom, ""),
        ] {
            let t = Target::new(a, base)?;
            assert_eq!(t.root, base.join(dir));
            let p = base.join("manifest.json");
            let record = Record {
                target: t,
                name: "demo".into(),
                tags: vec!["dev".into()],
                enabled: true,
                pinned: false,
                current: Revision {
                    source: None,
                    sha: None,
                    hashes: Hashes::from([("SKILL.md".into(), hash(b"ok"))]),
                },
                previous: None,
            };
            let mut m = Manifest {
                records: vec![record.clone()],
            };
            m.save(&p)?;
            assert_eq!(Manifest::load(&p)?, m);
            let plan = Manifest::import_plan(&p)?;
            assert!(plan.records[0].target.root.as_os_str().is_empty());
            assert_eq!(plan.records[0].current, m.records[0].current);
            m.records.push(record);
            assert!(m.save(&p).is_err());
            assert_eq!(Manifest::load(&p)?.records.len(), 1);
        }
        Ok(())
    }
}
