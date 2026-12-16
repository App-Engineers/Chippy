//! Chippy server core.
//!
//! Runs a local WebSocket server that:
//!   * captures the screen and streams compressed frames to clients
//!   * injects mouse / keyboard input based on capability level
//!   * enforces strict / default / full / custom permissions
//!   * authenticates clients with an API key / agent token
//!   * relays chat messages between clients

mod auth;
mod capability;
mod chat;
mod input_injector;
mod screen_capture;
mod ws_server;

pub use auth::AuthManager;
pub use capability::CapabilityManager;
pub use chat::ChatRelay;
pub use input_injector::InputInjector;
pub use screen_capture::ScreenCapture;
pub use ws_server::WsServer;

use chippy_protocol::CapabilityLevel;

/// Top-level server handle.
pub struct ChippyServer {
    pub auth: AuthManager,
    pub capability: CapabilityManager,
    pub chat: ChatRelay,
    pub input: InputInjector,
    pub capture: ScreenCapture,
    pub ws: WsServer,
}

impl ChippyServer {
    pub fn new(bind_addr: &str, token: Option<String>) -> Result<Self, Box<dyn std::error::Error>> {
        let auth = AuthManager::new(token)?;
        let capability = CapabilityManager::new(CapabilityLevel::Strict);
        let chat = ChatRelay::new();
        let input = InputInjector::new(&capability);
        let capture = ScreenCapture::new()?;
        let ws = WsServer::new(bind_addr)?;

        Ok(Self {
            auth,
            capability,
            chat,
            input,
            capture,
            ws,
        })
    }

    pub fn set_token(&mut self, token: String) {
        self.auth.set_token(token);
    }

    pub fn set_capability(&mut self, level: CapabilityLevel) {
        self.capability.set_level(level);
        self.input.set_capability(level);
    }

    pub fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        self.ws.run(self.auth, self.capability, self.chat, self.input, self.capture)
    }
}
