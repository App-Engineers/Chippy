//! Capability manager.

use chippy_protocol::CapabilityLevel;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone, Debug)]
pub struct CapabilityManager {
    pub(crate) inner: Arc<RwLock<CapabilityLevel>>,
}

impl CapabilityManager {
    pub fn new(level: CapabilityLevel) -> Self {
        Self {
            inner: Arc::new(RwLock::new(level)),
        }
    }

    pub fn level(&self) -> CapabilityLevel {
        self.inner
            .try_read()
            .map(|r| *r)
            .unwrap_or(CapabilityLevel::Strict)
    }

    pub fn set_level(&self, level: CapabilityLevel) {
        if let Ok(mut l) = self.inner.try_write() {
            *l = level;
        }
    }

    pub fn allows_input(&self) -> bool {
        self.level().allows_input()
    }

    pub fn allows_chat(&self) -> bool {
        self.level().allows_chat()
    }

    pub fn allows_filesystem(&self) -> bool {
        self.level().allows_filesystem()
    }
}

impl Default for CapabilityManager {
    fn default() -> Self {
        Self::new(CapabilityLevel::Strict)
    }
}
