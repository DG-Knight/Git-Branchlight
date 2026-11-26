use super::*;
use egui::{pos2, vec2, FontId, Rect, Stroke};

pub const MINT: Color32 = Color32::from_rgb(100, 236, 191);
const INK: Color32 = Color32::from_rgb(17, 33, 37);

pub fn accent(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        MINT
    } else {
        Color32::from_rgb(0, 112, 86)
    }
}

pub fn theme(dark: bool) -> egui::Visuals {
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let surface = if dark {
        Color32::from_rgb(22, 28, 39)
    } else {
        Color32::from_rgb(244, 248, 250)
    };
    let border = if dark {
        Color32::from_rgb(53, 66, 80)
    } else {
        Color32::from_rgb(191, 206, 211)
    };
    v.override_text_color = Some(if dark {
        Color32::from_rgb(231, 240, 246)
    } else {
        Color32::from_rgb(25, 43, 52)
    });
    v.panel_fill = surface;
    v.window_fill = surface;
    v.window_corner_radius = 14.into();
    v.menu_corner_radius = 9.into();
    v.extreme_bg_color = if dark {
        Color32::from_rgb(12, 18, 27)
    } else {
        Color32::WHITE
    };
    v.faint_bg_color = if dark {
        Color32::from_rgb(30, 40, 52)
    } else {
        Color32::from_rgb(228, 239, 240)
    };
    v.selection.bg_fill = if dark {
        Color32::from_rgb(32, 89, 83)
    } else {
        Color32::from_rgb(185, 234, 214)
    };
    v.hyperlink_color = if dark {
        MINT
    } else {
        Color32::from_rgb(0, 110, 84)
    };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    v.widgets.inactive.weak_bg_fill = v.faint_bg_color;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    v.widgets.hovered.weak_bg_fill = v.selection.bg_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, v.hyperlink_color);
    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.active,
        &mut v.widgets.hovered,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = 7.into();
    }
    v
}

pub fn primary(label: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).color(INK).strong())
        .fill(MINT)
        .corner_radius(8)
        .min_size(vec2(82.0, 32.0))
}

pub fn brand(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 6, MINT);
    let c = r.center();
    p.add(egui::Shape::line(
        vec![c + vec2(-4.0, 5.0), c + vec2(-4.0, -5.0)],
        Stroke::new(2.0, INK),
    ));
    p.line_segment(
        [c + vec2(-4.0, 2.0), c + vec2(4.0, -4.0)],
        Stroke::new(2.0, INK),
    );
    p.circle_filled(c + vec2(4.0, -4.0), 2.0, INK);
    ui.label(RichText::new("Branchlight").size(16.0).strong());
    ui.separator();
}

