use serde::{Deserialize, Serialize};
use skilldock_core::*;
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    pub english: bool,
    #[serde(default)]
    pub migrated: bool,
    #[serde(default)]
    pub system: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    pub dark: bool,
    pub use_token: bool,
    pub project: String,
    pub custom: String,
    pub codex: String,
    pub claude: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            english: true,
            migrated: true,
            system: true,
            reduce_motion: false,
            dark: true,
            use_token: false,
            project: String::new(),
            custom: String::new(),
            codex: String::new(),
            claude: String::new(),
        }
    }
}
impl Settings {
    pub fn targets(&self, home: &Path, project: bool, selected: [bool; 3]) -> Result<Vec<Target>> {
        let mut targets = vec![];
        for (agent, enabled, custom) in [
            (Agent::Codex, selected[0], &self.codex),
            (Agent::Claude, selected[1], &self.claude),
            (Agent::Custom, selected[2], &self.custom),
        ] {
            if !enabled {
                continue;
            }
            let t = if agent == Agent::Custom || (!project && !custom.is_empty()) {
                let mut t = Target::new(Agent::Custom, Path::new(custom))?;
                t.agent = agent;
                t
            } else {
                Target::new(
                    agent,
                    if project {
                        Path::new(&self.project)
                    } else {
                        home
                    },
                )?
            };
            if targets.iter().any(|other: &Target| other.root == t.root) {
                return Err(Error::Invalid(
                    crate::locale::EN.select_an_agent_and_use_distinct.into(),
                ));
            }
            targets.push(t);
        }
        if targets.is_empty() {
            return Err(Error::Invalid(
                crate::locale::EN.select_an_agent_and_use_distinct.into(),
            ));
        }
        Ok(targets)
    }
}
#[derive(Default)]
pub struct Tree {
    pub dirs: std::collections::BTreeMap<String, Tree>,
    pub files: Vec<(String, Kind, usize)>,
}
pub struct Review {
    pub tree: Tree,
    pub preview: Preview,
    pub update: Option<usize>,
    pub changes: Vec<Change>,
    pub kinds: Vec<(String, Kind, usize)>,
}
impl Review {
    pub fn new(preview: Preview, update: Option<usize>, changes: Vec<Change>) -> Self {
        let kinds: Vec<_> = preview
            .files()
            .iter()
            .map(|(p, d)| (p.clone(), kind(p, d), d.len()))
            .collect();
        let mut tree = Tree::default();
        for entry in &kinds {
            let mut node = &mut tree;
            if let Some((parent, _)) = entry.0.rsplit_once('/') {
                for part in parent.split('/') {
                    node = node.dirs.entry(part.into()).or_default();
                }
            }
            node.files.push(entry.clone());
        }
        Self {
            tree,
            preview,
            update,
            changes,
            kinds,
        }
    }
}
pub enum Output {
    Init(Settings, PathBuf, PathBuf),
    Repo(Arc<Repository>),
    Review(Arc<Review>),
    Imported(Manifest),
    Done(String),
    Refresh,
}
pub struct State {
    pub store: Store,
    pub config: PathBuf,
    pub runtime: tokio::runtime::Runtime,
}
impl State {
    pub fn read_settings(&self) -> Result<Settings> {
        if !self.config.try_exists()? {
            return Ok(Settings::default());
        }
        let mut prefs: Settings = serde_json::from_slice(&std::fs::read(&self.config)?)?;
        if !prefs.migrated {
            prefs.english = true;
            prefs.migrated = true;
            self.settings(&prefs)?;
        }
        Ok(prefs)
    }

