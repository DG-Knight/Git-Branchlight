use super::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Default)]
pub(super) struct Explorer {
    pub active: bool,
    pub data: Option<Vec<Row>>,
    selected: Option<usize>,
    base: Option<usize>,
    query: String,
    pub file: Option<String>,
}

pub(super) struct Row {
    commit: Commit,
    labels: String,
    parents: Vec<gix::ObjectId>,
    date: String,
    timestamp: i64,
    lane: usize,
    through: Vec<usize>,
    outgoing: Vec<usize>,
    incoming: bool,
}

pub(super) fn read(
    path: &std::path::Path,
    file: Option<&str>,
) -> Result<Vec<Row>, Box<dyn std::error::Error + Send + Sync>> {
    let repo = gix::open(path)?;
    let mut tips = BTreeSet::new();
    let mut refs: BTreeMap<_, Vec<String>> = BTreeMap::new();
    if let Some(head) = repo.head()?.id() {
        tips.insert(head.detach());
        refs.entry(head.detach()).or_default().push("HEAD".into());
    }
    for item in repo.references()?.all()? {
        let mut reference = item?;
        let name = reference.name().as_bstr().to_string();
        let label = if let Some(name) = name.strip_prefix("refs/heads/") {
            name.to_string()
        } else if let Some(name) = name.strip_prefix("refs/remotes/") {
            if name.ends_with("/HEAD") {
                continue;
            }
            name.to_string()
        } else if let Some(name) = name.strip_prefix("refs/tags/") {
            format!("tag: {name}")
        } else {
            continue;
        };
        let Ok(commit) = reference.peel_to_commit() else {
            continue;
        };
        tips.insert(commit.id);
        refs.entry(commit.id).or_default().push(label);
    }
    let mut entries = BTreeMap::new();
    for item in repo.rev_walk(tips).all()?.take(repository::HISTORY_LIMIT) {
        let obj = item?.object()?;
        if let Some(file) = file {
            let entry =
                |commit: &gix::Commit<'_>| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
                    Ok(commit
                        .tree()?
                        .lookup_entry_by_path(file)?
                        .map(|e| (e.mode(), e.object_id())))
                };
            let before = match obj.parent_ids().next() {
                Some(id) => entry(&repo.find_commit(id)?)?,
                None => None,
            };
            if entry(&obj)? == before {
                continue;
            }
        }
        let time = obj.time()?;
        let row = Row {
            commit: Commit {
                id: obj.id.to_string(),
                summary: obj
                    .message_raw()?
                    .to_string()
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
                author: obj.author()?.name.to_string(),
            },
            labels: refs.remove(&obj.id).unwrap_or_default().join(" · "),
            parents: obj.parent_ids().map(|id| id.detach()).collect(),
            date: time.format(gix::date::time::format::SHORT),
            timestamp: time.seconds,
            lane: 0,
            through: vec![],
            outgoing: vec![],
            incoming: false,
        };
        entries.insert(obj.id, row);
    }
    Ok(layout(entries))
}

// Order the bounded subgraph child-first even when a parent's clock is ahead.
fn layout(mut entries: BTreeMap<gix::ObjectId, Row>) -> Vec<Row> {
    let mut children = HashMap::new();
    for row in entries.values() {
        for p in &row.parents {
            *children.entry(*p).or_insert(0usize) += 1;
        }
    }
    let mut ready: BTreeSet<_> = entries
        .iter()
        .filter(|(id, _)| !children.contains_key(*id))
        .map(|(id, r)| (r.timestamp, *id))
        .collect();
    let mut lanes: Vec<Option<gix::ObjectId>> = vec![];
    let mut rows = Vec::with_capacity(entries.len());
    while let Some((_, id)) = ready.pop_last() {
        let mut row = entries.remove(&id).unwrap();
        let incoming = lanes.iter().position(|v| *v == Some(id));
        row.incoming = incoming.is_some();
        row.lane = incoming.unwrap_or_else(|| free_lane(&mut lanes));
        lanes[row.lane] = None;
        row.through = lanes
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.map(|_| i))
            .collect();
        for (n, p) in row.parents.iter().enumerate() {
            let Some(parent) = entries.get(p) else {
                continue;
            };
            let count = children.get_mut(p).unwrap();
            *count -= 1;
            if *count == 0 {
                ready.insert((parent.timestamp, *p));
            }
            let lane = lanes
                .iter()
                .position(|v| *v == Some(*p))
                .unwrap_or_else(|| {
                    if n == 0 {
                        row.lane
                    } else {
                        free_lane(&mut lanes)
                    }
                });
            lanes[lane] = Some(*p);
            row.outgoing.push(lane);
        }
        rows.push(row);
    }
    rows
}

