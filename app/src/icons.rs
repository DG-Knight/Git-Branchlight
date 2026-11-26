//! ไอคอนวาดด้วยเส้น ไม่พึ่งอักขระที่อาจไม่มีในฟอนต์ระบบ
use super::*;
pub(super) fn draw(ui: &egui::Ui, center: egui::Pos2, kind: &str) {
    let p = ui.painter();
    let stroke = egui::Stroke::new(1.5, ui.visuals().text_color());
    let at = |x: f32, y: f32| center + egui::vec2(x, y);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let box_at = |x, y, w, h| {
        p.rect_stroke(
            egui::Rect::from_min_size(at(x, y), egui::vec2(w, h)),
            1,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match kind {
        "exit" => {
            line(&[(0., -7.), (-6., -7.), (-6., 7.), (0., 7.)]);
            line(&[(-2., 0.), (7., 0.), (3., -4.)]);
            line(&[(7., 0.), (3., 4.)]);
        }
        "folder" => {
            line(&[
                (-7., -5.),
                (-2., -5.),
                (0., -3.),
                (7., -3.),
                (7., 6.),
                (-7., 6.),
                (-7., -5.),
            ]);
        }
        "up" | "down" => {
            let d = if kind == "up" { -1. } else { 1. };
            line(&[(0., -6. * d), (0., 6. * d), (-5., d)]);
            line(&[(0., 6. * d), (5., d)]);
        }
        "undo" | "redo" => {
            let d = if kind == "undo" { 1. } else { -1. };
            line(&[
                (6. * d, 5.),
                (6. * d, 1.),
                (3. * d, -2.),
                (-6. * d, -2.),
                (-2. * d, -6.),
            ]);
            line(&[(-6. * d, -2.), (-2. * d, 2.)]);
        }
        "cut" => {
            for x in [-4., 4.] {
                p.circle_stroke(at(x, 5.), 2., stroke);
                line(&[(x, 3.), (-x, -6.)]);
            }
        }
        "copy" => {
            box_at(-6., -7., 9., 11.);
            box_at(-2., -3., 9., 11.);
        }
        "paste" => {
            box_at(-6., -5., 12., 13.);
            box_at(-3., -7., 6., 4.);
        }
        "select" => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    line(&[(3. * x, 6. * y), (7. * x, 6. * y), (7. * x, 2. * y)]);
                }
            }
        }
        "edit" => {
            line(&[
                (-6., 6.),
                (-5., 2.),
                (3., -6.),
                (6., -3.),
                (-2., 5.),
                (-6., 6.),
            ]);
        }
        "terminal" => {
            box_at(-8., -6., 16., 12.);
            line(&[(-5., -3.), (-2., 0.), (-5., 3.)]);
            line(&[(0., 3.), (4., 3.)]);
        }
        "stash" => {
            box_at(-7., -5., 14., 4.);
            box_at(-6., -1., 12., 8.);
            line(&[(-2., 2.), (2., 2.)]);
        }
        "zoom-in" | "zoom-out" => {
            p.circle_stroke(at(-2., -2.), 5., stroke);
            line(&[(2., 2.), (7., 7.)]);
            line(&[(-5., -2.), (1., -2.)]);
            if kind == "zoom-in" {
                line(&[(-2., -5.), (-2., 1.)]);
            }
        }
        "minus" => line(&[(-6., 0.), (6., 0.)]),
        "external" => {
            line(&[(0., -4.), (-6., -4.), (-6., 6.), (5., 6.), (5., 1.)]);
            line(&[(-1., 1.), (6., -6.), (1., -6.)]);
            line(&[(6., -6.), (6., -1.)]);
        }
        "info" => {
            p.circle_stroke(center, 7., stroke);
            line(&[(0., 0.), (0., 4.)]);
            p.circle_filled(at(0., -3.), 1., stroke.color);
        }
        "compare" => {
            line(&[(-6., -3.), (6., -3.), (3., -6.)]);
            line(&[(6., 3.), (-6., 3.), (-3., 6.)]);
        }
        "keyboard" => {
            box_at(-8., -5., 16., 11.);
            for x in [-5., -2., 1., 4.] {
                p.circle_filled(at(x, -1.), 0.8, stroke.color);
            }
            line(&[(-4., 3.), (4., 3.)]);
        }
        "trash" => {
            line(&[(-7., -4.), (7., -4.)]);
            box_at(-5., -3., 10., 10.);
            line(&[(-2., -7.), (2., -7.)]);
        }
        "add" => {
            p.line_segment([at(-6.0, 0.0), at(6.0, 0.0)], stroke);
            p.line_segment([at(0.0, -6.0), at(0.0, 6.0)], stroke);
        }
        "history" => {
            p.circle_stroke(center, 7.0, stroke);
            p.line_segment([at(0.0, -4.0), center], stroke);
            p.line_segment([center, at(4.0, 2.0)], stroke);
        }
        "settings" => {
            for (y, x) in [(-4.0, -2.0), (3.0, 3.0)] {
                p.line_segment([at(-7.0, y), at(x - 2.0, y)], stroke);
                p.circle_stroke(at(x, y), 2.0, stroke);
                p.line_segment([at(x + 2.0, y), at(7.0, y)], stroke);
            }
        }
        "search" => {
            p.circle_stroke(at(-2.0, -2.0), 5.0, stroke);
            p.line_segment([at(2.0, 2.0), at(7.0, 7.0)], stroke);
        }
        "branch" => {
            for (x, y) in [(-4.0, -6.0), (-4.0, 6.0), (5.0, -5.0)] {
                p.circle_stroke(at(x, y), 2.0, stroke);
            }
            p.line_segment([at(-4.0, -4.0), at(-4.0, 4.0)], stroke);
            p.line_segment([at(-4.0, 2.0), at(5.0, -1.0)], stroke);
            p.line_segment([at(5.0, -1.0), at(5.0, -3.0)], stroke);
        }
        "fetch" => {
            let points: Vec<_> = (0..20)
                .map(|i| {
                    let a = -0.6 + i as f32 / 19.0 * 5.3;
                    at(a.cos() * 7.0, a.sin() * 7.0)
                })
                .collect();
            p.add(egui::Shape::line(points, stroke));
            p.line_segment([at(-4.0, -10.0), at(0.0, -7.0)], stroke);
            p.line_segment([at(0.0, -7.0), at(-4.0, -4.0)], stroke);
        }
        "person" => {
            p.circle_filled(at(0.0, -4.0), 4.0, stroke.color);
            p.rect_filled(
                egui::Rect::from_center_size(at(0.0, 5.0), egui::vec2(12.0, 8.0)),
                4,
                stroke.color,
            );
        }
        "filter" => {
            for (y, w) in [(-4.0, 8.0), (0.0, 5.0), (4.0, 2.0)] {
                p.line_segment([at(-w, y), at(w, y)], stroke);
            }
        }
        _ => {
            p.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(12.0, 15.0)),
                1,
                stroke,
                egui::StrokeKind::Inside,
            );
            p.line_segment([at(-3.0, -7.0), at(-3.0, 7.0)], stroke);
        }
    }
}
pub(super) fn toolbar(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    value: &str,
    kind: &str,
    expanded: Option<bool>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 50.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!("{label}: {value}"),
        )
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    let tile = rect.shrink2(egui::vec2(3.0, 4.0));
    ui.painter()
        .rect_filled(tile, 8, ui.visuals().faint_bg_color);
    if expanded == Some(true) {
        ui.painter().rect_stroke(
            tile,
            8,
            egui::Stroke::new(1.5, design::accent(ui)),
            egui::StrokeKind::Inside,
        );
    }
    if hover > 0.0 {
        ui.painter()
            .rect_filled(tile, 8, design::accent(ui).linear_multiply(0.07 * hover));
    }
    let center = egui::pos2(tile.left() + 19.0, tile.center().y);
    ui.painter().rect_filled(
        egui::Rect::from_center_size(center, egui::vec2(26.0, 26.0)),
        7,
        ui.visuals().selection.bg_fill,
    );
    draw(ui, center, kind);
    let color = if ui.is_enabled() {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    for (i, text) in [label, value].into_iter().enumerate() {
        let mut job = egui::text::LayoutJob::simple(
            text.into(),
            egui::FontId::proportional(if i == 0 { 12.0 } else { 14.0 }),
            color,
            (width - 64.0).max(20.0),
        );
        job.wrap.max_rows = 1;
        ui.painter().galley(
            rect.min + egui::vec2(41.0, 9.0 + i as f32 * 16.0),
            ui.fonts(|f| f.layout_job(job)),
            color,
        );
    }
    if let Some(open) = expanded {
        let sign = if open { -1.0 } else { 1.0 };
        let c = egui::pos2(rect.right() - 18.0, rect.center().y);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + egui::vec2(-4.0, -2.0 * sign),
                c + egui::vec2(4.0, -2.0 * sign),
                c + egui::vec2(0.0, 2.0 * sign),
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
    response.on_hover_text(format!("{label}: {value}"))
}

pub(super) fn settings_tab(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(160.0, 34.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    let visuals = ui.style().interact_selectable(&response, selected);
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 6, visuals.bg_fill);
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 6, visuals.bg_stroke, egui::StrokeKind::Inside);
    }
    let center = rect.left_center() + egui::vec2(17.0, 0.0);
    let p = ui.painter();
    let at = |x, y| center + egui::vec2(x, y);
    let stroke = egui::Stroke::new(1.5, ui.visuals().text_color());
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let ring = |x, y, r| {
        p.circle_stroke(at(x, y), r, stroke);
    };
    match label {
        "Accounts" => draw(ui, center, "person"),
        "Git" => draw(ui, center, "branch"),
        "Integrations" => {
            line(&[(-4., -7.), (-4., -3.)]);
            line(&[(2., -7.), (2., -3.)]);
            line(&[
                (-6., -3.),
                (4., -3.),
                (4., 1.),
                (1., 4.),
                (-3., 4.),
                (-6., 1.),
                (-6., -3.),
            ]);
            line(&[(-1., 4.), (-1., 8.)]);
        }
        "Appearance" => {
            ring(0., 0., 7.);
            p.circle_filled(at(-2., -1.), 3.5, stroke.color);
        }
        "Notifications" => {
            line(&[
                (-7., 4.),
                (-5., 2.),
                (-5., -2.),
                (-3., -6.),
                (0., -7.),
                (3., -6.),
                (5., -2.),
                (5., 2.),
                (7., 4.),
                (-7., 4.),
            ]);
            line(&[(-2., 7.), (2., 7.)]);
        }
        "Prompts" => {
            line(&[
                (-7., -6.),
                (7., -6.),
                (7., 4.),
                (0., 4.),
                (-4., 8.),
                (-4., 4.),
                (-7., 4.),
                (-7., -6.),
            ]);
            line(&[(-3., -1.), (3., -1.)]);
        }
        "Advanced" => {
            for (y, x) in [(-5., -2.), (0., 3.), (5., -3.)] {
                line(&[(-7., y), (x - 2., y)]);
                ring(x, y, 2.);
                line(&[(x + 2., y), (7., y)]);
            }
        }
        _ => {
            ring(0., -6., 2.);
            line(&[(-7., -2.), (0., 0.), (7., -2.)]);
            line(&[(0., 0.), (0., 3.), (-4., 8.)]);
            line(&[(0., 3.), (4., 8.)]);
        }
    }
    p.text(
        at(17., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::TextStyle::Button.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn toolbar_action(
    ui: &mut egui::Ui,
    label: &str,
    icon: &str,
    width: f32,
    compact: bool,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, label)
    });
    let visuals = ui.style().interact_selectable(&response, selected);
    ui.painter().rect_filled(rect, 7, visuals.weak_bg_fill);
    ui.painter().rect_stroke(
        rect,
        7,
        if selected || response.has_focus() {
            egui::Stroke::new(1.4, design::accent(ui))
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        },
        egui::StrokeKind::Inside,
    );
    let center = if compact {
        rect.center()
    } else {
        rect.left_center() + egui::vec2(15.0, 0.0)
    };
    draw(ui, center, icon);
    if !compact {
        ui.painter().text(
            rect.left_center() + egui::vec2(29.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::TextStyle::Button.resolve(ui.style()),
            visuals.text_color(),
        );
    }
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
