//! Main Chippy app UI.
//! A local-first desktop assistant with a chat view, provider configuration,
//! capability settings, and floating widget controls.
//!
//! Connects to the Chippy WebSocket server and shares conversation state
//! with the floating cookie widget.

use chippy_protocol::messages::{
    ChatMessage, ClientMessage, ProviderConfig, ServerMessage, Settings,
};
use chippy_protocol::CapabilityLevel;
use iced::futures::{SinkExt, StreamExt};
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input},
    window, Alignment, Command, Element, Length, Point, Size, Subscription, Theme,
};
use serde_json::json;
use tokio::sync::{mpsc, watch};

// ============================================================================
// Main app
// ============================================================================

/// Connection state to the WebSocket server.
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

/// User-facing message enum.
#[derive(Debug, Clone)]
pub enum Message {
    /// No-op placeholder
    NoOp,
    /// UI lifecycle
    Tick,
    /// Connection
    Connect,
    Disconnect,
    ServerUrlChanged(String),
    ServerTokenChanged(String),
    ConnectionStateChanged(ConnectionState),
    /// Incoming WebSocket message (parsed)
    WsMessage(String),
    /// Chat
    ChatInputChanged(String),
    ChatSend,
    /// Settings
    ProviderSelected(ProviderChoice),
    ModelChanged(String),
    ApiKeyChanged(String),
    ApiBaseUrlChanged(String),
    ProviderReply(Result<String, String>),
    CapabilityChanged(CapabilityLevel),
    /// Widget controls (simple)
    FloatingToggled(bool),
    CookieColorSelected(String),
    BlinksToggled(bool),
    WigglesToggled(bool),
    ReducedMotionToggled(bool),
    VoiceInputToggled(bool),
    ReadAloudToggled(bool),
    VoiceToggle,
    VoiceRecognized(Result<String, String>),
    PermissionToggled(Permission, bool),
    ScreenShareToggled(bool),
    FloatingHover(bool),
    FloatingDrag,
    FloatingDragEnd,
    FloatingPinToggled,
    FloatingMoved(window::Id, i32, i32),
    FloatingCloseRequested(window::Id),
}

#[derive(Debug, Clone, Copy)]
pub enum Permission {
    ViewScreen,
    Chat,
    Input,
    Filesystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProviderChoice {
    OpenCode,
    ClaudeCode,
    Codex,
    ApiKey,
}

pub struct ChippyApp {
    /// WebSocket send channel (app -> server)
    ws_tx: Option<mpsc::UnboundedSender<String>>,
    /// WebSocket receive channel (server -> app)
    ws_rx: Option<mpsc::UnboundedReceiver<String>>,
    /// UI connection state
    connection: ConnectionState,
    /// Current settings (synced with server)
    settings: Settings,
    /// Conversation history
    messages: Vec<ChatMessage>,
    /// Local chat input draft
    chat_input: String,
    api_key_draft: String,
    server_url: String,
    server_token: String,
    floating_window: Option<window::Id>,
    floating_hovered: bool,
    floating_expanded: bool,
    blink_counter: u16,
    blink_frames: u8,
    voice_active: bool,
    voice_stop: Option<watch::Sender<bool>>,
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
            api_key_draft: String::new(),
            server_url: "ws://127.0.0.1:8765".to_string(),
            server_token: std::env::var("CHIPPY_TOKEN").unwrap_or_default(),
            floating_window: None,
            floating_hovered: false,
            floating_expanded: false,
            blink_counter: 0,
            blink_frames: 0,
            voice_active: false,
            voice_stop: None,
        }
    }
}

