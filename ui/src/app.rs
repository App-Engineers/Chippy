//! Minimal Chippy UI - local-first remote control client.
//! Connects to the Chriggy WebSocket server.
//! Minimal implementation - just chat and capability settings.
//!
//! Connects to the Chippy WebSocket server and shares conversation state
//! with the floating cookie widget.

use chippy_protocol::messages::{
    ChatMessage, ClientMessage, ProviderConfig, ServerMessage, Settings,
};
use chippy_protocol::CapabilityLevel;
use iced::{
    Alignment, Application, Command, Element, Length, Subscription, Theme,
    widget::{button, column, container, row, scrollable, text, text_input},
};
use serde_json::json;
use std::path::PathBuf;
use tokio::sync::mpsc;

// Import futures StreamExt for WebSocketStream::split() and SinkExt for send()
use iced::futures::{SinkExt, StreamExt};

#[derive(Debug, Clone, PartialEq, Eq)]
enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Error(&'static str),
}

impl ConnectionState {
    fn as_str(&self) -> &'static str {
        match self {
            ConnectionState::Disconnected => "Disconnected",
            ConnectionState::Connecting => "Connecting...",
            ConnectionState::Connected => "Connected",
            ConnectionState::Error(_) => "Error",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    Connect,
    Disconnect,
    ConnectionStateChanged(ConnectionState),
    WsMessage(String),
    ChatInputChanged(String),
    ChatSend,
    ProviderSelected(ProviderConfig),
    ModelChanged(String),
    CapabilityChanged(CapabilityLevel),
    PermissionChanged(String, bool),
    FloatingToggled(bool),
    FloatingPinned(bool),
    FloatingPositionChanged(f64, f64),
    CookieColorChanged(String),
    BlinksToggled(bool),
    WigglesToggled(bool),
    ReducedMotionToggled(bool),
    VoiceEnabledToggled(bool),
    VoiceOptInToggled(bool),
    WidgetPositionChanged(f64, f64),
    WidgetPinnedChanged(bool),
    WidgetVisibleChanged(bool),
    NoOp,
}

pub struct ChippyApp {
    ws_tx: Option<mpsc::UnboundedSender<String>>,
    ws_rx: Option<mpsc::UnboundedReceiver<String>>,
    connection: ConnectionState,
    settings: Settings,
    messages: Vec<ChatMessage>,
    chat_input: String,
    server_url: String,
    server_token: String,
}

impl Default for ChippyApp {
    fn default() -> Self {
        Self {
            ws_tx: None,
            ws_rx: None,
            connection: ConnectionState::Disconnected,
            settings: Settings::default(),
            messages: Vec::new(),
            chat_input: String::new(),
            server_url: "ws://127.0.0.1:8765".to_string(),
            server_token: read_server_token(),
        }
    }
}

/// Read the auto-generated server token from %LOCALAPPDATA%\Chippy\chippy_token.json.
fn read_server_token() -> String {
    use std::env;
    use std::fs;
    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        let mut path = PathBuf::from(local_app_data);
        path.push("Chippy");
        path.push("chippy_token.json");
        if let Ok(data) = fs::read_to_string(&path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&data) {
                if let Some(token) = val.get("token").and_then(|v| v.as_str()) {
                    return token.to_string();
                }
            }
        }
    }
    String::new()
}

