//! แบบฟอร์มคลังแยกจากคลังที่เปิดอยู่ ยกเลิกแล้วไม่เปลี่ยนพาธงาน
use super::*;

pub(super) struct RepositoryForm {
    name: String,
    path: String,
    description: String,
    readme: bool,
    ignore: String,
    license: String,
    error: String,
}

impl Desktop {
    pub(super) fn repository_dialog(&mut self, ctx: &egui::Context) {
        if !self.open_dialog {
            self.repo_form = None;
            return;
        }
        self.branches = false;
        self.repository_list = false;
        let first = self.repo_form.is_none();
        let form = self.repo_form.get_or_insert_with(|| RepositoryForm {
            name: String::new(),
            path: if self.create {
                PathBuf::from(&self.path)
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| {
                        std::env::current_dir()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
            } else {
                self.path.clone()
            },
            description: String::new(),
            readme: false,
            ignore: "None".into(),
            license: "None".into(),
            error: String::new(),
        });
        let mut submit = false;
        let mut close = false;
        let response = egui::Modal::new(egui::Id::new("repository-form"))
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .corner_radius(4)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.strong(if self.create {
                        "Create a new repository"
                    } else {
                        "Add local repository"
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close |= ui.button("×").on_hover_text("Close").clicked();
                    });
                });
                ui.separator();
                ui.add_space(8.0);
                if self.create {
                    ui.label("Name");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut form.name)
                            .hint_text("repository name")
                            .desired_width(f32::INFINITY),
                    );
                    if first {
                        r.request_focus();
                    }
                }
                ui.label("Local path");
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut form.path)
                            .hint_text("repository path")
                            .desired_width(280.0),
                    );
                    if first && !self.create {
                        r.request_focus();
                    }
                    if ui.button("Choose…").clicked() {
                        match platform::choose_folder() {
                            Ok(Some(path)) => form.path = path.to_string_lossy().into_owned(),
                            Ok(None) => {}
                            Err(error) => form.error = error,
                        }
                    }
                });
                if self.create {
                    ui.label("Description");
                    ui.add(
                        egui::TextEdit::singleline(&mut form.description)
                            .desired_width(f32::INFINITY),
                    );
                    ui.checkbox(&mut form.readme, "Initialize this repository with a README");
                    ui.label("Git ignore");
                    egui::ComboBox::from_id_salt("new-ignore")
                        .width(360.0)
                        .selected_text(&form.ignore)
                        .show_ui(ui, |ui| {
                            for name in ["None", "Rust", "Node", "Python"] {
                                ui.selectable_value(&mut form.ignore, name.into(), name);
                            }
                        });
                    ui.label("License");
                    egui::ComboBox::from_id_salt("new-license")
                        .width(360.0)
                        .selected_text(&form.license)
                        .show_ui(ui, |ui| {
                            for name in ["None", "MIT"] {
                                ui.selectable_value(&mut form.license, name.into(), name);
                            }
                        });
                    if form.license == "MIT" {
                        ui.small(
                            "Fill in the year and copyright holder in LICENSE after creation.",
                        );
                    }
                }
                if !form.error.is_empty() {
                    ui.colored_label(Color32::LIGHT_RED, &form.error);
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close |= ui
                            .add_sized([120.0, 26.0], egui::Button::new("Cancel"))
                            .clicked();
                        submit = ui
                            .add_enabled(
                                self.pending.is_none()
                                    && !form.path.trim().is_empty()
                                    && (!self.create || !form.name.trim().is_empty()),
                                egui::Button::new(
                                    RichText::new(if self.create {
                                        "Create repository"
                                    } else {
                                        "Add repository"
                                    })
                                    .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(3, 102, 214))
                                .min_size(egui::vec2(120.0, 26.0)),
                            )
                            .clicked();
                    });
                });
            });
        if submit {
            let path = PathBuf::from(form.path.trim());
            let result = if self.create {
                repository::create_repository(
                    &path,
                    &form.name,
                    &form.description,
                    form.readme,
                    &form.ignore,
                    &form.license,
                )
            } else {
                repository::inspect(&path).map(|r| r.root)
            };
            match result {
                Ok(root) => {
                    self.path = root.to_string_lossy().into_owned();
                    self.load(ctx.clone());
                    close = true;
                }
                Err(error) => form.error = error,
            }
        }
        if close || response.should_close() {
            self.open_dialog = false;
            self.repo_form = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().into(), t.pos)),
            egui::Shape::Vec(v) => {
                for s in v {
                    texts(s, out)
                }
            }
            _ => {}
        }
    }
    fn frame(
        ctx: &egui::Context,
        app: &mut Desktop,
        width: f32,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Pos2)> {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 720.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.repository_dialog(ctx),
        );
        let mut result = vec![];
        for s in output.shapes {
            texts(&s.shape, &mut result);
        }
        result
    }
    #[test]
    fn centered_repository_forms_cancel_without_changing_open_path() {
        for width in [800.0, 1080.0] {
            for create in [false, true] {
                let ctx = egui::Context::default();
                let mut app = Desktop {
                    open_dialog: true,
                    create,
                    path: "kept-repository".into(),
                    ..Default::default()
                };
                frame(&ctx, &mut app, width, vec![]);
                frame(&ctx, &mut app, width, vec![]);
                let rendered = frame(&ctx, &mut app, width, vec![]);
                let title = rendered
                    .iter()
                    .find(|(t, _)| {
                        t == if create {
                            "Create a new repository"
                        } else {
                            "Add local repository"
                        }
                    })
                    .unwrap();
                assert!((title.1.x - (width / 2.0 - 180.0)).abs() < 3.0, "{title:?}");
                for label in if create {
                    vec![
                        "Name",
                        "Local path",
                        "Description",
                        "Git ignore",
                        "License",
                        "Create repository",
                    ]
                } else {
                    vec!["Local path", "Add repository"]
                } {
                    assert!(rendered.iter().any(|(t, _)| t == label), "Missing {label}");
                }
                app.repo_form.as_mut().unwrap().path = "unsaved-path".into();
                let pos =
                    rendered.iter().find(|(t, _)| t == "Cancel").unwrap().1 + egui::vec2(4.0, 4.0);
                for pressed in [true, false] {
                    frame(
                        &ctx,
                        &mut app,
                        width,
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
                assert!(!app.open_dialog);
                assert!(app.repo_form.is_none());
                assert_eq!(app.path, "kept-repository");
            }
        }
    }
}