    pub fn settings(&self, s: &Settings) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(self.config.parent().unwrap())?;
        tmp.write_all(&serde_json::to_vec(s)?)?;
        tmp.persist(&self.config).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn fetch(&self, src: &Source, token: bool, j: &Job) -> Result<Repository> {
        let value = if token {
            Some(entry()?.get_password().map_err(key_error)?)
        } else {
            None
        };
        self.runtime.block_on(async{
 tokio::select!{
 res=download(src,value.as_deref(),j)=>res,
 _=async{while !j.cancelled(){tokio::time::sleep(Duration::from_millis(100)).await}}=>Err(Error::Cancelled)
 }
 })
    }
}
fn key_error(_: keyring::Error) -> Error {
    Error::Invalid(crate::locale::EN.key_help.into())
}
fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new("io.skilldock.SkillDock", "github").map_err(key_error)
}
pub fn token(value: Option<String>) -> Result<()> {
    let key = entry()?;
    if let Some(t) = value {
        key.set_password(t.trim()).map_err(key_error)
    } else {
        key.delete_credential().map_err(key_error)
    }
}
type Work = Box<dyn FnOnce(&mut State, &Job) -> Result<Output> + Send>;
pub struct Reply {
    pub output: Result<Output>,
    pub snapshot: Option<(Manifest, Vec<bool>)>,
}
pub struct Worker {
    pub tx: mpsc::Sender<(Job, Work)>,
    pub rx: mpsc::Receiver<Reply>,
}
fn init() -> Result<(State, Output)> {
    let path = Manifest::default_path()?;
    let config = path.with_file_name("settings.json");
    let store = Store::open(path.clone())?;
    let home = directories::BaseDirs::new()
        .ok_or_else(|| Error::Invalid(crate::locale::EN.home_help.into()))?
        .home_dir()
        .to_owned();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let state = State {
        store,
        config,
        runtime,
    };
    let settings = state.read_settings()?;
    Ok((state, Output::Init(settings, home, path)))
}
impl Worker {
    pub fn start(ctx: eframe::egui::Context, first: Job) -> Self {
        let (tx, requests) = mpsc::channel::<(Job, Work)>();
        let (results, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut state, out) = match init() {
                Ok(s) => s,
                Err(e) => {
                    let _ = results.send(Reply {
                        output: Err(e),
                        snapshot: None,
                    });
                    ctx.request_repaint();
                    return;
                }
            };
            let send = |state: &State, output: Result<Output>, job: &Job| {
                let snapshot = if matches!(output, Ok(Output::Init(..) | Output::Refresh) | Err(_))
                {
                    let m = state.store.manifest().clone();
                    let dirty = m
                        .records
                        .iter()
                        .map(|r| r.modified(job).unwrap_or(true))
                        .collect();
                    Some((m, dirty))
                } else {
                    None
                };
                let _ = results.send(Reply { output, snapshot });
                ctx.request_repaint();
            };
            send(&state, Ok(out), &first);
            while let Ok((job, work)) = requests.recv() {
                let out = job.progress(0, 0).and_then(|_| work(&mut state, &job));
                send(&state, out, &job);
            }
        });
        Self { tx, rx }
    }
}

#[test]
fn scope_and_overrides() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().canonicalize()?;
    let project = home.join("project");
    let prefs = Settings {
        codex: home.join("override").display().to_string(),
        project: project.display().to_string(),
        ..Default::default()
    };
    assert_eq!(
        prefs.targets(&home, false, [true, false, false])?[0].root,
        home.join("override")
    );
    let targets = prefs.targets(&home, true, [true, true, false])?;
    assert_eq!(targets[0].root, project.join(".agents/skills"));
    assert_eq!(targets[1].root, project.join(".claude/skills"));
    assert!(prefs.targets(&home, false, [false, false, true]).is_err());
    Ok(())
}

#[test]
fn language_migrates_once() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let state = State {
        store: Store::open(temp.path().join("manifest.json"))?,
        config: temp.path().join("settings.json"),
        runtime: tokio::runtime::Builder::new_current_thread().build()?,
    };
    let clean = state.read_settings()?;
    assert!(clean.english && clean.system);
    let mut old = serde_json::to_value(clean)?;
    old.as_object_mut().unwrap().remove("migrated");
    old["english"] = false.into();
    old["custom"] = "test-path".into();
    std::fs::write(&state.config, serde_json::to_vec(&old)?)?;
    let mut migrated = state.read_settings()?;
    assert!(migrated.english && migrated.migrated);
    assert_eq!(migrated.custom, "test-path");
    migrated.english = false;
    state.settings(&migrated)?;
    assert!(!state.read_settings()?.english);
    Ok(())
}
