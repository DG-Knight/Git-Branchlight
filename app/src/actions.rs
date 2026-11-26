use super::*;
use branchlight::git_actions::{self, Action, State};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Tab {
    #[default]
    Sync,
    Branch,
    Stash,
    Resolve,
}

#[derive(Default)]
pub(super) struct Workspace {
    pub open: bool,
    tab: Tab,
    state: Option<State>,
    target: String,
    note: String,
    remote_url: String,
    selected_stash: String,
    path: String,
    report: String,
    failed: bool,
    root: PathBuf,
    preview: String,
    draft: Option<(String, String, String)>,
    pending_abort: bool,
    branch_mode: usize,
}
pub(super) struct ResultView {
    root: PathBuf,
    state: Result<State, String>,
    message: Result<String, String>,
    changed: bool,
}
impl ResultView {
    pub(super) fn completion_message(&self) -> Option<String> {
        if self.changed && self.state.is_ok() {
            self.message.as_ref().ok().cloned()
        } else {
            None
        }
    }
}
impl Workspace {
    pub(super) fn different_root(&self, repo: Option<&Snapshot>) -> bool {
        repo.is_none_or(|r| r.root != self.root)
    }
    pub(super) fn edit_text(&mut self, path: String, text: String) {
        self.draft = Some((path, text.clone(), text));
    }
    pub(super) fn show_error(&mut self, error: &str) {
        self.report = error.into();
        self.failed = true;
    }
    pub(super) fn set_preview(&mut self, preview: String) {
        self.preview = preview;
    }
}
impl Desktop {
    pub(super) fn sync_now(&mut self, ctx: &egui::Context, push: bool) {
        if self.pending.is_some() {
            return;
        }
        let Some(repo) = &self.repo else {
            return;
        };
        self.actions = Workspace {
            open: true,
            root: repo.root.clone(),
            state: Some(State {
                branch: repo.branch.clone(),
                ..Default::default()
            }),
            ..Default::default()
        };
        self.action_job(
            ctx,
            Some(if push {
                (Action::Push, "Branch pushed.")
            } else {
                (Action::Pull, "Local branch updated.")
            }),
        );
    }
    pub(super) fn open_actions(&mut self, ctx: &egui::Context, tab: Tab) {
        if self.pending.is_some() {
            return;
        }
        let Some(repo) = self.repo.as_ref() else {
            return;
        };
        self.actions = Workspace {
            open: true,
            tab,
            root: repo.root.clone(),
            ..Default::default()
        };
        self.branches = false;
        self.action_job(ctx, None);
    }
    pub(super) fn open_branch_action(&mut self, ctx: &egui::Context, mode: usize) {
        self.open_actions(ctx, Tab::Branch);
        self.actions.branch_mode = mode;
    }
    pub(super) fn action_job(
        &mut self,
        ctx: &egui::Context,
        action: Option<(Action, &'static str)>,
    ) {
        let root = self.actions.root.clone();
        let expected = self
            .actions
            .state
            .as_ref()
            .map(|s| s.branch.clone())
            .unwrap_or_default();
        self.run(ctx.clone(), move || {
            let changed = action.is_some();
            let message = action.map_or_else(
                || Ok(String::new()),
                |(a, label)| git_actions::perform(&root, &expected, a).map(|_| label.to_string()),
            );
            let state = State::read(&root);
            Ok(Reply::Actions(ResultView {
                root,
                state,
                message,
                changed,
            }))
        });
    }
    pub(super) fn actions_result(&mut self, ctx: &egui::Context, r: ResultView) {
        if self.repo.as_ref().is_none_or(|repo| repo.root != r.root) {
            return;
        }
        self.actions.preview.clear();
        self.actions.pending_abort = false;
        if r.message.is_ok() && r.changed {
            self.actions.draft = None;
        }
        self.actions.state = None;
        self.actions.failed = r.message.is_err() || r.state.is_err();
        match r.state {
            Ok(state) => {
                if !state.conflicts.is_empty() || state.sequence.is_some() {
                    self.actions.tab = Tab::Resolve;
                }
                if !state.conflicts.contains(&self.actions.path) {
                    self.actions.path = state.conflicts.first().cloned().unwrap_or_default();
                }
                if !state.branches.contains(&self.actions.target) {
                    self.actions.target = String::new();
                }
                if !state
                    .stashes
                    .iter()
                    .any(|(sha, _)| sha == &self.actions.selected_stash)
                {
                    self.actions.selected_stash = state
                        .stashes
                        .first()
                        .map(|v| v.0.clone())
                        .unwrap_or_default();
                }
                self.actions.state = Some(state);
                self.actions.report = r.message.unwrap_or_else(|e| e);
            }
            Err(error) => self.actions.report = error,
        }
        if r.changed {
            self.load(ctx.clone());
        }
    }
    pub(super) fn actions_dialog(&mut self, ctx: &egui::Context) {
        if !self.actions.open {
            return;
        }
        let ready = self.pending.is_none();
        let mut action = None;
        let mut refresh = false;
        let mut close = false;
        let mut inspect = false;
        let mut edit = false;
        let w = &mut self.actions;
        let frame = egui::Frame::window(&ctx.style())
            .inner_margin(20)
            .corner_radius(10);
        let modal = egui::Modal::new("git-actions".into()).frame(frame).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 9.0);
            ui.spacing_mut().button_padding = egui::vec2(10.0, 6.0);
            ui.set_width((ctx.screen_rect().width() - 92.0).clamp(360.0, 680.0));
            ui.add_space(5.0);
            ui.heading("Repository actions");
            ui.weak(w.root.display().to_string());
            ui.add_space(8.0);
            ui.add_enabled_ui(w.draft.is_none(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (tab, label) in [(Tab::Sync, "Sync"), (Tab::Branch, "Branches"), (Tab::Stash, "Stashes"), (Tab::Resolve, "Conflicts")] {
                        if ui.selectable_label(w.tab == tab, RichText::new(label).size(15.0)).clicked() {
                            w.tab = tab;
                            w.pending_abort = false;
                        }
                    }
                })
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height((ctx.screen_rect().height() - 240.0).max(180.0)).show(ui, |ui| {
                ui.add_enabled_ui(ready, |ui| {
                    if let Some((path, original, content)) = &mut w.draft {
                        ui.strong(path.as_str());
                        ui.add(egui::TextEdit::multiline(content).code_editor().desired_rows(10).desired_width(f32::INFINITY));
                        ui.horizontal(|ui| {
                            if ui.button("Save and stage resolution").clicked() {
                                action = Some((Action::SaveResolution(path.clone(), original.clone(), content.clone()), "Edited resolution saved and staged."));
                            }
                            if ui.button("Cancel edit").clicked() {
                                edit = true;
                            }
                        });
                        return;
                    }
                    if let Some(s) = &w.state {
                        let branch = if s.branch.is_empty() { "Detached HEAD" } else { &s.branch };
                        match w.tab {
                            Tab::Sync => {
                                ui.heading(branch);
                                if s.upstream.is_empty() {
                                    ui.label("First push publishes this branch to origin.");
                                } else {
                                    ui.label(format!("Tracking {}", s.upstream));
                                }
                                ui.add_space(8.0);
                                if let Some((ahead, behind)) = s.ahead {
                                    ui.strong(format!("{ahead} to push   ·   {behind} to pull"));
                                    ui.add_space(5.0);
                                }
                                if s.remotes.is_empty() {
                                    ui.label("Connect this branch to a remote repository.");
                                    ui.add(egui::TextEdit::singleline(&mut w.remote_url).hint_text("https://github.com/owner/repository.git").desired_width(360.0));
                                    if ui.add_enabled(!w.remote_url.trim().is_empty(), egui::Button::new("Add origin")).clicked() {
                                        action = Some((Action::AddOrigin(w.remote_url.trim().into()), "Origin added."));
                                    }
                                } else {
                                    ui.weak(format!("Remotes   {}", s.remotes.join(", ")));
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui.add_enabled(!s.remotes.is_empty(), egui::Button::new("Fetch changes")).clicked() {
                                        action = Some((Action::Fetch, "Remote references updated."));
                                    }
                                    if ui.add_enabled(!s.upstream.is_empty(), egui::Button::new("Pull · fast-forward")).clicked() {
                                        action = Some((Action::Pull, "Local branch updated."));
                                    }
                                    if ui
                                        .add_enabled(!s.branch.is_empty() && (!s.upstream.is_empty() || s.remotes.iter().any(|r| r == "origin")), egui::Button::new("Push branch"))
                                        .clicked()
                                    {
                                        action = Some((Action::Push, "Branch pushed."));
                                    }
                                });
                            }
                            Tab::Branch => {
                                ui.heading(format!("Current branch · {branch}"));
                                ui.horizontal_wrapped(|ui| {
                                    for (id, title) in ["Merge", "Squash merge", "Rebase"].iter().enumerate() {
                                        ui.selectable_value(&mut w.branch_mode, id, *title);
                                    }
                                });
                                ui.label(match w.branch_mode {
                                    0 => "Merge the selected branch into the current branch.",
                                    1 => "Stage the combined changes for a single commit.",
                                    _ => "Replay the current branch's commits onto the selected branch.",
                                });
                                egui::ComboBox::from_id_salt("action-target")
                                    .width(320.0)
                                    .selected_text(if w.target.is_empty() { "Select branch" } else { &w.target })
                                    .show_ui(ui, |ui| {
                                        for r in &s.branches {
                                            ui.selectable_value(&mut w.target, r.clone(), r.trim_start_matches("refs/"));
                                        }
                                    });
                                if ui
                                    .add_enabled(
                                        !w.target.is_empty() && !s.branch.is_empty() && s.sequence.is_none() && s.conflicts.is_empty(),
                                        egui::Button::new(["Merge branches", "Stage squash merge", "Rebase current branch"][w.branch_mode]),
                                    )
                                    .clicked()
                                {
                                    action = Some(match w.branch_mode {
                                        0 => (Action::Merge(w.target.clone()), "Merge completed."),
                                        1 => (Action::Squash(w.target.clone()), "Squashed changes staged. Commit them in Changes."),
                                        _ => (Action::Rebase(w.target.clone()), "Rebase completed."),
                                    });
                                }
                            }
                            Tab::Stash => {
                                ui.heading("Save working changes");
                                ui.label("Include tracked changes and untracked files.");
                                ui.add(egui::TextEdit::singleline(&mut w.note).hint_text("Stash message (optional)").desired_width(360.0));
                                if ui.button("Save stash").clicked() {
                                    action = Some((Action::Stash(w.note.clone()), "Stash operation completed."));
                                }
                                ui.separator();
                                ui.strong("Saved stashes");
                                if s.stashes.is_empty() {
                                    ui.weak("No saved stashes.");
                                }
                                for (sha, label) in &s.stashes {
                                    ui.selectable_value(&mut w.selected_stash, sha.clone(), label);
                                }
                                if ui.add_enabled(!w.selected_stash.is_empty(), egui::Button::new("Apply selected stash · keep saved copy")).clicked() {
                                    action = Some((Action::Apply(w.selected_stash.clone()), "Stash applied."));
                                }
                            }
                            Tab::Resolve => {
                                ui.heading(format!("{} unresolved files", s.conflicts.len()));
                                if let Some(kind) = s.sequence {
                                    ui.label(format!("In progress · {kind}"));
                                }
                                if !s.conflicts.is_empty() {
                                    egui::ComboBox::from_id_salt("conflict-path").width(360.0).selected_text(&w.path).show_ui(ui, |ui| {
                                        for p in &s.conflicts {
                                            if ui.selectable_value(&mut w.path, p.clone(), p).changed() {
                                                w.preview.clear();
                                            }
                                        }
                                    });
                                    ui.label(if s.sequence == Some("rebase") {
                                        "Stage 2 is the rebased base. Stage 3 is the commit being replayed."
                                    } else {
                                        "Stage 2 is the current version. Stage 3 is the incoming version."
                                    });
                                    ui.weak("Choosing a side replaces the working file and stages it. A deleted side removes the file.");
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button("View conflict diff").clicked() {
                                            inspect = true;
                                        }
                                        if ui.button("Edit here").clicked() {
                                            edit = true;
                                        }
                                        if ui.button("Open in editor").clicked() {
                                            if let Err(e) = platform::open("editor", &w.root.join(&w.path), &self.editor) {
                                                w.report = e;
                                                w.failed = true;
                                            }
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        for (label, side) in [
                                            (if s.sequence == Some("rebase") { "Use rebased base" } else { "Keep current version" }, Some("--ours")),
                                            (if s.sequence == Some("rebase") { "Use replayed commit" } else { "Use incoming version" }, Some("--theirs")),
                                            ("Stage edited file", None),
                                        ] {
                                            if ui.button(label).clicked() {
                                                action = Some((Action::Resolve(w.path.clone(), side), "Resolution staged."));
                                            }
                                        }
                                    });
                                    if !w.preview.is_empty() {
                                        ui.monospace(&w.preview);
                                    }
                                } else if s.sequence.is_none() {
                                    ui.label("No conflicts to resolve.");
                                }
                                if s.sequence.is_some() {
                                    ui.separator();
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.add_enabled(s.conflicts.is_empty(), egui::Button::new("Continue operation")).clicked() {
                                            action = Some((Action::Continue, "Operation continued."));
                                        }
                                        if w.pending_abort {
                                            if ui.button("Confirm abort").clicked() {
                                                action = Some((Action::Abort, "Operation aborted."));
                                            }
                                            if ui.button("Cancel").clicked() {
                                                w.pending_abort = false;
                                            }
                                        } else if ui.button("Abort operation…").clicked() {
                                            w.pending_abort = true;
                                        }
                                    });
                                }
                            }
                        }
                    }
                });
            });
            if !w.report.is_empty() {
                ui.separator();
                let color = if w.failed { ui.visuals().error_fg_color } else { ui.visuals().text_color() };
                ui.colored_label(color, &w.report);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if !ready {
                    ui.spinner();
                    ui.label("Working…");
                }
                if ui.add_enabled(ready, egui::Button::new("Refresh")).clicked() {
                    refresh = true;
                }
                if ui.add_enabled(ready && w.draft.is_none(), egui::Button::new("Close")).clicked() {
                    close = true;
                }
            });
        });
        if ready && w.draft.is_none() && (close || modal.should_close()) {
            w.open = false;
        }
        if edit {
            if w.draft.is_some() {
                w.draft = None;
            } else {
                let root = w.root.clone();
                let path = w.path.clone();
                self.run(ctx.clone(), move || {
                    let text = git_actions::read_conflict(&root, &path)?;
                    Ok(Reply::ConflictText(path, text))
                });
            }
        } else if inspect {
            let root = w.root.clone();
            let path = w.path.clone();
            self.run(ctx.clone(), move || {
                Ok(Reply::ConflictDiff(
                    git_actions::git(
                        &root,
                        &[
                            "--literal-pathspecs",
                            "diff",
                            "--no-ext-diff",
                            "--no-textconv",
                            "--cc",
                            "--",
                            &path,
                        ],
                    )
                    .map(|s| s.chars().take(32000).collect())?,
                ))
            });
        } else if refresh || action.is_some() {
            self.action_job(ctx, action);
        }
    }
}
