use crate::model::{JamMember, JamOrder, JamState, Track};
use anyhow::{Result, anyhow};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub const JAM_WS_URL: &str = "wss://ytm-rs-jam.grapedjuice.workers.dev";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JamClientMsg {
    Host {
        name: String,
        allow_add: bool,
        allow_control: bool,
        order: JamOrder,
    },
    Join {
        code: String,
        name: String,
    },
    Leave,
    End,
    AddTrack {
        track: Track,
        play_next: bool,
    },
    Playback {
        playing: bool,
        position_ms: u64,
        video_id: Option<String>,
    },
    QueueSync {
        queue: Vec<Track>,
        current_index: usize,
    },
    Settings {
        allow_add: bool,
        allow_control: bool,
        order: JamOrder,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JamServerEvent {
    Session {
        code: String,
        is_host: bool,
        allow_add: bool,
        allow_control: bool,
        order: JamOrder,
        members: Vec<JamMember>,
    },
    State {
        playing: bool,
        position_ms: u64,
        video_id: Option<String>,
        queue: Vec<Track>,
        current_index: usize,
        server_time_ms: u64,
    },
    GuestAdded {
        name: String,
        title: String,
        play_next: bool,
    },
    Ended {
        reason: String,
    },
    Error {
        code: String,
        message: String,
    },
}

pub struct JamHandle {
    tx: mpsc::UnboundedSender<JamClientMsg>,
}

impl JamHandle {
    pub fn send(&self, msg: JamClientMsg) -> Result<()> {
        self.tx
            .send(msg)
            .map_err(|_| anyhow!("jam connection closed"))
    }
}

pub async fn connect_jam(
    ws_url: &str,
    initial_msg: JamClientMsg,
    on_event: mpsc::UnboundedSender<JamServerEvent>,
) -> Result<JamHandle> {
    let (ws_stream, _) = connect_async(ws_url).await?;
    let (mut write, mut read) = ws_stream.split();
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<JamClientMsg>();

    let init_text = serde_json::to_string(&initial_msg)?;
    write.send(Message::Text(init_text.into())).await?;

    tokio::spawn(async move {
        loop {
            tokio::select! {
                Some(cmd) = cmd_rx.recv() => {
                    let Ok(txt) = serde_json::to_string(&cmd) else { continue };
                    if write.send(Message::Text(txt.into())).await.is_err() {
                        break;
                    }
                }
                incoming = read.next() => {
                    match incoming {
                        Some(Ok(Message::Text(txt))) => {
                            if let Ok(ev) = serde_json::from_str::<JamServerEvent>(&txt) {
                                let _ = on_event.send(ev);
                            }
                        }
                        Some(Ok(Message::Close(_))) | None | Some(Err(_)) => {
                            let _ = on_event.send(JamServerEvent::Ended { reason: "disconnected".to_string() });
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }
    });

    Ok(JamHandle { tx: cmd_tx })
}

pub fn apply_jam_event(state: &mut JamState, ev: &JamServerEvent) {
    match ev {
        JamServerEvent::Session {
            code,
            is_host,
            allow_add,
            allow_control,
            order,
            members,
        } => {
            state.connected = true;
            state.reconnecting = false;
            state.code = Some(code.clone());
            state.is_host = *is_host;
            state.allow_add = *allow_add;
            state.allow_control = *allow_control;
            state.order = *order;
            state.members = members.clone();
            state.error = None;
        }
        JamServerEvent::Ended { reason } => {
            state.connected = false;
            state.reconnecting = false;
            state.error = Some(reason.clone());
        }
        JamServerEvent::Error { message, .. } => {
            state.error = Some(message.clone());
        }
        JamServerEvent::State { .. } | JamServerEvent::GuestAdded { .. } => {}
    }
}
