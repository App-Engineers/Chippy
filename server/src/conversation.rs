//! Conversation history store.
//! Keeps chat messages in memory and persists them to a local JSON file
//! so the main app and floating widget share the same conversation.

use chippy_protocol::messages::ChatMessage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

const HISTORY_FILE: &str = "chippy_conversation.json";
const APP_DIR_NAME: &str = "Chippy";
const MAX_MESSAGES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ConversationFile {
    messages: Vec<ChatMessage>,
}

#[derive(Clone, Debug)]
pub struct ConversationStore {
    inner: Arc<RwLock<ConversationInner>>,
    path: PathBuf,
}

#[derive(Debug)]
struct ConversationInner {
    messages: Vec<ChatMessage>,
}

impl ConversationStore {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let path = Self::default_path()?;
        let messages = Self::load(&path)?;

        Ok(Self {
            inner: Arc::new(RwLock::new(ConversationInner { messages })),
            path,
        })
    }

    fn app_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let local_app_data = std::env::var("LOCALAPPDATA")
            .map_err(|_| "LOCALAPPDATA environment variable not found".to_string())?;
        let mut path = PathBuf::from(local_app_data);
        path.push(APP_DIR_NAME);
        std::fs::create_dir_all(&path)?;
        Ok(path)
    }

    fn default_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let mut path = Self::app_dir()?;
        path.push(HISTORY_FILE);
        Ok(path)
    }

    fn load(path: &PathBuf) -> Result<Vec<ChatMessage>, Box<dyn std::error::Error>> {
        if !path.exists() {
            return Ok(Vec::new());
        }
        let data = std::fs::read_to_string(path)?;
        let file: ConversationFile = serde_json::from_str(&data)?;
        Ok(file.messages)
    }

    fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let guard = self.inner.try_read();
        if let Ok(inner) = guard {
            let file = ConversationFile {
                messages: inner.messages.clone(),
            };
            let data = serde_json::to_string_pretty(&file)?;
            std::fs::write(&self.path, data)?;
        }
        Ok(())
    }

    /// Add a message to the conversation and persist.
    pub fn add_message(&self, message: ChatMessage) -> Result<(), Box<dyn std::error::Error>> {
        {
            let mut inner = self.inner.try_write()?;
            inner.messages.push(message);
            let len = inner.messages.len();
            if len > MAX_MESSAGES {
                inner.messages.drain(0..len - MAX_MESSAGES);
            }
        }
        self.save()?;
        Ok(())
    }

    /// Get all messages (clone).
    pub fn messages(&self) -> Vec<ChatMessage> {
        self.inner
            .try_read()
            .map(|inner| inner.messages.clone())
            .unwrap_or_default()
    }

    /// Clear all messages.
    pub fn clear(&self) -> Result<(), Box<dyn std::error::Error>> {
        {
            let mut inner = self.inner.try_write()?;
            inner.messages.clear();
        }
        self.save()?;
        Ok(())
    }
}

impl Default for ConversationStore {
    fn default() -> Self {
        match Self::new() {
            Ok(store) => store,
            Err(e) => {
                eprintln!("Failed to open conversation store: {e}");
                // Fallback: empty in-memory store
                Self {
                    inner: Arc::new(RwLock::new(ConversationInner {
                        messages: Vec::new(),
                    })),
                    path: PathBuf::new(),
                }
            }
        }
    }
}