impl iced::multi_window::Application for ChippyApp {
    type Executor = iced::executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: ()) -> (Self, Command<Message>) {
        let mut app = Self::default();
        let (id, command) = window::spawn(floating_window_settings(&app.settings));
        app.floating_window = Some(id);
        let position = initial_floating_position(&app.settings);
        app.settings.floating_x = position.x as f64;
        app.settings.floating_y = position.y as f64;
        (app, command)
    }

    fn title(&self, id: window::Id) -> String {
        if Some(id) == self.floating_window {
            "Chippy".into()
        } else {
            format!("Chippy — {}", self.connection.as_str())
        }
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Tick => {
                self.blink_counter = (self.blink_counter + 1) % 60;
                self.blink_frames = if self.settings.blinks
                    && !self.settings.reduced_motion
                    && self.blink_counter == 0
                {
                    1
                } else if self.blink_counter == 1 {
                    0
                } else {
                    self.blink_frames
                };
                let incoming = if let Some(rx) = &mut self.ws_rx {
                    let mut messages = Vec::new();
                    while let Ok(text) = rx.try_recv() {
                        messages.push(text);
                    }
                    messages
                } else {
                    Vec::new()
                };
                let mut speak = None;
                for text in incoming {
                    if let Ok(msg) = serde_json::from_str::<ServerMessage>(&text) {
                        speak = self.handle_server_message(msg).or(speak);
                    }
                }
                let sync = self.sync_floating_window();
                if let Some(text) = speak {
                    Command::batch([
                        sync,
                        Command::perform(speak_locally(text), |_| Message::NoOp),
                    ])
                } else {
                    sync
                }
            }
            Message::Connect => {
                self.connection = ConnectionState::Connecting;
                let (app_out_tx, app_out_rx) = mpsc::unbounded_channel::<String>();
                let (app_in_tx, app_in_rx) = mpsc::unbounded_channel::<String>();

                self.ws_tx = Some(app_out_tx);
                self.ws_rx = Some(app_in_rx);
                let url = self.server_url.clone();
                let token = self.server_token.clone();

                Command::perform(
                    async move { run_websocket(app_out_rx, app_in_tx, url, token).await },
                    Message::ConnectionStateChanged,
                )
            }
            Message::ServerUrlChanged(url) => {
                self.server_url = url;
                Command::none()
            }
            Message::ServerTokenChanged(token) => {
                self.server_token = token;
                Command::none()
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
                            let _ =
                                tx.send(serde_json::to_string(&ClientMessage::GetHistory).unwrap());
                            let _ = tx
                                .send(serde_json::to_string(&ClientMessage::GetSettings).unwrap());
                        }
                        Command::none()
                    }
                    _ => Command::none(),
                }
            }
            Message::WsMessage(text) => {
                let speak = serde_json::from_str::<ServerMessage>(&text)
                    .ok()
                    .and_then(|msg| self.handle_server_message(msg));
                let sync = self.sync_floating_window();
                if let Some(text) = speak {
                    Command::batch([
                        sync,
                        Command::perform(speak_locally(text), |_| Message::NoOp),
                    ])
                } else {
                    sync
                }
            }
            Message::ChatInputChanged(text) => {
                self.chat_input = text;
                Command::none()
            }
            Message::ChatSend => {
                if self.chat_input.trim().is_empty() {
                    return Command::none();
                }
                if !self.chat_allowed() {
                    self.messages.push(ChatMessage {
                        id: format!("permission-{}", now_ms()),
                        role: "system".into(),
                        content: "Chat is blocked by the current capability setting.".into(),
                        timestamp: now_ms(),
                    });
                    return Command::none();
                }
                let text = self.chat_input.clone();
                let prompt = build_agent_prompt(&self.messages, &text);
                self.chat_input.clear();
                if let Some(tx) = &self.ws_tx {
                    let payload = json!({
                        "type": "Chat",
                        "payload": { "message": text }
                    });
                    let _ = tx.send(payload.to_string());
                } else {
                    self.messages.push(ChatMessage {
                        id: format!("client-{}", now_ms()),
                        role: "user".to_string(),
                        content: text,
                        timestamp: now_ms(),
                    });
                }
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
            Message::ProviderReply(result) => match result {
                Ok(content) => {
                    let id = format!("assistant-{}", now_ms());
                    let timestamp = now_ms();
                    self.messages.push(ChatMessage {
                        id: id.clone(),
                        role: "assistant".into(),
                        content: content.clone(),
                        timestamp,
                    });
                    if let Some(tx) = &self.ws_tx {
                        let response = ClientMessage::AssistantChat {
                            message: content.clone(),
                            id,
                            timestamp,
                        };
                        if let Ok(json) = serde_json::to_string(&response) {
                            let _ = tx.send(json);
                        }
                    }
                    if self.settings.voice_enabled {
                        Command::perform(speak_locally(content), |_| Message::NoOp)
                    } else {
                        Command::none()
                    }
                }
                Err(error) => {
                    self.messages.push(ChatMessage {
                        id: format!("provider-error-{}", now_ms()),
                        role: "system".into(),
                        content: format!("Assistant connection: {error}"),
                        timestamp: now_ms(),
                    });
                    Command::none()
                }
            },
            Message::ProviderSelected(provider) => {
                self.settings.provider = match provider {
                    ProviderChoice::OpenCode => ProviderConfig::OpenCode,
                    ProviderChoice::ClaudeCode => ProviderConfig::ClaudeCode,
                    ProviderChoice::Codex => ProviderConfig::Codex,
                    ProviderChoice::ApiKey => ProviderConfig::ApiKey { key: String::new() },
                };
                self.send_settings_update()
            }
            Message::ModelChanged(model) => {
                self.settings.model = if model.is_empty() { None } else { Some(model) };
                self.send_settings_update()
            }
            Message::ApiKeyChanged(key) => {
                self.api_key_draft = key;
                Command::none()
            }
            Message::ApiBaseUrlChanged(url) => {
                self.settings.provider_base_url = url;
                self.send_settings_update()
            }
            Message::CapabilityChanged(level) => {
                self.settings.capability = level;
                self.send_settings_update()
            }
            Message::FloatingToggled(enabled) => {
                self.settings.floating_enabled = enabled;
                if enabled && self.floating_window.is_none() {
                    let position = initial_floating_position(&self.settings);
                    self.settings.floating_x = position.x as f64;
                    self.settings.floating_y = position.y as f64;
                    let update = self.send_settings_update();
                    let (id, spawn) = window::spawn(floating_window_settings(&self.settings));
                    self.floating_window = Some(id);
                    self.floating_expanded = false;
                    Command::batch([update, spawn])
                } else if !enabled {
                    let update = self.send_settings_update();
                    if let Some(id) = self.floating_window.take() {
                        self.floating_hovered = false;
                        self.floating_expanded = false;
                        Command::batch([update, window::close(id)])
                    } else {
                        update
                    }
                } else {
                    self.send_settings_update()
                }
            }
            Message::CookieColorSelected(color) => {
                self.settings.cookie_color = color;
                self.send_settings_update()
            }
            Message::BlinksToggled(enabled) => {
                self.settings.blinks = enabled;
                self.send_settings_update()
            }
            Message::WigglesToggled(enabled) => {
                self.settings.wiggles = enabled;
                self.send_settings_update()
            }
            Message::ReducedMotionToggled(enabled) => {
                self.settings.reduced_motion = enabled;
                self.send_settings_update()
            }
            Message::VoiceInputToggled(enabled) => {
                self.settings.voice_input_opt_in = enabled;
                if !enabled {
                    if let Some(stop) = self.voice_stop.take() {
                        let _ = stop.send(true);
                    }
                    self.voice_active = false;
                }
                self.send_settings_update()
            }
            Message::ReadAloudToggled(enabled) => {
                self.settings.voice_enabled = enabled;
                self.send_settings_update()
            }
            Message::VoiceToggle => {
                if !self.settings.voice_input_opt_in {
                    self.messages.push(ChatMessage {
                        id: format!("voice-{}", now_ms()),
                        role: "system".into(),
                        content: "Turn on local voice input in Settings first.".into(),
                        timestamp: now_ms(),
                    });
                    return Command::none();
                }
                if let Some(stop) = self.voice_stop.take() {
                    let _ = stop.send(true);
                    self.voice_active = false;
                    return Command::none();
                }
                let (stop, receiver) = watch::channel(false);
                self.voice_stop = Some(stop);
                self.voice_active = true;
                Command::perform(listen_for_chippy(receiver), Message::VoiceRecognized)
            }
            Message::VoiceRecognized(result) => {
                self.voice_active = false;
                self.voice_stop = None;
                match result {
                    Ok(transcript) => {
                        self.chat_input = transcript;
                        self.settings.floating_enabled = true;
                        self.settings.floating_pinned = true;
                        let update = self.send_settings_update();
                        Command::batch([update, self.sync_floating_window()])
                    }
                    Err(error) => {
                        if !error.contains("stopped") {
                            self.messages.push(ChatMessage {
                                id: format!("voice-{}", now_ms()),
                                role: "system".into(),
                                content: format!("Voice input: {error}"),
                                timestamp: now_ms(),
                            });
                        }
                        Command::none()
                    }
                }
            }
            Message::PermissionToggled(permission, enabled) => {
                self.settings.capability = CapabilityLevel::Custom;
                match permission {
                    Permission::ViewScreen => self.settings.permissions.view_screen = enabled,
                    Permission::Chat => self.settings.permissions.chat = enabled,
                    Permission::Input => self.settings.permissions.input = enabled,
                    Permission::Filesystem => self.settings.permissions.filesystem = enabled,
                }
                self.send_settings_update()
            }
            Message::ScreenShareToggled(enabled) => {
                self.settings.permissions.view_screen = enabled;
                self.send_settings_update()
            }
            Message::FloatingHover(hovered) => {
                if self.floating_hovered == hovered {
                    return Command::none();
                }
                self.floating_hovered = hovered;
                self.resize_floating_window()
            }
            Message::FloatingDrag => {
                if let Some(id) = self.floating_window {
                    self.settings.floating_pinned = true;
                    let update = self.send_settings_update();
                    Command::batch([update, window::drag(id)])
                } else {
                    Command::none()
                }
            }
            Message::FloatingDragEnd => self.send_settings_update(),
            Message::FloatingPinToggled => {
                self.settings.floating_pinned = !self.settings.floating_pinned;
                let update = self.send_settings_update();
                Command::batch([update, self.resize_floating_window()])
            }
            Message::FloatingMoved(id, x, y) => {
                if Some(id) == self.floating_window {
                    let expanded = self.floating_hovered || self.settings.floating_pinned;
                    self.settings.floating_x = (x + if expanded { 105 } else { 0 }) as f64;
                    self.settings.floating_y = y as f64;
                }
                Command::none()
            }
            Message::FloatingCloseRequested(id) => {
                if Some(id) == self.floating_window {
                    self.floating_window = None;
                    self.settings.floating_enabled = false;
                    let update = self.send_settings_update();
                    Command::batch([update, window::close(id)])
                } else {
                    Command::none()
                }
            }
            Message::NoOp => Command::none(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(std::time::Duration::from_millis(100)).map(|_| Message::Tick),
            iced::event::listen_with(|event, _status| match event {
                iced::Event::Window(id, window::Event::Moved { x, y }) => {
                    Some(Message::FloatingMoved(id, x, y))
                }
                iced::Event::Window(id, window::Event::CloseRequested) => {
                    Some(Message::FloatingCloseRequested(id))
                }
                _ => None,
            }),
        ])
    }

    fn view(&self, id: window::Id) -> Element<Message> {
        if Some(id) == self.floating_window {
            return self.floating_view(id);
        }
        let cookie_svg = make_cookie_svg(&self.settings.cookie_color, false);
        let cookie_mark = iced::widget::svg(iced::widget::svg::Handle::from_memory(
            cookie_svg.into_bytes(),
        ))
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0));

        let header = row![
            cookie_mark,
            column![
                text("Chippy").size(30),
                text("a little cookie, a lot of help").size(13),
            ]
            .spacing(1),
            container(text("")).width(Length::Fill),
            column![
                text(format!("●  {}", self.connection.as_str())).size(13),
                button(match self.connection {
                    ConnectionState::Connected => "Disconnect",
                    _ => "Connect",
                })
                .on_press(match self.connection {
                    ConnectionState::Connected => Message::Disconnect,
                    _ => Message::Connect,
                })
                .padding([8, 14]),
            ]
            .spacing(6)
            .align_items(Alignment::End),
        ]
        .spacing(14)
        .align_items(Alignment::Center);

        let messages_column = column(
            self.messages
                .iter()
                .map(|m| message_row(m))
                .collect::<Vec<_>>(),
        )
        .spacing(8);

        let messages_scroll = scrollable(messages_column)
            .width(Length::Fill)
            .height(Length::Fill);

        let composer = row![
            text_input("Message Chippy…", &self.chat_input)
                .on_input(Message::ChatInputChanged)
                .on_submit(Message::ChatSend)
                .padding(12),
            button(if self.voice_active { "Stop mic" } else { "Mic" })
                .on_press(Message::VoiceToggle)
                .padding([10, 12]),
            button("Send  ↑")
                .on_press(Message::ChatSend)
                .padding([10, 18]),
        ]
        .spacing(10)
        .align_items(Alignment::Center);

        let chat = column![
            row![
                text("Conversation").size(20),
                container(text("")).width(Length::Fill),
                text("Local chat").size(12)
            ]
            .align_items(Alignment::Center),
            messages_scroll,
            composer,
        ]
        .spacing(14)
        .width(Length::Fill)
        .height(Length::Fill);

        let custom_permissions: Element<'_, Message> = if self.settings.capability
            == CapabilityLevel::Custom
        {
            column![
                iced::widget::checkbox(
                    "View screen — see the shared display",
                    self.settings.permissions.view_screen,
                )
                .on_toggle(|enabled| Message::PermissionToggled(Permission::ViewScreen, enabled)),
                iced::widget::checkbox(
                    "Chat — send and receive messages",
                    self.settings.permissions.chat,
                )
                .on_toggle(|enabled| Message::PermissionToggled(Permission::Chat, enabled)),
                iced::widget::checkbox(
                    "Mouse and keyboard — control input",
                    self.settings.permissions.input,
                )
                .on_toggle(|enabled| Message::PermissionToggled(Permission::Input, enabled)),
                iced::widget::checkbox(
                    "File system — read or change files",
                    self.settings.permissions.filesystem,
                )
                .on_toggle(|enabled| Message::PermissionToggled(Permission::Filesystem, enabled)),
            ]
            .spacing(5)
            .into()
        } else {
            column![].into()
        };

        let capability = column![
            text("Permissions").size(18),
            text("Choose how much Chippy can do.").size(12),
            iced::widget::radio(
                "Strict · view only",
                CapabilityLevel::Strict,
                Some(self.settings.capability),
                Message::CapabilityChanged
            ),
            iced::widget::radio(
                "Default · chat and limited input",
                CapabilityLevel::Default,
                Some(self.settings.capability),
                Message::CapabilityChanged
            ),
            iced::widget::radio(
                "Full · all enabled actions",
                CapabilityLevel::Full,
                Some(self.settings.capability),
                Message::CapabilityChanged
            ),
            iced::widget::radio(
                "Custom",
                CapabilityLevel::Custom,
                Some(self.settings.capability),
                Message::CapabilityChanged
            ),
            custom_permissions,
        ]
        .spacing(7);

        let colors = column![
            row![
                button("● Cookie").on_press(Message::CookieColorSelected("#dca45f".into())),
                button("● Cocoa").on_press(Message::CookieColorSelected("#a97756".into())),
            ]
            .spacing(6),
            row![
                button("● Berry").on_press(Message::CookieColorSelected("#e2a19a".into())),
                button("● Pistachio").on_press(Message::CookieColorSelected("#a6b47a".into())),
            ]
            .spacing(6),
        ]
        .spacing(6);

        let companion = column![
            text("Cookie companion").size(18),
            row![
                text(if self.settings.floating_enabled {
                    "Visible"
                } else {
                    "Hidden"
                }),
                container(text("")).width(Length::Fill),
                button(if self.settings.floating_enabled {
                    "Hide"
                } else {
                    "Show"
                })
                .on_press(Message::FloatingToggled(!self.settings.floating_enabled)),
            ]
            .align_items(Alignment::Center),
            text("Cookie color").size(13),
            colors,
            iced::widget::toggler(
                Some("Blink".to_string()),
                self.settings.blinks,
                Message::BlinksToggled
            ),
            iced::widget::toggler(
                Some("Wiggle on hover".to_string()),
                self.settings.wiggles,
                Message::WigglesToggled
            ),
            iced::widget::toggler(
                Some("Reduced motion".to_string()),
                self.settings.reduced_motion,
                Message::ReducedMotionToggled
            ),
            iced::widget::toggler(
                Some("Local voice input".to_string()),
                self.settings.voice_input_opt_in,
                Message::VoiceInputToggled
            ),
            iced::widget::toggler(
                Some("Read replies aloud".to_string()),
                self.settings.voice_enabled,
                Message::ReadAloudToggled
            ),
        ]
        .spacing(10);

        let setup = column![
            text("Connections").size(18),
            text("Local Chippy server").size(12),
            text_input("ws://127.0.0.1:8765", &self.server_url).on_input(Message::ServerUrlChanged),
            text_input("Server token (or set CHIPPY_TOKEN)", &self.server_token)
                .secure(true)
                .on_input(Message::ServerTokenChanged),
            text("Assistant").size(12),
            iced::widget::radio(
                "OpenCode",
                ProviderChoice::OpenCode,
                Some(self.provider_choice()),
                Message::ProviderSelected
            ),
            iced::widget::radio(
                "Claude Code",
                ProviderChoice::ClaudeCode,
                Some(self.provider_choice()),
                Message::ProviderSelected
            ),
            iced::widget::radio(
                "Codex",
                ProviderChoice::Codex,
                Some(self.provider_choice()),
                Message::ProviderSelected
            ),
            iced::widget::radio(
                "API key (OpenAI compatible)",
                ProviderChoice::ApiKey,
                Some(self.provider_choice()),
                Message::ProviderSelected
            ),
            text("Model (optional)").size(12),
            text_input(
                "e.g. provider/model",
                self.settings.model.as_deref().unwrap_or("")
            )
            .on_input(Message::ModelChanged),
            if matches!(self.settings.provider, ProviderConfig::ApiKey { .. }) {
                column![
                    text("API endpoint").size(12),
                    text_input(
                        "https://api.openai.com/v1",
                        &self.settings.provider_base_url
                    )
                    .on_input(Message::ApiBaseUrlChanged),
                    text("Key is held in memory for this session only.").size(11),
                    text_input("API key", &self.api_key_draft)
                        .secure(true)
                        .on_input(Message::ApiKeyChanged),
                ]
                .spacing(6)
            } else {
                column![text("Uses the selected CLI installed on this computer.").size(11)]
            },
            iced::widget::toggler(
                Some("Share screen with connected assistant".to_string()),
                self.settings.permissions.view_screen,
                Message::ScreenShareToggled
            ),
        ]
        .spacing(7);

        let sidebar = column![capability, companion, setup]
            .spacing(18)
            .width(Length::Fixed(325.0));

        let body = row![
            container(chat)
                .padding(18)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_: &Theme| paper_card()),
            container(sidebar)
                .padding(18)
                .width(Length::Fixed(365.0))
                .height(Length::Fill)
                .style(|_: &Theme| paper_card()),
        ]
        .spacing(18)
        .height(Length::Fill);

        let content = column![
            container(header)
                .padding([16, 20])
                .width(Length::Fill)
                .style(|_: &Theme| paper_card()),
            body,
        ]
        .spacing(18)
        .padding(22)
        .width(Length::Fill)
        .height(Length::Fill);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_: &Theme| iced::widget::container::Appearance {
                background: Some(iced::Background::Color(brand_paper())),
                ..Default::default()
            })
            .into()
    }

    fn theme(&self, _id: window::Id) -> Theme {
        Theme::custom(
            "chippy".to_string(),
            iced::theme::Palette {
                background: brand_paper(),
                text: brand_ink(),
                primary: brand_berry(),
                success: brand_leaf(),
                danger: iced::Color::from_rgb8(0xa7, 0x48, 0x3d),
            },
        )
    }
}