// A branch-shaped light trace for the workspace header. Only pointer interaction
// animates the artwork, so an idle repository does not need a continuous repaint.
fn banner(ui: &mut egui::Ui, title: &str, subtitle: &str, kicker: &str) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 155.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 14, Color32::from_rgb(17, 47, 53));
    let t = ui
        .ctx()
        .animate_bool(response.id.with("focus"), response.hovered());
    let pos = |x: f32, y: f32| pos2(rect.right() - x, rect.top() + y);
    let art_left = rect.right() - width.min(450.0) * 0.48;
    let art = painter.with_clip_rect(Rect::from_min_max(
        pos2(art_left, rect.top() + 2.0),
        rect.right_bottom() - vec2(3.0, 3.0),
    ));
    for x in 0..19 {
        for y in 0..11 {
            art.circle_filled(
                pos(10.0 + x as f32 * 14.0, 8.0 + y as f32 * 14.0),
                1.0,
                Color32::from_rgb(46, 80, 83),
            );
        }
    }
    for (offset, color) in [
        (0.0, MINT),
        (29.0, Color32::from_rgb(138, 158, 255)),
        (-27.0, Color32::from_rgb(83, 187, 207)),
    ] {
        let points = vec![
            pos(238.0, 93.0 + offset),
            pos(168.0, 93.0 + offset),
            pos(126.0, 51.0 + offset),
            pos(47.0, 51.0 + offset),
            pos(22.0, 26.0 + offset),
        ];
        art.add(egui::Shape::line(
            points.clone(),
            Stroke::new(9.0 + t * 3.0, color.gamma_multiply(0.13)),
        ));
        art.add(egui::Shape::line(points, Stroke::new(2.0, color)));
        let c = pos(90.0 + t * 12.0, 51.0 + offset);
        art.circle_filled(c, 6.0, Color32::from_rgb(17, 47, 53));
        art.circle_stroke(c, 5.0, Stroke::new(2.0, color));
    }
    let start = rect.min + vec2(22.0, 22.0);
    let text = painter.with_clip_rect(Rect::from_min_max(
        start,
        pos2(art_left.max(start.x + 145.0) - 6.0, rect.bottom()),
    ));
    for (dy, label, size, color) in [
        (0.0, kicker, 12.0, MINT),
        (
            34.0,
            title,
            if width < 580.0 { 26.0 } else { 32.0 },
            Color32::WHITE,
        ),
        (85.0, subtitle, 13.0, Color32::from_rgb(204, 224, 223)),
    ] {
        let mut job = egui::text::LayoutJob::simple(
            label.into(),
            FontId::proportional(size),
            color,
            text.clip_rect().width(),
        );
        job.wrap.max_rows = if dy > 80.0 { 2 } else { 1 };
        text.galley(
            start + vec2(0.0, dy),
            ui.fonts(|f| f.layout_job(job)),
            color,
        );
    }
}

fn commit_card(ui: &mut egui::Ui, commit: &Commit) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 48.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &commit.summary)
    });
    let t = ui
        .ctx()
        .animate_bool(response.id, response.hovered() || response.has_focus());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 8, ui.visuals().panel_fill);
    if t > 0.0 {
        p.rect_filled(rect, 8, accent(ui).linear_multiply(0.12 * t));
    }
    let center = pos2(rect.left() + 19.0, rect.center().y);
    p.line_segment(
        [center - vec2(8.0, 0.0), center + vec2(8.0, 0.0)],
        Stroke::new(1.5, accent(ui)),
    );
    p.circle_filled(center, 4.0, ui.visuals().panel_fill);
    p.circle_stroke(center, 4.0, Stroke::new(1.5, accent(ui)));
    let secondary = if ui.visuals().dark_mode {
        Color32::from_rgb(163, 180, 192)
    } else {
        ui.visuals().weak_text_color()
    };
    for (label, y, size, color) in [
        (&commit.summary, 6.0, 15.0, ui.visuals().text_color()),
        (&commit.author, 26.0, 12.0, secondary),
    ] {
        let mut job = egui::text::LayoutJob::simple(
            label.clone(),
            FontId::proportional(size),
            color,
            (rect.width() - 138.0).max(30.0),
        );
        job.wrap.max_rows = 1;
        p.galley(
            rect.min + vec2(38.0 + 2.0 * t, y),
            ui.fonts(|f| f.layout_job(job)),
            color,
        );
    }
    let badge = Rect::from_center_size(pos2(rect.right() - 44.0, center.y), vec2(70.0, 23.0));
    p.rect_filled(badge, 6, ui.visuals().faint_bg_color);
    p.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        commit.id.chars().take(7).collect::<String>(),
        FontId::monospace(12.0),
        accent(ui),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&commit.summary)
}

