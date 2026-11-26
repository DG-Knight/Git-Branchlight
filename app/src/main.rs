#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! หน้าจอเนทีฟและคิวงานเบื้องหลัง แยกข้อมูลคลังออกจากการวาดหน้าจอ
mod accounts;
mod actions;
mod design;
mod graph;
mod icons;
mod menus;
mod navigation;
mod palette;
mod platform;
mod preferences;
mod repository_dialog;
mod review;
use branchlight::repository::{self, Commit, Snapshot};
use eframe::egui::{self, Color32, RichText};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

enum Reply {
    Actions(actions::ResultView),
    ConflictDiff(String),
    ConflictText(String, String),
    Graph(Vec<graph::Row>),
    Loaded(Snapshot, Vec<Commit>),
    Worktrees(Vec<PathBuf>),
    Compared(String, Vec<repository::CommitFile>),
    Detail(Vec<repository::CommitFile>),
    FileVersions(Vec<u8>, Vec<u8>),
    PreviewUnavailable(String),
    Changed(String),
    Committed(String, String),
    Fetched(PathBuf),
    SelectionUpdated(Snapshot),
}
#[derive(Clone)]
struct SelectionChange {
    root: PathBuf,
    paths: Vec<String>,
    checked: bool,
}
#[derive(Default)]
struct Desktop {
    actions: actions::Workspace,
    accounts: accounts::Accounts,
    show_actions_on_load: bool,
    palette: Option<palette::Palette>,
    graph: graph::Explorer,
    repo: Option<Snapshot>,
    commits: Vec<Commit>,
    pending: Option<mpsc::Receiver<Result<Reply, String>>>,
    selection_queue: std::collections::VecDeque<SelectionChange>,
    active_selection: Option<SelectionChange>,
    path: String,
    open_dialog: bool,
    create: bool,
    branch_dialog: bool,
    compare_picker: bool,
    worktrees: Option<Vec<PathBuf>>,
    comparison: Option<String>,
    branch_name: String,
    history: bool,
    selected: Option<usize>,
    details: String,
    review: review::Review,
    repo_form: Option<repository_dialog::RepositoryForm>,
    branch_pull_requests: bool,
    branch_catalog: Option<navigation::BranchCatalog>,
    preferences: preferences::Preferences,
    behavior: preferences::Behavior,
    completion: Option<(String, Instant)>,
    drafts: std::collections::HashMap<PathBuf, (String, String)>,
    summary: String,
    description: String,
    author: String,
    email: String,
    filter: String,
    notice: String,
    error: bool,
    dark: bool,
    about: bool,
    options: bool,
    branches: bool,
    repository_list: bool,
    saved_sidebar_width: Option<f32>,
    recent: Vec<PathBuf>,
    repository_filter: String,
    branch_filter: String,
    clone_dialog: bool,
    clone_url: String,
    clone_path: String,
    last_fetch: Option<(PathBuf, Instant)>,
    editor: String,
    edit_event: Option<egui::Event>,
    edit_focus: Option<egui::Id>,
    focus_filter: bool,
    focus_summary: bool,
    show_filter: bool,
    confirm_commit: bool,
    smoke_deadline: Option<Instant>,
    capture: Option<PathBuf>,
    capture_requested: bool,
    settings_file: Option<PathBuf>,
}

fn left_cell(ui: &mut egui::Ui, size: [f32; 2], widget: impl egui::Widget) -> egui::Response {
    let size = egui::Vec2::from(size);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center).with_main_align(egui::Align::Min),
        |ui| {
            ui.set_min_size(size);
            ui.add(widget)
        },
    )
    .inner
}

