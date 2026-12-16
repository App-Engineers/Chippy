//! Minimal UI stub — Codex will redesign this with branding/animation.
//! Compiles as a placeholder until the real UI is built.

use iced::{
    Alignment, Application, Command, Element, Length, Subscription, Theme,
};
use chippy_protocol::messages::ServerMessage;
use chippy_protocol::CapabilityLevel;

pub struct ChippyApp {
    connected: bool,
    capability: CapabilityLevel,
    messages: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Connect,
    Disconnect,
    CapabilityChanged(CapabilityLevel),
    ServerMessage(ServerMessage),
    Tick,
}

impl Application for ChippyApp {
    type Executor = iced::executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: ()) -> (Self, Command<Message>) {
        (
            Self {
                connected: false,
                capability: CapabilityLevel::Strict,
                messages: Vec::new(),
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        "Chippy".into()
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::Connect => {
                self.connected = true;
                self.messages.push("Connected".into());
                Command::none()
            }
            Message::Disconnect => {
                self.connected = false;
                Command::none()
            }
            Message::CapabilityChanged(level) => {
                self.capability = level;
                self.messages.push(format!("Capability: {:?}", level));
                Command::none()
            }
            Message::ServerMessage(msg) => match msg {
                ServerMessage::AuthOk { client_id } => {
                    self.messages.push(format!("Auth OK: {client_id}"));
                    Command::none()
                }
                ServerMessage::Error { message } => {
                    self.messages.push(format!("Error: {message}"));
                    Command::none()
                }
                _ => Command::none(),
            },
            Message::Tick => Command::none(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::none()
    }

    fn view(&self) -> Element<Message> {
        use iced::widget::{button, column, container, row, text, text_input};

        let connect_btn = if self.connected {
            button("Disconnect").on_press(Message::Disconnect)
        } else {
            button("Connect").on_press(Message::Connect)
        };

        let content = column![
            text("Chippy").size(30),
            text(format!("Connected: {}", self.connected)),
            text(format!("Capability: {:?}", self.capability)),
            row![
                connect_btn,
                text_input("token", "").on_input(|_| Message::Tick),
            ]
            .spacing(10),
            column(
                self.messages
                    .iter()
                    .map(|m| text(m).into())
                    .collect::<Vec<_>>(),
            )
            .spacing(5),
        ]
        .spacing(20)
        .padding(20)
        .align_items(Alignment::Center);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x()
            .center_y()
            .into()
    }
}