fn free_lane(lanes: &mut Vec<Option<gix::ObjectId>>) -> usize {
    lanes.iter().position(Option::is_none).unwrap_or_else(|| {
        lanes.push(None);
        lanes.len() - 1
    })
}

impl Desktop {
    pub(super) fn open_graph(&mut self, ctx: &egui::Context) {
        self.open_graph_for(ctx, None);
    }
    pub(super) fn open_graph_for(&mut self, ctx: &egui::Context, file: Option<String>) {
        let Some(repo) = &self.repo else { return };
        if self.pending.is_some() {
            return;
        }
        let root = repo.root.clone();
        self.comparison = None;
        self.graph = Explorer {
            active: true,
            file: file.clone(),
            ..Default::default()
        };
        self.branches = false;
        self.history = false;
        self.selected = None;
        self.review = Default::default();
        self.repository_list = false;
        self.run(ctx.clone(), move || {
            read(&root, file.as_deref())
                .map(Reply::Graph)
                .map_err(|e| e.to_string())
        });
    }
    pub(super) fn graph_panel(&mut self, ctx: &egui::Context) {
        let mut clicked = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(r, 8, ui.visuals().selection.bg_fill);
                icons::draw(ui, r.center(), "branch");
                ui.heading(if self.graph.file.is_some() {
                    "File history"
                } else {
                    "Commit graph"
                });
                if self.graph.file.is_some() && ui.button("Commit graph").clicked() {
                    self.open_graph(ctx);
                }
                if ui.button("Changes").clicked() {
                    self.set_history(false);
                }
                if ui.button("History").clicked() {
                    self.set_history(true);
                }
            });
            ui.add_space(6.0);
            if !self.graph.active {
                return;
            }
            if let Some(file) = &self.graph.file {
                ui.strong(file);
                ui.weak("First-parent changes at this path within the 300-commit graph window");
            }
            let Some(rows) = &self.graph.data else {
                if self.pending.is_some() {
                    ui.spinner();
                } else if ui.button("Retry").clicked() {
                    self.open_graph_for(ctx, self.graph.file.clone());
                }
                return;
            };
            ui.horizontal(|ui| {
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.graph.query)
                        .hint_text("Find branch, tag, author, message or SHA")
                        .desired_width(320.0),
                );
                if std::mem::take(&mut self.focus_filter) {
                    search.request_focus();
                }
                ui.weak(format!(
                    "{} commits shown · limit {}",
                    rows.len(),
                    repository::HISTORY_LIMIT
                ));
            });
            if rows.is_empty() {
                ui.label(if self.graph.file.is_some() {
                    "No changes to this path in the displayed history."
                } else {
                    "No commits yet."
                });
                return;
            }
            if let Some(base) = self.graph.base {
                ui.horizontal(|ui| {
                    ui.strong(format!("Comparing from {}", &rows[base].commit.id[..7]));
                    ui.label("Select a destination commit");
                    if ui.small_button("Cancel comparison").clicked() {
                        self.graph.base = None;
                        self.graph.selected = None;
                    }
                });
            }
            let q = self.graph.query.trim().to_lowercase();
            let matches = |r: &Row| {
                q.is_empty()
                    || [&r.labels, &r.commit.summary, &r.commit.author, &r.commit.id]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
            };
            let filtered = (!q.is_empty()).then(|| {
                rows.iter()
                    .enumerate()
                    .filter(|(_, r)| matches(r))
                    .map(|(i, _)| i)
                    .collect::<Vec<_>>()
            });
            let count = filtered.as_ref().map_or(rows.len(), Vec::len);
            if count == 0 {
                ui.label("No matching commits.");
            }
            let selected = self.graph.selected;
            let max_height = if selected.is_some() {
                (ui.available_height() * 0.43).max(90.0)
            } else {
                ui.available_height()
            };
            ui.separator();
            let max_lane = rows.iter().map(|r| r.lane).max().unwrap_or(0);
            let graph_width = if filtered.is_none() && self.graph.file.is_none() {
                16.0 + 12.0 * max_lane as f32
            } else {
                0.0
            };
            let message_width = (ui.available_width() - graph_width - 480.0).clamp(225.0, 800.0);
            egui::ScrollArea::both()
                .id_salt("graph-rows")
                .max_height(max_height)
                .auto_shrink([false, true])
                .show_rows(ui, 24.0, count + 1, |ui, range| {
                    for display in range {
                        if display == 0 {
                            ui.horizontal(|ui| {
                                if graph_width > 0.0 {
                                    ui.allocate_exact_size(
                                        egui::vec2(graph_width, 24.0),
                                        egui::Sense::hover(),
                                    );
                                }
                                for (label, w) in [
                                    ("BRANCH / TAG", 140.0),
                                    ("SHA", 66.0),
                                    ("COMMIT", message_width),
                                    ("AUTHOR", 120.0),
                                    ("DATE", 90.0),
                                ] {
                                    cell(
                                        ui,
                                        w,
                                        RichText::new(label)
                                            .small()
                                            .strong()
                                            .color(design::accent(ui)),
                                    );
                                }
                            });
                            continue;
                        }
                        let i = display - 1;
                        let idx = filtered.as_ref().map_or(i, |v| v[i]);
                        let r = &rows[idx];
                        ui.horizontal(|ui| {
                            if graph_width > 0.0 {
                                draw_lanes(ui, r, max_lane);
                            }
                            cell(
                                ui,
                                140.0,
                                RichText::new(&r.labels).color(ui.visuals().hyperlink_color),
                            )
                            .on_hover_text(&r.labels);
                            let sha = cell(ui, 66.0, RichText::new(&r.commit.id[..7]).monospace());
                            sha.context_menu(|ui| {
                                if Self::item(ui, "copy", "Copy full SHA", true) {
                                    ui.ctx().copy_text(r.commit.id.clone());
                                }
                            });
                            let summary = if r.commit.summary.is_empty() {
                                "(empty commit message)"
                            } else {
                                &r.commit.summary
                            };
                            if left_cell(
                                ui,
                                [message_width, 24.0],
                                egui::Button::new(summary)
                                    .min_size(egui::vec2(message_width, 24.0))
                                    .frame(false)
                                    .selected(selected == Some(idx))
                                    .truncate(),
                            )
                            .on_hover_text(summary)
                            .clicked()
                            {
                                clicked = Some(idx);
                            }
                            cell(ui, 120.0, RichText::new(&r.commit.author))
                                .on_hover_text(&r.commit.author);
                            cell(ui, 90.0, RichText::new(&r.date).weak());
                        });
                    }
                });
            if let Some(i) = selected {
                let commit = rows[i].commit.clone();
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.small_button("Close details").clicked() {
                        self.graph.selected = None;
                    }
                    if let Some(base) = self.graph.base {
                        ui.strong(format!(
                            "{} → {}",
                            &rows[base].commit.id[..7],
                            &commit.id[..7]
                        ));
                    } else if ui
                        .add_enabled(
                            self.pending.is_none(),
                            egui::Button::new("Compare from this commit"),
                        )
                        .clicked()
                    {
                        self.graph.base = Some(i);
                        self.graph.selected = None;
                    }
                });
                if self.graph.selected.is_none() {
                    return;
                }
                self.commit_inspector(ui, &commit);
            }
        });
        if let Some(i) = clicked {
            if self.pending.is_none() {
                let rows = self.graph.data.as_ref().unwrap();
                let id = rows[i].commit.id.clone();
                let base = self.graph.base.map(|i| rows[i].commit.id.clone());
                let root = self.repo.as_ref().unwrap().root.clone();
                self.graph.selected = Some(i);
                self.review = Default::default();
                self.run(ctx.clone(), move || {
                    match base {
                        Some(base) => repository::compare_commits(&root, &base, &id),
                        None => repository::commit_files(&root, &id),
                    }
                    .map(Reply::Detail)
                });
            }
        }
    }
}

