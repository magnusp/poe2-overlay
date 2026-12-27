//! Wayland clipboard adapters: read for the hotkey copy poll, write for the
//! regex cheat-sheet copy action. Uses the Wayland clipboard only.

/// Read the current Wayland clipboard text (empty when unreadable).
pub trait ClipboardRead {
    fn read(&self) -> String;
}

/// Write text to the Wayland clipboard the game pastes from.
pub trait ClipboardWrite {
    fn write(&self, text: &str) -> Result<(), String>;
}

pub use platform::{SystemClipboard, WaylandClipboard};

#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    use super::{ClipboardRead, ClipboardWrite};
    use crate::platform::process;

    const READ_TIMEOUT: Duration = Duration::from_millis(250);
    const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

    /// Read the Wayland clipboard text via `wl-paste`.
    pub struct SystemClipboard;

    impl ClipboardRead for SystemClipboard {
        fn read(&self) -> String {
            let Ok(output) = process::run("wl-paste", &[], None, READ_TIMEOUT) else {
                return String::new();
            };
            if output.status.success() {
                String::from_utf8_lossy(&output.stdout).into_owned()
            } else {
                String::new()
            }
        }
    }

    /// Write the Wayland clipboard text via `wl-copy` (which forks to serve
    /// the selection for the compositor).
    pub struct WaylandClipboard;

    impl WaylandClipboard {
        pub fn build() -> Result<Self, String> {
            Ok(WaylandClipboard)
        }
    }

    impl ClipboardWrite for WaylandClipboard {
        fn write(&self, text: &str) -> Result<(), String> {
            let output = process::run("wl-copy", &[], Some(text.as_bytes()), WRITE_TIMEOUT)?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "wl-copy exited with {}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::{ClipboardRead, ClipboardWrite};

    pub struct SystemClipboard;

    impl ClipboardRead for SystemClipboard {
        fn read(&self) -> String {
            String::new()
        }
    }

    pub struct WaylandClipboard;

    impl WaylandClipboard {
        pub fn build() -> Result<Self, String> {
            Ok(WaylandClipboard)
        }
    }

    impl ClipboardWrite for WaylandClipboard {
        fn write(&self, _text: &str) -> Result<(), String> {
            Err("Wayland clipboard write is only implemented on Linux".into())
        }
    }
}
