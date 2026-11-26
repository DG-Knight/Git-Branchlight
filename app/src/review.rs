//! แสดงไฟล์จริงของคอมมิตและผลต่าง โดยไม่แตะไฟล์งาน
use super::*;
#[derive(Default)]
pub(super) struct Review {
    pub files: Vec<repository::CommitFile>,
    selected: Option<usize>,
    lines: Vec<(char, String, String, String)>,
    images: [Option<egui::TextureHandle>; 2],
    difference: Option<egui::TextureHandle>,
    difference_sources: Option<[Vec<u8>; 2]>,
    sizes: [usize; 2],
    file_filter: String,
    binary_sample: Option<[Vec<u8>; 2]>,
    mode: usize,
    blend: f32,
    pub(super) message: String,
}
impl Review {
    pub fn load(&mut self, ctx: &egui::Context, before: Vec<u8>, after: Vec<u8>) {
        self.binary_sample = None;
        self.lines.clear();
        self.images = [None, None];
        self.difference = None;
        self.difference_sources = None;
        self.message.clear();
        self.blend = 0.5;
        self.sizes = [before.len(), after.len()];
        for (i, bytes) in [&before, &after].into_iter().enumerate() {
            let decoded = image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .ok()
                .and_then(|r| r.into_dimensions().ok())
                .filter(|(w, h)| u64::from(*w) * u64::from(*h) <= 8_000_000)
                .and_then(|_| image::load_from_memory(bytes).ok())
                .map(|image| image.into_rgba8());
            if let Some(image) = &decoded {
                self.images[i] = Some(ctx.load_texture(
                    format!("revision-{i}"),
                    egui::ColorImage::from_rgba_unmultiplied(
                        [image.width() as usize, image.height() as usize],
                        image.as_raw(),
                    ),
                    Default::default(),
                ));
            }
        }
        if self.images.iter().any(Option::is_some) {
            if let [Some(old), Some(new)] = &self.images {
                if old.size() == new.size() {
                    self.difference_sources = Some([before, after]);
                }
            }
            return;
        }
        if before.contains(&0) || after.contains(&0) {
            self.binary_sample =
                Some([&before, &after].map(|bytes| bytes.iter().take(256).copied().collect()));
            return;
        }
        if before.len().max(after.len()) > repository::PREVIEW_LIMIT {
            self.message = "Text preview exceeds the 256 KiB limit.".into();
            return;
        }
        let old = String::from_utf8_lossy(&before);
        let new = String::from_utf8_lossy(&after);
        let input = imara_diff::intern::InternedInput::new(old.as_ref(), new.as_ref());
        let diff = imara_diff::diff(
            imara_diff::Algorithm::Histogram,
            &input,
            imara_diff::UnifiedDiffBuilder::new(&input),
        );
        let (mut a, mut b) = (0, 0);
        for line in diff.lines() {
            if line.starts_with("@@") {
                let parts: Vec<_> = line.split_whitespace().collect();
                a = parts
                    .get(1)
                    .and_then(|s| s.trim_start_matches('-').split(',').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                b = parts
                    .get(2)
                    .and_then(|s| s.trim_start_matches('+').split(',').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                self.lines
                    .push(('@', String::new(), String::new(), line.into()));
                continue;
            }
            let kind = line.chars().next().unwrap_or(' ');
            let left = if kind != '+' {
                let s = a.to_string();
                a += 1;
                s
            } else {
                String::new()
            };
            let right = if kind != '-' {
                let s = b.to_string();
                b += 1;
                s
            } else {
                String::new()
            };
            self.lines
                .push((kind, left, right, line.get(1..).unwrap_or("").into()));
        }
        if self.lines.is_empty() {
            self.message = "No text changes (file mode or metadata changed).".into();
        }
    }
    fn prepare_difference(&mut self, ctx: &egui::Context) {
        let Some(sources) = self.difference_sources.take() else {
            return;
        };
        let [Some(old), Some(new)] = sources.map(|bytes| {
            image::load_from_memory(&bytes)
                .ok()
                .map(|im| im.into_rgba8())
        }) else {
            return;
        };
        let pixels = old
            .pixels()
            .zip(new.pixels())
            .map(|(a, b)| {
                Color32::from_rgb(
                    a[0].abs_diff(b[0]),
                    a[1].abs_diff(b[1]),
                    a[2].abs_diff(b[2]),
                )
            })
            .collect();
        self.difference = Some(ctx.load_texture(
            "revision-difference",
            egui::ColorImage {
                size: [old.width() as usize, old.height() as usize],
                pixels,
            },
            Default::default(),
        ));
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        if !self.message.is_empty() {
            ui.add_space(12.0);
            ui.group(|ui| {
                ui.label(&self.message);
            });
            return;
        }
        if let Some(samples) = &self.binary_sample {
            ui.heading("Binary file");
            ui.label("Hex preview of the first 256 bytes of each version");
            egui::ScrollArea::both().show(ui, |ui| {
                for (i, sample) in samples.iter().enumerate() {
                    ui.add_space(8.0);
                    ui.strong(format!(
                        "{} · {} bytes",
                        ["Before", "After"][i],
                        self.sizes[i]
                    ));
                    for (row, bytes) in sample.chunks(16).enumerate() {
                        let hex = bytes
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        ui.monospace(format!("{:04X}   {hex}", row * 16));
                    }
                }
            });
            return;
        }
        if self.images.iter().any(Option::is_some) {
            ui.horizontal(|ui| {
                for (i, label) in ["2-up", "Swipe", "Onion Skin", "Difference"]
                    .iter()
                    .enumerate()
                {
                    if ui.selectable_label(self.mode == i, *label).clicked() {
                        self.mode = i;
                    }
                }
            });
            ui.separator();
            if self.mode == 0 {
                ui.columns(2, |cols| {
                    for (i, col) in cols.iter_mut().enumerate() {
                        col.colored_label(
                            if i == 0 {
                                Color32::LIGHT_RED
                            } else {
                                Color32::LIGHT_GREEN
                            },
                            if i == 0 { "Deleted" } else { "Added" },
                        );
                        if let Some(texture) = &self.images[i] {
                            col.add(egui::Image::new(texture).max_size(egui::vec2(
                                col.available_width(),
                                col.available_height() - 32.0,
                            )));
                            col.weak(format!(
                                "W: {}px | H: {}px | Size: {:.2} KiB",
                                texture.size()[0],
                                texture.size()[1],
                                self.sizes[i] as f64 / 1024.0
                            ));
                        } else {
                            col.weak("File not present or preview unavailable");
                        }
                    }
                });
            } else if self.mode == 3 {
                self.prepare_difference(ui.ctx());
                if let Some(texture) = &self.difference {
                    ui.add(egui::Image::new(texture).max_size(ui.available_size()));
                } else {
                    ui.label("Difference requires two supported images with the same dimensions.");
                }
            } else if let (Some(old), Some(new)) = (&self.images[0], &self.images[1]) {
                ui.add(
                    egui::Slider::new(&mut self.blend, 0.0..=1.0).text(if self.mode == 1 {
                        "Position"
                    } else {
                        "Opacity"
                    }),
                );
                let size = old.size_vec2();
                let factor = (ui.available_width() / size.x)
                    .min((ui.available_height() / size.y).min(1.0))
                    .max(0.01);
                let (rect, _) = ui.allocate_exact_size(size * factor, egui::Sense::hover());
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                ui.painter().image(old.id(), rect, uv, Color32::WHITE);
                if self.mode == 1 {
                    let mut clip = rect;
                    clip.max.x = rect.left() + rect.width() * self.blend;
                    ui.painter()
                        .with_clip_rect(clip)
                        .image(new.id(), rect, uv, Color32::WHITE);
                } else {
                    ui.painter().image(
                        new.id(),
                        rect,
                        uv,
                        Color32::from_white_alpha((self.blend * 255.0) as u8),
                    );
                }
            } else {
                ui.label("This mode requires two supported images.");
            }
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .id_salt("unified-diff")
            .show_rows(ui, 18.0, self.lines.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for i in range {
                    let (kind, a, b, text) = &self.lines[i];
                    let fill = match kind {
                        '+' => {
                            if ui.visuals().dark_mode {
                                Color32::from_rgb(21, 57, 49)
                            } else {
                                Color32::from_rgb(216, 245, 229)
                            }
                        }
                        '-' => {
                            if ui.visuals().dark_mode {
                                Color32::from_rgb(65, 32, 47)
                            } else {
                                Color32::from_rgb(255, 228, 232)
                            }
                        }
                        '@' => ui.visuals().faint_bg_color,
                        _ => {
                            if ui.visuals().dark_mode {
                                Color32::from_rgb(21, 25, 29)
                            } else {
                                Color32::WHITE
                            }
                        }
                    };
                    egui::Frame::new().fill(fill).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(18.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(if *kind == '@' {
                                    text.clone()
                                } else {
                                    format!("{a:>5} {b:>5}  {kind}  {text}")
                                })
                                .monospace()
                                .size(12.0),
                            )
                            .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
                }
            });
    }
}
impl Desktop {
    pub(super) fn select_review_file(&mut self, index: usize, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let file = self.review.files[index].clone();
        let Some(repo) = &self.repo else {
            return;
        };
        let root = repo.root.clone();
        self.review.selected = Some(index);
        self.review.binary_sample = None;
        self.review.lines.clear();
        self.review.images = [None, None];
        self.review.message = "Loading…".into();
        self.run(ctx.clone(), move || {
            Ok(
                match repository::committed_file(&root, file.before.as_deref()).and_then(|before| {
                    Ok((
                        before,
                        repository::committed_file(&root, file.after.as_deref())?,
                    ))
                }) {
                    Ok((before, after)) => Reply::FileVersions(before, after),
                    Err(error) => Reply::PreviewUnavailable(error),
                },
            )
        });
    }
    pub(super) fn history_content(&mut self, ui: &mut egui::Ui, index: usize) {
        let commit = self.commits[index].clone();
        self.commit_inspector(ui, &commit);
    }
    pub(super) fn commit_inspector(&mut self, ui: &mut egui::Ui, commit: &Commit) {
        ui.strong(&commit.summary);
        ui.horizontal(|ui| {
            ui.label(&commit.author);
            ui.monospace(&commit.id[..7]);
            if ui.small_button("Copy SHA").clicked() {
                ui.ctx().copy_text(commit.id.clone());
            }
        });
        self.review_files(ui);
    }
    pub(super) fn review_files(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let mut clicked = None;
        let width = ui.available_width();
        let mut file_list = |ui: &mut egui::Ui| {
            ui.strong(format!("{} changed files", self.review.files.len()));
            if self.review.files.len() > 1 {
                ui.add(
                    egui::TextEdit::singleline(&mut self.review.file_filter)
                        .hint_text("Filter changed files")
                        .desired_width(f32::INFINITY),
                );
            }
            let query = self.review.file_filter.to_lowercase();
            let matches = (!query.is_empty()).then(|| {
                self.review
                    .files
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.path.to_lowercase().contains(&query))
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>()
            });
            if matches.as_ref().is_some_and(Vec::is_empty) {
                ui.label("No matching files");
            }

            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("commit-file-rows")
                .auto_shrink([false, false])
                .show_rows(
                    ui,
                    42.0,
                    matches.as_ref().map_or(self.review.files.len(), Vec::len),
                    |ui, rows| {
                        for row in rows {
                            let i = matches.as_ref().map_or(row, |indices| indices[row]);
                            let file = &self.review.files[i];
                            let (dir, name) =
                                file.path.rsplit_once('/').unwrap_or(("", &file.path));
                            let detail = if dir.is_empty() {
                                file.kind.to_owned()
                            } else {
                                format!("{} · {dir}", file.kind)
                            };
                            if Self::list_row(
                                ui,
                                &format!("{name}\n{detail}"),
                                self.review.selected == Some(i),
                            )
                            .on_hover_text(&file.path)
                            .clicked()
                            {
                                clicked = Some(i);
                            }
                        }
                    },
                );
        };
        if width < 660.0 {
            let height = (ui.available_height() * 0.32).clamp(90.0, 200.0);
            egui::TopBottomPanel::top("compact-commit-files")
                .exact_height(height)
                .show_inside(ui, &mut file_list);
        } else {
            egui::SidePanel::left("commit-files")
                .width_range(220.0..=(width * 0.5).min(560.0))
                .default_width((width * 0.32).clamp(220.0, 420.0))
                .resizable(true)
                .show_inside(ui, &mut file_list);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(8).fill(if self.dark {
                Color32::from_rgb(21, 25, 29)
            } else {
                Color32::WHITE
            }))
            .show_inside(ui, |ui| {
                if let Some(i) = self.review.selected {
                    let path = self.review.files[i].path.clone();
                    ui.horizontal(|ui| {
                        left_cell(
                            ui,
                            [(ui.available_width() - 104.0).max(36.0), 24.0],
                            egui::Label::new(RichText::new(&path).strong())
                                .truncate()
                                .halign(egui::Align::Min),
                        )
                        .on_hover_text(&path);
                        if ui
                            .add_enabled(self.pending.is_none(), egui::Button::new("File history"))
                            .clicked()
                        {
                            self.open_graph_for(ui.ctx(), Some(path));
                        }
                    });
                    ui.separator();
                }
                self.review.show(ui);
            });
        if let Some(i) = clicked {
            self.select_review_file(i, ui.ctx());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_versions_load_and_all_comparison_modes_render() {
        let encode = |color| {
            let image = image::RgbaImage::from_pixel(16, 12, image::Rgba(color));
            let mut out = std::io::Cursor::new(Vec::new());
            image.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let ctx = egui::Context::default();
        let mut review = Review::default();
        review.load(&ctx, encode([255, 0, 0, 255]), encode([0, 255, 0, 255]));
        assert!(review.images.iter().all(Option::is_some));
        assert!(review.difference.is_none());
        for mode in 0..4 {
            review.mode = mode;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| review.show(ui));
            });
        }
        assert!(review.difference.is_some());
        review.load(&ctx, b"\0binary".to_vec(), b"\0other".to_vec());
        assert!(review.images.iter().all(Option::is_none));
        assert_eq!(review.binary_sample.unwrap()[1], b"\0other");
    }
    #[test]
    fn diff_preserves_context_and_line_numbers() {
        let mut review = Review::default();
        review.load(
            &egui::Context::default(),
            b"one\nold\nthree\n".to_vec(),
            b"one\nnew\nthree\n".to_vec(),
        );
        assert!(review
            .lines
            .iter()
            .any(|(k, a, b, t)| *k == '-' && a == "2" && b.is_empty() && t == "old"));
        assert!(review
            .lines
            .iter()
            .any(|(k, a, b, t)| *k == '+' && a.is_empty() && b == "2" && t == "new"));
        assert!(review
            .lines
            .iter()
            .any(|(k, a, b, t)| *k == ' ' && a == "3" && b == "3" && t == "three"));
    }
}