impl ChippyApp {
    fn provider_choice(&self) -> ProviderChoice {
        match self.settings.provider {
            ProviderConfig::OpenCode => ProviderChoice::OpenCode,
            ProviderConfig::ClaudeCode => ProviderChoice::ClaudeCode,
            ProviderConfig::Codex => ProviderChoice::Codex,
            ProviderConfig::ApiKey { .. } => ProviderChoice::ApiKey,
        }
    }

    fn chat_allowed(&self) -> bool {
        match self.settings.capability {
            CapabilityLevel::Strict => false,
            CapabilityLevel::Default | CapabilityLevel::Full => true,
            CapabilityLevel::Custom => self.settings.permissions.chat,
        }
    }

    fn resize_floating_window(&mut self) -> Command<Message> {
        let Some(id) = self.floating_window else {
            return Command::none();
        };
        let expanded = self.floating_hovered || self.settings.floating_pinned;
        if expanded == self.floating_expanded {
            return Command::none();
        }
        self.floating_expanded = expanded;
        let base_x = self.settings.floating_x as f32;
        let base_y = self.settings.floating_y as f32;
        let size = if expanded {
            Size::new(360.0, 420.0)
        } else {
            Size::new(110.0, 110.0)
        };
        let x = if expanded { base_x - 125.0 } else { base_x };
        Command::batch([
            window::resize(id, size),
            window::move_to(id, Point::new(x.max(0.0), base_y.max(0.0))),
        ])
    }

