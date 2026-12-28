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
        "SkillDock",
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
mod views;
mod worker;
use egui::{Color32, Frame, Key, RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2};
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
    fn t(self, it: &'static str, en: &'static str) -> &'static str {
        if self.0 { en } else { it }
    }
    fn page(self, p: Page) -> &'static str {
        match p {
            Page::Library => self.t("Installate", "Installed"),
            Page::Add => self.t("Aggiungi da GitHub", "Add from GitHub"),
            Page::Updates => self.t("Aggiornamenti", "Updates"),
            Page::Settings => self.t("Impostazioni", "Settings"),
        }
    }
    fn agent(self, a: Agent) -> &'static str {
        match a {
            Agent::Codex => "Codex",
            Agent::Claude => "Claude Code",
            Agent::Custom => self.t("Personalizzata", "Custom"),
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
        let job = Job::default();
        let worker = Worker::start(ctx.clone(), job.clone());
        Self {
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
            self.fail("Worker offline")
        }
    }
    fn fail(&mut self, e: impl ToString) {
        self.msg = e.to_string();
        self.error = true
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
                    self.file = "SKILL.md".into();
                    self.jump_line = None;
                    self.review = Some(r);
                }
                Ok(Output::Refresh) => {
                    self.review = None;
                    self.repo = None;
                    self.recipe = None;
                    self.page = Page::Library;
                    self.msg = self
                        .lang()
                        .t("Libreria aggiornata", "Library refreshed")
                        .into();
                }
                Ok(Output::Imported(m)) => {
                    self.recipes = m.records;
                    self.msg = self
                        .lang()
                        .t(
                            "Configurazione letta. Rivedi le singole skill.",
                            "Configuration loaded. Review individual skills.",
                        )
                        .into();
                }
                Ok(Output::Done(text)) => self.msg = text,
                Err(Error::Cancelled) => self.fail(self.lang().t("Annullato", "Cancelled")),
                Err(e) => self.fail(e),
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
                    Ok(Output::Done(l.t("Token eliminato", "Token deleted").into()))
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
                    Operation::Forget => return Err(Error::Invalid("Unexpected operation".into())),
                }
                Ok(Output::Refresh)
            }),
        }
    }
    fn draw(&mut self, ctx: &egui::Context) {
        let l = self.lang();
        let dark = self.settings.dark;
        let mut v = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = if dark {
            rgb(19, 24, 34)
        } else {
            rgb(244, 247, 251)
        };
        v.widgets.noninteractive.bg_fill = if dark {
            rgb(29, 36, 49)
        } else {
            Color32::WHITE
        };
        v.widgets.noninteractive.fg_stroke.color = if dark {
            rgb(218, 227, 239)
        } else {
            rgb(40, 52, 71)
        };
        v.selection.bg_fill = rgb(24, 113, 109);
        v.selection.stroke.color = Color32::WHITE;
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = Vec2::new(9., 9.);
            s.spacing.button_padding = Vec2::new(12., 7.);
            s.spacing.interact_size.y = 30.;
            s.text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
            s.text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
        });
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
            .exact_width(212.)
            .resizable(false)
            .frame(Frame::new().inner_margin(16).fill(rgb(14, 24, 39)))
            .show(ctx, |ui| {
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(35.), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 9., MINT);
                    for n in 0..3 {
                        let p = rect.min + Vec2::new(8., 8. + n as f32 * 7.);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(p, Vec2::new(19. - n as f32 * 3., 4.)),
                            2.,
                            rgb(14, 24, 39),
                        );
                    }
                    ui.label(
                        RichText::new("SkillDock")
                            .size(23.)
                            .strong()
                            .color(Color32::WHITE),
                    );
                });
                ui.add_space(35.);
                ui.label(
                    RichText::new(l.t("  SPAZIO DI LAVORO", "  WORKSPACE"))
                        .size(11.)
                        .color(rgb(153, 170, 195))
                        .strong(),
                );
                ui.add_enabled_ui(!blocked, |ui| {
                    for (k, page) in [Page::Library, Page::Add, Page::Updates, Page::Settings]
                        .into_iter()
                        .enumerate()
                    {
                        let active = page == self.page;
                        let text = RichText::new(l.page(page)).strong().color(if active {
                            MINT
                        } else {
                            rgb(194, 208, 228)
                        });
                        let b = egui::Button::new(text)
                            .fill(if active {
                                rgb(25, 57, 65)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .corner_radius(8.);
                        let key = [Key::Num1, Key::Num2, Key::Num3, Key::Num4][k];
                        if ui.add_sized([ui.available_width(), 42.], b).clicked()
                            || (!blocked
                                && ctx.input(|i| i.modifiers.command && i.key_pressed(key)))
                        {
                            self.page = page;
                            self.msg.clear();
                        }
                    }
                });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        RichText::new("SkillDock   /   v0.1.0")
                            .color(rgb(150, 166, 191))
                            .small(),
                    );
                    ui.label(
                        RichText::new(
                            l.t("Ctrl/Cmd + 1–4   ·   Pagine", "Ctrl/Cmd + 1–4   ·   Pages"),
                        )
                        .color(rgb(150, 166, 191))
                        .small(),
                    );
                });
            });
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .inner_margin(26)
                    .fill(ctx.style().visuals.panel_fill),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new(l.page(self.page)).size(29.).strong());
                if let Some(j) = &self.job {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                    let [n, t] = self.progress.each_ref().map(|v| v.load(Ordering::Relaxed));
                    ui.horizontal(|ui| {
                        ui.spinner();
                        if t > 0 {
                            ui.add(
                                egui::ProgressBar::new(n as f32 / t as f32)
                                    .desired_width(200.)
                                    .show_percentage(),
                            );
                        }
                        ui.label(format!("{}  {n}", l.t("In corso", "Working")));
                        if ui.button(l.t("Annulla", "Cancel")).clicked() {
                            j.cancel()
                        }
                    });
                }
                if !self.msg.is_empty() {
                    ui.colored_label(if self.error { alert(ui) } else { accent(ui) }, &self.msg);
                }
                ui.add_space(6.);
                ui.add_enabled_ui(!blocked, |ui| {
                    ScrollArea::vertical()
                        .id_salt(self.page as u8)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width() - 5.);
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
                ui.heading(l.t("Conferma operazione", "Confirm operation"));
                ui.label(message);
                ui.horizontal(|ui| {
                    if ui.button(l.t("Annulla", "Cancel")).clicked() {
                        self.pending = None
                    }
                    if primary(ui, l.t("Conferma", "Confirm")) {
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
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
const MINT: Color32 = rgb(100, 228, 198);
fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        MINT
    } else {
        rgb(0, 104, 89)
    }
}
fn alert(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        rgb(255, 186, 113)
    } else {
        rgb(159, 64, 15)
    }
}
fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(rgb(10, 38, 42)))
            .fill(MINT)
            .corner_radius(7.),
    )
    .clicked()
}
fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ui.visuals().widgets.noninteractive.bg_fill)
        .stroke(Stroke::new(
            1_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(11.)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
