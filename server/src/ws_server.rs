//! WebSocket server.
//! Accepts local clients, authenticates them, and relays screen frames,
//! chat messages, conversation history, and settings between the main app
//! and the floating cookie widget.

use chippy_protocol::messages::{ChatMessage, ClientMessage, ServerMessage};
use futures::sink::SinkExt;
use futures::stream::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio_tungstenite::tungstenite::protocol::Message;

use crate::{
    auth::AuthManager, capability::CapabilityManager, chat::ChatRelay,
    conversation::ConversationStore, input_injector::InputInjector, screen_capture::ScreenCapture,
    settings::SettingsStore,
};

#[derive(Clone, Debug)]
pub struct WsServer {
    bind_addr: String,
}

impl WsServer {
    pub fn new(bind_addr: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            bind_addr: bind_addr.to_string(),
        })
    }

    pub fn run_with_shutdown(
        self,
        auth: AuthManager,
        capability: CapabilityManager,
        chat: ChatRelay,
        conversation: ConversationStore,
        input: InputInjector,
        capture: ScreenCapture,
        settings: SettingsStore,
        shutdown: Arc<AtomicBool>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async move {
            Self::run_async(
                auth,
                capability,
                chat,
                conversation,
                input,
                capture,
                settings,
                &self.bind_addr,
                shutdown,
            )
            .await
        })
    }

    async fn run_async(
        auth: AuthManager,
        capability: CapabilityManager,
        chat: ChatRelay,
        conversation: ConversationStore,
        input: InputInjector,
        capture: ScreenCapture,
        settings: SettingsStore,
        bind_addr: &str,
        shutdown: Arc<AtomicBool>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let listener = match tokio::net::TcpListener::bind(bind_addr).await {
            Ok(l) => l,
            Err(e) => {
                if e.kind() == std::io::ErrorKind::AddrInUse {
                    return Err(format!(
                        "port {} is already in use. Is another Chippy server running?",
                        bind_addr
                    )
                    .into());
                }
                return Err(e.into());
            }
        };
        log::info!("WebSocket server listening on {bind_addr}");

        let clients: Arc<RwLock<Vec<mpsc::UnboundedSender<ServerMessage>>>> =
            Arc::new(RwLock::new(Vec::new()));

        // Screen capture loop
        {
            let clients = clients.clone();
            let capture = capture.clone();
            let shutdown = shutdown.clone();
            tokio::spawn(async move {
                let mut interval =
                    tokio::time::interval(tokio::time::Duration::from_millis(100));
                loop {
                    if shutdown.load(Ordering::Relaxed) {
                        break;
                    }
                    interval.tick().await;
                    match capture.capture_frame() {
                        Ok((data, w, h, seq)) => {
                            let msg = ServerMessage::ScreenFrame {
                                data,
                                width: w,
                                height: h,
                                seq,
                            };
                            let guard = clients.try_read();
                            if let Ok(clients_vec) = guard {
                                for tx in clients_vec.iter() {
                                    let _ = tx.send(msg.clone());
                                }
                            }
                        }
                        Err(e) => log::error!("capture error: {e}"),
                    }
                }
            });
        }

        // Chat relay loop
        {
            let clients = clients.clone();
            let mut chat_rx = chat.subscribe();
            let conversation = conversation.clone();
            let shutdown = shutdown.clone();
            tokio::spawn(async move {
                while !shutdown.load(Ordering::Relaxed) {
                    match chat_rx.recv().await {
                        Ok(msg) => {
                            let server_msg = ServerMessage::Chat {
                                from: "system".into(),
                                message: msg.clone(),
                            };
                            let _ = conversation.add_message(ChatMessage {
                                id: uuid::Uuid::new_v4().to_string(),
                                role: "system".to_string(),
                                content: msg,
                                timestamp: now_ms(),
                            });
                            let guard = clients.try_read();
                            if let Ok(clients_vec) = guard {
                                for tx in clients_vec.iter() {
                                    let _ = tx.send(server_msg.clone());
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }

        loop {
            if shutdown.load(Ordering::Relaxed) {
                break;
            }
            match listener.accept().await {
                Ok((stream, addr)) => {
                    log::info!("New connection from {addr}");

                    let auth = auth.clone();
                    let capability = capability.clone();
                    let chat = chat.clone();
                    let conversation = conversation.clone();
                    let input = input.clone();
                    let clients = clients.clone();
                    let settings = settings.clone();
                    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMessage>();

                    {
                        let guard = clients.try_write();
                        if let Ok(mut clients_vec) = guard {
                            clients_vec.push(tx.clone());
                        }
                    }

                    tokio::spawn(async move {
                        let ws = match tokio_tungstenite::accept_async(stream).await {
                            Ok(ws) => ws,
                            Err(e) => {
                                log::error!("ws accept error: {e}");
                                return;
                            }
                        };

                        let (mut ws_sender, mut ws_receiver) = ws.split();

                        // Auth handshake
                        let authenticated = match ws_receiver.next().await {
                            Some(Ok(Message::Text(text))) => {
                                let parsed: Result<ClientMessage, _> =
                                    serde_json::from_str(&text);
                                match parsed {
                                    Ok(msg) => {
                                        let (_ok, _client_id, response) =
                                            auth.authenticate(&msg);
                                        if _ok {
                                            let json =
                                                serde_json::to_string(&response).unwrap();
                                            let _ = ws_sender
                                                .send(Message::Text(json))
                                                .await;
                                            true
                                        } else {
                                            let json =
                                                serde_json::to_string(&response).unwrap();
                                            let _ = ws_sender
                                                .send(Message::Text(json))
                                                .await;
                                            false
                                        }
                                    }
                                    Err(_) => false,
                                }
                            }
                            _ => false,
                        };

                        if !authenticated {
                            return;
                        }

                        // Send initial state on connect
                        let settings_msg = ServerMessage::Settings {
                            settings: settings.settings(),
                        };
                        let json = serde_json::to_string(&settings_msg).unwrap();
                        let _ = ws_sender.send(Message::Text(json)).await;

                        let history_msg = ServerMessage::History {
                            messages: conversation.messages(),
                        };
                        let json = serde_json::to_string(&history_msg).unwrap();
                        let _ = ws_sender.send(Message::Text(json)).await;

                        let ws_tx = async move {
                            while let Some(msg) = rx.recv().await {
                                if let Ok(json) = serde_json::to_string(&msg) {
                                    if ws_sender.send(Message::Text(json)).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        };

                        let ws_rx = async move {
                            while let Some(Ok(Message::Text(text))) =
                                ws_receiver.next().await
                            {
                                let parsed: Result<ClientMessage, _> =
                                    serde_json::from_str(&text);
                                match parsed {
                                    Ok(ClientMessage::Capability { level }) => {
                                        capability.set_level(level);
                                        input.set_capability(level);
                                        let resp =
                                            ServerMessage::CapabilityChanged { level };
                                        let _ = tx.send(resp);
                                        let mut s = settings.settings();
                                        s.capability = level;
                                        let _ = settings.update(s);
                                    }
                                    Ok(ClientMessage::CursorMove { x, y }) => {
                                        if let Err(e) = input.handle_mouse_move(x, y) {
                                            let _ = tx.send(ServerMessage::Error {
                                                message: e,
                                            });
                                        }
                                    }
                                    Ok(ClientMessage::CursorClick { button }) => {
                                        if let Err(e) = input.handle_mouse_click(&button) {
                                            let _ = tx.send(ServerMessage::Error {
                                                message: e,
                                            });
                                        }
                                    }
                                    Ok(ClientMessage::KeyPress { key, down }) => {
                                        if let Err(e) = input.handle_key(&key, down) {
                                            let _ = tx.send(ServerMessage::Error {
                                                message: e,
                                            });
                                        }
                                    }
                                    Ok(ClientMessage::Chat { message }) => {
                                        if capability.allows_chat() {
                                            let id = uuid::Uuid::new_v4().to_string();
                                            let ts = now_ms();
                                            let _ = conversation.add_message(ChatMessage {
                                                id: id.clone(),
                                                role: "user".to_string(),
                                                content: message.clone(),
                                                timestamp: ts,
                                            });
                                            let echo = ServerMessage::ChatMessage {
                                                id,
                                                role: "user".to_string(),
                                                content: message.clone(),
                                                timestamp: ts,
                                            };
                                            let _ = tx.send(echo.clone());
                                            let guard = clients.try_read();
                                            if let Ok(clients_vec) = guard {
                                                for c_tx in clients_vec.iter() {
                                                    let _ = c_tx.send(echo.clone());
                                                }
                                            }
                                            let _ = chat.publish("client", &message);
                                        } else {
                                            let _ = tx.send(ServerMessage::Error {
                                                message:
                                                    "chat blocked by capability level".into(),
                                            });
                                        }
                                    }
                                    Ok(ClientMessage::RequestScreen) => {}
                                    Ok(ClientMessage::GetCapability) => {
                                        let resp = ServerMessage::Capability {
                                            level: capability.level(),
                                        };
                                        let _ = tx.send(resp);
                                    }
                                    Ok(ClientMessage::GetHistory) => {
                                        let resp = ServerMessage::History {
                                            messages: conversation.messages(),
                                        };
                                        let _ = tx.send(resp);
                                    }
                                    Ok(ClientMessage::GetSettings) => {
                                        let resp = ServerMessage::Settings {
                                            settings: settings.settings(),
                                        };
                                        let _ = tx.send(resp);
                                    }
                                    Ok(ClientMessage::UpdateSettings {
                                        settings: new_settings,
                                    }) => {
                                        if let Ok(updated) =
                                            settings.update(new_settings.clone())
                                        {
                                            let resp = ServerMessage::Settings {
                                                settings: updated.clone(),
                                            };
                                            let resp_clone = resp.clone();
                                            let _ = tx.send(resp);
                                            let guard = clients.try_read();
                                            if let Ok(clients_vec) = guard {
                                                for c_tx in clients_vec.iter() {
                                                    let _ = c_tx.send(resp_clone.clone());
                                                }
                                            }
                                        }
                                    }
                                    Ok(ClientMessage::SetFloatingState { state }) => {
                                        let mut s = settings.settings();
                                        s.floating_pinned = state.pinned;
                                        s.floating_visible = state.visible;
                                        s.floating_x = state.x;
                                        s.floating_y = state.y;
                                        let updated =
                                            settings.update(s.clone());
                                        let settings_to_send =
                                            updated.unwrap_or(s);
                                        let resp =
                                            ServerMessage::Settings {
                                                settings: settings_to_send.clone(),
                                            };
                                        let resp_clone = resp.clone();
                                        let _ = tx.send(resp);
                                        let guard = clients.try_read();
                                        if let Ok(clients_vec) = guard {
                                            for c_tx in clients_vec.iter() {
                                                let _ = c_tx.send(resp_clone.clone());
                                            }
                                        }
                                    }
                                    Ok(ClientMessage::ConnectProvider { provider }) => {
                                        let mut s = settings.settings();
                                        s.provider = provider.clone();
                                        let updated =
                                            settings.update(s.clone());
                                        let settings_to_send =
                                            updated.unwrap_or(s);
                                        let resp = ServerMessage::Settings {
                                            settings: settings_to_send.clone(),
                                        };
                                        let resp_clone = resp.clone();
                                        let _ = tx.send(resp);
                                        log::info!(
                                            "Provider configured: {provider:?}"
                                        );
                                    }
                                    Ok(ClientMessage::Auth { .. }) => {} // already authed
                                    Ok(ClientMessage::AssistantChat { .. }) => {} // handled elsewhere
                                    Err(e) => {
                                        let _ = tx.send(ServerMessage::Error {
                                            message: format!("parse error: {e}"),
                                        });
                                    }
                                }
                            }
                        };

                        let _ = tokio::join!(ws_tx, ws_rx);
                    });
                }
                Err(e) => {
                    if shutdown.load(Ordering::Relaxed) {
                        break;
                    }
                    log::error!("accept error: {e}");
                }
            }
        }

        Ok(())
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}