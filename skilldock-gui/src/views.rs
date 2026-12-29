use super::*;

fn field(ui: &mut Ui, title: &str, text: &mut String, hint: &str) {
    ui.label(title);
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
}
fn risk(l: Lang, r: Risk) -> &'static str {
    match r {
        Risk::DescriptionLength => l.text().description_over_1024_characters,
        Risk::Credentials => l.text().credentials,
        Risk::Deletion => l.text().deletion,
        Risk::Network => l.text().network,
        Risk::Obfuscated => l.text().possible_obfuscation,
        Risk::Invisible => l.text().invisible_unicode,
        Risk::Instructions => l.text().suspicious_instructions,
    }
}
impl App {
    pub(super) fn library(&mut self, ui: &mut Ui, updates: bool) {
        let l = self.lang();
        if updates && let Some(r) = self.review.clone().filter(|r| r.update.is_some()) {
            if ui.button(l.text().back_to_list).clicked() {
                self.review = None;
                return;
            }
            self.preview(ui, &r);
            return;
        }
        let manifest = self.manifest.clone();
        let records = &manifest.records;
        if records.is_empty() {
            ui.add_space(16.);
            ui.heading(if updates {
                l.text().no_skills_to_update
            } else {
                l.text().no_installed_skills
            });
            ui.label(l.text().review_the_files_before_installing_a);
            ui.horizontal_wrapped(|ui| {
                if primary(ui, l.text().add_from_github) {
                    self.page = Page::Add
                }
                if ui.button(l.text().import_from_disk).clicked() {
                    self.page = Page::Settings
                }
            });
            return;
        }
        if !updates && ui.button(l.text().rescan_files).clicked() {
            self.run(|_, _| Ok(Output::Refresh))
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.input.search)
                    .hint_text(l.text().search_name_repo_or_tag)
                    .desired_width(225.),
            );
            ui.selectable_value(&mut self.input.agent, None, l.text().all);
            for a in [Agent::Codex, Agent::Claude, Agent::Custom] {
                ui.selectable_value(&mut self.input.agent, Some(a), l.agent(a));
            }
        });
        let query = self.input.search.to_lowercase();
        let mut matches = vec![];
        for (i, r) in records.iter().enumerate() {
            let repo = r.current.source.as_ref().map_or("", |s| &s.repo);
            if self.input.agent.is_some_and(|a| a != r.target.agent)
                || !format!("{} {repo} {}", r.name, r.tags.join(" "))
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            matches.push(i);
        }
        if matches.is_empty() {
            ui.label(l.text().no_matches_change_the_filters);
            return;
        }
        if !matches.contains(&self.selected) {
            self.selected = matches[0];
        }
        ui.separator();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(192., 0.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    for &idx in &matches {
                        let record = &records[idx];
                        if nav(ui, &record.name, self.selected == idx) {
                            self.selected = idx
                        }
                        ui.small(l.agent(record.target.agent));
                    }
                },
            );
            ui.separator();
            ui.vertical(|ui| {
                let i = self.selected;
                let r = &records[i];
                let repo = r.current.source.as_ref().map_or("", |s| &s.repo);
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(&r.name);
                        ui.colored_label(ui.visuals().text_color(), l.agent(r.target.agent));
                        ui.label(if r.enabled {
                            l.text().active
                        } else {
                            l.text().disabled
                        });
                        if r.pinned {
                            ui.label(l.text().pinned);
                        }
                        if records.iter().enumerate().any(|(n, other)| {
                            n != i
                                && (r.name == other.name
                                    || r.current.hashes == other.current.hashes)
                        }) {
                            ui.colored_label(ui.visuals().text_color(), l.text().duplicate);
                        }
                    });
                    ui.small(r.path().display().to_string());
                    if let Some(src) = &r.current.source {
                        ui.label(format!("{repo}  /  {}  @  {}", src.folder, src.reference));
                    }
                    if let Some(sha) = &r.current.sha {
                        ui.monospace(sha);
                    }
                    if self.dirty[i] {
                        ui.colored_label(
                            ui.visuals().text_color(),
                            l.text().changed_or_unreadable_files_changes_blocked,
                        );
                    }
                    if updates {
                        if let Some(src) = r.current.source.clone() {
                            if !r.pinned
                                && !self.dirty[i]
                                && primary(ui, l.text().check_for_updates)
                            {
                                let auth = self.settings.use_token;
                                self.run(move |s, j| {
                                    let repo = s.fetch(&src, auth, j)?;
                                    let record = &s.store.manifest().records[i];
                                    if record.current.sha.as_deref() == Some(repo.sha()) {
                                        return Ok(Output::Done(
                                            l.text().already_up_to_date.into(),
                                        ));
                                    }
                                    let p = repo.inspect(&src.folder, j)?;
                                    let changes = record.diff(&p, j)?;
                                    Ok(Output::Review(Arc::new(Review::new(p, Some(i), changes))))
                                });
                            }
                        } else {
                            ui.label(l.text().local_import_without_a_github_source);
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(l.text().tags);
                            ui.add(
                                TextEdit::singleline(&mut self.input.tags[i])
                                    .desired_width(210.)
                                    .hint_text(l.text().tag_hint),
                            );
                            let mut pinned = r.pinned;
                            if r.current.sha.is_some() {
                                ui.checkbox(&mut pinned, l.text().pin_sha);
                            }
                            if pinned != r.pinned || ui.button(l.text().save_tags).clicked() {
                                let tags = self.input.tags[i]
                                    .split(',')
                                    .map(str::trim)
                                    .filter(|v| !v.is_empty())
                                    .map(str::to_owned)
                                    .collect();
                                self.run(move |s, _| {
                                    s.store.organize(i, tags, pinned)?;
                                    Ok(Output::Refresh)
                                });
                            }
                        });
                        ui.add_enabled_ui(!self.dirty[i], |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button(if r.enabled {
                                        l.text().disable
                                    } else {
                                        l.text().enable
                                    })
                                    .clicked()
                                {
                                    self.run(move |s, j| {
                                        s.store.toggle(i, j)?;
                                        Ok(Output::Refresh)
                                    });
                                }
                                if !r.pinned
                                    && let Some(prev) = &r.previous
                                    && ui.button(l.text().roll_back).clicked()
                                {
                                    self.pending = Some((
                                        format!(
                                            "{} {}\n{}",
                                            l.text().roll_back,
                                            r.name,
                                            prev.sha.as_deref().unwrap_or("")
                                        ),
                                        Operation::Rollback(i),
                                    ));
                                }
                                if ui.button(l.text().uninstall).clicked() {
                                    self.pending = Some((
                                        format!(
                                            "{}\n{}",
                                            l.text().delete_the_skill_and_previous_copy,
                                            r.path().display()
                                        ),
                                        Operation::Remove(i),
                                    ))
                                }
                            })
                        });
                    }
                });
            });
        });
    }
    fn targets(&mut self, ui: &mut Ui) -> Result<Vec<Target>> {
        let l = self.lang();
        ui.horizontal_wrapped(|ui| {
            for (i, a) in [Agent::Codex, Agent::Claude, Agent::Custom]
                .into_iter()
                .enumerate()
            {
                ui.checkbox(&mut self.input.selected[i], l.agent(a));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.input.project, false, l.text().user);
            ui.selectable_value(&mut self.input.project, true, l.text().project);
        });
        if self.input.project {
            field(
                ui,
                l.text().project_directory,
                &mut self.settings.project,
                l.text().path_hint,
            );
        }
        if self.input.selected[2] {
            field(
                ui,
                l.text().custom_root,
                &mut self.settings.custom,
                l.text().path_hint,
            );
        }
        let result = self
            .settings
            .targets(&self.home, self.input.project, self.input.selected);
        if let Ok(targets) = &result {
            for t in targets {
                ui.small(format!("{}    {}", l.agent(t.agent), t.root.display()));
            }
        } else {
            ui.colored_label(
                ui.visuals().text_color(),
                l.text().select_an_agent_and_use_distinct,
            );
        }
        result
    }
    pub(super) fn add(&mut self, ui: &mut Ui) {
        let l = self.lang();
        if let Some(r) = self.review.clone().filter(|r| r.update.is_none()) {
            if ui.button(l.text().back_to_sources).clicked() {
                self.review = None;
                return;
            }
            self.preview(ui, &r);
            return;
        }
        section(ui, |ui| {
            field(
                ui,
                l.text().repository_or_github_directory_url,
                &mut self.input.repo,
                l.text().repository_hint,
            );
            ui.columns(2, |c| {
                field(
                    &mut c[0],
                    l.text().branch_tag_or_commit,
                    &mut self.input.reference,
                    l.text().ref_hint,
                );
                field(
                    &mut c[1],
                    l.text().optional_subdirectory,
                    &mut self.input.folder,
                    l.text().folder_hint,
                );
            });
            if primary(ui, l.text().discover_skills) {
                self.repo = None;
                self.recipe = None;
                match Source::parse(&self.input.repo, &self.input.reference, &self.input.folder) {
                    Ok(src) => {
                        let auth = self.settings.use_token;
                        self.run(move |s, j| Ok(Output::Repo(Arc::new(s.fetch(&src, auth, j)?))))
                    }
                    Err(e) => self.report_error(e),
                }
            }
        });
        if let Some(repo) = self.repo.clone() {
            ui.label(format!("{}   {}", l.text().files, repo.folders().len()));
            ui.monospace(repo.sha());
            for folder in repo.folders() {
                ui.horizontal_top(|ui| {
                    if ui.button(l.text().inspect).clicked() {
                        let path = folder.clone();
                        let repo = repo.clone();
                        self.run(move |_, j| {
                            Ok(Output::Review(Arc::new(Review::new(
                                repo.inspect(&path, j)?,
                                None,
                                vec![],
                            ))))
                        });
                    }
                    ui.label(format!("{folder}/{}", locale::SKILL_FILE));
                });
            }
        }
    }
    fn preview(&mut self, ui: &mut Ui, r: &Arc<Review>) {
        let l = self.lang();
        let p = &r.preview;
        let src = p.revision().source.as_ref().unwrap();
        let sha = p.revision().sha.as_ref().unwrap();
        section(ui, |ui| {
            ui.heading(&p.metadata().name);
            ui.collapsing(l.text().description, |ui| {
                ui.label(&p.metadata().description);
            });
            ui.label(format!(
                "{} / {}       {} B",
                src.repo,
                src.folder,
                r.kinds.iter().map(|(_, _, n)| n).sum::<usize>()
            ));

            ui.colored_label(
                ui.visuals().text_color(),
                l.text().static_analysis_cannot_guarantee_safety_read,
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.tab,
                0,
                format!("{} ({})", l.text().files, r.kinds.len()),
            );
            ui.selectable_value(
                &mut self.tab,
                1,
                format!("{} ({})", l.text().findings, p.findings().len()),
            );
            if r.update.is_some() {
                ui.selectable_value(
                    &mut self.tab,
                    2,
                    format!("{} ({})", l.text().diff, r.changes.len()),
                );
            }
        });
        section(ui, |ui| match self.tab {
            0 => {
                ui.horizontal_top(|ui| {
                    let height = (ui.ctx().screen_rect().height() * 0.43).max(220.);
                    ui.allocate_ui_with_layout(
                        egui::vec2(192., height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ScrollArea::vertical()
                                .id_salt("files")
                                .max_height(height)
                                .show(ui, |ui| file_tree(ui, &r.tree, &mut self.file, l));
                        },
                    );
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.small(&self.file);
                        let bytes = &p.files()[&self.file];
                        if r.kinds
                            .iter()
                            .any(|(path, k, _)| path == &self.file && *k == Kind::Binary)
                        {
                            ui.monospace(format!(
                                "{} {}",
                                locale::DIGEST,
                                p.revision().hashes[&self.file]
                            ));
                            return;
                        }
                        let text = std::str::from_utf8(bytes).unwrap();
                        let jump = self.jump_line.take();
                        let mut page = ui
                            .data(|d| d.get_temp::<usize>(ui.id().with(&self.file)))
                            .unwrap_or_default();
                        let count = text.len().div_ceil(16384);
                        if let Some(line) = jump {
                            page = text
                                .split_inclusive('\n')
                                .take(line - 1)
                                .map(str::len)
                                .sum::<usize>()
                                / 16384;
                        }
                        page = page.min(count.saturating_sub(1));
                        if count > 1 {
                            ui.add(
                                egui::Slider::new(&mut page, 0..=count - 1).text(l.text().chunk),
                            );
                            ui.data_mut(|d| d.insert_temp(ui.id().with(&self.file), page));
                        }
                        let start = text.floor_char_boundary(page * 16384);
                        let end = text.floor_char_boundary(((page + 1) * 16384).min(text.len()));
                        let first = text[..start].bytes().filter(|b| *b == 10).count() + 1;
                        ScrollArea::vertical()
                            .id_salt((&self.file, page))
                            .max_height(height - 36.)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.;
                                let mut findings = p
                                    .findings()
                                    .iter()
                                    .filter(|f| f.file == self.file && f.line >= first)
                                    .peekable();
                                for (offset, line) in text[start..end].lines().enumerate() {
                                    let number = first + offset;
                                    while let Some(f) = findings.next_if(|f| f.line == number) {
                                        let response = ui.label(
                                            RichText::new(format!(
                                                "! {number}  {}",
                                                risk(l, f.risk)
                                            ))
                                            .background_color(ui.visuals().text_color())
                                            .color(ui.visuals().panel_fill),
                                        );
                                        if jump == Some(number) {
                                            response.scroll_to_me(Some(egui::Align::Center));
                                        }
                                    }
                                    ui.horizontal_top(|ui| {
                                        ui.small(format!("{number:4}"));
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(source_line(ui, line)).monospace(),
                                            )
                                            .wrap()
                                            .selectable(true),
                                        );
                                    });
                                }
                            });
                    });
                });
            }
            1 => {
                if p.findings().is_empty() {
                    ui.label(l.text().no_indicators_found);
                }
                ScrollArea::vertical().max_height(330.).show(ui, |ui| {
                    for f in p.findings() {
                        if ui
                            .button(format!("{}   {}:{}", risk(l, f.risk), f.file, f.line))
                            .clicked()
                        {
                            self.tab = 0;
                            self.file = f.file.clone();
                            self.jump_line = Some(f.line);
                        }
                    }
                });
            }
            _ => {
                if r.changes.is_empty() {
                    ui.label(l.text().new_commit_identical_files);
                }
                for c in &r.changes {
                    ui.collapsing(format!("{}  {}", c.mode, c.file), |ui| {
                        ScrollArea::both().max_height(300.).show(ui, |ui| {
                            for line in c.text.lines() {
                                let mut text = RichText::new(line.replacen(
                                    '-',
                                    "−",
                                    usize::from(line.starts_with('-')),
                                ))
                                .monospace();
                                if line.starts_with(['+', '-']) {
                                    text = text.background_color(ui.visuals().faint_bg_color);
                                }
                                ui.label(text);
                            }
                        });
                    });
                }
            }
        });
        if let Some(i) = r.update {
            if primary(ui, l.text().approve_update) {
                self.pending = Some((
                    format!(
                        "{}\n{}\n{sha}",
                        l.text().update_to_the_reviewed_commit,
                        self.manifest.records[i].path().display()
                    ),
                    Operation::Update(i),
                ));
            }
        } else {
            section(ui, |ui| {
                ui.heading(l.text().destinations);
                if let Ok(targets) = self.targets(ui)
                    && primary(ui, l.text().install_skill)
                {
                    let paths = targets
                        .iter()
                        .map(|t| t.root.join(&p.metadata().name).display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.pending = Some((
                        format!("{}\n{sha}\n{paths}", l.text().install_the_reviewed_commit),
                        Operation::Install(targets),
                    ));
                }
            });
        }
    }
}
impl App {
    pub(super) fn settings_view(&mut self, ui: &mut Ui) {
        let l = self.lang();
        section(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let old_language = self.settings.english;
                ui.selectable_value(&mut self.settings.english, false, l.text().italian);
                ui.selectable_value(&mut self.settings.english, true, l.text().english);
                if old_language != self.settings.english {
                    let english = self.settings.english;
                    self.run(move |s, _| {
                        let mut prefs = s.read_settings()?;
                        prefs.english = english;
                        s.settings(&prefs)?;
                        Ok(Output::Done(String::new()))
                    });
                }
                ui.separator();
                if ui
                    .selectable_label(self.settings.system, l.text().system)
                    .clicked()
                {
                    self.settings.system = true;
                }
                if ui
                    .selectable_label(!self.settings.system && self.settings.dark, l.text().dark)
                    .clicked()
                {
                    self.settings.system = false;
                    self.settings.dark = true;
                }
                if ui
                    .selectable_label(!self.settings.system && !self.settings.dark, l.text().light)
                    .clicked()
                {
                    self.settings.system = false;
                    self.settings.dark = false;
                }
                ui.checkbox(&mut self.settings.reduce_motion, l.text().reduce_motion);
            });
            ui.small(l.text().tab_shift_tab_to_move_enter);
            field(
                ui,
                l.text().codex_user_path,
                &mut self.settings.codex,
                l.text().codex_hint,
            );
            field(
                ui,
                l.text().claude_code_user_path,
                &mut self.settings.claude,
                l.text().claude_hint,
            );
            ui.small(l.text().leave_blank_for_default_paths_use);
            ui.checkbox(
                &mut self.settings.use_token,
                l.text().use_github_token_from_keyring,
            );
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.input.token)
                        .password(true)
                        .hint_text(l.text().github_token),
                );
                if !self.input.token.trim().is_empty() && ui.button(l.text().store_token).clicked()
                {
                    let t = std::mem::take(&mut self.input.token);
                    self.settings.use_token = true;
                    let cfg = self.settings.clone();
                    self.run(move |s, _| {
                        token(Some(t))?;
                        s.settings(&cfg)?;
                        Ok(Output::Done(l.text().token_saved.into()))
                    });
                }
                if ui.button(l.text().delete_token).clicked() {
                    self.pending =
                        Some((l.text().delete_token_from_keyring.into(), Operation::Forget));
                }
            });
            if primary(ui, l.text().save_preferences) {
                let cfg = self.settings.clone();
                self.run(move |s, _| {
                    s.settings(&cfg)?;
                    Ok(Output::Done(l.text().preferences_saved.into()))
                });
            }
        });
        section(ui, |ui| {
            ui.heading(l.text().import_local_skills);
            if let Ok(targets) = self.targets(ui)
                && ui.button(l.text().register_existing_directories).clicked()
            {
                self.run(move |s, j| {
                    for target in targets {
                        s.store.import_local(target, j)?;
                    }
                    Ok(Output::Refresh)
                });
            }
        });
        section(ui, |ui| {
            ui.heading(l.text().configuration);
            ui.small(format!(
                "{}   {}",
                l.text().manifest,
                self.manifest_path.display()
            ));
            field(ui, l.text().json_file, &mut self.input.config, "");
            ui.horizontal_wrapped(|ui| {
                if ui.button(l.text().export).clicked() {
                    let path = PathBuf::from(&self.input.config);
                    self.run(move |s, _| {
                        let mut file = std::fs::File::create_new(path)?;
                        serde_json::to_writer_pretty(&mut file, s.store.manifest())?;
                        Ok(Output::Done(l.text().exported.into()))
                    });
                }
                if ui.button(l.text().import_label).clicked() {
                    let path = PathBuf::from(&self.input.config);
                    self.run(move |_, _| Ok(Output::Imported(Manifest::import_plan(&path)?)));
                }
            });
            ui.small(l.text().export_to_a_new_file_when);
            for r in self.recipes.clone() {
                ui.label(format!(
                    "{}       {}       {}",
                    r.name,
                    l.agent(r.target.agent),
                    r.tags.join(", ")
                ));
                if let (Some(mut src), Some(sha)) =
                    (r.current.source.clone(), r.current.sha.clone())
                {
                    if ui.button(format!("{}  {sha}", l.text().inspect)).clicked() {
                        self.input.selected = [
                            r.target.agent == Agent::Codex,
                            r.target.agent == Agent::Claude,
                            r.target.agent == Agent::Custom,
                        ];
                        self.recipe = Some(r.clone());
                        self.page = Page::Add;
                        self.repo = None;
                        self.review = None;
                        let auth = self.settings.use_token;
                        self.run(move |s, j| {
                            src.reference = sha;
                            let repo = s.fetch(&src, auth, j)?;
                            let p = repo.from_export(&r, j)?;
                            Ok(Output::Review(Arc::new(Review::new(p, None, vec![]))))
                        });
                    }
                } else {
                    ui.small(l.text().no_source_import_from_disk);
                }
            }
        });
    }
}

fn file_tree(ui: &mut Ui, tree: &Tree, selected: &mut String, l: Lang) {
    for (name, sub) in &tree.dirs {
        ui.collapsing(format!("{name}/"), |ui| file_tree(ui, sub, selected, l));
    }
    for (path, k, size) in &tree.files {
        let name = path.rsplit('/').next().unwrap();
        let label = match k {
            Kind::Script => l.text().script,
            Kind::Binary => l.text().binary,
            Kind::Text => "",
        };
        let mut text = RichText::new(format!("{label}{name}   {size} B")).monospace();
        if *k != Kind::Text {
            text = text.color(ui.visuals().text_color()).strong();
        }
        if ui.selectable_label(path == selected, text).clicked() {
            selected.clone_from(path)
        }
    }
}

fn source_line(ui: &Ui, line: &str) -> String {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    ui.fonts(|fonts| {
        let mut visible = String::with_capacity(line.len());
        for c in line.chars() {
            if invisible(c)
                || (c != '\t' && (c.is_control() || (!c.is_ascii() && !fonts.has_glyph(&font, c))))
            {
                visible.extend(c.escape_unicode());
            } else {
                visible.push(c);
            }
        }
        visible
    })
}