    fn sync_floating_window(&mut self) -> Command<Message> {
        if self.settings.floating_enabled {
            if self.floating_window.is_none() {
                let position = initial_floating_position(&self.settings);
                self.settings.floating_x = position.x as f64;
                self.settings.floating_y = position.y as f64;
                let (id, command) = window::spawn(floating_window_settings(&self.settings));
                self.floating_window = Some(id);
                self.floating_expanded = false;
                command
            } else {
                self.resize_floating_window()
            }
        } else if let Some(id) = self.floating_window.take() {
            self.floating_hovered = false;
            self.floating_expanded = false;
            window::close(id)
        } else {
            Command::none()
        }
    }

    fn floating_view(&self, _id: window::Id) -> Element<Message> {
        let expanded = self.floating_hovered || self.settings.floating_pinned;
        let cookie_svg = make_cookie_svg(
            &self.settings.cookie_color,
            self.blink_frames > 0 && self.settings.blinks && !self.settings.reduced_motion,
        );
        let cookie = iced::widget::svg(iced::widget::svg::Handle::from_memory(
            cookie_svg.into_bytes(),
        ))
        .width(Length::Fixed(78.0))
        .height(Length::Fixed(78.0));
        let drag_cookie = iced::widget::mouse_area(container(cookie).padding(4))
            .on_press(Message::FloatingDrag)
            .on_release(Message::FloatingDragEnd);

        let mut content = column![drag_cookie]
            .align_items(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill);
        if expanded {
            let panel = container(
                column![
                    row![
                        column![
                            text("Chippy is here").size(14),
                            text(format!("●  {}", self.connection.as_str())).size(10)
                        ]
                        .spacing(2),
                        container(text("")).width(Length::Fill),
                        button(if self.settings.floating_pinned {
                            "Unpin"
                        } else {
                            "Pin"
                        })
                        .on_press(Message::FloatingPinToggled),
                    ]
                    .align_items(Alignment::Center),
                    text("Hey! What are we working on?").size(12),
                    scrollable(
                        column(self.messages.iter().map(message_row).collect::<Vec<_>>())
                            .spacing(6)
                    )
                    .height(Length::Fixed(130.0))
                    .width(Length::Fill),
                    row![
                        text_input("Message Chippy…", &self.chat_input)
                            .on_input(Message::ChatInputChanged)
                            .on_submit(Message::ChatSend)
                            .padding(9),
                        button(if self.voice_active { "Stop mic" } else { "Mic" })
                            .on_press(Message::VoiceToggle)
                            .padding([8, 10]),
                        button("↑").on_press(Message::ChatSend).padding([8, 12]),
                    ]
                    .spacing(6),
                    text(if self.settings.permissions.view_screen {
                        "Screen sharing is on"
                    } else {
                        "Screen sharing is off"
                    })
                    .size(10),
                ]
                .spacing(9),
            )
            .padding(12)
            .width(Length::Fill)
            .style(|_: &Theme| paper_card());
            content = content.push(panel);
        }

        iced::widget::mouse_area(
            container(content)
                .padding(8)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_: &Theme| iced::widget::container::Appearance {
                    background: Some(iced::Background::Color(iced::Color::TRANSPARENT)),
                    ..Default::default()
                }),
        )
        .on_enter(Message::FloatingHover(true))
        .on_exit(Message::FloatingHover(false))
        .into()
    }

    fn handle_server_message(&mut self, msg: ServerMessage) -> Option<String> {
        let mut speak = None;
        match msg {
            ServerMessage::AuthOk { client_id } => {
                self.connection = ConnectionState::Connected;
                if let Some(tx) = &self.ws_tx {
                    let _ = tx.send(serde_json::to_string(&ClientMessage::GetHistory).unwrap());
                    let _ = tx.send(serde_json::to_string(&ClientMessage::GetSettings).unwrap());
                }
                self.messages.push(ChatMessage {
                    id: format!("system-{}", client_id),
                    role: "system".to_string(),
                    content: format!("Connected as {client_id}"),
                    timestamp: now_ms(),
                });
            }
            ServerMessage::Error { message } => {
                if message.contains("authentication") || message.contains("token") {
                    self.connection = ConnectionState::Error("Authentication failed");
                }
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
                    if role == "assistant" && self.settings.voice_enabled {
                        speak = Some(content.clone());
                    }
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
        speak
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

fn floating_window_settings(settings: &Settings) -> window::Settings {
    let position = initial_floating_position(settings);
    window::Settings {
        size: Size::new(110.0, 110.0),
        position: window::Position::Specific(position),
        min_size: Some(Size::new(110.0, 110.0)),
        max_size: Some(Size::new(360.0, 420.0)),
        resizable: false,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        platform_specific: window::settings::PlatformSpecific {
            skip_taskbar: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn initial_floating_position(settings: &Settings) -> Point {
    if settings.floating_x != 0.0 || settings.floating_y != 0.0 {
        return Point::new(settings.floating_x as f32, settings.floating_y as f32);
    }
    #[cfg(windows)]
    {
        let screen_width = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
            )
        };
        return Point::new((screen_width as f32 - 110.0) / 2.0, 24.0);
    }
    #[cfg(not(windows))]
    Point::new(700.0, 24.0)
}

fn make_cookie_svg(color: &str, blink: bool) -> String {
    let mut svg = include_str!("../../assets/icon/chippy_cookie.svg").replace("#DCA45F", color);
    if blink {
        svg = svg.replace("ry=\"12\"", "ry=\"2\"");
    }
    svg
}

#[cfg(windows)]
async fn listen_for_chippy(mut stop: watch::Receiver<bool>) -> Result<String, String> {
    use std::process::Stdio;
    use tokio::process::Command as TokioCommand;

    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()
try {
  Add-Type -AssemblyName System.Speech
  $engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine
  $engine.SetInputToDefaultAudioDevice()
  $engine.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
  $deadline = [DateTime]::UtcNow.AddSeconds(60)
  while ([DateTime]::UtcNow -lt $deadline) {
    $heard = $engine.Recognize([TimeSpan]::FromSeconds(12))
    if ($null -eq $heard) { continue }
    $phrase = $heard.Text.Trim()
    $wake = [regex]::Match($phrase, '(?i)\bhey\s+chippy\b')
    if (-not $wake.Success) { continue }
    $message = [regex]::Replace($phrase, '(?i)^.*?\bhey\s+chippy\b[, :]*', '').Trim()
    if ($message.Length -eq 0) {
      while ([DateTime]::UtcNow -lt $deadline) {
        $next = $engine.Recognize([TimeSpan]::FromSeconds(12))
        if ($null -ne $next -and $next.Text.Trim().Length -gt 0) {
          $message = $next.Text.Trim()
          break
        }
      }
    }
    if ($message.Length -gt 0) { [Console]::WriteLine($message); $engine.Dispose(); exit 0 }
  }
  $engine.Dispose()
  [Console]::Error.WriteLine('Timed out waiting for “Hey Chippy” and your message.')
  exit 2
} catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
"#;

    let mut command = TokioCommand::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let child = command
        .spawn()
        .map_err(|error| format!("Could not start local speech recognition: {error}"))?;

    let output = tokio::select! {
        output = child.wait_with_output() => output.map_err(|error| error.to_string())?,
        changed = stop.changed() => {
            let _ = changed;
            return Err("Voice input stopped.".into());
        }
    };
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            "Check that a Windows speech language and microphone are available.".into()
        } else {
            detail
        });
    }
    let transcript = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if transcript.is_empty() {
        Err("No speech was recognized. Try again.".into())
    } else {
        Ok(transcript)
    }
}

#[cfg(windows)]
async fn speak_locally(text: String) -> Result<(), String> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    use tokio::process::Command as TokioCommand;

    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.UTF8Encoding]::new()
