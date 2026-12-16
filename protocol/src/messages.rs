//! Wire messages exchanged over the WebSocket between the Chippy server,
// the main app window, and the floating cookie widget.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::CapabilityLevel;

/// A single chat message in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String, // "user" | "assistant" | "system"
    pub content: String,
    pub timestamp: u64, // milliseconds since epoch
}

/// Provider configuration for connecting an assistant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ProviderConfig {
    OpenCode,
    ClaudeCode,
    Codex,
    ApiKey { key: String },
}

/// Individual permission flags for Custom capability mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permissions {
    pub view_screen: bool,
    pub chat: bool,
    pub input: bool,
    pub filesystem: bool,
}

/// Persisted settings shared by the main app and floating widget.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: ProviderConfig,
    /// Base URL for the user-configured OpenAI-compatible API endpoint.
    pub provider_base_url: String,
    pub model: Option<String>,
    pub capability: CapabilityLevel,
    pub permissions: Permissions,
    pub floating_enabled: bool,
    pub floating_pinned: bool,
    pub floating_visible: bool,
    pub floating_x: f64,
    pub floating_y: f64,
    pub cookie_color: String, // hex #RRGGBB
    pub blinks: bool,
    pub wiggles: bool,
    pub reduced_motion: bool,
    pub voice_enabled: bool,
    pub voice_input_opt_in: bool,
    pub microphone_active: bool,
    pub start_with_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: ProviderConfig::OpenCode,
            provider_base_url: "https://api.openai.com/v1".to_string(),
            model: None,
            capability: CapabilityLevel::Strict,
            permissions: Permissions {
                view_screen: false,
                chat: false,
                input: false,
                filesystem: false,
            },
            floating_enabled: true,
            floating_pinned: false,
            floating_visible: true,
            floating_x: 0.0,
            floating_y: 0.0,
            cookie_color: "#dca45f".to_string(),
            blinks: true,
            wiggles: true,
            reduced_motion: false,
            voice_enabled: false,
            voice_input_opt_in: false,
            microphone_active: false,
            start_with_windows: false,
        }
    }
}

/// Position/state of the floating cookie widget.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloatingState {
    pub pinned: bool,
    pub visible: bool,
    pub x: f64,
    pub y: f64,
}

/// Messages sent from client (main app / floating widget) to the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMessage {
    /// Authenticate with an API key or agent token.
    Auth { token: String },
    /// Set the capability level for this session.
    Capability { level: super::CapabilityLevel },
    /// Move the remote cursor.
    CursorMove { x: f64, y: f64 },
    /// Click a mouse button.
    CursorClick { button: String },
    /// Press / release a keyboard key.
    KeyPress { key: String, down: bool },
    /// Send a chat message.
    Chat { message: String },
    /// Persist and broadcast a provider response.
    AssistantChat {
        message: String,
        id: String,
        timestamp: u64,
    },
    /// Request a fresh screen frame.
    RequestScreen,
    /// Request the current capability level.
    GetCapability,
    /// Request the full conversation history.
    GetHistory,
    /// Request current settings.
    GetSettings,
    /// Update settings (shared across main + floating).
    UpdateSettings { settings: Settings },
    /// Update floating widget state (position, pinned, visible).
    SetFloatingState { state: FloatingState },
    /// Connect to a provider (OpenCode / Claude Code / Codex / API key).
    ConnectProvider { provider: ProviderConfig },
}

/// Messages sent from the server to the client.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    /// Authentication succeeded.
    AuthOk { client_id: String },
    /// Authentication failed.
    AuthError { reason: String },
    /// A compressed screen frame (JPEG bytes).
    ScreenFrame {
        data: Vec<u8>,
        width: u32,
        height: u32,
        seq: u64,
    },
    /// Remote cursor position update (from the AI's cursor).
    CursorUpdate { client_id: String, x: f64, y: f64 },
    /// Remote cursor click.
    CursorClick { client_id: String, button: String },
    /// Chat message (broadcast to all clients).
    Chat { from: String, message: String },
    /// A structured chat message (role, content, timestamp).
    ChatMessage {
        id: String,
        role: String,
        content: String,
        timestamp: u64,
    },
    /// Full conversation history.
    History { messages: Vec<ChatMessage> },
    /// Current settings.
    Settings { settings: Settings },
    /// Capability level changed.
    CapabilityChanged { level: super::CapabilityLevel },
    /// Capability level response.
    Capability { level: super::CapabilityLevel },
    /// Error notification.
    Error { message: String },
}

/// A uniquely identified cursor (one per connected client).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorIdentity {
    pub id: Uuid,
    pub name: String,
    pub color: String, // hex #RRGGBB
}

impl CursorIdentity {
    pub fn new(name: impl Into<String>, color: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            color: color.into(),
        }
    }
}
