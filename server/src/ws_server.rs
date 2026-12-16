//! WebSocket server.
//! Accepts local clients, authenticates them, and relays screen frames + input.

use chippy_protocol::messages::{ClientMessage, ServerMessage};
use futures::sink::SinkExt;
use futures::stream::StreamExt;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio_tungstenite::tungstenite::protocol::Message;

use crate::{
    auth::AuthManager,
    capability::CapabilityManager,
    chat::ChatRelay,
    input_injector::InputInjector,
    screen_capture::ScreenCapture,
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

    pub fn run(
        self,
        auth: AuthManager,
        capability: CapabilityManager,
        chat: ChatRelay,
        input: InputInjector,
        capture: ScreenCapture,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(async move {
            Self::run_async(auth, capability, chat, input, capture, &self.bind_addr).await
        })
    }

    async fn run_async(
        auth: AuthManager,
        capability: CapabilityManager,
        chat: ChatRelay,
        input: InputInjector,
        capture: ScreenCapture,
        bind_addr: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let listener = tokio::net::TcpListener::bind(bind_addr).await?;
        log::info!("WebSocket server listening on {bind_addr}");

        let clients: Arc<RwLock<Vec<mpsc::UnboundedSender<ServerMessage>>>> =
            Arc::new(RwLock::new(Vec::new()));

        // Screen capture loop.
        {
            let clients = clients.clone();
            tokio::spawn(async move {
                let mut interval =
                    tokio::time::interval(tokio::time::Duration::from_millis(100));
                loop {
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

        // Chat relay loop.
        {
            let clients = clients.clone();
            let mut chat_rx = chat.subscribe();
            tokio::spawn(async move {
                while let Ok(msg) = chat_rx.recv().await {
                    let server_msg = ServerMessage::Chat {
                        from: "system".into(),
                        message: msg,
                    };
                    let guard = clients.try_read();
                    if let Ok(clients_vec) = guard {
                        for tx in clients_vec.iter() {
                            let _ = tx.send(server_msg.clone());
                        }
                    }
                }
            });
        }

        loop {
            let (stream, addr) = listener.accept().await?;
            log::info!("New connection from {addr}");

            let auth = auth.clone();
            let capability = capability.clone();
            let chat = chat.clone();
            let input = input.clone();
            let clients = clients.clone();
            let (tx, mut rx) = mpsc::unbounded_channel::<ServerMessage>();

            {
                let mut guard = clients.try_write();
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

                // Auth handshake.
                let authenticated = match ws_receiver.next().await {
                    Some(Ok(Message::Text(text))) => {
                        let parsed: Result<ClientMessage, _> = serde_json::from_str(&text);
                        match parsed {
                            Ok(msg) => {
                                let (_ok, _client_id, response) = auth.authenticate(&msg);
                                if _ok {
                                    let json = serde_json::to_string(&response).unwrap();
                                    let _ = ws_sender.send(Message::Text(json)).await;
                                    true
                                } else {
                                    let json = serde_json::to_string(&response).unwrap();
                                    let _ = ws_sender.send(Message::Text(json)).await;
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
                    while let Some(Ok(Message::Text(text))) = ws_receiver.next().await {
                        let parsed: Result<ClientMessage, _> = serde_json::from_str(&text);
                        match parsed {
                            Ok(ClientMessage::Capability { level }) => {
                                capability.set_level(level);
                                input.set_capability(level);
                                let resp = ServerMessage::CapabilityChanged { level };
                                let _ = tx.send(resp);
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
                                    let resp = chat.publish("client", &message);
                                    let _ = tx.send(resp);
                                }
                            }
                            Ok(ClientMessage::RequestScreen) => {}
                            Ok(ClientMessage::GetCapability) => {
                                let resp = ServerMessage::Capability {
                                    level: capability.level(),
                                };
                                let _ = tx.send(resp);
                            }
                            Ok(ClientMessage::Auth { .. }) => {}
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
    }
}
