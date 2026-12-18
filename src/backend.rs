use crate::settings::Modes;
use grammers_client::{types::PackedChat, Client, Config, SignInError, Update};
use grammers_session::Session;
use grammers_tl_types as tl;
use std::sync::{atomic::Ordering, mpsc::Sender};
use tokio::sync::mpsc::UnboundedReceiver;

const SESSION_FILE: &str = "rustgram.session";

#[derive(Clone)]
pub struct ChatInfo {
    pub id: i64,
    pub name: String,
    pub packed: PackedChat,
}

#[derive(Clone)]
pub struct MsgInfo {
    pub sender_id: Option<i64>,
    pub sender: String,
    pub text: String,
    pub outgoing: bool,
}

pub enum Cmd {
    Phone(String),
    Code(String),
    Password(String),
    OpenChat(PackedChat),
    Send(PackedChat, String),
    GhostChanged,
}

pub enum Event {
    NeedPhone,
    NeedCode,
    NeedPassword,
    LoggedIn,
    Chats(Vec<ChatInfo>),
    History(i64, Vec<MsgInfo>),
    NewMessage(i64, MsgInfo),
    Error(String),
}

fn to_info(m: &grammers_client::types::Message) -> MsgInfo {
    let s = m.sender();
    MsgInfo {
        sender_id: s.as_ref().map(|c| c.id()),
        sender: s.map(|c| c.name().to_string()).unwrap_or_default(),
        text: m.text().to_string(),
        outgoing: m.outgoing(),
    }
}

/// Runtime env var wins; otherwise the value baked in at build time (GitHub Actions secrets).
fn credential(name: &str, built_in: Option<&'static str>) -> anyhow::Result<String> {
    std::env::var(name)
        .ok()
        .or(built_in.map(String::from))
        .filter(|v| !v.is_empty())
        .ok_or_else(|| anyhow::anyhow!("{name} is not set"))
}

async fn wait<T>(rx: &mut UnboundedReceiver<Cmd>, f: impl Fn(Cmd) -> Option<T>) -> Option<T> {
    while let Some(c) = rx.recv().await {
        if let Some(v) = f(c) {
            return Some(v);
        }
    }
    None
}

pub async fn run(
    mut rx: UnboundedReceiver<Cmd>,
    tx: Sender<Event>,
    ctx: eframe::egui::Context,
    modes: Modes,
) -> anyhow::Result<()> {
    let send = |e: Event| {
        let _ = tx.send(e);
        ctx.request_repaint();
    };

    let api_id: i32 = credential("RUSTGRAM_API_ID", option_env!("RUSTGRAM_API_ID"))?.parse()?;
    let api_hash = credential("RUSTGRAM_API_HASH", option_env!("RUSTGRAM_API_HASH"))?;

    let client = Client::connect(Config {
        session: Session::load_file_or_create(SESSION_FILE)?,
        api_id,
        api_hash,
        params: Default::default(),
    })
    .await?;

    if !client.is_authorized().await? {
        send(Event::NeedPhone);
        let phone = wait(&mut rx, |c| if let Cmd::Phone(p) = c { Some(p) } else { None })
            .await
            .unwrap_or_default();
        let token = client.request_login_code(&phone).await?;
        send(Event::NeedCode);
        loop {
            let code = wait(&mut rx, |c| if let Cmd::Code(p) = c { Some(p) } else { None })
                .await
                .unwrap_or_default();
            match client.sign_in(&token, &code).await {
                Ok(_) => break,
                Err(SignInError::PasswordRequired(pt)) => {
                    send(Event::NeedPassword);
                    let pw = wait(&mut rx, |c| if let Cmd::Password(p) = c { Some(p) } else { None })
                        .await
                        .unwrap_or_default();
                    client.check_password(pt, pw).await.map_err(|e| anyhow::anyhow!("{e:?}"))?;
                    break;
                }
                Err(SignInError::InvalidCode) => send(Event::Error("Wrong code".into())),
                Err(e) => return Err(e.into()),
            }
        }
        client.session().save_to_file(SESSION_FILE)?;
    }
    send(Event::LoggedIn);

    // Ghost: appear offline (we never send read receipts or typing in ghost mode).
    let apply_ghost = |client: Client, ghost: bool| async move {
        let _ = client.invoke(&tl::functions::account::UpdateStatus { offline: ghost }).await;
    };
    apply_ghost(client.clone(), modes.ghost.load(Ordering::Relaxed)).await;

    // Chat list
    let mut chats = Vec::new();
    let mut dialogs = client.iter_dialogs();
    while let Some(d) = dialogs.next().await? {
        let c = d.chat();
        chats.push(ChatInfo { id: c.id(), name: c.name().to_string(), packed: c.pack() });
        if chats.len() >= 100 {
            break;
        }
    }
    send(Event::Chats(chats));

    // Live updates in a separate task
    let upd_client = client.clone();
    let upd_tx = tx.clone();
    let upd_ctx = ctx.clone();
    tokio::spawn(async move {
        while let Ok(update) = upd_client.next_update().await {
            if let Update::NewMessage(m) = update {
                let _ = upd_tx.send(Event::NewMessage(m.chat().id(), to_info(&m)));
                upd_ctx.request_repaint();
            }
        }
    });

    // Commands from UI
    while let Some(cmd) = rx.recv().await {
        match cmd {
            Cmd::OpenChat(packed) => {
                let mut msgs = Vec::new();
                let mut it = client.iter_messages(packed).limit(50);
                while let Some(m) = it.next().await? {
                    msgs.push(to_info(&m));
                }
                msgs.reverse();
                send(Event::History(packed.id, msgs));
                if !modes.ghost.load(Ordering::Relaxed) {
                    let _ = client.mark_as_read(packed).await;
                }
            }
            Cmd::Send(packed, text) => {
                if let Err(e) = client.send_message(packed, text).await {
                    send(Event::Error(e.to_string()));
                }
            }
            Cmd::GhostChanged => apply_ghost(client.clone(), modes.ghost.load(Ordering::Relaxed)).await,
            _ => {}
        }
    }
    Ok(())
}