impl Desktop {
    fn list_row(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                text,
            )
        });
        if ui.is_rect_visible(rect) {
            let visuals = ui.style().interact_selectable(&response, selected);
            ui.painter().rect_filled(
                rect,
                6.0,
                if selected {
                    ui.visuals().selection.bg_fill
                } else if response.hovered() {
                    ui.visuals().faint_bg_color
                } else {
                    ui.visuals().panel_fill
                },
            );
            if selected {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(0.0, 6.0),
                        egui::vec2(3.0, rect.height() - 12.0),
                    ),
                    2,
                    design::accent(ui),
                );
            }
            for (line, value) in text.lines().take(2).enumerate() {
                let mut job = egui::text::LayoutJob::simple(
                    value.into(),
                    if line == 0 {
                        egui::TextStyle::Button.resolve(ui.style())
                    } else {
                        egui::FontId::proportional(12.0)
                    },
                    if line == 0 {
                        visuals.text_color()
                    } else {
                        ui.visuals().weak_text_color()
                    },
                    rect.width() - 12.0,
                );
                job.wrap.max_rows = 1;
                let galley = ui.fonts(|fonts| fonts.layout_job(job));
                ui.painter().galley(
                    rect.min + egui::vec2(6.0, 5.0 + line as f32 * 17.0),
                    galley,
                    visuals.text_color(),
                );
            }
        }
        response
    }
    fn new(
        cc: &eframe::CreationContext<'_>,
        path: Option<String>,
        smoke: bool,
        settings_file: Option<PathBuf>,
    ) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.set_visuals(Self::dark_visuals());
        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        style.spacing.button_padding = egui::vec2(9.0, 4.0);
        style.animation_time = 0.16;
        cc.egui_ctx.set_style(style);
        // ใช้ฟอนต์ของระบบเมื่อมี เพื่ออ่านชื่อไฟล์ภาษาไทยโดยไม่แจกจ่ายฟอนต์ของผู้อื่น
        if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/tahoma.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "system-thai".into(),
                egui::FontData::from_owned(bytes).into(),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .push("system-thai".into());
            }
            for (name, path, family) in [
                (
                    "system-ui",
                    "C:/Windows/Fonts/segoeui.ttf",
                    egui::FontFamily::Proportional,
                ),
                (
                    "system-code",
                    "C:/Windows/Fonts/consola.ttf",
                    egui::FontFamily::Monospace,
                ),
            ] {
                if let Ok(bytes) = std::fs::read(path) {
                    fonts
                        .font_data
                        .insert(name.into(), egui::FontData::from_owned(bytes).into());
                    fonts
                        .families
                        .entry(family)
                        .or_default()
                        .insert(0, name.into());
                }
            }
            cc.egui_ctx.set_fonts(fonts);
        }
        let mut app = Self {
            actions: Default::default(),
            accounts: Default::default(),
            show_actions_on_load:false,
            palette: None,
            graph: Default::default(),
            repo: None,
            commits: vec![],
            pending: None,
            selection_queue: Default::default(),
            active_selection: None,
            path: path.clone().unwrap_or_default(),
            open_dialog: false,
            create: false,
            branch_dialog: false,
            compare_picker: false,
            worktrees: None,
            comparison: None,
            branch_name: String::new(),
            history: false,
            selected: None,
            details: String::new(),
            review: Default::default(),
            repo_form: None,
            branch_pull_requests: false,
            branch_catalog: None,
            preferences: Default::default(),
            behavior:Default::default(), completion:None,
            drafts:Default::default(),
            summary: String::new(),
            description: String::new(),
            author: String::new(),
            email: String::new(),
            filter: String::new(),
            notice:
                "Local preview release · HTTPS clone and fetch available · Push, pull and merge are not available yet"
                    .into(),
            error: false,
            dark: true,
            about: false,
            options: false,
            branches: false,
            repository_list: false,
            saved_sidebar_width: None,
            recent: Vec::new(),
            repository_filter: String::new(),
            branch_filter: String::new(),
            clone_dialog: false,
            clone_url: String::new(),
            clone_path: String::new(),
            last_fetch: None,
            editor: platform::find_editor(),
            edit_event: None,
            edit_focus: None,
            focus_filter: false,
            focus_summary: false,
            show_filter: true,
            confirm_commit: false,
            smoke_deadline: smoke.then(|| Instant::now() + Duration::from_secs(20)),
            capture: None,
            capture_requested: false,
            settings_file,
        };
        app.read_options(&cc.egui_ctx);
        app.restore_repository(path.as_deref());
        if !app.path.is_empty() {
            app.load(cc.egui_ctx.clone());
        }
        app
    }
    fn restore_repository(&mut self, explicit: Option<&str>) {
        if let Some(path) = explicit {
            self.path = path.into();
        } else if let Some(path) = self.recent.first().filter(|_| self.behavior.reopen) {
            self.path = path.to_string_lossy().into_owned();
        }
    }
    fn run(
        &mut self,
        ctx: egui::Context,
        job: impl FnOnce() -> Result<Reply, String> + Send + 'static,
    ) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.error = false;
        self.notice = "Working…".into();
        std::thread::spawn(move || {
            let result = job();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn load(&mut self, ctx: egui::Context) {
        let path = PathBuf::from(self.path.trim());
        self.run(ctx, move || {
            Ok(Reply::Loaded(
                repository::inspect(&path)?,
                repository::history(&path)?,
            ))
        });
    }
    fn file_checked(&self, file: &repository::ChangedFile) -> bool {
        let Some(repo) = &self.repo else {
            return file.staged;
        };
        self.selection_queue
            .iter()
            .rev()
            .chain(self.active_selection.iter())
            .find(|change| change.root == repo.root && change.paths.contains(&file.path))
            .map_or(file.staged, |change| change.checked)
    }
    fn queue_selection(&mut self, paths: Vec<String>, checked: bool, ctx: &egui::Context) {
        if let Some(repo) = &self.repo {
            if !paths.is_empty() {
                self.selection_queue.push_back(SelectionChange {
                    root: repo.root.clone(),
                    paths,
                    checked,
                });
                ctx.request_repaint();
            }
        }
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let result = self.pending.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                "The background operation stopped. You can retry.".into(),
            )),
            Err(mpsc::TryRecvError::Empty) => None,
        });
        if let Some(result) = result {
            self.pending = None;
            if self.behavior.notifications || self.behavior.taskbar {
                let message = match &result {
                    Ok(Reply::Fetched(_)) => Some("Fetch completed".to_owned()),
                    Ok(Reply::Committed(summary, _)) => Some(format!("Committed: {summary}")),
                    Ok(Reply::Actions(result)) => result.completion_message(),
                    Ok(Reply::Changed(message)) => Some(message.clone()),
                    _ => None,
                };
                if let Some(message) = message {
                    if self.behavior.taskbar && !ctx.input(|i| i.focused) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                            egui::UserAttentionType::Informational,
                        ));
                    }
                    if self.behavior.notifications {
                        self.completion = Some((message, Instant::now() + Duration::from_secs(5)));
                    }
                    ctx.request_repaint_after(Duration::from_secs(5));
                }
            }
            match result {
                Ok(Reply::Actions(result)) => self.actions_result(ctx, result),
                Ok(Reply::ConflictText(path, text)) => self.actions.edit_text(path, text),
                Ok(Reply::ConflictDiff(diff)) => self.actions.set_preview(diff),
                Ok(Reply::Graph(rows)) => {
                    if self.graph.active {
                        self.graph.data = Some(rows);
                    }
                }
                Ok(Reply::SelectionUpdated(snapshot)) => {
                    self.active_selection = None;
                    if self.repo.as_ref().is_some_and(|r| r.root == snapshot.root) {
                        let selected_path = self
                            .repo
                            .as_ref()
                            .and_then(|r| self.selected.and_then(|i| r.changes.get(i)))
                            .map(|f| f.path.clone());
                        if !self.history {
                            self.selected = selected_path
                                .and_then(|p| snapshot.changes.iter().position(|f| f.path == p));
                            if self.selected.is_none() {
                                self.review = Default::default();
                            }
                        }
                        self.repo = Some(snapshot);
                    }
                    self.notice = "File selection updated".into();
                }
                Ok(Reply::Loaded(snapshot, commits)) => {
                    if self.repo.as_ref().is_none_or(|r| r.root != snapshot.root) {
                        if let Some(previous) = &self.repo {
                            if !self.summary.is_empty() || !self.description.is_empty() {
                                self.drafts.insert(
                                    previous.root.clone(),
                                    (
                                        std::mem::take(&mut self.summary),
                                        std::mem::take(&mut self.description),
                                    ),
                                );
                            }
                        }
                        (self.summary, self.description) =
                            self.drafts.remove(&snapshot.root).unwrap_or_default();
                        self.selected = None;
                        self.review = Default::default();
                        self.filter.clear();
                    }
                    let graph_file = self
                        .repo
                        .as_ref()
                        .filter(|r| r.root == snapshot.root)
                        .and(self.graph.file.clone());
                    self.path = snapshot.root.to_string_lossy().into_owned();
                    self.notice = if snapshot.truncated {
                        "Showing the first 10,000 changes"
                    } else {
                        "Repository refreshed · Local operations only"
                    }
                    .into();
                    if let Ok(repo) = gix::open(&snapshot.root) {
                        let config = repo.config_snapshot();
                        if self.author.is_empty() {
                            self.author = config
                                .string("user.name")
                                .map(|v| v.to_string())
                                .unwrap_or_default();
                        }
                        if self.email.is_empty() {
                            self.email = config
                                .string("user.email")
                                .map(|v| v.to_string())
                                .unwrap_or_default();
                        }
                    }
                    self.recent.retain(|p| p != &snapshot.root);
                    self.recent.insert(0, snapshot.root.clone());
                    self.save_options();
                    if !self.error {
                        self.notice = if snapshot.truncated {
                            "Showing the first 10,000 changes"
                        } else {
                            "Repository refreshed"
                        }
                        .into();
                    }
                    let selected_path = if !self.history {
                        self.repo
                            .as_ref()
                            .and_then(|r| self.selected.and_then(|i| r.changes.get(i)))
                            .map(|f| f.path.clone())
                    } else {
                        None
                    };
                    let restore = selected_path
                        .and_then(|path| snapshot.changes.iter().position(|f| f.path == path));
                    self.worktrees = None;
                    self.comparison = None;
                    self.compare_picker = false;
                    self.branch_catalog = None;
                    self.repo = Some(snapshot);
                    self.commits = commits;
                    self.selected = None;
                    self.details.clear();
                    if std::mem::take(&mut self.show_actions_on_load) {
                        self.open_actions(ctx, actions::Tab::Sync);
                    } else if self.graph.active {
                        self.open_graph_for(ctx, graph_file);
                    } else if let Some(index) = restore {
                        self.select(index, ctx);
                    }
                }
                Ok(Reply::Worktrees(paths)) => self.worktrees = Some(paths),
                Ok(Reply::Compared(title, files)) => {
                    if self.history && self.selected.is_none() && !self.graph.active {
                        self.comparison = Some(title);
                        self.review = Default::default();
                        self.review.files = files;
                        if !self.review.files.is_empty() {
                            self.select_review_file(0, ctx);
                        }
                    }
                }
                Ok(Reply::Detail(detail)) => {
                    self.review.files = detail;
                    if !self.review.files.is_empty() {
                        self.select_review_file(0, ctx);
                    }
                    self.notice = "Commit files loaded".into();
                }
                Ok(Reply::PreviewUnavailable(error)) => self.review.message = error,
                Ok(Reply::FileVersions(before, after)) => {
                    self.review.load(ctx, before, after);
                }
                Ok(Reply::Fetched(root)) => {
                    self.branch_catalog = None;
                    self.last_fetch = Some((root, Instant::now()));
                    self.notice = "Fetch completed. Working files are unchanged.".into();
                }
                Ok(Reply::Committed(summary, description)) => {
                    if self.summary == summary && self.description == description {
                        self.summary.clear();
                        self.description.clear();
                    }
                    self.load(ctx.clone());
                }
                Ok(Reply::Changed(message)) => {
                    self.notice = message;
                    self.load(ctx.clone());
                }
                Err(error) => {
                    if let Some(repo) = &self.repo {
                        self.path = repo.root.to_string_lossy().into_owned();
                    }
                    if self.actions.open {
                        self.actions.show_error(&error);
                    }
                    if self.active_selection.take().is_some() {
                        self.selection_queue.clear();
                    }
                    self.notice = error;
                    self.error = true;
                }
            }
        }
        if self.pending.is_none() {
            if let Some(change) = self.selection_queue.pop_front() {
                self.active_selection = Some(change.clone());
                self.run(ctx.clone(), move || {
                    repository::set_files_staged(&change.root, &change.paths, change.checked)?;
                    repository::inspect(&change.root).map(Reply::SelectionUpdated)
                });
            }
        }
    }
    fn select(&mut self, index: usize, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(repo) = &self.repo else {
            return;
        };
        let root = repo.root.clone();
        self.comparison = None;
        self.selected = Some(index);
        self.review = Default::default();
        if self.history {
            let id = self.commits[index].id.clone();
            self.run(ctx.clone(), move || {
                repository::commit_files(&root, &id).map(Reply::Detail)
            });
        } else {
            let path = repo.changes[index].path.clone();
            self.run(ctx.clone(), move || {
                Ok(match repository::working_versions(&root, &path) {
                    Ok((before, after)) => Reply::FileVersions(before, after),
                    Err(error) => Reply::PreviewUnavailable(error),
                })
            });
        }
    }
    fn sidebar(&mut self, ctx: &egui::Context) {
        if self.repository_list {
            self.repository_panel(ctx);
            return;
        }
        egui::SidePanel::left("sidebar")
            .default_width(self.sidebar_width(ctx))
            .width_range(220.0..=Self::max_sidebar_width(ctx))
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                    for (history, label) in [(false, "Changes"), (true, "History")] {
                        if ui
                            .add_sized(
                                [width, 30.0],
                                egui::Button::new(label).selected(self.history == history),
                            )
                            .clicked()
                        {
                            self.set_history(history);
                        }
                    }
                });
                ui.separator();
                if self.history
                    && ui
                        .add_enabled(
                            self.repo.is_some() && self.pending.is_none(),
                            egui::Button::new("Select branch to compare…")
                                .min_size(egui::vec2(ui.available_width(), 26.0)),
                        )
                        .clicked()
                {
                    self.compare_picker = true;
                }
                if !self.history
                    && self.repo.as_ref().is_some_and(|r| r.changes.is_empty())
                    && !self.focus_summary
                    && !self.focus_filter
                    && !ctx.wants_keyboard_input()
                    && self.summary.is_empty()
                {
                    ui.add_space(13.0);
                    ui.label(RichText::new("Workspace").size(17.0).strong());
                    ui.add_space(6.0);
                    ui.add_enabled_ui(self.pending.is_none(), |ui| {
                        for (kind, name) in [
                            ("branch", "Switch branch"),
                            ("repository", "Worktrees"),
                            ("filter", "Saved stashes"),
                        ] {
                            let (rect, r) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 35.0),
                                egui::Sense::click(),
                            );
                            r.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    ui.is_enabled(),
                                    name,
                                )
                            });
                            if r.hovered() || r.has_focus() {
                                ui.painter()
                                    .rect_filled(rect, 7, ui.visuals().faint_bg_color);
                            }
                            icons::draw(ui, rect.left_center() + egui::vec2(15.0, 0.0), kind);
                            ui.painter().text(
                                rect.left_center() + egui::vec2(34.0, 0.0),
                                egui::Align2::LEFT_CENTER,
                                name,
                                egui::FontId::proportional(14.0),
                                ui.visuals().text_color(),
                            );
                            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                match kind {
                                    "branch" => self.branches = true,
                                    "repository" => self.open_worktrees(ctx),
                                    _ => self.open_actions(ctx, actions::Tab::Stash),
                                }
                            }
                        }
                    });
                    return;
                }
                if self.show_filter {
                    let response = ui
                        .horizontal(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                            icons::draw(ui, rect.center(), "filter");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .id_salt("filter")
                                    .hint_text(if self.history {
                                        "Find commit, author or SHA"
                                    } else {
                                        "Filter files"
                                    })
                                    .desired_width(f32::INFINITY),
                            )
                        })
                        .inner;
                    if self.focus_filter && !self.branches {
                        response.request_focus();
                        self.focus_filter = false;
                    }
                }
                let count = if self.history {
                    self.commits.len()
                } else {
                    self.repo.as_ref().map_or(0, |r| r.changes.len())
                };
                if !self.history {
                    let mut all = self.repo.as_ref().is_some_and(|r| {
                        !r.changes.is_empty() && r.changes.iter().all(|f| self.file_checked(f))
                    });
                    if ui
                        .add_enabled(
                            count > 0,
                            egui::Checkbox::new(&mut all, format!("{count} changed files")),
                        )
                        .changed()
                    {
                        let repo = self.repo.as_ref().unwrap();
                        let paths: Vec<_> = repo
                            .changes
                            .iter()
                            .filter(|f| self.file_checked(f) != all)
                            .map(|f| f.path.clone())
                            .collect();
                        self.queue_selection(paths, all, ctx);
                    }
                }
                let list_height = if self.history {
                    ui.available_height()
                } else {
                    (ui.available_height() - 190.0).max(60.0)
                };
                let mut clicked = None;
                let mut toggle = None;
                let filter = self.filter.to_lowercase();
                let filtered_indices = (!filter.is_empty()).then(|| {
                    (0..count)
                        .filter(|&i| {
                            if self.history {
                                self.commits[i].summary.to_lowercase().contains(&filter)
                                    || self.commits[i].author.to_lowercase().contains(&filter)
                                    || self.commits[i].id.starts_with(&filter)
                            } else {
                                self.repo.as_ref().unwrap().changes[i]
                                    .path
                                    .to_lowercase()
                                    .contains(&filter)
                            }
                        })
                        .collect::<Vec<_>>()
                });
                egui::ScrollArea::vertical()
                    .id_salt("files")
                    .max_height(list_height)
                    .auto_shrink([false, false])
                    .show_rows(
                        ui,
                        if self.history { 42.0 } else { 26.0 },
                        filtered_indices.as_ref().map_or(count, Vec::len),
                        |ui, range| {
                            for row in range {
                                let i = filtered_indices
                                    .as_ref()
                                    .map_or(row, |indices| indices[row]);
                                if self.history {
                                    let text = format!(
                                        "{}\n{} · {}",
                                        self.commits[i].summary,
                                        self.commits[i].author,
                                        &self.commits[i].id[..7]
                                    );
                                    if Self::list_row(ui, &text, self.selected == Some(i))
                                        .on_hover_text(&self.commits[i].summary)
                                        .clicked()
                                    {
                                        clicked = Some(i);
                                    }
                                } else {
                                    let f = &self.repo.as_ref().unwrap().changes[i];
                                    let fill = if self.selected == Some(i) {
                                        ui.visuals().selection.bg_fill
                                    } else {
                                        ui.visuals().panel_fill
                                    };
                                    egui::Frame::new()
                                        .fill(fill)
                                        .corner_radius(6)
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                let mut checked = self.file_checked(f);
                                                if ui
                                                    .add_enabled(
                                                        true,
                                                        egui::Checkbox::without_text(&mut checked),
                                                    )
                                                    .on_hover_text("Include file in commit")
                                                    .changed()
                                                {
                                                    toggle = Some((f.path.clone(), checked));
                                                }
                                                let label = egui::Label::new(&f.path)
                                                    .truncate()
                                                    .sense(egui::Sense::click());
                                                if ui
                                                    .allocate_ui_with_layout(
                                                        egui::vec2(
                                                            ui.available_width() - 24.0,
                                                            24.0,
                                                        ),
                                                        egui::Layout::left_to_right(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.set_min_width(ui.available_width());
                                                            ui.add(label)
                                                        },
                                                    )
                                                    .inner
                                                    .on_hover_text(&f.path)
                                                    .clicked()
                                                {
                                                    clicked = Some(i);
                                                }
                                                let (symbol, color) = if f.kind.contains("Added")
                                                    || f.kind.contains("Untracked")
                                                {
                                                    ("+", Color32::LIGHT_GREEN)
                                                } else if f.kind.contains("Removed")
                                                    || f.kind.contains("Deleted")
                                                {
                                                    ("−", Color32::LIGHT_RED)
                                                } else {
                                                    ("•", Color32::YELLOW)
                                                };
                                                ui.colored_label(color, symbol)
                                                    .on_hover_text(&f.kind);
                                            });
                                        });
                                }
                            }
                        },
                    );
                if let Some(i) = clicked {
                    self.select(i, ctx);
                }
                if let Some((path, checked)) = toggle {
                    self.queue_selection(vec![path], checked, ctx);
                }
                if !self.history {
                    ui.separator();
                    let summary_response = ui
                        .horizontal(|ui| {
                            let (rect, response) = ui
                                .allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                            icons::draw(ui, rect.center(), "person");
                            if response.on_hover_text("Configure commit author").clicked() {
                                self.open_git_preferences();
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.summary)
                                    .id_salt("summary")
                                    .hint_text("Summary (required)")
                                    .desired_width(f32::INFINITY),
                            )
                        })
                        .inner;
                    if self.focus_summary {
                        summary_response.request_focus();
                        self.focus_summary = false;
                    }
                    ui.add_sized(
                        [ui.available_width(), 95.0],
                        egui::TextEdit::multiline(&mut self.description)
                            .id_salt("commit-description")
                            .hint_text("Description"),
                    );
                    if (self.author.is_empty() || self.email.is_empty())
                        && ui
                            .link("Configure your name and email in Options")
                            .clicked()
                    {
                        self.open_git_preferences();
                    }
                    let staged = self
                        .repo
                        .as_ref()
                        .map_or(0, |r| r.changes.iter().filter(|f| f.staged).count());
                    let enabled = staged > 0
                        && !self.summary.trim().is_empty()
                        && !self.author.trim().is_empty()
                        && !self.email.trim().is_empty()
                        && self.pending.is_none()
                        && self.selection_queue.is_empty();
                    let branch = self.repo.as_ref().map_or("branch", |r| r.branch.as_str());
                    if ui
                        .add_enabled(
                            enabled,
                            egui::Button::new(
                                RichText::new(format!(
                                    "Commit {staged} file{} to {branch}",
                                    if staged == 1 { "" } else { "s" }
                                ))
                                .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(9, 105, 218))
                            .min_size(egui::vec2(ui.available_width(), 30.0)),
                        )
                        .clicked()
                    {
                        if self.behavior.confirm {
                            self.confirm_commit = true;
                        } else {
                            self.submit_commit(ctx);
                        }
                    }
                }
            });
    }
    fn content(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(if self.dark {
                Color32::from_rgb(15, 20, 30)
            } else {
                Color32::WHITE
            }))
            .show(ctx, |ui| {
                if self.repo.is_none() {
                    self.overview(ui);
                } else if let Some(title) = &self.comparison {
                    ui.heading(title);
                    if self.review.files.is_empty() {
                        ui.label("Both branches have identical file contents.");
                    } else {
                        self.review_files(ui);
                    }
                } else if let (Some(selected), Some(repo)) = (self.selected, self.repo.as_ref()) {
                    if self.history {
                        self.history_content(ui, selected);
                    } else {
                        let file = repo.changes[selected].clone();
                        ui.horizontal(|ui| {
                            ui.label(&file.path);
                            if ui
                                .add_enabled(
                                    self.pending.is_none(),
                                    egui::Button::new("File history"),
                                )
                                .clicked()
                            {
                                self.open_graph_for(ui.ctx(), Some(file.path.clone()));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.colored_label(
                                        if file.kind.contains("Added") {
                                            Color32::LIGHT_GREEN
                                        } else {
                                            Color32::YELLOW
                                        },
                                        if file.kind.contains("Added") {
                                            "+"
                                        } else {
                                            "•"
                                        },
                                    );
                                },
                            );
                        });
                        ui.separator();
                        self.review.show(ui);
                    }
                } else {
                    self.overview(ui);
                }
            });
    }
    fn status_bar(&mut self, ctx: &egui::Context) {
        if self
            .completion
            .as_ref()
            .is_some_and(|(_, end)| Instant::now() >= *end)
        {
            self.completion = None;
        }
        // Keep the form anchored while background work starts and finishes.
        egui::TopBottomPanel::bottom("status")
            .exact_height(24.0)
            .show(ctx, |ui| {
                let message = if self.error || self.pending.is_some() {
                    self.notice.as_str()
                } else if let Some((message, _)) = &self.completion {
                    message
                } else {
                    "Ready"
                };
                let text = if self.error {
                    RichText::new(message).color(ui.visuals().error_fg_color)
                } else {
                    RichText::new(message)
                };
                ui.add(egui::Label::new(text).truncate())
                    .on_hover_text(message);
            });
    }
    fn submit_commit(&mut self, ctx: &egui::Context) {
        let root = self.repo.as_ref().unwrap().root.clone();
        let summary = self.summary.clone();
        let description = self.description.clone();
        let message = format!("{summary}\n\n{description}");
        let name = self.author.clone();
        let email = self.email.clone();
        self.run(ctx.clone(), move || {
            repository::commit_staged(&root, &message, &name, &email)
                .map(|_| Reply::Committed(summary, description))
        });
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        self.worktree_dialog(ctx);
        self.actions_dialog(ctx);
        self.compare_dialog(ctx);
        self.command_palette(ctx);
        self.options_dialog(ctx);
        self.navigation_dialogs(ctx);
        self.repository_dialog(ctx);
        if self.branch_dialog {
            let modal = egui::Modal::new("create-branch".into()).show(ctx, |ui| {
                ui.heading("Create branch");
                ui.label("Branch name");
                ui.text_edit_singleline(&mut self.branch_name);
                ui.small("Creates a branch at the current commit and switches to it.");
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.repo.is_some()
                                && self.pending.is_none()
                                && !self.branch_name.trim().is_empty(),
                            egui::Button::new("Create"),
                        )
                        .clicked()
                    {
                        let root = self.repo.as_ref().unwrap().root.clone();
                        let name = self.branch_name.clone();
                        self.run(ctx.clone(), move || {
                            if !repository::inspect(&root)?.changes.is_empty() {
                                return Err(
                                    "Commit your changes before creating and switching branches."
                                        .into(),
                                );
                            }
                            repository::create_and_switch_branch(&root, &name)?;
                            Ok(Reply::Changed("Branch created".into()))
                        });
                        self.branch_dialog = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.branch_dialog = false;
                    }
                });
            });
            if modal.should_close() {
                self.branch_dialog = false;
            }
        }
        if self.confirm_commit {
            let modal = egui::Modal::new("confirm-commit".into()).show(ctx, |ui| {
                ui.heading("Confirm commit");
                ui.label("This saves every currently staged file to local history.");
                ui.label("It does not upload anything or include unstaged edits.");
                ui.strong(&self.summary);
                ui.horizontal(|ui| {
                    if ui.button("Commit staged changes").clicked() {
                        self.submit_commit(ctx);
                        self.confirm_commit = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm_commit = false;
                    }
                });
            });
            if modal.should_close() {
                self.confirm_commit = false;
            }
        }
        if self.about {
            egui::Window::new("About Branchlight").open(&mut self.about).show(ctx, |ui| {
                ui.heading("Branchlight 0.1 · Preview");
                ui.label("A native Rust workspace inspired by a familiar Git desktop workflow.");
                ui.label("Windows x64 portable: extract the ZIP and open Branchlight.exe.");
                ui.label("CMD: branchlight-cli.exe status \"C:\\My Project\"");
                ui.label("CLI commands: init, status, log. Use --help for examples.");
                ui.label("Ctrl+N: New repository · Ctrl+O: Add local repository · F5: Refresh");
                ui.label("Ctrl+1: Changes · Ctrl+2: History · Ctrl+F: Filter · Ctrl+G: Summary");
                ui.label("Ctrl+Shift+F: Explorer · Ctrl+`: Command Prompt · Ctrl+,: Options");
                ui.label("Available: HTTPS clone/fetch, open/init, history, stage, commit and clean branch switching.");
                ui.label("Git actions: authenticated sync, merge, rebase, stashes and conflict resolution with Git for Windows.");
                ui.label("Staging supports text attributes and line-ending conversion; external filters and LFS are not available.");
                ui.label("512 MB compatibility has not been verified on a target machine.");
                ui.label("Uses egui/eframe and gitoxide; no GitHub logos or branding are bundled.");
            });
        }
    }
}
impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(event) = self.edit_event.take() {
            if let Some(id) = self.edit_focus {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            ctx.input_mut(|i| i.events.push(event));
        }
        self.shortcuts(ctx);
        self.poll(ctx);
        if self.history
            && self.comparison.is_none()
            && self.selected.is_none()
            && self.pending.is_none()
            && !self.commits.is_empty()
        {
            self.select(0, ctx);
        }
        if self.capture.is_some()
            && self.selected.is_none()
            && self.pending.is_none()
            && !self.history
            && !self.graph.active
            && self.repo.as_ref().is_some_and(|r| !r.changes.is_empty())
        {
            self.select(0, ctx);
        }
        if let Some(path) = &self.capture {
            let screenshot = ctx.input(|i| {
                i.raw.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = screenshot {
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                match image::save_buffer(
                    path,
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(error) => {
                        self.notice = error.to_string();
                        self.error = true;
                    }
                }
            }
            if !self.capture_requested
                && self.pending.is_none()
                && self
                    .smoke_deadline
                    .is_some_and(|d| Instant::now() + Duration::from_secs(16) >= d)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                self.capture_requested = true;
            }
        }
        if let Some(deadline) = self.smoke_deadline {
            ctx.request_repaint_after(Duration::from_millis(250));
            if Instant::now() >= deadline {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if !self.dialog_active()
            && ctx.input(|i| i.key_pressed(egui::Key::F5))
            && self.repo.is_some()
        {
            self.load(ctx.clone());
        }
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            if self.pending.is_none() && !self.dialog_active() {
                self.path = path.to_string_lossy().into_owned();
                self.load(ctx.clone());
            }
        }
        self.top(ctx);
        if self.actions.open && self.actions.different_root(self.repo.as_ref()) {
            self.actions = Default::default();
        }
        self.status_bar(ctx);
        if self.graph.active && !self.repository_list {
            self.graph_panel(ctx);
            self.dialogs(ctx);
            return;
        }
        if self.repo.is_some() || self.repository_list {
            self.sidebar(ctx);
        }
        if ctx.input(|i| i.pointer.primary_released()) {
            let width = self.sidebar_width(ctx);
            if (width - self.saved_sidebar_width.unwrap_or(250.0)).abs() >= 1.0 {
                self.saved_sidebar_width = Some(width);
                self.save_options();
            }
        }
        self.content(ctx);
        self.dialogs(ctx);
    }
}
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .iter()
        .position(|a| a == "--repo")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let capture = args
        .iter()
        .position(|a| a == "--capture")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let smoke = args.iter().any(|a| a == "--smoke-test") || capture.is_some();
    let width = args
        .iter()
        .position(|a| a == "--width")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 800.0 && *v <= 1920.0)
        .unwrap_or(1080.0);
    eframe::run_native(
        "Branchlight",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([width, 720.0])
                .with_min_inner_size([800.0, 600.0]),
            renderer: eframe::Renderer::Glow,
            multisampling: 0,
            ..Default::default()
        },
        Box::new(move |cc| {
            let settings_file = args
                .iter()
                .position(|a| a == "--settings")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from)
                .or_else(|| capture.as_ref().map(|p| p.with_extension("settings.txt")));
            let mut app = Desktop::new(cc, path, smoke, settings_file);
            app.capture = capture;
            app.show_actions_on_load = args.iter().any(|a| a == "--show-actions");
            app.graph.active = args.iter().any(|a| a == "--show-graph");
            app.repository_list = args.iter().any(|a| a == "--show-repositories");
            app.branches = args.iter().any(|a| a == "--show-branches");
            app.history = args.iter().any(|a| a == "--show-history");
            app.options = args.iter().any(|a| a == "--show-options");
            app.open_dialog = args
                .iter()
                .any(|a| a == "--show-add" || a == "--show-create");
            app.create = args.iter().any(|a| a == "--show-create");
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graph_and_option_buttons_start_at_a_shared_left_edge() {
        let ctx = egui::Context::default();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for title in ["A", "Longer commit summary"] {
                    left_cell(
                        ui,
                        [320.0, 24.0],
                        egui::Button::new(title).min_size(egui::vec2(320.0, 24.0)),
                    );
                }
            });
        });
        let xs: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if ["A", "Longer commit summary"].contains(&t.galley.text()) =>
                {
                    Some(t.pos.x)
                }
                _ => None,
            })
            .collect();
        assert_eq!(xs.len(), 2);
        assert!((xs[0] - xs[1]).abs() < 1.0 && xs[0] < 24.0);
    }

    fn inject_reply(app: &mut Desktop, ctx: &egui::Context, result: Result<Reply, String>) {
        let (tx, rx) = mpsc::channel();
        tx.send(result).unwrap();
        app.pending = Some(rx);
        app.poll(ctx);
    }
    #[test]
    fn commit_drafts_follow_the_repository_and_successful_submission() {
        let base = std::env::temp_dir().join(format!("branchlight-drafts-{}", std::process::id()));
        let ctx = egui::Context::default();
        let repo = |name: &str| Snapshot {
            root: base.join(name),
            branch: "main".into(),
            changes: vec![],
            branches: vec![],
            truncated: false,
        };
        let mut app = Desktop {
            settings_file: Some(base.join("settings")),
            repo: Some(repo("first")),
            summary: "my draft".into(),
            description: "body".into(),
            ..Default::default()
        };
        inject_reply(&mut app, &ctx, Ok(Reply::Loaded(repo("second"), vec![])));
        assert!(app.summary.is_empty() && app.description.is_empty());
        inject_reply(&mut app, &ctx, Ok(Reply::Loaded(repo("first"), vec![])));
        assert_eq!((&*app.summary, &*app.description), ("my draft", "body"));
        app.path = "disappeared".into();
        inject_reply(&mut app, &ctx, Err("Cannot open repository".into()));
        assert_eq!(PathBuf::from(&app.path), repo("first").root);
        assert_eq!(app.summary, "my draft");
        inject_reply(
            &mut app,
            &ctx,
            Ok(Reply::Committed("my draft".into(), "body".into())),
        );
        assert!(app.summary.is_empty() && app.description.is_empty());
        let _ = std::fs::remove_dir_all(base);
    }
    #[test]
    fn options_blocks_global_commands_until_closed() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            options: true,
            ..Default::default()
        };
        for key in [egui::Key::K, egui::Key::N, egui::Key::O] {
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::CTRL,
                    }],
                    ..Default::default()
                },
                |ctx| app.shortcuts(ctx),
            );
            assert!(app.options && app.palette.is_none() && !app.open_dialog);
        }
    }
    #[test]
    fn main_views_and_dialogs_render_at_both_window_sizes() {
        for width in [800.0, 1080.0] {
            let ctx = egui::Context::default();
            for state in 0..8 {
                let mut app = Desktop {
                    show_filter: true,
                    ..Default::default()
                };
                if state > 0 {
                    app.repo = Some(Snapshot {
                        root: PathBuf::from("example"),
                        branch: "main".into(),
                        branches: vec!["main".into()],
                        changes: vec![],
                        truncated: false,
                    });
                }
                app.history = state == 2;
                app.open_dialog = state == 3;
                app.branch_dialog = state == 4;
                app.options = state == 5;
                app.branches = state == 6;
                app.about = state == 7;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 600.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        app.top(ctx);
                        app.sidebar(ctx);
                        app.content(ctx);
                        app.dialogs(ctx);
                    },
                );
                assert!(!output.shapes.is_empty());
            }
        }
    }
    #[test]
    fn failed_background_work_preserves_repository_and_shows_error() {
        let ctx = egui::Context::default();
        let (tx, rx) = mpsc::channel();
        let mut app = Desktop {
            repo: Some(Snapshot {
                root: PathBuf::from("kept"),
                branch: "main".into(),
                branches: vec![],
                changes: vec![],
                truncated: false,
            }),
            pending: Some(rx),
            ..Default::default()
        };
        tx.send(Err("Cannot open repository".into())).unwrap();
        app.poll(&ctx);
        assert!(app.error);
        assert_eq!(app.repo.unwrap().root, PathBuf::from("kept"));
        assert!(app.pending.is_none());
    }
}