fn cell(ui: &mut egui::Ui, width: f32, text: RichText) -> egui::Response {
    left_cell(ui, [width, 24.0], egui::Label::new(text).truncate())
}

fn draw_lanes(ui: &mut egui::Ui, r: &Row, max: usize) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(16.0 + (max as f32) * 12.0, 24.0),
        egui::Sense::hover(),
    );
    let colors = [
        Color32::from_rgb(60, 188, 161),
        Color32::from_rgb(208, 117, 45),
        Color32::from_rgb(118, 138, 220),
        Color32::from_rgb(167, 120, 212),
    ];
    let x = |n: usize| rect.left() + 8.0 + n as f32 * 12.0;
    let paint = ui.painter();
    let mid = rect.center().y;
    let gap = ui.spacing().item_spacing.y / 2.0;
    let top = rect.top() - gap;
    let bottom = rect.bottom() + gap;
    let line = |a: usize, y: f32, b: usize, z: f32| {
        paint.line_segment(
            [egui::pos2(x(a), y), egui::pos2(x(b), z)],
            egui::Stroke::new(1.8, colors[b % colors.len()]),
        )
    };
    for &n in &r.through {
        line(n, top, n, bottom);
    }
    if r.incoming {
        line(r.lane, top, r.lane, mid);
    }
    for &n in &r.outgoing {
        line(r.lane, mid, n, bottom);
    }
    paint.circle_filled(
        egui::pos2(x(r.lane), mid),
        4.0,
        colors[r.lane % colors.len()],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_forks_merges_and_exact_file_history() {
        let dir = std::env::temp_dir().join(format!("branchlight-graph-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let repo = gix::init(&dir).unwrap();
        assert!(read(&dir, None).unwrap().is_empty());
        let head = repo.head_name().unwrap().unwrap().to_string();
        let mut tree = repo
            .edit_tree(gix::ObjectId::empty_tree(repo.object_hash()))
            .unwrap();
        let file = repo.write_blob(b"base").unwrap().detach();
        tree.upsert("readme", gix::objs::tree::EntryKind::Blob, file)
            .unwrap();
        let base_tree = tree.write().unwrap().detach();
        let write = |branch: &str, msg: &str, tree: gix::ObjectId, parents: Vec<gix::ObjectId>| {
            let sig = gix::actor::Signature {
                name: "Tester".into(),
                email: "test@example.invalid".into(),
                time: gix::date::Time::now_utc(),
            };
            repo.commit_as(
                sig.to_ref(&mut Default::default()),
                sig.to_ref(&mut Default::default()),
                branch,
                msg,
                tree,
                parents,
            )
            .unwrap()
            .detach()
        };
        let base = write(&head, "base", base_tree, vec![]);
        let other = repo.write_blob(b"feature").unwrap().detach();
        tree.upsert("feature", gix::objs::tree::EntryKind::Blob, other)
            .unwrap();
        let feature_tree = tree.write().unwrap().detach();
        let side = write(
            "refs/heads/feature",
            "feature work",
            feature_tree,
            vec![base],
        );
        let main = write(&head, "main work", base_tree, vec![base]);
        write(&head, "merge", feature_tree, vec![main, side]);
        let diff = repository::compare_commits(&dir, &main.to_string(), &side.to_string()).unwrap();
        assert_eq!(
            (diff.len(), diff[0].kind, diff[0].path.as_str()),
            (1, "Added", "feature")
        );
        assert_eq!(
            repository::compare_commits(&dir, &side.to_string(), &main.to_string()).unwrap()[0]
                .kind,
            "Deleted"
        );
        let rows = read(&dir, None).unwrap();
        assert_eq!(rows.len(), 4);
        assert!(rows[0].labels.contains("HEAD"));
        assert_eq!(rows[0].outgoing.len(), 2);
        assert_ne!(rows[0].outgoing[0], rows[0].outgoing[1]);
        assert_eq!(rows.last().unwrap().commit.summary, "base");
        assert!(rows
            .iter()
            .any(|r| r.labels == "feature" && r.commit.summary == "feature work"));
        let history = read(&dir, Some("feature")).unwrap();
        assert_eq!(
            history
                .iter()
                .map(|r| r.commit.summary.as_str())
                .collect::<Vec<_>>(),
            ["merge", "feature work"]
        );
        assert!(read(&dir, Some("missing")).unwrap().is_empty());
        drop(tree);
        drop(repo);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
