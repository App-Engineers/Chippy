//! Authentication manager.

use chippy_protocol::messages::{ClientMessage, ServerMessage};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone, Debug)]
pub struct AuthManager {
    inner: Arc<RwLock<AuthInner>>,
}

#[derive(Debug)]
struct AuthInner {
    token: Option<String>,
    next_id: u64,
}

impl AuthManager {
    pub fn new(token: Option<String>) -> Result<Self, Box<dyn std::error::Error>> {
        let token = match token {
            Some(t) if !t.is_empty() => Some(t),
            _ => {
                use rand::RngCore;
                let mut rng = rand::thread_rng();
                let mut bytes = [0u8; 32];
                rng.fill_bytes(&mut bytes);
                Some(format!("chippy-{}", hex::encode(bytes)))
            }
        };

        Ok(Self {
            inner: Arc::new(RwLock::new(AuthInner { token, next_id: 0 })),
        })
    }

    pub fn token(&self) -> Option<String> {
        self.inner.try_read().ok().and_then(|i| i.token.clone())
    }

    pub fn set_token(&self, token: String) {
        if let Ok(mut i) = self.inner.try_write() {
            i.token = Some(token);
        }
    }

    pub fn authenticate(&self, msg: &ClientMessage) -> (bool, Option<String>, ServerMessage) {
        match msg {
            ClientMessage::Auth { token } => {
                let expected = self
                    .inner
                    .try_read()
                    .map(|i| i.token.clone())
                    .unwrap_or(None);
                let ok = expected.as_ref() == Some(token);
                if ok {
                    let id = self
                        .inner
                        .try_write()
                        .map(|mut i| {
                            i.next_id += 1;
                            format!("client-{}", i.next_id)
                        })
                        .unwrap_or_else(|_| {
                            format!(
                                "client-{}",
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap()
                                    .as_nanos()
                            )
                        });
                    (
                        true,
                        Some(id.clone()),
                        ServerMessage::AuthOk { client_id: id },
                    )
                } else {
                    (
                        false,
                        None,
                        ServerMessage::Error {
                            message: "invalid token".into(),
                        },
                    )
                }
            }
            _ => (
                false,
                None,
                ServerMessage::Error {
                    message: "authentication required".into(),
                },
            ),
        }
    }
}
