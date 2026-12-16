//! Shared permission state for all connected clients.

use chippy_protocol::{
    messages::{Permissions, Settings},
    CapabilityLevel,
};
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone, Debug)]
pub struct CapabilityManager {
    inner: Arc<RwLock<State>>,
}

#[derive(Clone, Copy, Debug)]
struct State {
    level: CapabilityLevel,
    permissions: Permissions,
}

impl CapabilityManager {
    pub fn new(level: CapabilityLevel) -> Self {
        Self::from_state(State {
            level,
            permissions: Permissions {
                view_screen: false,
                chat: false,
                input: false,
                filesystem: false,
            },
        })
    }

    pub fn from_settings(settings: &Settings) -> Self {
        Self::from_state(State {
            level: settings.capability,
            permissions: settings.permissions,
        })
    }

    fn from_state(state: State) -> Self {
        Self {
            inner: Arc::new(RwLock::new(state)),
        }
    }

    pub fn update_settings(&self, settings: &Settings) {
        if let Ok(mut state) = self.inner.try_write() {
            state.level = settings.capability;
            state.permissions = settings.permissions;
        }
    }

    pub fn level(&self) -> CapabilityLevel {
        self.inner
            .try_read()
            .map(|state| state.level)
            .unwrap_or(CapabilityLevel::Strict)
    }

    pub fn set_level(&self, level: CapabilityLevel) {
        if let Ok(mut state) = self.inner.try_write() {
            state.level = level;
        }
    }

    pub fn allows_screen(&self) -> bool {
        self.inner
            .try_read()
            .map(|state| state.permissions.view_screen)
            .unwrap_or(false)
    }

    pub fn allows_input(&self) -> bool {
        self.inner
            .try_read()
            .map(|state| match state.level {
                CapabilityLevel::Strict => false,
                CapabilityLevel::Default | CapabilityLevel::Full => true,
                CapabilityLevel::Custom => state.permissions.input,
            })
            .unwrap_or(false)
    }

    pub fn allows_chat(&self) -> bool {
        self.inner
            .try_read()
            .map(|state| match state.level {
                CapabilityLevel::Strict => false,
                CapabilityLevel::Default | CapabilityLevel::Full => true,
                CapabilityLevel::Custom => state.permissions.chat,
            })
            .unwrap_or(false)
    }

    pub fn allows_filesystem(&self) -> bool {
        self.inner
            .try_read()
            .map(|state| match state.level {
                CapabilityLevel::Full => true,
                CapabilityLevel::Custom => state.permissions.filesystem,
                CapabilityLevel::Strict | CapabilityLevel::Default => false,
            })
            .unwrap_or(false)
    }
}

impl Default for CapabilityManager {
    fn default() -> Self {
        Self::new(CapabilityLevel::Strict)
    }
}
