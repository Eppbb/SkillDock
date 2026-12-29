#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use eframe::egui;
fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1130., 770.])
            .with_min_inner_size([860., 590.]),
        ..Default::default()
    };
    eframe::run_native(
        locale::EN.skilldock,
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
mod locale;
mod theme;
use theme::*;
mod views;
mod worker;
use egui::{Frame, Key, RichText, ScrollArea, TextEdit, Ui};
use skilldock_core::*;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use worker::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Library,
    Add,
    Updates,
    Settings,
}
#[derive(Clone, Copy)]
struct Lang(bool);
impl Lang {
    fn text(self) -> &'static locale::Text {
        if self.0 { &locale::EN } else { &locale::IT }
    }
    fn page(self, p: Page) -> &'static str {
        match p {
            Page::Library => self.text().installed,
            Page::Add => self.text().add_from_github,
            Page::Updates => self.text().updates,
            Page::Settings => self.text().settings,
        }
    }
    fn agent(self, a: Agent) -> &'static str {
        match a {
            Agent::Codex => self.text().codex,
            Agent::Claude => self.text().claude_code,
            Agent::Custom => self.text().custom,
        }
    }
}
#[derive(Default)]
struct Input {
    repo: String,
    reference: String,
    folder: String,
    search: String,
    agent: Option<Agent>,
    project: bool,
    selected: [bool; 3],
    config: String,
    token: String,
    tags: Vec<String>,
}
struct App {
    selected: usize,
    worker: Worker,
    job: Option<Job>,
    progress: Arc<[AtomicUsize; 2]>,
    settings: Settings,
    home: PathBuf,
    manifest_path: PathBuf,
    manifest: Arc<Manifest>,
    dirty: Vec<bool>,
    page: Page,
    msg: String,
    error: bool,
    ready: bool,
    input: Input,
    repo: Option<Arc<Repository>>,
    review: Option<Arc<Review>>,
    file: String,
    jump_line: Option<usize>,
    tab: usize,
    pending: Option<(String, Operation)>,
    recipes: Vec<Record>,
    recipe: Option<Record>,
}
#[derive(Clone)]
enum Operation {
    Install(Vec<Target>),
    Update(usize),
    Remove(usize),
    Rollback(usize),
    Forget,
}
impl App {
    fn new(ctx: &egui::Context) -> Self {
        fonts(ctx);
        let job = Job::default();
        let worker = Worker::start(ctx.clone(), job.clone());
        Self {
            selected: 0,
            worker,
            job: Some(job),
            progress: Arc::default(),
            settings: Settings::default(),
            home: PathBuf::new(),
            manifest_path: PathBuf::new(),
            manifest: Arc::default(),
            dirty: vec![],
            page: Page::Library,
            msg: String::new(),
            error: false,
            ready: false,
            input: Input {
                selected: [true, false, false],
                ..Default::default()
            },
            repo: None,
            review: None,
            file: String::new(),
            jump_line: None,
            tab: 0,
            pending: None,
            recipes: vec![],
            recipe: None,
        }
    }
    fn lang(&self) -> Lang {
        Lang(self.settings.english)
    }
    fn run(&mut self, work: impl FnOnce(&mut State, &Job) -> Result<Output> + Send + 'static) {
        if self.job.is_some() {
            return;
        }
        self.msg.clear();
        let progress = self.progress.clone();
        let job = Job::new(move |n, t| {
            progress[0].store(n, Ordering::Relaxed);
            progress[1].store(t, Ordering::Relaxed);
        });
        if self.worker.tx.send((job.clone(), Box::new(work))).is_ok() {
            self.job = Some(job)
        } else {
            self.fail(self.lang().text().worker_offline)
        }
    }
    fn fail(&mut self, e: impl ToString) {
        self.msg = e.to_string();
        self.error = true
    }
    fn report_error(&mut self, error: Error) {
        let t = self.lang().text();
        let help = match &error {
            Error::Invalid(message) if message == locale::EN.key_help => {
                return self.fail(t.key_help);
            }
            Error::Invalid(message) if message == locale::EN.home_help => {
                return self.fail(t.home_help);
            }
            Error::Github(_) => t.network_help,
            Error::Conflict(_) => t.conflict_help,
            Error::Io(_) => t.io_help,
            Error::Json(_) => t.json_help,
            Error::Yaml(_) => t.yaml_help,
            _ => t.check_the_details_and_retry,
        };
        self.fail(format!("{error}  {help}"));
    }
    fn poll(&mut self) {
        if let Ok(reply) = self.worker.rx.try_recv() {
            self.job = None;
            self.error = false;
            if let Some((m, d)) = reply.snapshot {
                self.input.tags = m.records.iter().map(|r| r.tags.join(", ")).collect();
                self.manifest = Arc::new(m);
                self.dirty = d;
            }
            match reply.output {
                Ok(Output::Init(s, home, path)) => {
                    self.ready = true;
                    self.settings = s;
                    self.home = home;
                    self.manifest_path = path;
                    self.input.config = self
                        .home
                        .join("skilldock-export.json")
                        .display()
                        .to_string();
                }
                Ok(Output::Repo(r)) => {
                    self.repo = Some(r);
                    self.review = None;
                }
                Ok(Output::Review(r)) => {
                    self.tab = if r.update.is_some() { 2 } else { 0 };
                    self.file = locale::SKILL_FILE.into();
                    self.jump_line = None;
                    self.review = Some(r);
                }
                Ok(Output::Refresh) => {
                    self.review = None;
                    self.repo = None;
                    self.recipe = None;
                    self.page = Page::Library;
                    self.msg = self.lang().text().library_refreshed.into();
                }
                Ok(Output::Imported(m)) => {
                    self.recipes = m.records;
                    self.msg = self
                        .lang()
                        .text()
                        .configuration_loaded_review_individual_skills
                        .into();
                }
                Ok(Output::Done(text)) => self.msg = text,
                Err(Error::Cancelled) => self.msg = self.lang().text().cancelled.into(),
                Err(e) => self.report_error(e),
            }
        }
    }
    fn execute(&mut self, op: Operation) {
        let review = self.review.clone();
        let recipe = self.recipe.clone();
        let l = self.lang();
        match op {
            Operation::Forget => {
                self.settings.use_token = false;
                let settings = self.settings.clone();
                self.run(move |s, _| {
                    token(None)?;
                    s.settings(&settings)?;
                    Ok(Output::Done(l.text().token_deleted.into()))
                })
            }
            _ => self.run(move |s, j| {
                match op {
                    Operation::Remove(i) => s.store.remove(i, j)?,
                    Operation::Rollback(i) => s.store.rollback(i, j)?,
                    Operation::Update(i) => {
                        s.store.update(i, &review.as_ref().unwrap().preview, j)?
                    }
                    Operation::Install(targets) => {
                        let p = &review.as_ref().unwrap().preview;
                        for t in targets {
                            s.store.install(t, p, j)?;
                            if let Some(r) = &recipe {
                                let i = s.store.manifest().records.len() - 1;
                                s.store.organize(i, r.tags.clone(), r.pinned)?;
                                if !r.enabled {
                                    s.store.toggle(i, j)?;
                                }
                            }
                        }
                    }
                    Operation::Forget => {
                        return Err(Error::Invalid(l.text().worker_offline.into()));
                    }
                }
                Ok(Output::Refresh)
            }),
        }
    }
    fn draw(&mut self, ctx: &egui::Context) {
        let l = self.lang();
        apply(ctx, &self.settings);
        if let Some(job) = &self.job
            && ctx.input(|i| i.viewport().close_requested())
        {
            job.cancel();
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let blocked = self.job.is_some() || self.pending.is_some() || !self.ready;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if let Some(j) = &self.job {
                j.cancel()
            } else {
                self.pending = None
            }
        }
        egui::SidePanel::left("nav")
            .exact_width(184.)
            .resizable(false)
            .frame(
                Frame::new()
                    .inner_margin(12)
                    .fill(ctx.style().visuals.faint_bg_color),
            )
            .show(ctx, |ui| {
                ui.heading(l.text().skilldock);
                ui.small(env!("CARGO_PKG_VERSION"));
                ui.add_space(16.);
                ui.add_enabled_ui(!blocked, |ui| {
                    for (k, page) in [Page::Library, Page::Add, Page::Updates, Page::Settings]
                        .into_iter()
                        .enumerate()
                    {
                        let active = page == self.page;
                        let key = [Key::Num1, Key::Num2, Key::Num3, Key::Num4][k];
                        if nav(ui, l.page(page), active)
                            || (!blocked
                                && ctx.input(|i| i.modifiers.command && i.key_pressed(key)))
                        {
                            self.page = page;
                            self.msg.clear();
                        }
                    }
                });
                ui.add_space(16.);
                ui.small(l.text().ctrl_cmd_1_4);
            });
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .inner_margin(16)
                    .fill(ctx.style().visuals.panel_fill),
            )
            .show(ctx, |ui| {
                let inspecting = self.review.clone().filter(|r| {
                    self.page
                        == if r.update.is_some() {
                            Page::Updates
                        } else {
                            Page::Add
                        }
                });
                ui.heading(if inspecting.is_some() {
                    l.text().inspect_skill
                } else {
                    l.page(self.page)
                });
                if let Some(review) = &inspecting {
                    let revision = review.preview.revision();
                    ui.monospace(format!(
                        "{}  {}",
                        l.text().commit,
                        revision.sha.as_deref().unwrap_or_default()
                    ));
                }
                ui.separator();
                if let Some(j) = &self.job {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                    let [n, t] = self.progress.each_ref().map(|v| v.load(Ordering::Relaxed));
                    ui.horizontal_wrapped(|ui| {
                        if t > 0 {
                            ui.add(
                                egui::ProgressBar::new(progress_fraction(
                                    ui,
                                    n,
                                    t,
                                    self.settings.reduce_motion,
                                ))
                                .desired_width(200.)
                                .show_percentage(),
                            );
                        }
                        ui.label(format!("{}  {n}", l.text().working));
                        if ui.button(l.text().cancel).clicked() {
                            j.cancel()
                        }
                    });
                }
                if !self.msg.is_empty() {
                    if self.error {
                        ui.label(format!("! {}", self.msg));
                    } else {
                        ui.label(&self.msg);
                    }
                }
                ui.add_space(4.);
                ui.add_enabled_ui(!blocked, |ui| {
                    ScrollArea::vertical()
                        .id_salt((self.page as u8, inspecting.is_some()))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width() - 8.);
                            let state = (
                                self.page as u8,
                                inspecting.is_some(),
                                self.manifest.records.len(),
                                self.tab,
                            );
                            let id = egui::Id::new("transition");
                            if ui.data_mut(|d| d.get_temp::<(u8, bool, usize, usize)>(id))
                                != Some(state)
                            {
                                ui.data_mut(|d| {
                                    d.insert_temp(id, state);
                                    d.remove::<f64>(id.with("time"));
                                });
                            }
                            transition(ui, id.with("time"), self.settings.reduce_motion);
                            match self.page {
                                Page::Library => self.library(ui, false),
                                Page::Updates => self.library(ui, true),
                                Page::Add => self.add(ui),
                                Page::Settings => self.settings_view(ui),
                            }
                        });
                });
            });
        if let Some((message, op)) = self.pending.clone() {
            let response = egui::Modal::new("approve".into()).show(ctx, |ui| {
                ui.set_width(450.);
                ui.heading(l.text().confirm_operation);
                ui.label(message);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(l.text().cancel).clicked() {
                        self.pending = None
                    }
                    if primary(ui, l.text().confirm) {
                        self.pending = None;
                        self.execute(op)
                    }
                });
            });
            if response.should_close() {
                self.pending = None
            }
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll();
        self.draw(ctx)
    }
}