impl Application for ChippyApp {
    type Executor = iced::executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: ()) -> (Self, Command<Message>) {
        (
            Self::default(),
            Command::none(),
        )
    }

    fn title(&self) -> String {
        format!("Chippy — {}", self.connection.as_str())
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Tick => {
                // Drain the receiver into an owned Vec first, so we don't hold
                // a mutable borrow of self while calling handle_server_message.
                let texts: Vec<String> = if let Some(rx) = &mut self.ws_rx {
                    let mut v = Vec::new();
                    while let Ok(text) = rx.try_recv() {
                        v.push(text);
                    }
                    v
                } else {
                    Vec::new()
                };
                for text in texts {
                    if let Ok(msg) = serde_json::from_str::<ServerMessage>(&text) {
                        self.handle_server_message(msg);
                    }
                }
                Command::none()
            }
            Message::Connect => {
                let (app_out_tx, app_out_rx) = mpsc::unbounded_channel::<String>();
                let (app_in_tx, app_in_rx) = mpsc::unbounded_channel::<String>();

                self.ws_tx = Some(app_out_tx);
                self.ws_rx = Some(app_in_rx);

                Command::perform(
                    async move { run_websocket(app_out_rx, app_in_tx).await },
                    Message::ConnectionStateChanged,
                )
            }
            Message::Disconnect => {
                self.connection = ConnectionState::Disconnected;
                self.ws_tx = None;
                self.ws_rx = None;
                Command::none()
            }
            Message::ConnectionStateChanged(state) => {
                self.connection = state;
                match self.connection {
                    ConnectionState::Connected => {
                        if let Some(tx) = &self.ws_tx {
                            let _ = tx.send(
                                serde_json::to_string(&ClientMessage::GetHistory).unwrap(),
                            );
                            let _ = tx.send(
                                serde_json::to_string(&ClientMessage::GetSettings).unwrap(),
                            );
                        }
                        Command::none()
                    }
                    _ => Command::none(),
                }
            }
            Message::WsMessage(text) => {
                if let Ok(msg) = serde_json::from_str::<ServerMessage>(&text) {
                    self.handle_server_message(msg);
                }
                Command::none()
            }
            Message::ChatInputChanged(text) => {
                self.chat_input = text;
                Command::none()
            }
            Message::ChatSend => {
                if self.chat_input.trim().is_empty() {
                    return Command::none();
                }
                let text = self.chat_input.clone();
                self.chat_input.clear();
                let id = format!("client-{}", now_ms());
                let optimistic = ChatMessage {
                    id: id.clone(),
                    role: "user".to_string(),
                    content: text.clone(),
                    timestamp: now_ms(),
                };
                self.messages.push(optimistic);
                if let Some(tx) = &self.ws_tx {
                    let payload = json!({
                        "type": "Chat",
                        "payload": { "message": text }
                    });
                    let _ = tx.send(payload.to_string());
                }
                Command::none()
            }
            Message::ProviderSelected(provider) => {
                self.settings.provider = provider;
                self.send_settings_update()
            }
            Message::ModelChanged(model) => {
                self.settings.model = if model.is_empty() {
                    None
                } else {
                    Some(model)
                };
                self.send_settings_update()
            }
            Message::CapabilityChanged(level) => {
                self.settings.capability = level;
                self.send_settings_update()
            }
            Message::PermissionChanged(key, value) => {
                match key.as_str() {
                    "view_screen" => self.settings.permissions.view_screen = value,
                    "chat" => self.settings.permissions.chat = value,
                    "input" => self.settings.permissions.input = value,
                    "filesystem" => self.settings.permissions.filesystem = value,
                    _ => {}
                }
                self.send_settings_update()
            }
            Message::FloatingToggled(enabled) => {
                self.settings.floating_enabled = enabled;
                self.send_settings_update()
            }
            Message::FloatingPinned(pinned) => {
                self.settings.floating_pinned = pinned;
                self.send_settings_update()
            }
            Message::FloatingPositionChanged(x, y) => {
                self.settings.floating_x = x;
                self.settings.floating_y = y;
                Command::none()
            }
            Message::CookieColorChanged(color) => {
                self.settings.cookie_color = color;
                self.send_settings_update()
            }
            Message::BlinksToggled(blinks) => {
                self.settings.blinks = blinks;
                self.send_settings_update()
            }
            Message::WigglesToggled(wiggles) => {
                self.settings.wiggles = wiggles;
                self.send_settings_update()
            }
            Message::ReducedMotionToggled(reduced) => {
                self.settings.reduced_motion = reduced;
                self.send_settings_update()
            }
            Message::VoiceEnabledToggled(enabled) => {
                self.settings.voice_enabled = enabled;
                self.send_settings_update()
            }
            Message::VoiceOptInToggled(opt_in) => {
                self.settings.voice_input_opt_in = opt_in;
                self.send_settings_update()
            }
            Message::WidgetPositionChanged(_, _) => Command::none(),
            Message::WidgetPinnedChanged(pinned) => {
                self.settings.floating_pinned = pinned;
                self.send_settings_update()
            }
            Message::WidgetVisibleChanged(visible) => {
                self.settings.floating_visible = visible;
                self.send_settings_update()
            }
            Message::NoOp => Command::none(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::none()
    }

    fn view(&self) -> Element<Message> {
        let header = column![
            text("Chippy").size(32).width(Length::Fill),
            row![
                text(format!("Status: {}", self.connection.as_str())).size(12),
                button(match self.connection {
                    ConnectionState::Connected => "Disconnect",
                    _ => "Connect",
                })
                .on_press(match self.connection {
                    ConnectionState::Connected => Message::Disconnect,
                    _ => Message::Connect,
                })
            ]
            .spacing(10)
            .align_items(Alignment::Center),
        ]
        .spacing(10);

        let messages_col = column(
            self.messages
                .iter()
                .map(|m| text(format!("{}: {}", m.role, m.content)).size(14).into())
                .collect::<Vec<_>>(),
        )
        .spacing(8);

        let messages_scroll = scrollable(messages_col)
            .width(Length::Fill)
            .height(Length::Fill);

        let composer = row![
            text_input("Message Chippy…", &self.chat_input)
                .on_input(Message::ChatInputChanged)
                .on_submit(Message::ChatSend)
                .padding(10),
            button("Send").on_press(Message::ChatSend).padding(10),
        ]
        .spacing(10);

        let settings_panel = column![
            text("Settings").size(18),
            row![
                text("Provider:").width(Length::Fixed(60.0)),
                text(format!("{:?}", self.settings.provider)).size(12),
            ]
            .spacing(10),
            row![
                text("Model:").width(Length::Fixed(60.0)),
                text(self.settings.model.as_deref().unwrap_or("-")).size(12),
            ]
            .spacing(10),
            row![
                text("Capability:").width(Length::Fixed(60.0)),
                text(format!("{:?}", self.settings.capability)).size(12),
            ]
            .spacing(10),
        ]
        .spacing(8)
        .padding(16)
        .width(Length::Fill);

        let content = column![
            header,
            messages_scroll,
            composer,
            settings_panel,
        ]
        .spacing(16)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_items(Alignment::Start);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x()
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "chippy".to_string(),
            iced::theme::Palette {
                background: iced::Color::from_rgb8(0x05, 0x06, 0x08),
                text: iced::Color::from_rgb8(0xf3, 0xf4, 0xf6),
                primary: iced::Color::from_rgb8(0x7c, 0x5c, 0xff),
                success: iced::Color::from_rgb8(0x22, 0xc5, 0x5e),
                danger: iced::Color::from_rgb8(0xef, 0x44, 0x44),
            },
        )
    }
}

