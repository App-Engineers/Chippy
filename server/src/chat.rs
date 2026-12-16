//! Chat relay.

use chippy_protocol::messages::ServerMessage;
use tokio::sync::broadcast;

#[derive(Clone, Debug)]
pub struct ChatRelay {
    tx: broadcast::Sender<String>,
}

impl ChatRelay {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(128);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.tx.subscribe()
    }

    pub fn publish(&self, from: &str, message: &str) -> ServerMessage {
        let _ = self.tx.send(format!("[{from}] {message}"));
        ServerMessage::Chat {
            from: from.into(),
            message: message.into(),
        }
    }
}

impl Default for ChatRelay {
    fn default() -> Self {
        Self::new()
    }
}
