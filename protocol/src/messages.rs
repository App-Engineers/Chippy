//! Wire messages exchanged over the WebSocket.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Messages sent from client (agent / UI) to the server.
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
    /// Request a fresh screen frame.
    RequestScreen,
    /// Request the current capability level.
    GetCapability,
}

/// Messages sent from the server to the client.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    /// Authentication succeeded.
    AuthOk { client_id: String },
    /// Authentication failed.
    AuthError { reason: String },
    /// A compressed screen frame (JPEG/PNG bytes).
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
    /// Chat message.
    Chat { from: String, message: String },
    /// Capability level changed.
    CapabilityChanged { level: super::CapabilityLevel },
    /// Error notification.
    Error { message: String },
    /// Capability level response.
    Capability { level: super::CapabilityLevel },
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


