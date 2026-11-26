use super::*;

#[derive(Default)]
pub(super) struct Palette {
    text: String,
    index: usize,
    focus: bool,
}

#[derive(Clone, Copy)]
enum Action {
    Changes,
    History,
    Graph,
    Repositories,
    Branches,
    Add,
    New,
    Clone,
    Refresh,
    Compare,
    GitActions,
    NewBranch,
    Options,
}

impl Action {
    const ALL: [Self; 13] = [
        Self::Changes,
        Self::History,
        Self::Graph,
        Self::Repositories,
        Self::Branches,
        Self::Add,
        Self::New,
        Self::Clone,
        Self::Refresh,
        Self::Compare,
        Self::NewBranch,
        Self::GitActions,
        Self::Options,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Changes => "Changes",
            Self::History => "Commit history",
            Self::Graph => "Commit graph",
            Self::GitActions => "Git actions: sync, branches, stashes and conflicts",
            Self::Repositories => "Switch repository",
            Self::Branches => "Switch branch",
            Self::Add => "Add local repository",
            Self::New => "Create repository",
            Self::Clone => "Clone repository",
            Self::Refresh => "Refresh repository",
            Self::Compare => "Compare to branch",
            Self::NewBranch => "Create branch",
            Self::Options => "Options",
        }
    }
    fn requires_repo(self) -> bool {
        matches!(
            self,
            Self::Changes
                | Self::History
                | Self::GitActions
                | Self::Graph
                | Self::Branches
                | Self::Refresh
                | Self::Compare
                | Self::NewBranch
        )
    }
    fn run(self, app: &mut Desktop, ctx: &egui::Context) {
        match self {
            Self::Changes | Self::History => {
                app.repository_list = false;
                app.branches = false;
                app.set_history(matches!(self, Self::History));
            }
            Self::Graph => app.open_graph(ctx),
            Self::GitActions => app.open_actions(ctx, actions::Tab::Sync),
            Self::Repositories => {
                app.repository_list = true;
                app.branches = false;
            }
            Self::Branches => {
                app.branches = true;
                app.repository_list = false;
            }
            Self::Add | Self::New => {
                app.create = matches!(self, Self::New);
                app.open_dialog = true;
            }
            Self::Clone => app.clone_dialog = true,
            Self::Options => app.options = true,
            Self::Refresh => app.load(ctx.clone()),
            Self::Compare => app.compare_picker = true,
            Self::NewBranch => app.branch_dialog = true,
        }
    }
}

impl Desktop {
    pub(super) fn open_palette(&mut self) {
        self.palette = Some(Palette {
            focus: true,
            ..Default::default()
        });
    }
    pub(super) fn command_palette(&mut self, ctx: &egui::Context) {
        let Some(palette) = &mut self.palette else {
            return;
        };
        let mut chosen = None;
        let key = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        let down = key(egui::Key::ArrowDown);
        let up = key(egui::Key::ArrowUp);
        let enter = key(egui::Key::Enter);
        let escape = key(egui::Key::Escape);
        let modal = egui::Modal::new(egui::Id::new("commands")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading("Command palette");
            let field = ui.add(
                egui::TextEdit::singleline(&mut palette.text)
                    .desired_width(f32::INFINITY)
                    .hint_text("Search commands"),
            );
            if palette.focus {
                field.request_focus();
                palette.focus = false;
            }
            if field.changed() {
                palette.index = 0;
            }
            let q = palette.text.to_lowercase();
            let actions: Vec<_> = Action::ALL
                .into_iter()
                .filter(|a| {
                    (!a.requires_repo() || self.repo.is_some())
                        && (self.pending.is_none() || matches!(a, Action::Options))
                        && q.split_whitespace()
                            .all(|word| a.label().to_ascii_lowercase().contains(word))
                })
                .collect();
            ui.separator();
            if actions.is_empty() {
                ui.weak("No matching commands");
                return;
            }
            palette.index = palette
                .index
                .saturating_add(usize::from(down))
                .saturating_sub(usize::from(up))
                .min(actions.len() - 1);
            for (i, a) in actions.iter().enumerate() {
                if ui.selectable_label(i == palette.index, a.label()).clicked()
                    || (enter && i == palette.index)
                {
                    chosen = Some(*a);
                }
            }
        });
        if escape || modal.backdrop_response.clicked() || chosen.is_some() {
            self.palette = None;
        }
        if let Some(action) = chosen {
            action.run(self, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, app: &mut Desktop, events: Vec<egui::Event>) {
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                app.shortcuts(ctx);
                app.command_palette(ctx);
            },
        );
    }

    fn key(key: egui::Key, ctrl: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl,
                command: ctrl,
                ..Default::default()
            },
        }
    }

    #[test]
    fn palette_filters_executes_and_cancels_from_keyboard() {
        let ctx = egui::Context::default();
        let mut app = Desktop::default();
        frame(&ctx, &mut app, vec![key(egui::Key::K, true)]);
        assert!(app.palette.is_some());
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![egui::Event::Text("clone".into())]);
        assert_eq!(app.palette.as_ref().unwrap().text, "clone");
        frame(&ctx, &mut app, vec![key(egui::Key::Enter, false)]);
        assert!(app.palette.is_none() && app.clone_dialog);
        app.clone_dialog = false;
        app.open_palette();
        frame(&ctx, &mut app, vec![key(egui::Key::Escape, false)]);
        assert!(app.palette.is_none() && !app.clone_dialog);
    }
}
