//! เมนู Windows และข้อความอ้างอิงจากต้นฉบับ แยกจากส่วนทำงานกับคลัง
use super::*;

impl Desktop {
    pub(super) fn dark_visuals() -> egui::Visuals {
        design::theme(true)
    }
    pub(super) fn sidebar_width(&self, ctx: &egui::Context) -> f32 {
        egui::containers::panel::PanelState::load(ctx, egui::Id::new("sidebar"))
            .map(|panel| panel.rect.width())
            .or(self.saved_sidebar_width)
            .unwrap_or(250.0)
            .clamp(220.0, Self::max_sidebar_width(ctx))
    }
    pub(super) fn max_sidebar_width(ctx: &egui::Context) -> f32 {
        (ctx.screen_rect().width() - 460.0).max(220.0)
    }
    fn unavailable(ui: &mut egui::Ui, items: &[(&str, &str)]) {
        for &(icon, label) in items {
            Self::menu_row(ui, icon, label, false).on_disabled_hover_text(
                "Not available in this preview. Use your existing Git tools for this operation.",
            );
        }
    }
    fn menu_row(ui: &mut egui::Ui, icon: &str, label: &str, enabled: bool) -> egui::Response {
        let (title, shortcut) = label
            .split_once("  ")
            .map_or((label, ""), |(a, b)| (a, b.trim()));
        ui.add_enabled_ui(enabled, |ui| {
            let font = egui::TextStyle::Button.resolve(ui.style());
            let color = ui.visuals().text_color();
            let title_text = ui
                .painter()
                .layout_no_wrap(title.into(), font.clone(), color);
            let key_text =
                ui.painter()
                    .layout_no_wrap(shortcut.into(), font, ui.visuals().weak_text_color());
            let width = (48.0 + title_text.size().x + key_text.size().x).max(310.0);
            let (rect, r) = ui.allocate_exact_size(egui::vec2(width, 25.0), egui::Sense::click());
            r.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
            });
            if r.hovered() || r.has_focus() {
                ui.painter()
                    .rect_filled(rect, 4, ui.visuals().widgets.hovered.bg_fill);
            }
            icons::draw(ui, rect.left_center() + egui::vec2(13.0, 0.0), icon);
            ui.painter().galley(
                egui::pos2(
                    rect.left() + 29.0,
                    rect.center().y - title_text.size().y / 2.0,
                ),
                title_text,
                color,
            );
            ui.painter().galley(
                egui::pos2(
                    rect.right() - 8.0 - key_text.size().x,
                    rect.center().y - key_text.size().y / 2.0,
                ),
                key_text,
                color,
            );
            r
        })
        .inner
    }
    pub(super) fn item(ui: &mut egui::Ui, icon: &str, label: &str, enabled: bool) -> bool {
        let clicked = Self::menu_row(ui, icon, label, enabled).clicked();
        if clicked {
            ui.close_menu();
        }
        clicked
    }
    pub(super) fn external(&mut self, kind: &str) {
        let Some(repo) = &self.repo else { return };
        let kind = if kind == "cmd" && self.behavior.powershell {
            "powershell"
        } else {
            kind
        };
        match platform::open(kind, &repo.root, &self.editor) {
            Ok(()) => {
                self.error = false;
                self.notice = format!("Opened {kind}");
            }
            Err(e) => {
                self.error = true;
                self.notice = e;
            }
        }
    }
    pub(super) fn open_github(&mut self, ctx: &egui::Context, suffix: &str) {
        if let Some(base) = self
            .repo
            .as_ref()
            .and_then(|r| platform::remote_url(&r.root))
        {
            ctx.open_url(egui::OpenUrl::new_tab(format!("{base}{suffix}")));
        } else {
            self.error = true;
            self.notice = "This repository has no supported GitHub origin URL.".into();
        }
    }
    pub(super) fn open_branch_page(&mut self, ctx: &egui::Context, compare: bool) {
        if let Some(repo) = &self.repo {
            if let Some(base) = platform::remote_url(&repo.root) {
                let branch: String = repo
                    .branch
                    .bytes()
                    .map(|b| {
                        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                            (b as char).to_string()
                        } else {
                            format!("%{b:02X}")
                        }
                    })
                    .collect();
                ctx.open_url(egui::OpenUrl::new_tab(format!(
                    "{base}/{}/{branch}",
                    if compare { "compare" } else { "tree" }
                )));
            }
        }
    }
    fn edit(&mut self, ui: &mut egui::Ui, icon: &str, label: &str, event: egui::Event) {
        if Self::item(ui, icon, label, self.edit_focus.is_some()) {
            self.edit_event = Some(event);
            ui.ctx().request_repaint();
        }
    }
    fn key(key: egui::Key, shift: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                command: true,
                shift,
                ..Default::default()
            },
        }
    }
    pub(super) fn menu_bar(&mut self, ctx: &egui::Context) {
        if let Some(id) = ctx.memory(|m| m.focused()) {
            self.edit_focus = Some(id);
        }
        let ready = self.repo.is_some() && self.pending.is_none();
        egui::TopBottomPanel::top("menu")
            .exact_height(27.0)
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    design::brand(ui);
                    ui.menu_button("File", |ui| {
                        if Self::item(ui, "add", "New repository…     Ctrl+N", self.pending.is_none()) {
                            self.create = true;
                            self.open_dialog = true;
                        }
                        if Self::item(
                            ui,
                            "folder", "Add local repository…     Ctrl+O",
                            self.pending.is_none(),
                        ) {
                            self.create = false;
                            self.open_dialog = true;
                        }
                        if Self::item(
                            ui,
                            "down", "Clone repository…     Ctrl+Shift+O",
                            self.pending.is_none(),
                        ) {
                            self.clone_dialog = true;
                        }
                        ui.separator();
                        if Self::item(ui, "settings", "Options…     Ctrl+,", true) {
                            self.options = true;
                        }
                        ui.separator();
                        if Self::item(ui, "exit", "Exit     Alt+F4", true) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        self.edit(ui, "undo", "Undo     Ctrl+Z", Self::key(egui::Key::Z, false));
                        self.edit(ui, "redo", "Redo     Ctrl+Y", Self::key(egui::Key::Y, false));
                        ui.separator();
                        self.edit(ui, "cut", "Cut     Ctrl+X", egui::Event::Cut);
                        self.edit(ui, "copy", "Copy     Ctrl+C", egui::Event::Copy);
                        if Self::item(ui, "paste", "Paste     Ctrl+V", self.edit_focus.is_some()) {
                            match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                                Ok(text) => {
                                    self.edit_event = Some(egui::Event::Paste(text));
                                    ctx.request_repaint();
                                }
                                Err(_) => {
                                    self.notice = "The clipboard does not contain text.".into();
                                }
                            }
                        }
                        self.edit(ui, "select", "Select all     Ctrl+A", Self::key(egui::Key::A, false));
                        ui.separator();
                        if Self::item(ui, "search", "Find     Ctrl+F", true) {
                            self.focus_filter = true;
                            self.show_filter = true;
                        }
                    });
                    ui.menu_button("View", |ui| {
                        if Self::item(ui, "terminal", "Command palette…     Ctrl+K", true) {self.open_palette();}
                        ui.separator();
                        if Self::item(ui, "edit", "Changes     Ctrl+1", true) {
                            self.set_history(false);
                        }
                        if Self::item(ui, "history", "History     Ctrl+2", true) {
                            self.set_history(true);
                        }
                        ui.separator();
                        if Self::item(ui, "branch", "Commit graph", ready) {self.open_graph(ctx);}
                        if Self::item(ui, "repository", "Repository list     Ctrl+T", true) {
                            self.repository_list = true;
                        }
                        if Self::item(ui, "branch", "Branches list     Ctrl+B", ready) {
                            self.branches = true;
                        }
                        if Self::item(ui, "folder", "Worktrees list", ready) { self.open_worktrees(ctx); }
                        if Self::item(ui, "edit", "Go to Summary     Ctrl+G", ready) {
                            self.set_history(false);
                            self.focus_summary = true;
                        }
                        if Self::item(ui,"stash", "Show stashed changes",ready){self.open_actions(ctx,actions::Tab::Stash);}
                        if Self::item(
                            ui,
                            "filter", if self.show_filter {
                                "Hide changes filter     Ctrl+L"
                            } else {
                                "Show changes filter     Ctrl+L"
                            },
                            true,
                        ) {
                            self.show_filter = !self.show_filter;
                            if !self.show_filter {
                                self.filter.clear();
                            }
                        }
                        ui.separator();
                        if Self::item(ui, "select", "Toggle full screen     F11", true) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                                !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
                            ));
                        }
                        if Self::item(ui, "fetch", "Reset zoom     Ctrl+0", true) {
                            ctx.set_zoom_factor(1.0);
                        }
                        if Self::item(ui, "zoom-in", "Zoom in     Ctrl+=", true) {
                            ctx.set_zoom_factor((ctx.zoom_factor() + 0.1).min(1.5));
                        }
                        if Self::item(ui, "zoom-out", "Zoom out     Ctrl+-", true) {
                            ctx.set_zoom_factor((ctx.zoom_factor() - 0.1).max(0.8));
                        }
                    });
                    ui.menu_button("Repository", |ui| {
                        if Self::item(ui,"up", "Push     Ctrl+P",ready){self.sync_now(ctx,true);}
                        if Self::item(ui,"down", "Pull     Ctrl+Shift+P",ready){self.sync_now(ctx,false);}
                        if Self::item(ui, "fetch", "Fetch     Ctrl+Shift+T", ready) {
                            self.fetch(ctx);
                        }
                        if Self::item(ui, "fetch", "Refresh     F5", ready) {
                            self.load(ctx.clone());
                        }
                        ui.separator();
                        if Self::item(ui, "minus", "Remove…", ready) {
                            self.remove_repository();
                        }
                        ui.separator();
                        let github = ready && self.repo.as_ref().and_then(|r| platform::remote_url(&r.root)).is_some();
                        if Self::item(ui, "external", "View on GitHub     Ctrl+Shift+G", github) {
                            self.open_github(ctx, "");
                        }
                        if Self::item(ui,"terminal", if self.behavior.powershell {"Open in Windows PowerShell     Ctrl+`"} else {"Open in Command Prompt     Ctrl+`"}, ready) {
                            self.external("cmd");
                        }
                        if Self::item(ui, "folder", "Show in Explorer     Ctrl+Shift+F", ready) {
                            self.external("explorer");
                        }
                        if Self::item(ui, "edit", "Open in External Editor     Ctrl+Shift+A", ready) {
                            self.external("editor");
                        }
                        Self::unavailable(ui, &[("external","Open with…")]);
                        ui.separator();
                        if Self::item(ui, "info", "Create issue on GitHub     Ctrl+I", github) {
                            self.open_github(ctx, "/issues/new/choose");
                        }
                        ui.separator();
                        Self::unavailable(ui, &[("add","New worktree…"), ("settings","Repository settings…")]);
                    });
                    ui.menu_button("Branch", |ui| {
                        if Self::item(ui, "branch", "New branch…     Ctrl+Shift+N", ready) {
                            self.branch_dialog = true;
                        }
                        if Self::item(ui, "compare", "Compare to branch…", ready) { self.compare_picker = true; }
                        for (mode,label) in ["Merge into current branch…","Squash and merge into current branch…","Rebase current branch…"].iter().enumerate() {
                            if Self::item(ui,"branch",label,ready){self.open_branch_action(ctx,mode);}
                        }
                        if Self::item(ui,"stash", "Stash all changes",ready){self.open_actions(ctx,actions::Tab::Stash);}
                        if Self::item(ui,"compare", "Resolve conflicts…",ready){self.open_actions(ctx,actions::Tab::Resolve);}
                        Self::unavailable(ui, &[("edit","Rename…"), ("trash","Delete…")]);
                        ui.separator();
                        Self::unavailable(
                            ui,
                            &[
                                ("trash","Discard all changes…"),

                                ("down","Update from default branch"),



                            ],
                        );
                        ui.separator();
                        let github = self
                            .repo
                            .as_ref()
                            .and_then(|r| platform::remote_url(&r.root))
                            .is_some();
                        if Self::item(ui, "compare", "Compare on GitHub", github) {
                            self.open_branch_page(ctx, true);
                        }
                        if Self::item(ui, "external", "View branch on GitHub", github) {
                            self.open_branch_page(ctx, false);
                        }
                        if Self::item(ui, "branch", "Preview pull request     Ctrl+Alt+P", github) {
                            self.open_branch_page(ctx, true);
                        }
                        if Self::item(ui, "branch", "Create pull request     Ctrl+R", github) {
                            self.open_branch_page(ctx, true);
                        }
                    });
                    ui.menu_button("Help", |ui| {
                        if Self::item(ui, "repository", "Show User Guides", true) {
                            ctx.open_url(egui::OpenUrl::new_tab("https://docs.github.com/en/desktop"));
                        }
                        if Self::item(ui, "keyboard", "Show keyboard shortcuts", true) {
                            ctx.open_url(egui::OpenUrl::new_tab("https://docs.github.com/en/desktop/installing-and-configuring-github-desktop/overview/keyboard-shortcuts"));
                        }
                        ui.separator();
                        if Self::item(ui, "info", "About Branchlight", true) {
                            self.about = true;
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        if ui.button("Search commands   Ctrl K").clicked(){self.open_palette();}
                    });
                });
            });
    }
    pub(super) fn set_history(&mut self, history: bool) {
        self.graph = Default::default();
        self.comparison = None;
        self.repository_list = false;
        self.branches = false;
        self.history = history;
        self.selected = None;
        self.filter.clear();
    }
    pub(super) fn dialog_active(&self) -> bool {
        self.actions.open
            || self.palette.is_some()
            || self.compare_picker
            || self.worktrees.is_some()
            || self.options
            || self.open_dialog
            || self.branch_dialog
            || self.clone_dialog
            || self.confirm_commit
            || self.about
    }
    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        let ready = self.repo.is_some() && self.pending.is_none();
        let pressed = |key, shift| {
            ctx.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers {
                        ctrl: true,
                        shift,
                        ..Default::default()
                    },
                    key,
                )
            })
        };
        if self.dialog_active() {
            if self.palette.is_none()
                && !self.actions.open
                && !self.compare_picker
                && self.worktrees.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                self.options = false;
                self.open_dialog = false;
                self.branch_dialog = false;
                self.clone_dialog = false;
                self.confirm_commit = false;
                self.about = false;
            }
            return;
        }
        if ready && !ctx.input(|i| i.modifiers.alt) {
            if pressed(egui::Key::P, true) {
                self.sync_now(ctx, false);
                return;
            }
            if pressed(egui::Key::P, false) {
                self.sync_now(ctx, true);
                return;
            }
        }
        if pressed(egui::Key::K, false) {
            self.open_palette();
            return;
        }
        if pressed(egui::Key::O, true) && self.pending.is_none() {
            self.clone_dialog = true;
        }
        if pressed(egui::Key::O, false) && self.pending.is_none() {
            self.create = false;
            self.open_dialog = true;
        }
        if pressed(egui::Key::I, false) && ready {
            self.open_github(ctx, "/issues/new/choose");
        }
        if pressed(egui::Key::T, true) && ready {
            self.fetch(ctx);
        }
        if pressed(egui::Key::N, true) && ready {
            self.branch_dialog = true;
        }
        if pressed(egui::Key::N, false) {
            self.create = true;
            self.open_dialog = true;
        }
        if pressed(egui::Key::Comma, false) {
            self.options = true;
        }
        if pressed(egui::Key::Num1, false) {
            self.set_history(false);
        }
        if pressed(egui::Key::Num2, false) {
            self.set_history(true);
        }
        if pressed(egui::Key::T, false) {
            self.repository_list = true;
        }
        if pressed(egui::Key::B, false) && ready {
            self.branches = true;
        }
        if pressed(egui::Key::F, true) && ready {
            self.external("explorer");
        }
        if pressed(egui::Key::A, true) && ready {
            self.external("editor");
        }
        if pressed(egui::Key::G, true) && ready {
            self.open_github(ctx, "");
        }
        if pressed(egui::Key::Backtick, false) && ready {
            self.external("cmd");
        }
        if pressed(egui::Key::G, false) {
            self.set_history(false);
            self.focus_summary = true;
        }
        if pressed(egui::Key::F, false) {
            self.show_filter = true;
            self.focus_filter = true;
        }
        if pressed(egui::Key::L, false) {
            self.show_filter = !self.show_filter;
            if !self.show_filter {
                self.filter.clear();
            }
        }
        if (pressed(egui::Key::R, false)
            || ctx.input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::P)))
            && ready
        {
            self.open_branch_page(ctx, true);
        }
        if pressed(egui::Key::Num0, false) {
            ctx.set_zoom_factor(1.0);
        }
        if pressed(egui::Key::Equals, false) {
            ctx.set_zoom_factor((ctx.zoom_factor() + 0.1).min(1.5));
        }
        if pressed(egui::Key::Minus, false) {
            ctx.set_zoom_factor((ctx.zoom_factor() - 0.1).max(0.8));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
            ));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.options = false;
            self.clone_dialog = false;
            self.open_dialog = false;
            self.branch_dialog = false;
            self.branches = false;
            self.repository_list = false;
            self.confirm_commit = false;
            self.about = false;
        }
    }
    fn settings_path(&self) -> Option<PathBuf> {
        self.settings_file.clone().or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("Branchlight/branchlight-settings.txt"))
        })
    }
    fn remove_repository(&mut self) {
        let Some(repo) = &self.repo else { return };
        let removed = repo.root.clone();
        let previous = self.recent.clone();
        self.recent.retain(|path| path != &removed);
        self.save_options();
        if self.error {
            self.recent = previous;
            return;
        }
        self.graph = Default::default();
        self.compare_picker = false;
        self.comparison = None;
        self.worktrees = None;
        self.drafts.remove(&removed);
        self.summary.clear();
        self.description.clear();
        self.repo = None;
        self.commits.clear();
        self.selected = None;
        self.path.clear();
        self.review = Default::default();
        self.branch_catalog = None;
        self.details.clear();
        self.repository_list = true;
        self.notice = "Repository removed from the list. Files on disk are unchanged.".into();
    }
    pub(super) fn read_options(&mut self, ctx: &egui::Context) {
        let result = self
            .settings_path()
            .ok_or_else(|| std::io::Error::other("Cannot locate settings folder"))
            .and_then(|p| match std::fs::read_to_string(p) {
                Err(e)
                    if e.kind() == std::io::ErrorKind::NotFound && self.settings_file.is_none() =>
                {
                    std::env::current_exe().and_then(|p| {
                        std::fs::read_to_string(p.with_file_name("branchlight-settings.txt"))
                    })
                }
                other => other,
            });
        if let Ok(text) = &result {
            self.recent.clear();
            for line in text.lines() {
                if let Some((key, value)) = line.split_once('=') {
                    match key {
                        "name" => self.author = value.into(),
                        "email" => self.email = value.into(),
                        "editor" => self.editor = value.into(),
                        "powershell" => self.behavior.powershell = value == "true",
                        "taskbar" => self.behavior.taskbar = value == "true",
                        "notifications" => self.behavior.notifications = value != "false",
                        "confirm-commit" => self.behavior.confirm = value != "false",
                        "reopen" => self.behavior.reopen = value != "false",
                        "reduce-motion" => self.behavior.reduce_motion = value == "true",
                        "sidebar-width" => {
                            self.saved_sidebar_width = value
                                .parse::<f32>()
                                .ok()
                                .filter(|v| v.is_finite() && *v >= 220.0)
                        }
                        "dark" => self.dark = value == "true",
                        "repo" if !value.is_empty() => {
                            let path = PathBuf::from(value);
                            if !self.recent.contains(&path) {
                                self.recent.push(path);
                            }
                        }
                        _ => {}
                    }
                }
            }
            ctx.set_theme(if self.dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            ctx.set_visuals(if self.dark {
                Self::dark_visuals()
            } else {
                design::theme(false)
            });
        }
        self.behavior.apply_motion(ctx);
        if let Err(e) = result {
            if e.kind() != std::io::ErrorKind::NotFound {
                self.error = true;
                self.notice = format!("Cannot read saved repositories: {e}");
            }
        }
    }
    pub(super) fn save_options(&mut self) {
        let result = self
            .settings_path()
            .ok_or_else(|| "Cannot locate portable settings folder".to_string())
            .and_then(|p| {
                let parent = p.parent().ok_or("Cannot locate settings folder")?;
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                let temporary = p.with_extension(format!("{}.tmp", std::process::id()));
                let content = format!(
                    "name={}\nemail={}\neditor={}\ndark={}\nsidebar-width={}\nnotifications={}\nconfirm-commit={}\nreopen={}\nreduce-motion={}\npowershell={}\ntaskbar={}\n",
                    self.author.replace(['\r', '\n'], ""),
                    self.email.replace(['\r', '\n'], ""),
                    self.editor.replace(['\r', '\n'], ""),
                    self.dark,
                    self.saved_sidebar_width.unwrap_or(250.0),self.behavior.notifications,self.behavior.confirm,self.behavior.reopen,self.behavior.reduce_motion, self.behavior.powershell,self.behavior.taskbar
                ) + &self
                    .recent
                    .iter()
                    .map(|p| format!("repo={}\n", p.display()))
                    .collect::<String>();
                // เขียนไฟล์ใหม่ให้ครบก่อนแทนที่ไฟล์เดิม เพื่อรักษาข้อมูลเมื่อเขียนไม่สำเร็จ
                use std::io::Write;
                let mut file = std::fs::File::create(&temporary).map_err(|e| e.to_string())?;
                file.write_all(content.as_bytes())
                    .and_then(|_| file.sync_all())
                    .map_err(|e| e.to_string())?;
                drop(file);
                std::fs::rename(&temporary, &p).map_err(|e| e.to_string())
            });
        match result {
            Ok(()) => {
                self.error = false;
                self.notice = "Options and repositories saved for your Windows account.".into();
            }
            Err(e) => {
                self.error = true;
                self.notice = format!("Cannot save Options and repositories. {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rapid_checkbox_clicks_are_queued_while_preview_is_loading() {
        let dir = std::env::temp_dir().join(format!("branchlight-checkbox-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        repository::initialize(&dir).unwrap();
        std::fs::write(
            dir.join(".git/config"),
            "[core]\nrepositoryformatversion=0\nbare=false\nautocrlf=true\n",
        )
        .unwrap();
        for name in ["one.txt", "two.txt"] {
            std::fs::write(dir.join(name), "content\r\n").unwrap();
        }
        let ctx = egui::Context::default();
        let (_tx, rx) = mpsc::channel();
        let mut app = Desktop {
            repo: Some(repository::inspect(&dir).unwrap()),
            pending: Some(rx),
            ..Default::default()
        };
        frame(&ctx, &mut app, vec![]);
        for name in ["one.txt", "two.txt"] {
            let texts = frame(&ctx, &mut app, vec![]);
            let y = texts.iter().find(|(text, _)| text == name).unwrap().1.y + 6.0;
            let pos = egui::pos2(14.0, y);
            for pressed in [true, false] {
                frame(
                    &ctx,
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        }
        assert_eq!(
            app.selection_queue.len(),
            2,
            "Rapid clicks must not be discarded"
        );
        app.pending = None;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            app.poll(&ctx);
            if app.pending.is_none() && app.selection_queue.is_empty() {
                break;
            }
            assert!(Instant::now() < deadline, "Selection did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.error, "{}", app.notice);
        assert_eq!(
            repository::inspect(&dir)
                .unwrap()
                .changes
                .iter()
                .filter(|f| f.staged)
                .count(),
            2
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn removing_repository_is_persistent_and_keeps_working_files() {
        let dir =
            std::env::temp_dir().join(format!("branchlight-remove-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("keep.txt"), "keep").unwrap();
        let settings = dir.join("settings.txt");
        let mut app = Desktop {
            settings_file: Some(settings.clone()),
            recent: vec![dir.clone()],
            repo: Some(Snapshot {
                root: dir.clone(),
                branch: "main".into(),
                branches: vec![],
                changes: vec![],
                truncated: false,
            }),
            ..Default::default()
        };
        app.remove_repository();
        assert!(!app.error, "{}", app.notice);
        let mut reopened = Desktop {
            settings_file: Some(settings),
            ..Default::default()
        };
        reopened.read_options(&egui::Context::default());
        assert!(reopened.recent.is_empty());
        assert!(app.repo.is_none());
        assert_eq!(
            std::fs::read_to_string(dir.join("keep.txt")).unwrap(),
            "keep"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn repositories_and_options_survive_restart_and_keep_more_than_twenty() {
        let dir =
            std::env::temp_dir().join(format!("branchlight-settings-test-{}", std::process::id()));
        let path = dir.join("nested/settings.txt");
        let mut app = Desktop {
            settings_file: Some(path.clone()),
            author: "User".into(),
            dark: true,
            saved_sidebar_width: Some(378.0),
            recent: (0..30)
                .map(|i| PathBuf::from(format!("C:/งาน repo={i}")))
                .collect(),
            ..Default::default()
        };
        app.save_options();
        assert!(!app.error, "{}", app.notice);
        // ตรวจการแทนที่ไฟล์เดิมด้วย ไม่ใช่แค่การบันทึกครั้งแรก
        app.email = "test@example.com".into();
        app.save_options();
        assert!(!app.error, "{}", app.notice);
        let mut restarted = Desktop {
            settings_file: Some(path),
            ..Default::default()
        };
        restarted.read_options(&egui::Context::default());
        restarted.restore_repository(None);
        assert_eq!(restarted.recent, app.recent);
        assert_eq!(restarted.path, app.recent[0].to_string_lossy());
        assert_eq!(restarted.email, app.email);
        assert!(restarted.dark);
        assert_eq!(restarted.saved_sidebar_width, Some(378.0));
        restarted.restore_repository(Some("explicit-repo"));
        assert_eq!(restarted.path, "explicit-repo");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_settings_write_preserves_previous_file() {
        let dir = std::env::temp_dir().join(format!(
            "branchlight-settings-failure-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.txt");
        std::fs::write(&path, "repo=keep-me\n").unwrap();
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::create_dir_all(&temporary).unwrap();
        let mut app = Desktop {
            settings_file: Some(path.clone()),
            ..Default::default()
        };
        app.save_options();
        assert!(app.error);
        assert_eq!(std::fs::read_to_string(path).unwrap(), "repo=keep-me\n");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn change_and_history_rows_start_at_the_left_edge() {
        for history in [false, true] {
            let ctx = egui::Context::default();
            let mut app = Desktop {
                history,
                repo: Some(Snapshot {
                    root: PathBuf::from("example"),
                    branch: "main".into(),
                    branches: vec![],
                    truncated: false,
                    changes: vec![repository::ChangedFile {
                        path: "short.txt".into(),
                        kind: "Added".into(),
                        staged: false,
                    }],
                }),
                commits: vec![Commit {
                    id: "123456789abcdef".into(),
                    summary: "Short title".into(),
                    author: "Author".into(),
                }],
                ..Default::default()
            };
            frame(&ctx, &mut app, vec![]);
            let texts = frame(&ctx, &mut app, vec![]);
            let row = texts
                .iter()
                .find(|(text, _)| text.contains(if history { "Short title" } else { "short.txt" }))
                .unwrap();
            assert!(
                row.1.x < if history { 25.0 } else { 45.0 },
                "Row is centered: {row:?}"
            );
            if !history {
                assert!(
                    texts.iter().any(|(text, _)| text == "+"),
                    "Change status icon must remain visible"
                );
                continue;
            }
            let detail = texts
                .iter()
                .find(|(text, _)| text.starts_with(if history { "Author" } else { "Added" }))
                .expect("Second line must remain visible");
            assert!((detail.1.x - row.1.x).abs() < 1.0);
        }
    }
    fn text_shapes(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(text) => out.push((text.galley.text().into(), text.pos)),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    text_shapes(shape, out);
                }
            }
            _ => {}
        }
    }
    fn frame(
        ctx: &egui::Context,
        app: &mut Desktop,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Pos2)> {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1080.0, 720.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                app.shortcuts(ctx);
                app.top(ctx);
                app.status_bar(ctx);
                app.sidebar(ctx);
                app.content(ctx);
            },
        );
        let mut texts = vec![];
        for shape in output.shapes {
            text_shapes(&shape.shape, &mut texts);
        }
        texts
    }
    #[test]
    fn bulk_stage_keeps_summary_under_pointer_during_paste() {
        let ctx = egui::Context::default();
        let root =
            std::env::temp_dir().join(format!("branchlight-stage-focus-{}", std::process::id()));
        let snapshot = |staged| Snapshot {
            root: root.clone(),
            branch: "main".into(),
            branches: vec![],
            truncated: false,
            changes: (0..32)
                .map(|i| repository::ChangedFile {
                    path: format!("file-{i}.txt"),
                    kind: "Added".into(),
                    staged,
                })
                .collect(),
        };
        let mut app = Desktop {
            repo: Some(snapshot(false)),
            ..Default::default()
        };
        let pos = |rows: &[(String, egui::Pos2)], label: &str| {
            rows.iter().find(|(s, _)| s == label).unwrap().1
        };
        frame(&ctx, &mut app, vec![]);
        let initial = frame(&ctx, &mut app, vec![]);
        let summary = pos(&initial, "Summary (required)");
        let click = |app: &mut Desktop, point| {
            for pressed in [true, false] {
                frame(
                    &ctx,
                    app,
                    vec![
                        egui::Event::PointerMoved(point),
                        egui::Event::PointerButton {
                            pos: point,
                            pressed,
                            button: egui::PointerButton::Primary,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        click(
            &mut app,
            pos(&initial, "32 changed files") + egui::vec2(3.0, 5.0),
        );
        assert!(app.active_selection.is_some() || !app.selection_queue.is_empty());
        // Hold the stage reply until the user has clicked and pasted.
        let (tx, rx) = mpsc::channel();
        app.pending = Some(rx);
        let busy = frame(&ctx, &mut app, vec![]);
        assert_eq!(summary, pos(&busy, "Summary (required)"));
        click(&mut app, summary + egui::vec2(5.0, 6.0));
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::Paste("Publish Branchlight".into())],
        );
        tx.send(Ok(Reply::SelectionUpdated(snapshot(true))))
            .unwrap();
        app.selection_queue.clear();
        app.poll(&ctx);
        frame(&ctx, &mut app, vec![egui::Event::Text(" today".into())]);
        assert_eq!(app.summary, "Publish Branchlight today");
        assert!(app.description.is_empty());
    }
    #[test]
    fn every_top_menu_opens_with_expected_original_labels() {
        for (menu, first, last) in [
            ("File", "New repository…", "Exit"),
            ("Edit", "Undo", "Find"),
            ("View", "Command palette…", "Zoom out"),
            ("Repository", "Push", "Repository settings…"),
            ("Branch", "New branch…", "Create pull request"),
            ("Help", "Show User Guides", "About Branchlight"),
        ] {
            let ctx = egui::Context::default();
            let mut app = Desktop {
                show_filter: true,
                ..Default::default()
            };
            frame(&ctx, &mut app, vec![]);
            let texts = frame(&ctx, &mut app, vec![]);
            let pos = texts.iter().find(|(text, _)| text == menu).unwrap().1 + egui::vec2(5.0, 5.0);
            frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                ],
            );
            frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                }],
            );
            let opened = frame(&ctx, &mut app, vec![]);
            let position = |name| {
                opened
                    .iter()
                    .find(|(text, _)| text == name)
                    .unwrap_or_else(|| panic!("{menu} missing {name}"))
                    .1
            };
            assert!(
                (position(first).x - position(last).x).abs() < 1.0,
                "{menu} label alignment"
            );
            if menu == "File" {
                for name in ["Add local repository…", "Clone repository…", "Options…"] {
                    assert!((position(name).x - position("Exit").x).abs() < 1.0);
                }
                assert!(position("Alt+F4").x > position("Exit").x + 100.0);
            }
        }
    }
    #[test]
    fn toolbar_graph_and_actions_are_adjacent_and_open_from_history() {
        for label in ["Commit graph", "Git actions"] {
            let ctx = egui::Context::default();
            let mut app = Desktop {
                history: true,
                repo: Some(Snapshot {
                    root: "demo".into(),
                    branch: "main".into(),
                    branches: vec![],
                    changes: vec![],
                    truncated: false,
                }),
                ..Default::default()
            };
            frame(&ctx, &mut app, vec![]);
            let texts = frame(&ctx, &mut app, vec![]);
            let position = |label: &str| texts.iter().find(|(text, _)| text == label).unwrap().1;
            let graph = position("Commit graph");
            let actions = position("Git actions");
            assert!(
                (graph.y - actions.y).abs() < 1.0
                    && (100.0..130.0).contains(&(actions.x - graph.x))
            );
            let pos = position(label) + egui::vec2(3.0, 4.0);
            for pressed in [true, false] {
                frame(
                    &ctx,
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            pressed,
                            button: egui::PointerButton::Primary,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            assert_eq!(app.graph.active, label == "Commit graph");
            assert_eq!(app.actions.open, label == "Git actions");
        }
    }
    #[test]
    fn keyboard_navigation_switches_views_and_opens_repository_list() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            selected: Some(7),
            ..Default::default()
        };
        frame(&ctx, &mut app, vec![Desktop::key(egui::Key::Num2, false)]);
        assert!(app.history);
        assert!(app.selected.is_none());
        frame(&ctx, &mut app, vec![Desktop::key(egui::Key::Num1, false)]);
        assert!(!app.history);
        frame(&ctx, &mut app, vec![Desktop::key(egui::Key::T, false)]);
        assert!(app.repository_list);
    }

    #[test]
    fn add_and_clone_shortcuts_open_only_the_requested_dialog() {
        for shift in [false, true] {
            let ctx = egui::Context::default();
            let mut app = Desktop::default();
            frame(&ctx, &mut app, vec![Desktop::key(egui::Key::O, shift)]);
            assert_eq!(app.open_dialog, !shift);
            assert_eq!(app.clone_dialog, shift);
        }
    }

    #[test]
    fn find_in_history_filters_by_sha_at_keyboard_focus() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            history: true,
            repo: Some(Snapshot {
                root: "demo".into(),
                branch: "main".into(),
                branches: vec![],
                changes: vec![],
                truncated: false,
            }),
            commits: vec![
                Commit {
                    id: "123456789abcdef".into(),
                    summary: "Alpha commit".into(),
                    author: "QA".into(),
                },
                Commit {
                    id: "fedcba987654321".into(),
                    summary: "Beta commit".into(),
                    author: "QA".into(),
                },
            ],
            ..Default::default()
        };
        frame(&ctx, &mut app, vec![Desktop::key(egui::Key::F, false)]);
        let texts = frame(&ctx, &mut app, vec![egui::Event::Text("fedcba".into())]);
        assert_eq!(app.filter, "fedcba");
        let sidebar = app.sidebar_width(&ctx);
        let has_row = |label| texts.iter().any(|(s, pos)| s == label && pos.x < sidebar);
        assert!(has_row("Beta commit"));
        assert!(!has_row("Alpha commit"));
    }
    #[test]
    fn history_file_search_selects_the_matching_file_from_a_large_commit() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            history: true,
            comparison: Some("Review files".into()),
            repo: Some(Snapshot {
                root: "fixture".into(),
                branch: "main".into(),
                branches: vec![],
                changes: vec![],
                truncated: false,
            }),
            ..Default::default()
        };
        app.review.files = (1..=591)
            .map(|n| repository::CommitFile {
                path: format!("apps/desktop/resources/cache/component-{n:03}.bin"),
                kind: "Added",
                before: None,
                after: None,
            })
            .collect();
        let click = |app: &mut Desktop, pos: egui::Pos2| {
            for pressed in [true, false] {
                frame(
                    &ctx,
                    app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            pressed,
                            button: egui::PointerButton::Primary,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        let position = |texts: &[(String, egui::Pos2)], label: &str| {
            texts.iter().find(|(s, _)| s == label).unwrap().1 + egui::vec2(4.0, 5.0)
        };
        frame(&ctx, &mut app, vec![]);
        let texts = frame(&ctx, &mut app, vec![]);
        click(&mut app, position(&texts, "Filter changed files"));
        let texts = frame(&ctx, &mut app, vec![egui::Event::Text("591.BIN".into())]);
        assert!(!texts.iter().any(|(s, _)| s == "component-001.bin"));
        click(&mut app, position(&texts, "component-591.bin"));
        let texts = frame(&ctx, &mut app, vec![]);
        assert!(texts.iter().any(|(s, _)| s.ends_with("/component-591.bin")));
    }
    #[test]
    fn repository_picker_is_an_inline_searchable_panel() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            repository_list: true,
            recent: vec![PathBuf::from("C:/work/alpha")],
            ..Default::default()
        };
        frame(&ctx, &mut app, vec![]);
        let texts = frame(&ctx, &mut app, vec![]);
        assert!(texts.iter().any(|(t, _)| t == "Add"));
        assert!(texts.iter().any(|(t, _)| t == "Recent"));
        assert!(texts.iter().any(|(t, _)| t.contains("alpha")));
        assert!(!texts.iter().any(|(t, _)| t == "Changes"));
    }
    #[test]
    fn repository_filter_and_escape_work_without_changing_file_filter() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            repository_list: true,
            repository_filter: "beta".into(),
            filter: "keep".into(),
            recent: vec![PathBuf::from("C:/alpha"), PathBuf::from("C:/beta")],
            ..Default::default()
        };
        frame(&ctx, &mut app, vec![]);
        let texts = frame(&ctx, &mut app, vec![]);
        assert!(texts.iter().any(|(t, _)| t == "beta"));
        assert!(!texts.iter().any(|(t, _)| t == "alpha"));
        assert_eq!(app.filter, "keep");
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(!app.repository_list);
    }
}
