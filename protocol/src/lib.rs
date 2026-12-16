//! Shared protocol between the Chippy server and UI / agent clients.

pub mod capability;
pub mod messages;

pub use capability::CapabilityLevel;
pub use messages::{ClientMessage, ServerMessage};


