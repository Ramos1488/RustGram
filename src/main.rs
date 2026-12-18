#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backend;
mod settings;

use backend::{ChatInfo, Cmd, Event, MsgInfo};
use eframe::egui;
use settings::{is_rust_verified, Modes};
use std::collections::HashMap;
use std::sync::{atomic::Ordering, mpsc};
use tokio::sync::mpsc::UnboundedSender;

#[derive(PartialEq)]
enum Stage {
    Connecting,
    Phone,
    Code,
    Password,
    Chats,
}

struct App {
    stage: Stage,
    cmd: UnboundedSender<Cmd>,
    events: mpsc::Receiver<Event>,
    modes: Modes,
    streamer: bool,
    input: String,
    chats: Vec<ChatInfo>,
    history: HashMap<i64, Vec<MsgInfo>>,
    current: Option<usize>,
    draft: String,
    error: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (cmd, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
        let (ev_tx, events) = mpsc::channel();
        let modes = Modes::default();
        let (ctx, m) = (cc.egui_ctx.clone(), modes.clone());
        let tx = ev_tx.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
            if let Err(e) = rt.block_on(backend::run(cmd_rx, ev_tx, ctx.clone(), m)) {
                let _ = tx.send(Event::Error(e.to_string()));
                ctx.request_repaint();
            }
        });
        Self {
            stage: Stage::Connecting,
            cmd,
            events,
            modes,
            streamer: false,
            input: String::new(),
            chats: vec![],
            history: HashMap::new(),
            current: None,
            draft: String::new(),
            error: String::new(),
        }
    }

    fn pump(&mut self) {
        while let Ok(e) = self.events.try_recv() {
            match e {
                Event::NeedPhone => self.stage = Stage::Phone,
                Event::NeedCode => self.stage = Stage::Code,
                Event::NeedPassword => self.stage = Stage::Password,
                Event::LoggedIn => self.stage = Stage::Chats,
                Event::Chats(c) => self.chats = c,
                Event::History(id, h) => {
                    self.history.insert(id, h);
                }
                Event::NewMessage(id, m) => self.history.entry(id).or_default().push(m),
                Event::Error(e) => self.error = e,
            }
        }
    }

    fn name(&self, real: &str, idx: usize) -> String {
        if self.streamer { format!("Chat {}", idx + 1) } else { real.to_string() }
    }

    fn login_ui(&mut self, ui: &mut egui::Ui) {
        let (label, hint, mask) = match self.stage {
            Stage::Phone => ("Phone number", "+1234567890", self.streamer),
            Stage::Code => ("Login code", "12345", false),
            Stage::Password => ("2FA password", "", true),
            _ => {
                ui.label("Connecting…");
                return;
            }
        };
        ui.label(label);
        let r = ui.add(egui::TextEdit::singleline(&mut self.input).hint_text(hint).password(mask));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) || ui.button("Next").clicked() {
            let v = std::mem::take(&mut self.input);
            let _ = self.cmd.send(match self.stage {
                Stage::Phone => Cmd::Phone(v),
                Stage::Code => Cmd::Code(v),
                _ => Cmd::Password(v),
            });
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump();

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("RustGram");
                ui.separator();
                let mut ghost = self.modes.ghost.load(Ordering::Relaxed);
                if ui.checkbox(&mut ghost, "👻 Ghost").changed() {
                    self.modes.ghost.store(ghost, Ordering::Relaxed);
                    let _ = self.cmd.send(Cmd::GhostChanged);
                }
                ui.checkbox(&mut self.streamer, "🎥 Streamer");
                if !self.error.is_empty() {
                    ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
                }
            });
        });

        if self.stage != Stage::Chats {
            egui::CentralPanel::default().show(ctx, |ui| self.login_ui(ui));
            return;
        }

        egui::SidePanel::left("chats").min_width(240.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for i in 0..self.chats.len() {
                    let label = self.name(&self.chats[i].name, i);
                    if ui.selectable_label(self.current == Some(i), label).clicked() {
                        self.current = Some(i);
                        let _ = self.cmd.send(Cmd::OpenChat(self.chats[i].packed));
                    }
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let Some(i) = self.current else {
                ui.label("Select a chat");
                return;
            };
            let chat = self.chats[i].clone();
            egui::TopBottomPanel::bottom("composer").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.draft).desired_width(f32::INFINITY));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.draft.trim().is_empty() {
                        let text = std::mem::take(&mut self.draft);
                        let _ = self.cmd.send(Cmd::Send(chat.packed, text));
                        r.request_focus();
                    }
                });
            });
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for m in self.history.get(&chat.id).into_iter().flatten() {
                    ui.horizontal_wrapped(|ui| {
                        let who = if self.streamer { "•••".to_string() } else { m.sender.clone() };
                        ui.strong(who);
                        if m.sender_id.is_some_and(is_rust_verified) {
                            ui.colored_label(egui::Color32::from_rgb(222, 99, 40), "✔ Rust Verified");
                        }
                        // Streamer mode: message text is hidden until hovered.
                        let shown = if self.streamer { "••••••••".to_string() } else { m.text.clone() };
                        let r = ui.label(shown);
                        if self.streamer {
                            r.on_hover_text(&m.text);
                        }
                    });
                }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "RustGram",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 650.0]),
            ..Default::default()
        },
        Box::new(|cc| Box::new(App::new(cc))),
    )
}
