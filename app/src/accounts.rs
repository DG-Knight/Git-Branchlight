use super::*;
use std::io::Read;

#[derive(Default)]
pub(super) struct Accounts {
    profiles: Vec<Profile>,
    inbox: Option<mpsc::Receiver<Event>>,
    error: String,
    listed: bool,
    confirm: Option<String>,
}
struct Profile {
    login: String,
    name: Option<String>,
    avatar: Option<egui::TextureHandle>,
}
enum Event {
    List(Result<Vec<String>, String>),
    ActionError(String),
    Profile(String, Option<String>, Option<egui::ColorImage>),
}
enum Action {
    List,
    Login,
    Logout(String),
}

fn public_profile(client: &reqwest::blocking::Client, login: &str) -> Option<Event> {
    let get = |url: &str, limit: usize| -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        client
            .get(url)
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes.len() <= limit).then_some(bytes)
    };
    let json: serde_json::Value = serde_json::from_slice(&get(
        &format!("https://api.github.com/users/{login}"),
        65536,
    )?)
    .ok()?;
    let name = json["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned);
    let avatar = json["id"].as_u64().and_then(|id| {
        let bytes = get(
            &format!("https://avatars.githubusercontent.com/u/{id}?s=80"),
            512 * 1024,
        )?;
        let dimensions = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?;
        if dimensions.0.max(dimensions.1) > 512 {
            return None;
        }
        let img = image::load_from_memory(&bytes)
            .ok()?
            .thumbnail(80, 80)
            .into_rgba8();
        Some(egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ))
    });
    Some(Event::Profile(login.into(), name, avatar))
}
impl Accounts {
    pub(super) fn refresh(&mut self, ctx: &egui::Context) {
        self.start(ctx, Action::List);
    }
    fn start(&mut self, ctx: &egui::Context, action: Action) {
        self.confirm = None;
        self.error.clear();
        let (tx, rx) = mpsc::channel();
        self.inbox = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            use branchlight::git_actions::{git, login};
            let root = std::env::temp_dir();
            let result = match action {
                Action::List => Ok(()),
                Action::Login => login(),
                Action::Logout(user) => git(
                    &root,
                    &[
                        "credential-manager",
                        "github",
                        "logout",
                        &user,
                        "--url",
                        "https://github.com",
                        "--no-ui",
                    ],
                )
                .map(|_| ()),
            };
            if let Err(error) = result {
                if tx.send(Event::ActionError(error)).is_err() {
                    return;
                }
            }
            let accounts = git(
                &root,
                &[
                    "credential-manager",
                    "github",
                    "list",
                    "--url",
                    "https://github.com",
                    "--no-ui",
                ],
            )
            .map(|s| {
                s.lines()
                    .map(str::trim)
                    .filter(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    })
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            });
            let names = accounts.as_ref().cloned().unwrap_or_default();
            if tx.send(Event::List(accounts)).is_err() {
                return;
            }
            ctx.request_repaint();
            if let Ok(client) = reqwest::blocking::Client::builder()
                .user_agent("Branchlight")
                .timeout(Duration::from_secs(4))
                .build()
            {
                for login in names {
                    if let Some(event) = public_profile(&client, &login) {
                        if tx.send(event).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                }
            }
            drop(tx);
            ctx.request_repaint();
        });
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.inbox {
            loop {
                match rx.try_recv() {
                    Ok(Event::ActionError(error)) => self.error = error,
                    Ok(Event::List(Ok(names))) => {
                        self.listed = true;
                        self.profiles = names
                            .into_iter()
                            .map(|login| Profile {
                                login,
                                name: None,
                                avatar: None,
                            })
                            .collect();
                    }
                    Ok(Event::List(Err(e))) => {
                        self.listed = false;
                        self.profiles.clear();
                        self.error = e;
                    }
                    Ok(Event::Profile(login, name, image)) => {
                        if let Some(p) = self.profiles.iter_mut().find(|p| p.login == login) {
                            p.name = name;
                            p.avatar = image.map(|image| {
                                ui.ctx()
                                    .load_texture(&login, image, egui::TextureOptions::LINEAR)
                            });
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.inbox = None;
                        break;
                    }
                }
            }
        }
        ui.heading("GitHub.com");
        let ready = self.inbox.is_none();
        let mut action = None;
        for profile in &self.profiles {
            ui.add_space(6.0);
            ui.group(|ui| {
                ui.set_width((ui.available_width() - 2.0).max(230.0));
                ui.horizontal(|ui| {
                    if let Some(texture) = &profile.avatar {
                        ui.add(
                            egui::Image::new(texture)
                                .fit_to_exact_size(egui::vec2(40.0, 40.0))
                                .corner_radius(20),
                        );
                    } else {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            19.0,
                            ui.visuals().selection.bg_fill,
                        );
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            profile.login[..1].to_ascii_uppercase(),
                            egui::FontId::proportional(20.0),
                            ui.visuals().text_color(),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(profile.name.as_deref().unwrap_or(&profile.login))
                                .strong(),
                        );
                        ui.hyperlink_to(
                            format!("@{}", profile.login),
                            format!("https://github.com/{}", profile.login),
                        );
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Signed in on this device");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(ready, egui::Button::new("Sign out"))
                            .clicked()
                        {
                            self.confirm = Some(profile.login.clone());
                        }
                    });
                });
            });
        }
        if let Some(login) = self.confirm.clone() {
            ui.label(format!("Remove @{login} from Git Credential Manager? Other Git apps on this device may ask you to sign in again."));
            ui.horizontal(|ui| {
                if ui.button("Sign out account").clicked() {
                    action = Some(Action::Logout(login));
                }
                if ui.button("Keep account").clicked() {
                    self.confirm = None;
                }
            });
        } else {
            if !self.error.is_empty() {
                ui.label("Could not read or update GitHub accounts on this device.");
                ui.collapsing("Error details", |ui| {
                    ui.label(&self.error);
                });
            } else if self.listed && self.profiles.is_empty() {
                ui.label("Sign in to access your private repositories.");
            }
            if !ready {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Loading account information…");
                });
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        ready,
                        design::primary(if self.profiles.is_empty() {
                            "Sign in with GitHub"
                        } else {
                            "Add GitHub.com account"
                        }),
                    )
                    .clicked()
                {
                    action = Some(Action::Login);
                }
                if ui
                    .add_enabled(ready, egui::Button::new("Refresh"))
                    .clicked()
                {
                    action = Some(Action::List);
                }
            });
        }
        if let Some(action) = action {
            self.start(ui.ctx(), action);
        }
    }
    pub(super) fn is_busy(&self) -> bool {
        self.inbox.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_card_uses_listed_identity_and_clears_it_after_logout() {
        let ctx = egui::Context::default();
        let (tx, rx) = mpsc::channel();
        let mut accounts = Accounts {
            inbox: Some(rx),
            ..Default::default()
        };
        let frame = |accounts: &mut Accounts| {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| accounts.show(ui));
            });
        };
        tx.send(Event::List(Ok(vec!["sample-user".into()])))
            .unwrap();
        tx.send(Event::Profile(
            "sample-user".into(),
            Some("Sample Name".into()),
            Some(egui::ColorImage::new([4, 4], Color32::RED)),
        ))
        .unwrap();
        frame(&mut accounts);
        assert_eq!(accounts.profiles[0].name.as_deref(), Some("Sample Name"));
        assert!(accounts.profiles[0].avatar.is_some());
        tx.send(Event::List(Ok(vec![]))).unwrap();
        frame(&mut accounts);
        assert!(accounts.profiles.is_empty() && accounts.listed);
        tx.send(Event::List(Err("Store unavailable".into())))
            .unwrap();
        frame(&mut accounts);
        assert!(!accounts.listed);
        assert_eq!(accounts.error, "Store unavailable");
    }
}
