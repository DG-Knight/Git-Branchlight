//! ตัวเลือกแบบร่าง: Save จึงนำไปใช้ ส่วน Cancel และ Escape ไม่เปลี่ยนค่าจริง
use super::*;
const TABS: [&str; 8] = [
    "Accounts",
    "Integrations",
    "Git",
    "Appearance",
    "Notifications",
    "Prompts",
    "Advanced",
    "Accessibility",
];
#[derive(Clone, Copy)]
pub(super) struct Behavior {
    pub notifications: bool,
    pub taskbar: bool,
    pub powershell: bool,
    pub confirm: bool,
    pub reopen: bool,
    pub reduce_motion: bool,
}
impl Default for Behavior {
    fn default() -> Self {
        Self {
            notifications: true,
            taskbar: false,
            powershell: false,
            confirm: true,
            reopen: true,
            reduce_motion: false,
        }
    }
}
impl Behavior {
    pub fn apply_motion(self, ctx: &egui::Context) {
        ctx.style_mut(|s| s.animation_time = if self.reduce_motion { 0.0 } else { 0.16 });
    }
}
#[derive(Clone)]
struct Draft {
    author: String,
    email: String,
    editor: String,
    dark: bool,
    behavior: Behavior,
}
#[derive(Default)]
pub(super) struct Preferences {
    draft: Option<Draft>,
    tab: usize,
    open_git: bool,
}
impl Desktop {
    pub(super) fn open_git_preferences(&mut self) {
        self.options = true;
        self.preferences.open_git = true;
    }
    pub(super) fn options_dialog(&mut self, ctx: &egui::Context) {
        if !self.options {
            self.preferences.draft = None;
            return;
        }
        if self.preferences.draft.is_none() {
            self.preferences.draft = Some(Draft {
                author: self.author.clone(),
                email: self.email.clone(),
                editor: self.editor.clone(),
                dark: self.dark,
                behavior: self.behavior,
            });
            self.preferences.tab = if std::mem::take(&mut self.preferences.open_git) {
                TABS.iter().position(|tab| *tab == "Git").unwrap()
            } else {
                0
            };
            if !self.accounts.is_busy() {
                self.accounts.refresh(ctx);
            }
        }
        let mut open = true;
        let mut save = false;
        let mut cancel = false;

        egui::Modal::new(egui::Id::new("options-modal")).frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).corner_radius(5).inner_margin(20)).show(ctx,|ui| {
            ui.set_width(558.0);
            ui.style_mut().wrap_mode=Some(egui::TextWrapMode::Wrap);
            ui.horizontal(|ui| { ui.strong("Options");ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {if ui.button("×").on_hover_text("Close").clicked() {open=false;}}); });
            ui.separator();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(170.0,(ctx.screen_rect().height()-180.0).clamp(350.0,475.0)),egui::Layout::top_down(egui::Align::Min),|ui| {
                    for (i,label) in TABS.iter().enumerate() {
                        if icons::settings_tab(ui,label,self.preferences.tab==i).clicked() {self.preferences.tab=i;}
                    }
                });
                let (divider,_) = ui.allocate_exact_size(egui::vec2(1.0,(ctx.screen_rect().height()-180.0).clamp(350.0,475.0)),egui::Sense::hover());
                ui.painter().line_segment([divider.left_top(),divider.left_bottom()],egui::Stroke::new(1.0,Color32::from_rgb(20,23,26)));
                ui.vertical(|ui| {
                    ui.set_width(365.0); ui.add_space(14.0);
                    let draft=self.preferences.draft.as_mut().unwrap();
                    match TABS[self.preferences.tab] {
                        "Accounts"=>{egui::ScrollArea::vertical().id_salt("account-list").max_height((ctx.screen_rect().height()-180.0).clamp(350.0,475.0)-20.0).show(ui,|ui|self.accounts.show(ui));}
                        "Integrations"=> {
                            ui.strong("External editor");
                            egui::ComboBox::from_id_salt("external-editor").width(355.0).selected_text(if draft.editor.contains("Code.exe") {"Visual Studio Code"} else {"Custom editor"}).show_ui(ui,|ui| {
                                let code=platform::find_editor();
                                if ui.add_enabled(!code.is_empty(),egui::Button::new("Visual Studio Code")).clicked() {draft.editor=code;ui.close_menu();}
                                ui.label("Custom editor: enter its .exe path below");
                            });
                            ui.add(egui::TextEdit::singleline(&mut draft.editor).hint_text("Path to editor.exe").desired_width(f32::INFINITY));
                            ui.add_space(8.0); ui.strong("Shell");
                            ui.radio_value(&mut draft.behavior.powershell,false,"Command Prompt");
                            ui.radio_value(&mut draft.behavior.powershell,true,"Windows PowerShell");

                        }
                        "Git"=> { ui.strong("Git");ui.label("Name");ui.text_edit_singleline(&mut draft.author);ui.label("Email");ui.text_edit_singleline(&mut draft.email);ui.weak("Used for commits created in Branchlight."); }
                        "Appearance"=> {ui.strong("Appearance");ui.label("Theme");ui.radio_value(&mut draft.dark,false,"Light");ui.radio_value(&mut draft.dark,true,"Dark");}
                        "Accessibility"=> {ui.strong("Accessibility");ui.checkbox(&mut draft.behavior.reduce_motion,"Reduce interface animations");ui.label("Applies to hover and selection transitions.");}
                        "Advanced"=> {ui.strong("Startup");ui.checkbox(&mut draft.behavior.reopen,"Reopen the last repository at startup");ui.label("Turn this off to start on the repository chooser.");}
                        "Prompts"=> {ui.strong("Commit confirmation");ui.checkbox(&mut draft.behavior.confirm,"Ask before committing staged files");ui.label("When turned off, the Commit button immediately records the staged files.");}
                        "Notifications"=> {ui.strong("In-app notifications");ui.checkbox(&mut draft.behavior.notifications,"Show completion messages");ui.label("Shows a short message after a commit, fetch or successful change. Errors always appear.");ui.add_space(10.0);ui.checkbox(&mut draft.behavior.taskbar,"Flash the taskbar when Branchlight is in the background");}
                        _=>unreachable!(),

                    }
                });
            });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                cancel=ui.add_sized([120.0,26.0],egui::Button::new("Cancel")).clicked();
                save=ui.add_sized([120.0,26.0],egui::Button::new(RichText::new("Save").color(Color32::WHITE)).fill(Color32::from_rgb(3,102,214))).clicked();
            });
        });
        if save {
            let draft = self.preferences.draft.as_ref().unwrap().clone();
            let previous = (
                self.author.clone(),
                self.email.clone(),
                self.editor.clone(),
                self.dark,
                self.behavior,
            );
            self.author = draft.author;
            self.email = draft.email;
            self.editor = draft.editor;
            self.dark = draft.dark;
            self.behavior = draft.behavior;
            self.save_options();
            if self.error {
                (
                    self.author,
                    self.email,
                    self.editor,
                    self.dark,
                    self.behavior,
                ) = previous;
            } else {
                if !self.behavior.notifications {
                    self.completion = None;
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
                self.options = false;
                self.behavior.apply_motion(ctx);
                self.preferences.draft = None;
            }
        }
        if cancel || !open {
            self.options = false;
            self.preferences.draft = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().into(), t.pos)),
            egui::Shape::Vec(items) => {
                for s in items {
                    texts(s, out)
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
        let result = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1080.0, 720.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.options_dialog(ctx),
        );
        let mut result_text = vec![];
        for s in result.shapes {
            texts(&s.shape, &mut result_text);
        }
        result_text
    }
    fn click(ctx: &egui::Context, app: &mut Desktop, label: &str) {
        frame(ctx, app, vec![]);
        let rendered = frame(ctx, app, vec![]);
        let pos = rendered
            .iter()
            .find(|(s, _)| s == label)
            .unwrap_or_else(|| panic!("Missing {label}: {rendered:?}"))
            .1
            + egui::vec2(4.0, 4.0);
        for pressed in [true, false] {
            frame(
                ctx,
                app,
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
    #[test]
    fn all_options_sections_open_and_cancel_discards_draft() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            options: true,
            author: "Original".into(),
            ..Default::default()
        };
        for (i, tab) in TABS.iter().enumerate() {
            click(&ctx, &mut app, tab);
            let rendered = frame(&ctx, &mut app, vec![]);
            assert_eq!(app.preferences.tab, i, "{tab}: {rendered:?}");
        }
        app.preferences.draft.as_mut().unwrap().author = "Unsaved".into();
        click(&ctx, &mut app, "Cancel");
        assert!(!app.options);
        assert_eq!(app.author, "Original");
        assert!(app.preferences.draft.is_none());
    }
    #[test]
    fn behavior_controls_apply_after_save_and_survive_restart() {
        let ctx = egui::Context::default();
        let path =
            std::env::temp_dir().join(format!("branchlight-behavior-{}.txt", std::process::id()));
        let mut app = Desktop {
            options: true,
            settings_file: Some(path.clone()),
            ..Default::default()
        };
        for (tab, option) in [
            ("Integrations", "Windows PowerShell"),
            ("Notifications", "Show completion messages"),
            (
                "Notifications",
                "Flash the taskbar when Branchlight is in the background",
            ),
            ("Prompts", "Ask before committing staged files"),
            ("Advanced", "Reopen the last repository at startup"),
            ("Accessibility", "Reduce interface animations"),
        ] {
            click(&ctx, &mut app, tab);
            click(&ctx, &mut app, option);
        }
        assert!(app.behavior.confirm);
        click(&ctx, &mut app, "Save");
        let mut reopened = Desktop {
            settings_file: Some(path.clone()),
            ..Default::default()
        };
        reopened.read_options(&ctx);
        assert!(
            !reopened.behavior.confirm
                && !reopened.behavior.notifications
                && !reopened.behavior.reopen
        );
        assert!(
            reopened.behavior.taskbar
                && reopened.behavior.powershell
                && reopened.behavior.reduce_motion
        );
        assert_eq!(ctx.style().animation_time, 0.0);
        reopened.recent.push("example".into());
        reopened.restore_repository(None);
        assert!(reopened.path.is_empty());
        reopened.restore_repository(Some("explicit"));
        assert_eq!(reopened.path, "explicit");
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn save_applies_and_persists_options() {
        let path =
            std::env::temp_dir().join(format!("branchlight-options-ui-{}.txt", std::process::id()));
        let ctx = egui::Context::default();
        let mut app = Desktop {
            options: true,
            settings_file: Some(path.clone()),
            ..Default::default()
        };
        frame(&ctx, &mut app, vec![]);
        app.preferences.draft.as_mut().unwrap().author = "Saved author".into();
        click(&ctx, &mut app, "Save");
        assert!(!app.options);
        assert_eq!(app.author, "Saved author");
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("name=Saved author"));
        std::fs::remove_file(path).unwrap();
    }
}