impl ChippyApp {
    fn handle_server_message(&mut self, msg: ServerMessage) {
        match msg {
            ServerMessage::AuthOk { client_id } => {
                self.messages.push(ChatMessage {
                    id: format!("system-{}", client_id),
                    role: "system".to_string(),
                    content: format!("Connected as {client_id}"),
                    timestamp: now_ms(),
                });
            }
            ServerMessage::Error { message } => {
                self.messages.push(ChatMessage {
                    id: format!("error-{}", now_ms()),
                    role: "system".to_string(),
                    content: format!("Error: {message}"),
                    timestamp: now_ms(),
                });
            }
            ServerMessage::ChatMessage {
                id,
                role,
                content,
                timestamp,
            } => {
                if !self.messages.iter().any(|m| m.id == id) {
                    self.messages.push(ChatMessage {
                        id,
                        role,
                        content,
                        timestamp,
                    });
                }
            }
            ServerMessage::History { messages } => {
                self.messages = messages;
            }
            ServerMessage::Settings { settings } => {
                self.settings = settings;
            }
            ServerMessage::CapabilityChanged { level } => {
                self.settings.capability = level;
            }
            ServerMessage::Capability { level } => {
                self.settings.capability = level;
            }
            _ => {}
        }
    }

    fn send_settings_update(&mut self) -> Command<Message> {
        let settings = self.settings.clone();
        let payload = json!({
            "type": "UpdateSettings",
            "payload": { "settings": settings }
        });
        if let Some(tx) = &self.ws_tx {
            let _ = tx.send(payload.to_string());
        }
        Command::none()
    }
}

/// Current time in milliseconds since epoch.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Run the WebSocket connection.
async fn run_websocket(
    mut app_out_rx: mpsc::UnboundedReceiver<String>,
    app_in_tx: mpsc::UnboundedSender<String>,
) -> ConnectionState {
    let url = url::Url::parse("ws://127.0.0.1:8765").unwrap();
    match tokio_tungstenite::connect_async(url).await {
        Ok((ws, _)) => {
            let (mut ws_sender, mut ws_receiver) = ws.split();

            let forward_out = async move {
                while let Some(msg) = app_out_rx.recv().await {
                    if ws_sender
                        .send(tokio_tungstenite::tungstenite::protocol::Message::Text(msg))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            };

            let forward_in = async move {
                while let Some(Ok(msg)) = ws_receiver.next().await {
                    if let tokio_tungstenite::tungstenite::protocol::Message::Text(text) = msg {
                        let _ = app_in_tx.send(text);
                    }
                }
            };

            let _ = tokio::join!(forward_out, forward_in);
            ConnectionState::Connected
        }
        Err(_) => ConnectionState::Error("Failed to connect to server"),
    }
}