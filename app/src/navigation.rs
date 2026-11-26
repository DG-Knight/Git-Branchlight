//! แผงนำทางอิงตำแหน่งและข้อความจาก GitHub Desktop
use super::*;

#[derive(Default)]
pub(super) struct BranchCatalog {
    rows: Vec<BranchRow>,
    default: Option<String>,
    error: String,
}
struct BranchRow {
    name: String,
    remote: bool,
    age: String,
}
impl BranchCatalog {
    fn read(root: &std::path::Path) -> Self {
        let mut catalog = Self::default();
        let result = (|| -> Result<(), String> {
            let repo = gix::open(root).map_err(|e| e.to_string())?;
            if let Ok(reference) = repo.find_reference("refs/remotes/origin/HEAD") {
                catalog.default = reference
                    .target()
                    .try_name()
                    .map(|n| n.shorten().to_string())
                    .and_then(|n| n.strip_prefix("origin/").map(str::to_owned));
            }
            let refs = repo.references().map_err(|e| e.to_string())?;
            for reference in refs.all().map_err(|e| e.to_string())?.take(10_000) {
                let mut reference = reference.map_err(|e| e.to_string())?;
                let full = reference.name().as_bstr().to_string();
                let (name, remote) = if let Some(name) = full.strip_prefix("refs/heads/") {
                    (name, false)
                } else if let Some(name) = full.strip_prefix("refs/remotes/") {
                    if name.ends_with("/HEAD") {
                        continue;
                    }
                    (name, true)
                } else {
                    continue;
                };
                let age = reference
                    .peel_to_commit()
                    .ok()
                    .and_then(|c| c.time().ok())
                    .map(|t| relative_age(t.seconds))
                    .unwrap_or_default();
                catalog.rows.push(BranchRow {
                    name: name.into(),
                    remote,
                    age,
                });
            }
            catalog
                .rows
                .sort_by(|a, b| a.remote.cmp(&b.remote).then(a.name.cmp(&b.name)));
            Ok(())
        })();
        if let Err(error) = result {
            catalog.error = error;
        }
        catalog
    }
}
fn relative_age(seconds: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let age = now.saturating_sub(seconds).max(0);
    if age < 60 {
        "just now".into()
    } else if age < 3600 {
        format!("{} min ago", age / 60)
    } else if age < 86400 {
        format!("{} hours ago", age / 3600)
    } else if age < 2592000 {
        format!("{} days ago", age / 86400)
    } else {
        format!("{} months ago", age / 2592000)
    }
}

impl Desktop {
    pub(super) fn open_worktrees(&mut self, ctx: &egui::Context) {
        let Some(snapshot) = &self.repo else {
            return;
        };
        let root = snapshot.root.clone();
        self.run(ctx.clone(), move || {
            let repo = gix::open(root).map_err(|e| e.to_string())?;
            let main = repo.main_repo().map_err(|e| e.to_string())?;
            let mut paths: Vec<PathBuf> = main.workdir().map(PathBuf::from).into_iter().collect();
            for entry in repo.worktrees().map_err(|e| e.to_string())? {
                paths.push(entry.base().map_err(|e| e.to_string())?);
            }
            Ok(Reply::Worktrees(paths))
        });
    }