impl Desktop {
    pub(super) fn overview(&mut self, ui: &mut egui::Ui) {
        let has_repo = self.repo.is_some();
        let ready = self.pending.is_none();
        egui::ScrollArea::vertical()
            .id_salt("workspace-overview")
            .show(ui, |ui| {
                egui::Frame::new().inner_margin(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let repo = self.repo.as_ref();
                    let clean = repo.is_some_and(|r| r.changes.is_empty());
                    let title = if !has_repo {
                        "Open a repository"
                    } else if clean {
                        "Working tree clean"
                    } else {
                        "Review your changes"
                    };
                    let subtitle = if !has_repo {
                        "Choose a project to start reviewing changes."
                    } else if clean {
                        "All local changes have been committed."
                    } else {
                        "Select a changed file to inspect its diff."
                    };
                    let branch = repo.map_or("BRANCHLIGHT", |r| r.branch.as_str());
                    banner(ui, title, subtitle, branch);
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        if has_repo {
                            if ui
                                .add_enabled(ready, egui::Button::new("Sync repository"))
                                .clicked()
                            {
                                self.open_actions(ui.ctx(), actions::Tab::Sync);
                            }
                        } else {
                            if ui.add_enabled(ready, primary("Open repository")).clicked() {
                                self.create = false;
                                self.open_dialog = true;
                            }
                            if ui
                                .add_enabled(ready, egui::Button::new("Clone repository"))
                                .clicked()
                            {
                                self.clone_dialog = true;
                            }
                            if ui
                                .add_enabled(ready, egui::Button::new("New repository"))
                                .clicked()
                            {
                                self.create = true;
                                self.open_dialog = true;
                            }
                        }
                    });
                    ui.add_space(16.0);
                    if has_repo {
                        ui.horizontal(|ui| {
                            ui.heading("Recent commits");
                            if ui.link("View history").clicked() {
                                self.set_history(true);
                            }
                        });
                        ui.add_space(5.0);
                        if self.commits.is_empty() {
                            ui.weak("Your first commit will appear here.");
                        }
                        for i in 0..self.commits.len().min(4) {
                            let c = &self.commits[i];
                            if commit_card(ui, c).clicked() && ready {
                                self.set_history(true);
                                self.select(i, ui.ctx());
                                break;
                            }
                        }
                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Open in editor").clicked() {
                                self.external("editor");
                            }
                            if ui.button("Show in Explorer").clicked() {
                                self.external("explorer");
                            }
                            if self
                                .repo
                                .as_ref()
                                .and_then(|r| platform::remote_url(&r.root))
                                .is_some()
                            {
                                if ui.button("View on GitHub").clicked() {
                                    self.open_github(ui.ctx(), "");
                                }
                                if ui.button("Preview pull request").clicked() {
                                    self.open_branch_page(ui.ctx(), true);
                                }
                            }
                        });
                    } else if !self.repository_list && !self.recent.is_empty() {
                        ui.heading("Recent repositories");
                        for path in self.recent.clone().into_iter().take(5) {
                            let title = path.file_name().unwrap_or_default().to_string_lossy();
                            if Self::list_row(ui, &format!("{title}\n{}", path.display()), false)
                                .clicked()
                                && ready
                            {
                                self.path = path.to_string_lossy().into();
                                self.load(ui.ctx().clone());
                            }
                        }
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_a_recent_commit_opens_its_history_entry() {
        let ctx = egui::Context::default();
        let mut app = Desktop {
            repo: Some(Snapshot {
                root: "demo".into(),
                branch: "main".into(),
                changes: vec![],
                branches: vec!["main".into()],
                truncated: false,
            }),
            commits: ["Recent change", "Earlier change"]
                .into_iter()
                .map(|title| Commit {
                    id: "123456789abcdef".into(),
                    summary: title.into(),
                    author: "Designer".into(),
                })
                .collect(),
            ..Default::default()
        };
        let frame = |app: &mut Desktop, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 720.0))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.overview(ui));
                },
            )
        };
        frame(&mut app, vec![]);
        let output = frame(&mut app, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Earlier change" => {
                    Some(t.pos + vec2(6.0, 6.0))
                }
                _ => None,
            })
            .unwrap();
        for pressed in [true, false] {
            frame(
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
        assert!(app.history);
        assert_eq!(app.selected, Some(1));
    }
}
