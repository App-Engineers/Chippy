//! Input injector.
//! Translates client input requests into OS-level input events.
//! Respects the current capability level.

use crate::CapabilityManager;
use chippy_protocol::CapabilityLevel;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone, Debug)]
pub struct InputInjector {
    capability: Arc<RwLock<CapabilityLevel>>,
}

impl InputInjector {
    pub fn new(capability: &CapabilityManager) -> Self {
        Self {
            capability: capability.inner.clone(),
        }
    }

    pub fn set_capability(&self, level: CapabilityLevel) {
        if let Ok(mut l) = self.capability.try_write() {
            *l = level;
        }
    }

    pub fn handle_mouse_move(&self, x: f64, y: f64) -> Result<(), String> {
        if !self.capability_read().allows_input() {
            return Err("input blocked by capability level".into());
        }
        #[cfg(windows)]
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetCursorPos(x as i32, y as i32);
        }
        Ok(())
    }

    pub fn handle_mouse_click(&self, _button: &str) -> Result<(), String> {
        if !self.capability_read().allows_input() {
            return Err("input blocked by capability level".into());
        }
        // Mouse click injection via Windows API would go here.
        Ok(())
    }

    pub fn handle_key(&self, _key: &str, _down: bool) -> Result<(), String> {
        if !self.capability_read().allows_input() {
            return Err("input blocked by capability level".into());
        }
        // Keyboard injection via Windows API would go here.
        Ok(())
    }

    fn capability_read(&self) -> CapabilityLevel {
        self.capability
            .try_read()
            .map(|r| *r)
            .unwrap_or(CapabilityLevel::Strict)
    }
}

#[cfg(not(windows))]
impl InputInjector {
    pub fn handle_mouse_move(&self, _x: f64, _y: f64) -> Result<(), String> {
        Err("input injection only supported on Windows".into())
    }
    pub fn handle_mouse_click(&self, _button: &str) -> Result<(), String> {
        Err("input injection only supported on Windows".into())
    }
    pub fn handle_key(&self, _key: &str, _down: bool) -> Result<(), String> {
        Err("input injection only supported on Windows".into())
    }
    pub fn set_capability(&self, _level: CapabilityLevel) {}
}

impl Default for InputInjector {
    fn default() -> Self {
        Self::new(&CapabilityManager::default())
    }
}
