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
        Risk::DescriptionLength => l.t(
            "Descrizione oltre 1024 caratteri",
            "Description over 1024 characters",
        ),
        Risk::Credentials => l.t("Credenziali", "Credentials"),
        Risk::Deletion => l.t("Cancellazione", "Deletion"),
        Risk::Network => l.t("Rete", "Network"),
        Risk::Obfuscated => l.t("Possibile offuscamento", "Possible obfuscation"),
        Risk::Invisible => l.t("Unicode invisibile", "Invisible Unicode"),
        Risk::Instructions => l.t("Istruzioni sospette", "Suspicious instructions"),
    }
}
impl App {
    pub(super) fn library(&mut self, ui: &mut Ui, updates: bool) {
        let l = self.lang();
        if updates && let Some(r) = self.review.clone().filter(|r| r.update.is_some()) {
            if ui.button(l.t("< Elenco", "< Back to list")).clicked() {
                self.review = None;
                return;
            }
            self.preview(ui, &r);
            return;
        }
        let manifest = self.manifest.clone();
        let records = &manifest.records;
        if !updates {
            ui.horizontal(|ui| {
                let active = records.iter().filter(|r| r.enabled).count();
                ui.label(format!(
                    "{} {active}   /   {} {}",
                    l.t("Attive", "Active"),
                    l.t("Totale", "Total"),
                    records.len()
                ));
                if ui.button(l.t("Ricontrolla file", "Rescan files")).clicked() {
                    self.run(|_, _| Ok(Output::Refresh))
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary(ui, l.t("+ Aggiungi da GitHub", "+ Add from GitHub")) {
                        self.page = Page::Add;
                    }
                });
            });
        } else {
            ui.label(l.t("Controlla la sorgente di ogni skill. Puoi esaminare le differenze prima di approvare.","Check each skill’s source. Review the differences before approving."));
        }
        if records.is_empty() {
            ui.add_space(16.);
            card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.);
                    ui.colored_label(accent(ui), RichText::new("SKILL.md").monospace().size(21.));
                    ui.heading(l.t("La libreria è vuota", "Your library is empty"));
                    ui.label(l.t(
                        "Esamina una skill su GitHub o importa una cartella esistente.",
                        "Inspect a GitHub skill or import an existing directory.",
                    ));
                    ui.add_space(12.);
                    if primary(ui, l.t("Esplora GitHub", "Explore GitHub")) {
                        self.page = Page::Add
                    }
                    if ui
                        .button(l.t("Importa dal disco", "Import from disk"))
                        .clicked()
                    {
                        self.page = Page::Settings
                    }
                    ui.add_space(40.);
                });
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.input.search)
                    .hint_text(l.t("Cerca nome, repo o tag", "Search name, repo or tag"))
                    .desired_width(225.),
            );
            ui.selectable_value(&mut self.input.agent, None, l.t("Tutte", "All"));
            for a in [Agent::Codex, Agent::Claude, Agent::Custom] {
                ui.selectable_value(&mut self.input.agent, Some(a), l.agent(a));
            }
        });
        let query = self.input.search.to_lowercase();
        let mut matches = 0;
        for (i, r) in records.iter().enumerate() {
            let repo = r.current.source.as_ref().map_or("", |s| &s.repo);
            if self.input.agent.is_some_and(|a| a != r.target.agent)
                || !format!("{} {repo} {}", r.name, r.tags.join(" "))
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            matches += 1;
            ui.push_id(i, |ui| {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(&r.name);
                        ui.colored_label(accent(ui), l.agent(r.target.agent));
                        ui.label(if r.enabled {
                            l.t("Attiva", "Active")
                        } else {
                            l.t("Disattivata", "Disabled")
                        });
                        if r.pinned {
                            ui.label(l.t("Bloccata", "Pinned"));
                        }
                        if records.iter().enumerate().any(|(n, other)| {
                            n != i
                                && (r.name == other.name
                                    || r.current.hashes == other.current.hashes)
                        }) {
                            ui.colored_label(alert(ui), l.t("Duplicato", "Duplicate"));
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
                            alert(ui),
                            l.t(
                                "File modificati o non leggibili. Modifiche bloccate.",
                                "Changed or unreadable files. Changes blocked.",
                            ),
                        );
                    }
                    if updates {
                        if let Some(src) = r.current.source.clone() {
                            if !r.pinned
                                && !self.dirty[i]
                                && primary(ui, l.t("Controlla aggiornamenti", "Check for updates"))
                            {
                                let auth = self.settings.use_token;
                                self.run(move |s, j| {
                                    let repo = s.fetch(&src, auth, j)?;
                                    let record = &s.store.manifest().records[i];
                                    if record.current.sha.as_deref() == Some(repo.sha()) {
                                        return Ok(Output::Done(
                                            l.t("Già aggiornata", "Already up to date").into(),
                                        ));
                                    }
                                    let p = repo.inspect(&src.folder, j)?;
                                    let changes = record.diff(&p, j)?;
                                    Ok(Output::Review(Arc::new(Review::new(p, Some(i), changes))))
                                });
                            }
                        } else {
                            ui.label(l.t(
                                "Importazione locale senza sorgente GitHub",
                                "Local import without a GitHub source",
                            ));
                        }
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Tag");
                            ui.add(
                                TextEdit::singleline(&mut self.input.tags[i])
                                    .desired_width(210.)
                                    .hint_text("design, dev"),
                            );
                            let mut pinned = r.pinned;
                            if r.current.sha.is_some() {
                                ui.checkbox(&mut pinned, l.t("Blocca SHA", "Pin SHA"));
                            }
                            if pinned != r.pinned
                                || ui.button(l.t("Salva tag", "Save tags")).clicked()
                            {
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
                                        l.t("Disattiva", "Disable")
                                    } else {
                                        l.t("Attiva", "Enable")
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
                                    && ui.button(l.t("Ripristina", "Roll back")).clicked()
                                {
                                    self.pending = Some((
                                        format!(
                                            "{} {}\n{}",
                                            l.t("Ripristina", "Roll back"),
                                            r.name,
                                            prev.sha.as_deref().unwrap_or("")
                                        ),
                                        Operation::Rollback(i),
                                    ));
                                }
                                if ui.button(l.t("Disinstalla", "Uninstall")).clicked() {
                                    self.pending = Some((
                                        format!(
                                            "{}\n{}",
                                            l.t(
                                                "Eliminare la skill e la copia precedente?",
                                                "Delete the skill and previous copy?"
                                            ),
                                            r.path().display()
                                        ),
                                        Operation::Remove(i),
                                    ))
                                }
                            })
                        });
                    }
                })
            });
        }
        if matches == 0 {
            ui.label(l.t("Nessuna corrispondenza", "No matches"));
        }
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
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.input.project, false, l.t("Utente", "User"));
            ui.selectable_value(&mut self.input.project, true, l.t("Progetto", "Project"));
        });
        if self.input.project {
            field(
                ui,
                l.t("Cartella progetto", "Project directory"),
                &mut self.settings.project,
                "/…",
            );
        }
        if self.input.selected[2] {
            field(
                ui,
                l.t("Radice personalizzata", "Custom root"),
                &mut self.settings.custom,
                "/…",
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
                alert(ui),
                l.t(
                    "Seleziona un agente e usa percorsi assoluti distinti.",
                    "Select an agent and use distinct absolute paths.",
                ),
            );
        }
        result
    }
    pub(super) fn add(&mut self, ui: &mut Ui) {
        let l = self.lang();
        if let Some(r) = self.review.clone().filter(|r| r.update.is_none()) {
            if ui
                .button(l.t("< Torna alle sorgenti", "< Back to sources"))
                .clicked()
            {
                self.review = None;
                return;
            }
            self.preview(ui, &r);
            return;
        }
        card(ui, |ui| {
            field(
                ui,
                l.t(
                    "Repository o URL di una cartella GitHub",
                    "Repository or GitHub directory URL",
                ),
                &mut self.input.repo,
                "anthropics/skills",
            );
            ui.columns(2, |c| {
                field(
                    &mut c[0],
                    l.t("Branch, tag o commit", "Branch, tag or commit"),
                    &mut self.input.reference,
                    "HEAD",
                );
                field(
                    &mut c[1],
                    l.t("Sottocartella facoltativa", "Optional subdirectory"),
                    &mut self.input.folder,
                    "skills/pdf",
                );
            });
            if primary(ui, l.t("Cerca skill", "Discover skills")) {
                self.repo = None;
                self.recipe = None;
                match Source::parse(&self.input.repo, &self.input.reference, &self.input.folder) {
                    Ok(src) => {
                        let auth = self.settings.use_token;
                        self.run(move |s, j| Ok(Output::Repo(Arc::new(s.fetch(&src, auth, j)?))))
                    }
                    Err(e) => self.fail(e),
                }
            }
        });
        if let Some(repo) = self.repo.clone() {
            ui.label(format!("{} SKILL.md", repo.folders().len()));
            ui.monospace(repo.sha());
            for folder in repo.folders() {
                ui.horizontal(|ui| {
                    if ui.button(l.t("Ispeziona", "Inspect")).clicked() {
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
                    ui.label(format!("{folder}/SKILL.md"));
                });
            }
        }
    }
    fn preview(&mut self, ui: &mut Ui, r: &Arc<Review>) {
        let l = self.lang();
        let p = &r.preview;
        let src = p.revision().source.as_ref().unwrap();
        let sha = p.revision().sha.as_ref().unwrap();
        card(ui, |ui| {
            ui.heading(&p.metadata().name);
            ui.label(&p.metadata().description);
            ui.label(format!(
                "{} / {}   ·   {} B",
                src.repo,
                src.folder,
                r.kinds.iter().map(|(_, _, n)| n).sum::<usize>()
            ));
            ui.monospace(sha);
            ui.colored_label(alert(ui),l.t("L’analisi statica non garantisce la sicurezza. Leggi i file prima di approvare.","Static analysis cannot guarantee safety. Read the files before approving."));
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, 0, format!("File ({})", r.kinds.len()));
            ui.selectable_value(
                &mut self.tab,
                1,
                format!(
                    "{} ({})",
                    l.t("Segnalazioni", "Findings"),
                    p.findings().len()
                ),
            );
            if r.update.is_some() {
                ui.selectable_value(&mut self.tab, 2, format!("Diff ({})", r.changes.len()));
            }
        });
        card(ui, |ui| match self.tab {
            0 => {
                ScrollArea::vertical()
                    .id_salt("files")
                    .max_height(155.)
                    .show(ui, |ui| {
                        file_tree(ui, &r.tree, &mut self.file);
                    });
                ui.separator();
                ui.label(&self.file);
                let bytes = &p.files()[&self.file];
                ScrollArea::both()
                    .id_salt(("content", &self.file))
                    .max_height(300.)
                    .show(ui, |ui| {
                        if r.kinds
                            .iter()
                            .any(|(path, k, _)| path == &self.file && *k == Kind::Binary)
                        {
                            ui.monospace(format!("SHA-256 {}", p.revision().hashes[&self.file]));
                        } else {
                            let text = std::str::from_utf8(bytes).unwrap();
                            let count = text.len().div_ceil(16384);
                            let mut page = ui
                                .data(|d| d.get_temp::<usize>(ui.id().with(&self.file)))
                                .unwrap_or(0)
                                .min(count.saturating_sub(1));
                            if let Some(line) = self.jump_line.take() {
                                let offset = text
                                    .split_inclusive('\n')
                                    .take(line.saturating_sub(1))
                                    .map(str::len)
                                    .sum::<usize>();
                                page = (offset / 16384).min(count.saturating_sub(1));
                            }
                            if count > 1 {
                                ui.add(
                                    egui::Slider::new(&mut page, 0..=count - 1)
                                        .text(l.t("Blocco", "Chunk")),
                                );
                                ui.data_mut(|d| d.insert_temp(ui.id().with(&self.file), page));
                            }
                            let start = text.floor_char_boundary(page * 16384);
                            let end =
                                text.floor_char_boundary(((page + 1) * 16384).min(text.len()));
                            let first = text.as_bytes()[..start]
                                .iter()
                                .filter(|&&b| b == b'\n')
                                .count()
                                + 1;
                            let numbered = text[start..end]
                                .lines()
                                .enumerate()
                                .map(|(i, line)| format!("{:4}  {line}", first + i))
                                .collect::<Vec<_>>()
                                .join("\n");
                            ui.add(
                                egui::Label::new(RichText::new(numbered).monospace())
                                    .wrap()
                                    .selectable(true),
                            );
                        }
                    });
            }
            1 => {
                if p.findings().is_empty() {
                    ui.label(l.t("Nessun indicatore rilevato", "No indicators found"));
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
                    ui.label(l.t("Nuovo commit, file identici", "New commit, identical files"));
                }
                for c in &r.changes {
                    ui.collapsing(format!("{}  {}", c.mode, c.file), |ui| {
                        ScrollArea::both().max_height(300.).show(ui, |ui| {
                            ui.monospace(&c.text);
                        });
                    });
                }
            }
        });
        if let Some(i) = r.update {
            if primary(ui, l.t("Approva aggiornamento", "Approve update")) {
                self.pending = Some((
                    format!(
                        "{}\n{}\n{sha}",
                        l.t(
                            "Aggiornare al commit esaminato?",
                            "Update to the reviewed commit?"
                        ),
                        self.manifest.records[i].path().display()
                    ),
                    Operation::Update(i),
                ));
            }
        } else {
            card(ui, |ui| {
                ui.heading(l.t("Destinazioni", "Destinations"));
                if let Ok(targets) = self.targets(ui)
                    && primary(ui, l.t("Installa…", "Install…"))
                {
                    let paths = targets
                        .iter()
                        .map(|t| t.root.join(&p.metadata().name).display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.pending = Some((
                        format!(
                            "{}\n{sha}\n{paths}",
                            l.t(
                                "Installare il commit esaminato?",
                                "Install the reviewed commit?"
                            )
                        ),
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
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.settings.english, false, "Italiano");
                ui.selectable_value(&mut self.settings.english, true, "English");
                ui.separator();
                ui.selectable_value(&mut self.settings.dark, true, l.t("Scuro", "Dark"));
                ui.selectable_value(&mut self.settings.dark, false, l.t("Chiaro", "Light"));
            });
            ui.small(l.t(
                "Tab / Maiusc+Tab per spostarti, Invio o Spazio per selezionare. Esc annulla.",
                "Tab / Shift+Tab to move, Enter or Space to select. Escape cancels.",
            ));
            field(
                ui,
                l.t("Percorso utente Codex", "Codex user path"),
                &mut self.settings.codex,
                "~/.agents/skills",
            );
            field(
                ui,
                l.t("Percorso utente Claude Code", "Claude Code user path"),
                &mut self.settings.claude,
                "~/.claude/skills",
            );
            ui.small(l.t(
                "Lascia vuoto per i percorsi predefiniti. Usa percorsi assoluti.",
                "Leave blank for default paths. Use absolute paths.",
            ));
            ui.checkbox(
                &mut self.settings.use_token,
                l.t(
                    "Usa token GitHub dal portachiavi",
                    "Use GitHub token from keyring",
                ),
            );
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.input.token)
                        .password(true)
                        .hint_text("GitHub token"),
                );
                if !self.input.token.trim().is_empty()
                    && ui.button(l.t("Salva token", "Store token")).clicked()
                {
                    let t = std::mem::take(&mut self.input.token);
                    self.settings.use_token = true;
                    let cfg = self.settings.clone();
                    self.run(move |s, _| {
                        token(Some(t))?;
                        s.settings(&cfg)?;
                        Ok(Output::Done(l.t("Token salvato", "Token saved").into()))
                    });
                }
                if ui.button(l.t("Elimina token", "Delete token")).clicked() {
                    self.pending = Some((
                        l.t(
                            "Eliminare il token dal portachiavi?",
                            "Delete token from keyring?",
                        )
                        .into(),
                        Operation::Forget,
                    ));
                }
            });
            if primary(ui, l.t("Salva preferenze", "Save preferences")) {
                let cfg = self.settings.clone();
                self.run(move |s, _| {
                    s.settings(&cfg)?;
                    Ok(Output::Done(
                        l.t("Preferenze salvate", "Preferences saved").into(),
                    ))
                });
            }
        });
        card(ui, |ui| {
            ui.heading(l.t("Importa skill locali", "Import local skills"));
            if let Ok(targets) = self.targets(ui)
                && ui
                    .button(l.t(
                        "Registra cartelle esistenti",
                        "Register existing directories",
                    ))
                    .clicked()
            {
                self.run(move |s, j| {
                    for target in targets {
                        s.store.import_local(target, j)?;
                    }
                    Ok(Output::Refresh)
                });
            }
        });
        card(ui, |ui| {
            ui.heading(l.t("Configurazione", "Configuration"));
            ui.small(format!("Manifest   {}", self.manifest_path.display()));
            field(
                ui,
                l.t("File JSON", "JSON file"),
                &mut self.input.config,
                "",
            );
            ui.horizontal(|ui| {
                if ui.button(l.t("Esporta", "Export")).clicked() {
                    let path = PathBuf::from(&self.input.config);
                    self.run(move |s, _| {
                        let mut file = std::fs::File::create_new(path)?;
                        serde_json::to_writer_pretty(&mut file, s.store.manifest())?;
                        Ok(Output::Done(l.t("Esportata", "Exported").into()))
                    });
                }
                if ui.button(l.t("Importa", "Import")).clicked() {
                    let path = PathBuf::from(&self.input.config);
                    self.run(move |_, _| Ok(Output::Imported(Manifest::import_plan(&path)?)));
                }
            });
            ui.small(l.t("Esporta in un nuovo file. All’importazione scegli nuovamente la destinazione e conferma ogni skill.","Export to a new file. When importing, select the destination again and confirm each skill."));
            for r in self.recipes.clone() {
                ui.label(format!(
                    "{}   ·   {}   ·   {}",
                    r.name,
                    l.agent(r.target.agent),
                    r.tags.join(", ")
                ));
                if let (Some(mut src), Some(sha)) =
                    (r.current.source.clone(), r.current.sha.clone())
                {
                    if ui
                        .button(format!("{}  {sha}", l.t("Ispeziona", "Inspect")))
                        .clicked()
                    {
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
                    ui.small(l.t(
                        "Senza sorgente. Importa dal disco.",
                        "No source. Import from disk.",
                    ));
                }
            }
        });
    }
}

fn file_tree(ui: &mut Ui, tree: &Tree, selected: &mut String) {
    for (name, sub) in &tree.dirs {
        ui.collapsing(format!("{name}/"), |ui| file_tree(ui, sub, selected));
    }
    for (path, k, size) in &tree.files {
        let name = path.rsplit('/').next().unwrap();
        let label = match k {
            Kind::Script => "SCRIPT  ",
            Kind::Binary => "BIN  ",
            Kind::Text => "",
        };
        let mut text = RichText::new(format!("{label}{name}   {size} B")).monospace();
        if *k != Kind::Text {
            text = text.color(alert(ui)).strong();
        }
        if ui.selectable_label(path == selected, text).clicked() {
            selected.clone_from(path)
        }
    }
}
