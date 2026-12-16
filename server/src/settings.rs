//! Persisted settings store.
//! Settings are shared between the main app and floating widget
//! and stored in a local JSON file.

use chippy_protocol::messages::Settings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

const SETTINGS_FILE: &str = "chippy_settings.json";
const APP_DIR_NAME: &str = "Chippy";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SettingsFile {
    settings: Settings,
}

#[derive(Clone, Debug)]
pub struct SettingsStore {
    inner: Arc<RwLock<SettingsInner>>,
    path: PathBuf,
}

#[derive(Debug)]
struct SettingsInner {
    settings: Settings,
}

impl SettingsStore {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let path = Self::default_path()?;
        let settings = Self::load(&path)?;

        Ok(Self {
            inner: Arc::new(RwLock::new(SettingsInner { settings })),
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
        path.push(SETTINGS_FILE);
        Ok(path)
    }

    fn load(path: &PathBuf) -> Result<Settings, Box<dyn std::error::Error>> {
        if !path.exists() {
            return Ok(Settings::default());
        }
        let data = std::fs::read_to_string(path)?;
        let file: SettingsFile = serde_json::from_str(&data)?;
        Ok(file.settings)
    }

    fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let guard = self.inner.try_read();
        if let Ok(inner) = guard {
            let file = SettingsFile {
                settings: inner.settings.clone(),
            };
            let data = serde_json::to_string_pretty(&file)?;
            std::fs::write(&self.path, data)?;
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        self.inner
            .try_read()
            .map(|inner| inner.settings.clone())
            .unwrap_or_default()
    }

    /// Update settings and persist. Returns the new settings.
    pub fn update(&self, mut settings: Settings) -> Result<Settings, Box<dyn std::error::Error>> {
        // API keys stay in the UI process memory and are never written to JSON.
        if let chippy_protocol::messages::ProviderConfig::ApiKey { key } = &mut settings.provider {
            key.clear();
        }
        {
            let mut inner = self.inner.try_write()?;
            inner.settings = settings.clone();
        }
        self.save()?;
        Ok(settings)
    }
}

impl Default for SettingsStore {
    fn default() -> Self {
        Self::new().unwrap_or_else(|e| {
            eprintln!("Failed to open settings store: {e}");
            Self {
                inner: Arc::new(RwLock::new(SettingsInner {
                    settings: Settings::default(),
                })),
                path: PathBuf::new(),
            }
        })
    }
}