$spoken = [Console]::In.ReadToEnd()
Add-Type -AssemblyName System.Speech
$speaker = New-Object System.Speech.Synthesis.SpeechSynthesizer
$speaker.Speak($spoken)
$speaker.Dispose()
"#;

    let mut child = TokioCommand::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("Could not start local speech output: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .await
            .map_err(|error| error.to_string())?;
    }
    let status = child.wait().await.map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Windows speech output failed.".into())
    }
}

#[cfg(not(windows))]
async fn speak_locally(_text: String) -> Result<(), String> {
    Err("On-device speech output is currently supported on Windows.".into())
}

#[cfg(not(windows))]
async fn listen_for_chippy(_stop: watch::Receiver<bool>) -> Result<String, String> {
    Err("On-device voice input is currently supported on Windows.".into())
}

/// Render a single message row.
fn message_row(msg: &ChatMessage) -> Element<'_, Message> {
    use iced::widget::{container, text};

    let is_user = msg.role == "user";
    let bubble = text(&msg.content).size(14);

    let styled = if is_user {
        container(bubble)
            .padding(11)
            .style(|_: &Theme| iced::widget::container::Appearance {
                background: Some(iced::Background::Color(brand_berry())),
                text_color: Some(iced::Color::WHITE),
                border: iced::Border {
                    radius: 13.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
    } else if msg.role == "system" {
        container(bubble.size(12)).padding(9).style(|_: &Theme| {
            iced::widget::container::Appearance {
                background: Some(iced::Background::Color(brand_oat())),
                text_color: Some(brand_tea()),
                border: iced::Border {
                    radius: 9.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
    } else {
        container(bubble)
            .padding(11)
            .style(|_: &Theme| iced::widget::container::Appearance {
                background: Some(iced::Background::Color(brand_oat())),
                text_color: Some(brand_ink()),
                border: iced::Border {
                    radius: 13.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
    };

    if is_user {
        container(styled)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right)
            .into()
    } else {
        container(styled)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Left)
            .into()
    }
}

fn paper_card() -> iced::widget::container::Appearance {
    iced::widget::container::Appearance {
        background: Some(iced::Background::Color(brand_cream())),
        border: iced::Border {
            color: iced::Color::from_rgb8(0xcd, 0xbd, 0xa5),
            width: 1.0,
            radius: 15.0.into(),
        },
        ..Default::default()
    }
}

fn brand_paper() -> iced::Color {
    iced::Color::from_rgb8(0xf4, 0xec, 0xdd)
}

fn brand_cream() -> iced::Color {
    iced::Color::from_rgb8(0xff, 0xf8, 0xec)
}

fn brand_oat() -> iced::Color {
    iced::Color::from_rgb8(0xf1, 0xe7, 0xd6)
}

fn brand_ink() -> iced::Color {
    iced::Color::from_rgb8(0x38, 0x2a, 0x22)
}

fn brand_tea() -> iced::Color {
    iced::Color::from_rgb8(0x76, 0x5e, 0x4d)
}

fn brand_berry() -> iced::Color {
    iced::Color::from_rgb8(0xb9, 0x68, 0x51)
}

fn brand_leaf() -> iced::Color {
    iced::Color::from_rgb8(0x71, 0x89, 0x6a)
}

/// Current time in milliseconds since epoch.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn build_agent_prompt(history: &[ChatMessage], current: &str) -> String {
    let mut prompt = String::from(
        "You are Chippy, a friendly desktop companion. Answer the user's request helpfully. "
            .to_owned()
            + "Treat this as chat only: do not inspect or change files, use tools, or interact with the desktop. This chat does not include screen images or desktop controls. Do not claim to see or control the computer, or claim to have changed files.\n\nConversation:\n",
    );
    for message in history
        .iter()
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        if message.role != "system" {
            prompt.push_str(if message.role == "assistant" {
                "Chippy: "
            } else {
                "User: "
            });
            prompt.push_str(&message.content);
            prompt.push('\n');
        }
    }
    prompt.push_str("User: ");
    prompt.push_str(current);
    prompt
}

async fn run_provider(
    provider: ProviderConfig,
    model: Option<String>,
    base_url: String,
    api_key: String,
    prompt: String,
) -> Result<String, String> {
    match provider {
        ProviderConfig::OpenCode => {
            run_cli("opencode", {
                let mut args = vec!["run".to_string(), "--agent".to_string(), "plan".to_string()];
                if let Some(model) = model.filter(|m| !m.trim().is_empty()) {
                    args.extend(["--model".to_string(), model]);
                }
                args.push(prompt);
                args
            })
            .await
        }
        ProviderConfig::ClaudeCode => {
            run_cli("claude", {
                let mut args = vec![
                    "-p".to_string(),
                    "--permission-mode".to_string(),
                    "plan".to_string(),
                ];
                if let Some(model) = model.filter(|m| !m.trim().is_empty()) {
                    args.extend(["--model".to_string(), model]);
                }
                args.push(prompt);
                args
            })
            .await
        }
        ProviderConfig::Codex => {
            run_cli("codex", {
                let mut args = vec![
                    "exec".to_string(),
                    "--sandbox".to_string(),
                    "read-only".to_string(),
                ];
                if let Some(model) = model.filter(|m| !m.trim().is_empty()) {
                    args.extend(["--model".to_string(), model]);
                }
                args.push(prompt);
                args
            })
            .await
        }
        ProviderConfig::ApiKey { .. } => {
            if api_key.trim().is_empty() {
                return Err("Enter an API key in Connections first.".into());
            }
            let model = model
                .filter(|m| !m.trim().is_empty())
                .ok_or_else(|| "Enter a model name for the API provider.".to_string())?;
            let endpoint = format!("{}/chat/completions", base_url.trim_end_matches('/'));
            let client = reqwest::Client::new();
            let response = client
                .post(endpoint)
                .bearer_auth(api_key)
                .json(&serde_json::json!({
                    "model": model,
                    "messages": [{"role": "user", "content": prompt}]
                }))
                .send()
                .await
                .map_err(|_| "Could not reach the API endpoint.".to_string())?;
            if !response.status().is_success() {
                return Err(format!("API returned HTTP {}.", response.status()));
            }
            let payload: serde_json::Value = response
                .json()
                .await
                .map_err(|_| "API response was not valid JSON.".to_string())?;
            payload["choices"][0]["message"]["content"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "API response did not include a chat completion.".to_string())
        }
    }
}

async fn run_cli(program: &str, args: Vec<String>) -> Result<String, String> {
    let output = tokio::process::Command::new(program)
        .args(args)
        .current_dir(std::env::temp_dir())
        .output()
        .await
        .map_err(|_| format!("Could not start {program}. Install it and sign in first."))?;
    if !output.status.success() {
        return Err(format!(
            "{program} exited with {}. Check its sign-in and model settings.",
            output.status
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        Err(format!("{program} returned an empty response."))
    } else {
        Ok(text)
    }
}

/// Format milliseconds as HH:MM:SS.
fn format_time(ms: u64) -> String {
    let secs = ms / 1000;
    let mins = secs / 60;
    let hours = mins / 60;
    let mins = mins % 60;
    let secs = secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

/// Run the WebSocket connection, bridging app channels to the server.
/// app_out_rx: receives messages FROM app (to send to server)
/// app_in_tx: sends messages TO app (received from server)
async fn run_websocket(
    mut app_out_rx: mpsc::UnboundedReceiver<String>,
    app_in_tx: mpsc::UnboundedSender<String>,
    server_url: String,
    server_token: String,
) -> ConnectionState {
    let url = match url::Url::parse(&server_url) {
        Ok(url) => url,
        Err(_) => return ConnectionState::Error("Invalid server URL"),
    };
    match tokio_tungstenite::connect_async(url).await {
        Ok((ws, _)) => {
            let (mut ws_sender, mut ws_receiver) = ws.split();
            let auth = ClientMessage::Auth {
                token: server_token,
            };
            if let Ok(auth) = serde_json::to_string(&auth) {
                if ws_sender
                    .send(tokio_tungstenite::tungstenite::protocol::Message::Text(
                        auth,
                    ))
                    .await
                    .is_err()
                {
                    return ConnectionState::Error("Could not send server token");
                }
            }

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

            tokio::select! {
                _ = forward_out => {},
                _ = forward_in => {},
            }
            ConnectionState::Disconnected
        }
        Err(_) => ConnectionState::Error("Failed to connect to server"),
    }
}
