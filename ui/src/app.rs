//! Chippy UI - MCP-style remote control client.
//! A clean desktop app for connecting to the Chippy server,
//! viewing screen, chatting, and controlling capabilities.

use chippy_protocol::messages::{
    ChatMessage, ClientMessage, ProviderConfig, ServerMessage, Settings,
};
use chippy_protocol::CapabilityLevel;
use iced::{
    Alignment, Application, Command, Element, Length, Subscription, Theme,
    widget::{
        button, column, container, image, radio, row, scrollable, svg, text, text_input, toggler,
    },
};
use serde_json::json;
use std::path::PathBuf;
use tokio::sync::mpsc;

// Import futures traits for WebSocketStream::split() and send()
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
    ApiKeyChanged(String),
    ApiBaseUrlChanged(String),
    ProviderReply(Result<String, String>),
    SaveSettings,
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
    Navigate(View),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Screen,
    Chat,
    Settings,
    Capability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProviderChoice {
    OpenCode,
    ClaudeCode,
    Codex,
    ApiKey,
}

pub struct ChippyApp {
    ws_tx: Option<mpsc::UnboundedSender<String>>,
    ws_rx: Option<mpsc::UnboundedReceiver<String>>,
    connection: ConnectionState,
    settings: Settings,
    messages: Vec<ChatMessage>,
    chat_input: String,
    screen_data: Option<iced::widget::image::Handle>,
    screen_width: u32,
    screen_height: u32,
    current_view: View,
    server_url: String,
    server_token: String,
    api_key_draft: String,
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
            screen_data: None,
            screen_width: 0,
            screen_height: 0,
            current_view: View::Screen,
            server_url: "ws://127.0.0.1:8765".to_string(),
            server_token: read_server_token(),
            api_key_draft: String::new(),
        }
    }
}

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
        (Self::default(), Command::none())
    }

    fn title(&self) -> String {
        format!("Chippy — {}", self.connection.as_str())
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Tick => {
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
                if self.connection == ConnectionState::Connected
                    || self.connection == ConnectionState::Connecting
                {
                    return Command::none();
                }
                if self.server_token.is_empty() {
                    self.connection = ConnectionState::Error("Local server token not found");
                    self.push_system_message("The local server token is missing. Restart Chippy so the bundled server can create it.");
                    return Command::none();
                }
                self.connection = ConnectionState::Connecting;
                let (app_out_tx, app_out_rx) = mpsc::unbounded_channel::<String>();
                let (app_in_tx, app_in_rx) = mpsc::unbounded_channel::<String>();

                self.ws_tx = Some(app_out_tx);
                self.ws_rx = Some(app_in_rx);
                let token = self.server_token.clone();
                let url = self.server_url.clone();

                Command::perform(
                    async move { run_websocket(app_out_rx, app_in_tx, url, token).await },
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
                if let ConnectionState::Error(error) = self.connection {
                    self.push_system_message(error);
                }
                Command::none()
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
                if self.connection != ConnectionState::Connected {
                    self.push_system_message("Connect to the local Chippy server before sending a message.");
                    return Command::none();
                }
                if !self.chat_allowed() {
                    self.push_system_message("Chat is disabled by the current capability level.");
                    return Command::none();
                }
                let text = self.chat_input.clone();
                self.chat_input.clear();
                if let Some(tx) = &self.ws_tx {
                    let _ = tx.send(serde_json::to_string(&ClientMessage::Chat {
                        message: text.clone(),
                    }).unwrap_or_default());
                }
                let prompt = build_agent_prompt(&self.messages, &text);
                Command::perform(
                    run_provider(
                        self.settings.provider.clone(),
                        self.settings.model.clone(),
                        self.settings.provider_base_url.clone(),
                        self.api_key_draft.clone(),
                        prompt,
                    ),
                    Message::ProviderReply,
                )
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
                Command::none()
            }
            Message::ApiKeyChanged(key) => {
                self.api_key_draft = key;
                Command::none()
            }
            Message::ApiBaseUrlChanged(url) => {
                self.settings.provider_base_url = url;
                Command::none()
            }
            Message::SaveSettings => self.send_settings_update(),
            Message::ProviderReply(result) => match result {
                Ok(content) => {
                    let id = format!("assistant-{}", now_ms());
                    let timestamp = now_ms();
                    let assistant = ChatMessage {
                        id: id.clone(),
                        role: "assistant".into(),
                        content: content.clone(),
                        timestamp,
                    };
                    self.messages.push(assistant);
                    if let Some(tx) = &self.ws_tx {
                        let reply = ClientMessage::AssistantChat {
                            message: content,
                            id,
                            timestamp,
                        };
                        let _ = tx.send(serde_json::to_string(&reply).unwrap_or_default());
                    }
                    Command::none()
                }
                Err(error) => {
                    self.push_system_message(&format!("Assistant error: {error}"));
                    Command::none()
                }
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
            Message::Navigate(view) => {
                self.current_view = view;
                Command::none()
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::time::every(std::time::Duration::from_millis(100)).map(|_| Message::Tick)
    }

    fn view(&self) -> Element<Message> {
        let header = header_view(&self.connection);
        let nav = nav_view(self.current_view);
        let content = match self.current_view {
            View::Screen => screen_view(self),
            View::Chat => chat_view(self),
            View::Settings => settings_view(self),
            View::Capability => capability_view(self),
        };

        let body = row![
            container(nav).width(Length::Fixed(200.0)),
            column![content]
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(24),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        container(
            column![header, body]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "chippy".to_string(),
            iced::theme::Palette {
                background: iced::Color::from_rgb8(0xf4, 0xec, 0xdd),
                text: iced::Color::from_rgb8(0x49, 0x33, 0x29),
                primary: iced::Color::from_rgb8(0xb9, 0x68, 0x51),
                success: iced::Color::from_rgb8(0x71, 0x8d, 0x69),
                danger: iced::Color::from_rgb8(0xa7, 0x48, 0x3d),
            },
        )
    }
}

// ---------- View builders ----------

fn header_view(connection: &ConnectionState) -> Element<Message> {
    let status = text(connection.as_str()).size(13);
    let logo = svg(svg::Handle::from_memory(
        include_bytes!("../../assets/icon/chippy_cookie.svg").to_vec(),
    ))
    .width(Length::Fixed(36.0))
    .height(Length::Fixed(36.0));

    let connect_btn = match connection {
        ConnectionState::Connected => button("Disconnect")
            .on_press(Message::Disconnect)
            .padding([6, 12]),
        _ => button("Connect")
            .on_press(Message::Connect)
            .padding([6, 12]),
    };

    row![
        logo,
        text("Chippy").size(24),
        container("").width(Length::Fill),
        status,
        connect_btn,
    ]
    .spacing(16)
    .align_items(Alignment::Center)
    .padding([16, 24])
    .width(Length::Fill)
    .into()
}

fn nav_view(current: View) -> Element<'static, Message> {
    let nav_item = |label: &str, view: View, active: bool| {
        let btn = button(text(label).size(14))
            .padding([10, 16])
            .width(Length::Fill)
            .on_press(Message::Navigate(view));

        if active {
            btn.style(iced::theme::Button::Primary)
        } else {
            btn.style(iced::theme::Button::Secondary)
        }
    };

    column![
        text("CHIPPY").size(11),
        nav_item("Screen", View::Screen, current == View::Screen),
        nav_item("Chat", View::Chat, current == View::Chat),
        nav_item("Settings", View::Settings, current == View::Settings),
        nav_item("Capability", View::Capability, current == View::Capability),
    ]
    .spacing(2)
    .padding(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn screen_view(app: &ChippyApp) -> Element<Message> {
    let screen_area: Element<'_, Message> = if let Some(frame) = &app.screen_data {
        container(
            image(frame.clone())
                .content_fit(iced::ContentFit::Contain)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(8)
        .into()
    } else {
        container(
            column![
                text("Screen sharing is off").size(20),
                text("Connect, then enable View screen in Capability settings.").size(14),
                button(if app.connection == ConnectionState::Connected { "Open Capability settings" } else { "Connect" })
                    .on_press(if app.connection == ConnectionState::Connected { Message::Navigate(View::Capability) } else { Message::Connect })
                    .padding([8, 16]),
            ]
            .spacing(12)
            .align_items(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x()
        .center_y()
        .into()
    };

    column![
        text("Screen").size(24),
        container(screen_area).width(Length::Fill).height(Length::Fill),
    ]
    .spacing(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn chat_view(app: &ChippyApp) -> Element<Message> {
    let messages_col = column(
        app.messages
            .iter()
            .map(|m| text(format!("{}: {}", m.role, m.content)).size(14).into())
            .collect::<Vec<_>>(),
    )
    .spacing(8);

    let messages_scroll = scrollable(messages_col)
        .width(Length::Fill)
        .height(Length::Fill);

    let composer = row![
        text_input("Message Chippy…", &app.chat_input)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::ChatSend)
            .padding(10),
        button("Send").on_press(Message::ChatSend).padding([10, 16]),
    ]
    .spacing(10);

    column![
        text("Conversation").size(24),
        messages_scroll,
        composer,
    ]
    .spacing(16)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn settings_view(app: &ChippyApp) -> Element<Message> {
    let s = &app.settings;
    let choice = match s.provider {
        ProviderConfig::OpenCode => ProviderChoice::OpenCode,
        ProviderConfig::ClaudeCode => ProviderChoice::ClaudeCode,
        ProviderConfig::Codex => ProviderChoice::Codex,
        ProviderConfig::ApiKey { .. } => ProviderChoice::ApiKey,
    };
    let selected = Some(choice);
    let provider_options = column![
        radio("OpenCode", ProviderChoice::OpenCode, selected, provider_selected),
        radio("Claude Code", ProviderChoice::ClaudeCode, selected, provider_selected),
        radio("Codex", ProviderChoice::Codex, selected, provider_selected),
        radio("OpenAI-compatible API", ProviderChoice::ApiKey, selected, provider_selected),
    ]
    .spacing(7);
    let api_fields: Element<'_, Message> = if choice == ProviderChoice::ApiKey {
        column![
            text("API endpoint").size(12),
            text_input("https://api.openai.com/v1", &s.provider_base_url)
                .on_input(Message::ApiBaseUrlChanged)
                .on_submit(Message::SaveSettings)
                .padding(9),
            text("API key · held in memory for this run").size(12),
            text_input("Paste API key", &app.api_key_draft)
                .secure(true)
                .on_input(Message::ApiKeyChanged)
                .padding(9),
        ]
        .spacing(7)
        .into()
    } else {
        column![text("Uses the CLI already installed and signed in on this computer.").size(12)]
            .into()
    };
    let setting = |label: &str, control: Element<'_, Message>| {
        column![text(label).size(13), control].spacing(6)
    };

    column![
        text("Settings").size(24),
        column![
            setting("Assistant", provider_options.into()),
            setting(
                "Model (optional)",
                text_input("Provider/model or model name", s.model.as_deref().unwrap_or(""))
                    .on_input(Message::ModelChanged)
                    .on_submit(Message::SaveSettings)
                    .padding(8),
                    .width(Length::Fill)
                    .into(),
            ),
            api_fields,
        ]
        .spacing(18)
        .padding(20)
        .width(Length::Fill),
    ]
    .spacing(20)
    .width(Length::Fill)
    .into()
}

fn provider_selected(choice: ProviderChoice) -> Message {
    let provider = match choice {
        ProviderChoice::OpenCode => ProviderConfig::OpenCode,
        ProviderChoice::ClaudeCode => ProviderConfig::ClaudeCode,
        ProviderChoice::Codex => ProviderConfig::Codex,
        ProviderChoice::ApiKey => ProviderConfig::ApiKey { key: String::new() },
    };
    Message::ProviderSelected(provider)
}

fn capability_view(app: &ChippyApp) -> Element<Message> {
    let level = app.settings.capability;
    let perms = &app.settings.permissions;

    let level_row = row![
        button("Strict")
            .on_press(Message::CapabilityChanged(CapabilityLevel::Strict))
            .padding([10, 16])
            .width(Length::Fixed(110.0))
            .style(if level == CapabilityLevel::Strict {
                iced::theme::Button::Primary
            } else {
                iced::theme::Button::Secondary
            }),
        button("Default")
            .on_press(Message::CapabilityChanged(CapabilityLevel::Default))
            .padding([10, 16])
            .width(Length::Fixed(110.0))
            .style(if level == CapabilityLevel::Default {
                iced::theme::Button::Primary
            } else {
                iced::theme::Button::Secondary
            }),
        button("Full")
            .on_press(Message::CapabilityChanged(CapabilityLevel::Full))
            .padding([10, 16])
            .width(Length::Fixed(110.0))
            .style(if level == CapabilityLevel::Full {
                iced::theme::Button::Primary
            } else {
                iced::theme::Button::Secondary
            }),
        button("Custom")
            .on_press(Message::CapabilityChanged(CapabilityLevel::Custom))
            .padding([10, 16])
            .width(Length::Fixed(110.0))
            .style(if level == CapabilityLevel::Custom {
                iced::theme::Button::Primary
            } else {
                iced::theme::Button::Secondary
            }),
    ]
    .spacing(10);

    let perm_toggle = |label: &str, key: &'static str, enabled: bool| {
        row![
            text(label).size(13).width(Length::Fixed(170.0)),
            toggler(None::<String>, enabled, move |_| {
                Message::PermissionChanged(key.to_string(), !enabled)
            })
        ]
        .spacing(12)
        .align_items(Alignment::Center)
    };

    column![
        text("Capability Level").size(24),
        column![level_row]
        .spacing(12)
        .padding(16)
        .width(Length::Fill),
        column![
            text("Custom Permissions").size(18),
            perm_toggle("View screen", "view_screen", perms.view_screen),
            perm_toggle("Chat", "chat", perms.chat),
            perm_toggle("Input (mouse/keyboard)", "input", perms.input),
            perm_toggle("File system", "filesystem", perms.filesystem),
        ]
        .spacing(12)
        .padding(16)
        .width(Length::Fill),
    ]
    .spacing(20)
    .width(Length::Fill)
    .into()
}

// ---------- Server message handling ----------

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
                id, role, content, timestamp,
            } => {
                if !self.messages.iter().any(|m| m.id == id) {
                    self.messages.push(ChatMessage {
                        id, role, content, timestamp,
                    });
                }
            }
            ServerMessage::History { messages } => {
                self.messages = messages;
            }
            ServerMessage::Settings { settings } => {
                self.settings = settings;
            }
            ServerMessage::ScreenFrame { data, width, height, .. } => {
                self.screen_data = Some(data);
                self.screen_width = width;
                self.screen_height = height;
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
