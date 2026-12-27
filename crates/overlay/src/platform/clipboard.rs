//! Clipboard adapters: read for the hotkey copy poll, write-owner for the regex
//! cheat-sheet copy action.

/// Read the current clipboard text (empty when unreadable).
pub trait ClipboardRead {
    fn read(&self) -> String;
}

/// Write text to the X11 CLIPBOARD selection the game pastes from.
pub trait ClipboardWrite {
    fn write(&self, text: &str) -> Result<(), String>;
}

pub use platform::{SystemClipboard, X11Clipboard};

#[cfg(target_os = "linux")]
mod platform {
    use std::sync::Mutex;

    use super::{ClipboardRead, ClipboardWrite};

    /// Clipboard text via `wl-paste` (KWin syncs Proton/XWayland copies to the
    /// Wayland clipboard, which is what the working reference read).
    pub struct SystemClipboard;

    impl ClipboardRead for SystemClipboard {
        fn read(&self) -> String {
            let Ok(out) = std::process::Command::new("wl-paste").output() else {
                return String::new();
            };
            if out.status.success() {
                String::from_utf8_lossy(&out.stdout).into_owned()
            } else {
                String::new()
            }
        }
    }

    /// Persistent X11 clipboard owner; lives for the process lifetime so paste
    /// requests keep being served.
    pub struct X11Clipboard(Mutex<x11_clipboard::Clipboard>);

    impl X11Clipboard {
        pub fn build() -> Result<Self, String> {
            x11_clipboard::Clipboard::new()
                .map(|c| X11Clipboard(Mutex::new(c)))
                .map_err(|e| e.to_string())
        }
    }

    impl ClipboardWrite for X11Clipboard {
        fn write(&self, text: &str) -> Result<(), String> {
            let clip = self.0.lock().unwrap_or_else(|e| e.into_inner());
            clip.store(
                clip.getter.atoms.clipboard,
                clip.getter.atoms.utf8_string,
                text.as_bytes().to_vec(),
            )
            .map_err(|e| e.to_string())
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

    pub struct X11Clipboard;

    impl X11Clipboard {
        pub fn build() -> Result<Self, String> {
            Ok(X11Clipboard)
        }
    }

    impl ClipboardWrite for X11Clipboard {
        fn write(&self, _text: &str) -> Result<(), String> {
            Err("clipboard write is only implemented on Linux".into())
        }
    }
}