    pub(super) fn worktree_dialog(&mut self, ctx: &egui::Context) {
        let Some(paths) = &self.worktrees else {
            return;
        };
        let mut selected = None;
        let modal = egui::Modal::new("worktrees".into()).show(ctx, |ui| {
            ui.heading("Worktrees");
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for path in paths {
                        let active = self.repo.as_ref().is_some_and(|r| r.root == *path);
                        if ui
                            .selectable_label(active, path.display().to_string())
                            .clicked()
                        {
                            selected = Some(path.clone());
                        }
                    }
                });
            ui.button("Close").clicked()
        });
        if modal.inner || modal.should_close() || selected.is_some() {
            self.worktrees = None;
        }
        if let Some(path) = selected {
            self.run(ctx.clone(), move || {
                Ok(Reply::Loaded(
                    repository::inspect(&path)?,
                    repository::history(&path)?,
                ))
            });
        }
    }
    pub(super) fn compare_dialog(&mut self, ctx: &egui::Context) {
        if !self.compare_picker {
            return;
        }
        let Some(repo) = &self.repo else {
            self.compare_picker = false;
            return;
        };
        let root = repo.root.clone();
        let current = repo.branch.clone();
        let catalog = self
            .branch_catalog
            .get_or_insert_with(|| BranchCatalog::read(&root));
        let mut chosen = None;
        let modal = egui::Modal::new("compare-branches".into()).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading("Compare to branch");
            ui.label(format!(
                "Show changes from the selected branch to {current}."
            ));
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    let mut count = 0;
                    for row in &catalog.rows {
                        if !row.remote && row.name == current {
                            continue;
                        }
                        count += 1;
                        let prefix = if row.remote { "remotes" } else { "heads" };
                        let label = if row.remote {
                            format!("{} (remote)", row.name)
                        } else {
                            row.name.clone()
                        };
                        if ui.selectable_label(false, label).clicked() {
                            chosen =
                                Some((format!("refs/{prefix}/{}", row.name), row.name.clone()));
                        }
                    }
                    if !catalog.error.is_empty() {
                        ui.colored_label(Color32::LIGHT_RED, &catalog.error);
                    } else if count == 0 {
                        ui.weak("No other branches available.");
                    }
                });
            if ui.button("Cancel").clicked() {
                self.compare_picker = false;
            }
        });
        if modal.should_close() {
            self.compare_picker = false;
        }
        if let Some((reference, name)) = chosen {
            self.compare_picker = false;
            self.set_history(true);
            self.branches = false;
            self.repository_list = false;
            self.run(ctx.clone(), move || {
                let repo = gix::open(&root).map_err(|e| e.to_string())?;
                let base = repo
                    .find_reference(reference.as_str())
                    .map_err(|e| e.to_string())?
                    .peel_to_commit()
                    .map_err(|e| e.to_string())?
                    .id
                    .to_string();
                let head = repo
                    .head_commit()
                    .map_err(|e| e.to_string())?
                    .id
                    .to_string();
                let files = repository::compare_commits(&root, &base, &head)?;
                Ok(Reply::Compared(format!("{name} → {current}"), files))
            });
        }
    }
    pub(super) fn fetch(&mut self, ctx: &egui::Context) {
        if let Some(repo) = &self.repo {
            let root = repo.root.clone();
            self.run(ctx.clone(), move || {
                branchlight::network::fetch_origin(&root)?;
                Ok(Reply::Fetched(root))
            });
        }
    }
    pub(super) fn top(&mut self, ctx: &egui::Context) {
        self.menu_bar(ctx);
        let ready = self.repo.is_some() && self.pending.is_none();
        egui::TopBottomPanel::top("toolbar")
            .exact_height(50.0)
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal(|ui| {
                    let remaining = ui.available_width() - self.sidebar_width(ctx);
                    let compact = remaining < 448.0;
                    let graph_width = if compact { 36.0 } else { 124.0 };
                    let actions_width = if compact { 36.0 } else { 102.0 };
                    let spinner_width = if self.pending.is_some() { 22.0 } else { 0.0 };
                    let tile_width =
                        ((remaining - graph_width - actions_width - spinner_width - 16.0) / 2.0)
                            .clamp(48.0, 230.0);
                    let title = self
                        .repo
                        .as_ref()
                        .and_then(|r| r.root.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "Choose a repository".into());
                    if icons::toolbar(
                        ui,
                        self.sidebar_width(ctx),
                        "Current repository",
                        &title,
                        "repository",
                        Some(self.repository_list),
                    )
                    .clicked()
                    {
                        self.repository_list = !self.repository_list;
                        self.branches = false;
                    }
                    let branch = self
                        .repo
                        .as_ref()
                        .map(|r| r.branch.as_str())
                        .unwrap_or("No repository selected");
                    if ui
                        .add_enabled_ui(ready, |ui| {
                            icons::toolbar(
                                ui,
                                tile_width,
                                "Current branch",
                                branch,
                                "branch",
                                Some(self.branches),
                            )
                        })
                        .inner
                        .clicked()
                    {
                        self.branches = !self.branches;
                        self.repository_list = false;
                    }
                    let subtitle = if self.pending.is_some() {
                        "Working…".into()
                    } else if let Some((root, at)) = &self.last_fetch {
                        if self.repo.as_ref().is_some_and(|r| &r.root == root) {
                            format!("Last fetched {} minutes ago", at.elapsed().as_secs() / 60)
                        } else {
                            "Fetch remote changes".into()
                        }
                    } else {
                        "Fetch remote changes".into()
                    };
                    if ui
                        .add_enabled_ui(ready, |ui| {
                            icons::toolbar(ui, tile_width, "Fetch origin", &subtitle, "fetch", None)
                        })
                        .inner
                        .clicked()
                    {
                        self.fetch(ctx);
                    }
                    ui.add_space(6.0);
                    ui.add_enabled_ui(ready, |ui| {
                        let graph_active =
                            self.graph.active && self.graph.file.is_none() && !self.repository_list;
                        if icons::toolbar_action(
                            ui,
                            "Commit graph",
                            "branch",
                            graph_width,
                            compact,
                            graph_active,
                        )
                        .clicked()
                            && !graph_active
                        {
                            self.open_graph(ctx);
                        }
                        ui.add_space(4.0);
                        if icons::toolbar_action(
                            ui,
                            "Git actions",
                            "settings",
                            actions_width,
                            compact,
                            self.actions.open,
                        )
                        .clicked()
                        {
                            self.branches = false;
                            self.repository_list = false;
                            self.open_actions(ctx, actions::Tab::Sync);
                        }
                    });
                    if self.pending.is_some() {
                        ui.spinner();
                    }
                });
            });
    }
    pub(super) fn repository_panel(&mut self, ctx: &egui::Context) {
        let mut selected = None;
        egui::SidePanel::left("sidebar")
            .default_width(self.sidebar_width(ctx))
            .width_range(220.0..=Self::max_sidebar_width(ctx))
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.repository_filter)
                            .hint_text("Filter")
                            .desired_width(ui.available_width() - 64.0),
                    );
                    if std::mem::take(&mut self.focus_filter) {
                        field.request_focus();
                    }
                    ui.menu_button("Add", |ui| {
                        ui.add_enabled_ui(self.pending.is_none(), |ui| {
                            if Self::item(ui, "down", "Clone repository…", true) {
                                self.clone_dialog = true;
                            }
                            if Self::item(ui, "add", "Create new repository…", true) {
                                self.create = true;
                                self.open_dialog = true;
                            }
                            if Self::item(ui, "folder", "Add existing repository…", true) {
                                self.create = false;
                                self.open_dialog = true;
                            }
                        });
                    });
                });
                ui.separator();
                let filter = self.repository_filter.to_lowercase();
                let paths: Vec<_> = self
                    .recent
                    .iter()
                    .filter(|p| p.to_string_lossy().to_lowercase().contains(&filter))
                    .collect();
                if paths.is_empty() {
                    ui.label("Sorry, I can't find that repository");
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.strong("Recent");
                    for path in paths {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let active = self.repo.as_ref().is_some_and(|r| &r.root == path);
                        if ui
                            .add_enabled(
                                self.pending.is_none(),
                                egui::Button::new(name)
                                    .selected(active)
                                    .min_size(egui::vec2(ui.available_width(), 29.0)),
                            )
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            selected = Some(path.clone());
                        }
                    }
                });
            });
        if let Some(path) = selected {
            self.path = path.to_string_lossy().into_owned();
            self.repository_list = false;
            self.load(ctx.clone());
        }
    }
    pub(super) fn navigation_dialogs(&mut self, ctx: &egui::Context) {
        if self.branches {
            let mut selected_branch = None;
            if self.branch_catalog.is_none() {
                self.branch_catalog = self.repo.as_ref().map(|r| BranchCatalog::read(&r.root));
            }
            let area = egui::Area::new(egui::Id::new("branch-dropdown"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(self.sidebar_width(ctx), 76.0))
                .show(ctx, |ui| {
                    egui::Frame::new().fill(ui.visuals().panel_fill).stroke(egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color)).show(ui, |ui| {
                        ui.set_width(360.0);
                        ui.set_min_height((ctx.screen_rect().height()-76.0).max(300.0));
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            for (label, pr) in [("Branches",false),("Pull requests",true)] {
                                let r = ui.add_sized([176.0,30.0],egui::Button::new(label).frame(false));
                                if r.clicked() {self.branch_pull_requests=pr;}
                                if self.branch_pull_requests==pr {ui.painter().line_segment([r.rect.left_bottom(),r.rect.right_bottom()],egui::Stroke::new(2.0,Color32::from_rgb(3,102,214)));}
                            }
                        });
                        if self.branch_pull_requests {
                            ui.add_space(20.0);
                            ui.label("Pull requests are not loaded in this preview.");
                            if let Some(url) = self.repo.as_ref().and_then(|r| platform::remote_url(&r.root)) {
                                ui.hyperlink_to("View pull requests on GitHub",format!("{url}/pulls"));
                            }
                        } else {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let field=ui.add(egui::TextEdit::singleline(&mut self.branch_filter).hint_text("Filter").desired_width(258.0));
                                if std::mem::take(&mut self.focus_filter){field.request_focus();}
                                if ui.button("New branch").clicked() { self.branch_dialog=true;self.branches=false; }
                            });
                            ui.add_space(8.0);
                            if let (Some(repo),Some(catalog))=(&self.repo,&self.branch_catalog) {
                                egui::ScrollArea::vertical().max_height((ctx.screen_rect().height()-210.0).max(160.0)).auto_shrink([false,false]).show(ui,|ui| {
                                    for default in [true,false] {
                                        let rows: Vec<_> = catalog.rows.iter().filter(|r| (catalog.default.as_deref()==Some(r.name.as_str()))==default && r.name.to_lowercase().contains(&self.branch_filter.to_lowercase())).collect();
                                        if rows.is_empty() {continue;}
                                        ui.add_space(6.0);
                                        ui.strong(if default {"Default branch"} else {"Other branches"});
                                        for row in rows {
                                            let (rect,response)=ui.allocate_exact_size(egui::vec2(360.0,29.0),egui::Sense::click());
                                            if row.name==repo.branch || response.hovered() {ui.painter().rect_filled(rect,0.0,Color32::from_rgb(63,72,81));}
                                            if row.name==repo.branch {
                                                let center=rect.left_center()+egui::vec2(12.0,0.0);
                                                ui.painter().add(egui::Shape::line(vec![center+egui::vec2(-4.0,0.0),center+egui::vec2(-1.0,3.0),center+egui::vec2(5.0,-4.0)],egui::Stroke::new(1.5,ui.visuals().text_color())));
                                            } else {icons::draw(ui,rect.left_center()+egui::vec2(12.0,0.0),"branch");}
                                            let mut job=egui::text::LayoutJob::simple(row.name.clone(),egui::FontId::proportional(12.0),ui.visuals().text_color(),242.0);
                                            job.wrap.max_rows=1;
                                            let galley=ui.fonts(|f|f.layout_job(job));
                                            ui.painter().galley(rect.min+egui::vec2(26.0,7.0),galley,ui.visuals().text_color());
                                            ui.painter().text(rect.right_center()-egui::vec2(6.0,0.0),egui::Align2::RIGHT_CENTER,&row.age,egui::FontId::proportional(10.0),ui.visuals().weak_text_color());
                                            let response=response.on_hover_text(if row.remote {format!("{} · Remote branch; checkout is not supported yet",row.name)} else {row.name.clone()});
                                            if response.clicked() && !row.remote && row.name!=repo.branch && self.pending.is_none() {selected_branch=Some((repo.root.clone(),row.name.clone()));}
                                        }
                                    }
                                    if !catalog.error.is_empty() {ui.colored_label(Color32::LIGHT_RED,&catalog.error);}
                                });
                            }
                        }
                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center),|ui| {
                            if ui.button("Choose a branch to merge…").clicked(){self.open_branch_action(ctx,0);}
                        });
                    });
                });
            if ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !area.response.rect.contains(p) && p.y > 76.0)
            }) {
                self.branches = false;
            }
            if let Some((root, name)) = selected_branch {
                self.run(ctx.clone(), move || {
                    repository::switch_branch(&root, &name)?;
                    Ok(Reply::Changed("Branch switched".into()))
                });
                self.branches = false;
            }
        }
        if self.clone_dialog {
            let modal = egui::Modal::new("clone-repository".into()).show(ctx, |ui| {
                ui.heading("Clone a repository");
                ui.strong("URL");
                ui.label("Repository URL (HTTPS)");
                ui.add(egui::TextEdit::singleline(&mut self.clone_url).desired_width(480.0));
                ui.label("Local path");
                ui.add(egui::TextEdit::singleline(&mut self.clone_path).desired_width(480.0));
                ui.small("Choose a new folder. Existing folders will not be overwritten.");
                ui.small("For private repositories, sign in under File > Options > Accounts.");
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.pending.is_none()
                                && !self.clone_url.trim().is_empty()
                                && !self.clone_path.trim().is_empty(),
                            egui::Button::new("Clone"),
                        )
                        .clicked()
                    {
                        let url = self.clone_url.trim().to_owned();
                        let root = PathBuf::from(self.clone_path.trim());
                        self.run(ctx.clone(), move || {
                            branchlight::network::clone_repository(&url, &root)?;
                            Ok(Reply::Loaded(
                                repository::inspect(&root)?,
                                repository::history(&root)?,
                            ))
                        });
                        self.clone_dialog = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.clone_dialog = false;
                    }
                });
            });
            if modal.should_close() {
                self.clone_dialog = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn branch_catalog_reads_local_remote_and_default_without_fabricated_counts() {
        let root = std::env::temp_dir().join(format!("branchlight-catalog-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        repository::initialize(&root).unwrap();
        std::fs::write(root.join(".git/config"), "[core]\nautocrlf = false\n").unwrap();
        std::fs::write(root.join("a.txt"), "one").unwrap();
        repository::stage_file(&root, "a.txt").unwrap();
        let id = repository::commit_staged(&root, "first", "Tester", "test@example.com").unwrap();
        let branch = repository::inspect(&root).unwrap().branch;
        std::fs::create_dir_all(root.join(".git/refs/remotes/origin")).unwrap();
        std::fs::write(
            root.join(".git/refs/remotes/origin/topic"),
            format!("{id}\n"),
        )
        .unwrap();
        std::fs::write(
            root.join(".git/refs/remotes/origin/HEAD"),
            format!("ref: refs/remotes/origin/{branch}\n"),
        )
        .unwrap();
        let catalog = BranchCatalog::read(&root);
        assert!(catalog.error.is_empty());
        assert_eq!(catalog.default, Some(branch.clone()));
        assert!(catalog.rows.iter().any(|r| r.name == branch && !r.remote));
        assert!(catalog
            .rows
            .iter()
            .any(|r| r.name == "origin/topic" && r.remote && !r.age.is_empty()));
        assert!(!catalog.rows.iter().any(|r| r.name.ends_with("HEAD")));
        std::fs::write(root.join("b.txt"), "two").unwrap();
        repository::stage_file(&root, "b.txt").unwrap();
        repository::commit_staged(&root, "second", "Tester", "test@example.com").unwrap();
        let ctx = egui::Context::default();
        let mut app = Desktop {
            repo: Some(repository::inspect(&root).unwrap()),
            compare_picker: true,
            ..Default::default()
        };
        let frame = |app: &mut Desktop, events: Vec<egui::Event>| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    ..Default::default()
                },
                |ctx| app.compare_dialog(ctx),
            )
        };
        frame(&mut app, vec![]);
        let output = frame(&mut app, vec![]);
        let point = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text().contains("origin/topic (remote)") => {
                    Some(t.pos + egui::vec2(4.0, 4.0))
                }
                _ => None,
            })
            .expect("remote branch must be visible");
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(point),
                    egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        let wait = |app: &mut Desktop| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.pending.is_some() {
                app.poll(&ctx);
                assert!(Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert!(!app.error, "{}", app.notice);
        };
        wait(&mut app);
        assert_eq!(app.comparison.unwrap(), format!("origin/topic → {branch}"));
        assert_eq!(app.review.files.len(), 1);
        assert_eq!(app.review.files[0].path, "b.txt");
        assert_eq!(app.review.files[0].kind, "Added");
        let mut app = Desktop {
            repo: Some(repository::inspect(&root).unwrap()),
            ..Default::default()
        };
        app.open_worktrees(&ctx);
        wait(&mut app);
        assert_eq!(
            app.worktrees.unwrap(),
            vec![repository::inspect(&root).unwrap().root]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
