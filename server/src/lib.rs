//! Chippy server core.
//!
//! Runs a local WebSocket server that:
//!   * captures the screen and streams compressed frames to clients
//!   * injects mouse / keyboard input based on capability level
//!   * enforces strict / default / full / custom permissions
//!   * authenticates clients with an API key / agent token
//!   * relays chat messages between clients
//!   * persists conversation history and settings locally

mod auth;
mod capability;
mod chat;
mod conversation;
mod input_injector;
mod screen_capture;
mod settings;
mod ws_server;

pub use auth::AuthManager;
pub use capability::CapabilityManager;
pub use chat::ChatRelay;
pub use conversation::ConversationStore;
pub use input_injector::InputInjector;
pub use screen_capture::ScreenCapture;
pub use settings::SettingsStore;
pub use ws_server::WsServer;

use chippy_protocol::CapabilityLevel;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Top-level server handle.
pub struct ChippyServer {
    pub auth: AuthManager,
    pub capability: CapabilityManager,
    pub chat: ChatRelay,
    pub conversation: ConversationStore,
    pub input: InputInjector,
    pub capture: ScreenCapture,
    pub settings: SettingsStore,
    pub ws: WsServer,
}

impl ChippyServer {
    pub fn new(bind_addr: &str, token: Option<String>) -> Result<Self, Box<dyn std::error::Error>> {
        let auth = AuthManager::new(token)?;
        let chat = ChatRelay::new();
        let conversation = ConversationStore::new()?;
        let capture = ScreenCapture::new()?;
        let settings = SettingsStore::new()?;
        let capability = CapabilityManager::from_settings(&settings.settings());
        let input = InputInjector::new(&capability);
        let ws = WsServer::new(bind_addr)?;

        Ok(Self {
            auth,
            capability,
            chat,
            conversation,
            input,
            capture,
            settings,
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

    /// Run the server until the shutdown flag is set or an error occurs.
    pub fn run_with_shutdown(
        self,
        shutdown: Arc<AtomicBool>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.ws.run_with_shutdown(
            self.auth,
            self.capability,
            self.chat,
            self.conversation,
            self.input,
            self.capture,
            self.settings,
            shutdown,
        )
    }

    /// Run the server until an error occurs (no external shutdown signal).
    pub fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        let shutdown = Arc::new(AtomicBool::new(false));
        self.ws.run_with_shutdown(
            self.auth,
            self.capability,
            self.chat,
            self.conversation,
            self.input,
            self.capture,
            self.settings,
            shutdown,
        )
    }
}
