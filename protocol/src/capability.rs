//! Capability levels for the remote-control session.
//!
//! - strict   : view-only. No input injection, no chat, no file access.
//! - default  : view + chat + limited mouse/keyboard (no file system writes).
//! - full     : view + chat + full input + file system access.
//! - custom   : user-defined permission bitmask.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CapabilityLevel {
    Strict,
    Default,
    Full,
    Custom,
}

impl Default for CapabilityLevel {
    fn default() -> Self {
        CapabilityLevel::Strict
    }
}

impl CapabilityLevel {
    pub fn allows_input(self) -> bool {
        matches!(
            self,
            CapabilityLevel::Default | CapabilityLevel::Full | CapabilityLevel::Custom
        )
    }

    pub fn allows_chat(self) -> bool {
        matches!(
            self,
            CapabilityLevel::Default | CapabilityLevel::Full | CapabilityLevel::Custom
        )
    }

    pub fn allows_filesystem(self) -> bool {
        matches!(self, CapabilityLevel::Full | CapabilityLevel::Custom)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            CapabilityLevel::Strict => "strict",
            CapabilityLevel::Default => "default",
            CapabilityLevel::Full => "full",
            CapabilityLevel::Custom => "custom",
        }
    }
}
