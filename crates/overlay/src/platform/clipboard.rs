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
    use std::io::Write;
    use std::process::{Command, Stdio};

    use super::{ClipboardRead, ClipboardWrite};

    /// Read the Wayland clipboard text via `wl-paste`.
    pub struct SystemClipboard;

    impl ClipboardRead for SystemClipboard {
        fn read(&self) -> String {
            let Ok(out) = Command::new("wl-paste").output() else {
                return String::new();
            };
            if out.status.success() {
                String::from_utf8_lossy(&out.stdout).into_owned()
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
            let mut child = Command::new("wl-copy")
                .stdin(Stdio::piped())
                .spawn()
                .map_err(|e| format!("wl-copy is unavailable ({e})"))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(text.as_bytes())
                    .map_err(|e| format!("could not write to wl-copy ({e})"))?;
            }
            let status = child
                .wait()
                .map_err(|e| format!("wl-copy failed ({e})"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("wl-copy exited with {status}"))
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
