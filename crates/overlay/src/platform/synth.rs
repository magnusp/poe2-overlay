//! Ctrl+C / Ctrl+Alt+C synthesis behind a small adapter trait.
//!
//! Linux uses the warm `uinput` virtual keyboard, preferring ydotool's daemon
//! when its socket is present (useful where the game ignores a synthetic uinput
//! device). No `/dev/input` reads and no `input` group are needed.

/// The copy primitive the hotkey flow calls.
pub trait InputSynth {
    /// Synthesize Ctrl+C (`advanced == false`) or Ctrl+Alt+C (`true`).
    fn synth_copy(&self, advanced: bool) -> Result<(), String>;
}

pub use platform::UinputSynth;

#[cfg(target_os = "linux")]
mod platform {
    use std::sync::Mutex;
    use std::thread;
    use std::time::Duration;

    use evdev::uinput::{VirtualDevice, VirtualDeviceBuilder};
    use evdev::{AttributeSet, EventType, InputEvent, Key};

    use super::InputSynth;

    const KEY_PRESS: i32 = 1;
    const KEY_RELEASE: i32 = 0;

    /// Warm virtual keyboard device.
    pub struct UinputSynth(Mutex<VirtualDevice>);

    impl UinputSynth {
        /// Build the uinput device once at startup (needs write access to
        /// `/dev/uinput`, granted by the session ACL).
        pub fn build() -> Result<Self, String> {
            let mut keys = AttributeSet::<Key>::new();
            for k in [
                Key::KEY_C,
                Key::KEY_LEFTCTRL,
                Key::KEY_RIGHTCTRL,
                Key::KEY_LEFTALT,
                Key::KEY_RIGHTALT,
                Key::KEY_LEFTSHIFT,
                Key::KEY_RIGHTSHIFT,
                Key::KEY_LEFTMETA,
            ] {
                keys.insert(k);
            }
            let dev = VirtualDeviceBuilder::new()
                .map_err(|e| e.to_string())?
                .name("poe2-overlay virtual keyboard")
                .with_keys(&keys)
                .map_err(|e| e.to_string())?
                .build()
                .map_err(|e| e.to_string())?;
            Ok(UinputSynth(Mutex::new(dev)))
        }
    }

    impl InputSynth for UinputSynth {
        fn synth_copy(&self, advanced: bool) -> Result<(), String> {
            if synth_copy_ydotool(advanced) {
                return Ok(());
            }
            synth_copy_evdev(&self.0, advanced).map_err(|e| e.to_string())
        }
    }

    fn synth_copy_ydotool(advanced: bool) -> bool {
        let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else {
            return false;
        };
        let socket = std::path::Path::new(&runtime).join(".ydotool_socket");
        if !socket.exists() {
            return false;
        }
        let args: &[&str] = if advanced {
            &["key", "29:1", "56:1", "46:1", "46:0", "56:0", "29:0"]
        } else {
            &["key", "29:1", "46:1", "46:0", "29:0"]
        };
        let output = std::process::Command::new("ydotool")
            .env("YDOTOOL_SOCKET", &socket)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        // Run with a short timeout so a wedged ydotool daemon cannot hold the
        // in-flight guard; fall back to our own uinput device on failure.
        let Ok(mut child) = output else {
            return false;
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) => {
                    if std::time::Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return false;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
            }
        }
    }

    fn synth_copy_evdev(synth: &Mutex<VirtualDevice>, advanced: bool) -> std::io::Result<()> {
        let mut dev = synth.lock().unwrap_or_else(|e| e.into_inner());
        let down = |k: Key| InputEvent::new(EventType::KEY, k.code(), KEY_PRESS);
        let up = |k: Key| InputEvent::new(EventType::KEY, k.code(), KEY_RELEASE);

        // Clear any held modifier so the seat baseline is clean.
        for m in [
            Key::KEY_LEFTCTRL,
            Key::KEY_RIGHTCTRL,
            Key::KEY_LEFTALT,
            Key::KEY_RIGHTALT,
            Key::KEY_LEFTSHIFT,
            Key::KEY_RIGHTSHIFT,
            Key::KEY_LEFTMETA,
        ] {
            dev.emit(&[up(m)])?;
        }
        thread::sleep(Duration::from_millis(25));

        dev.emit(&[down(Key::KEY_LEFTCTRL)])?;
        if advanced {
            dev.emit(&[down(Key::KEY_LEFTALT)])?;
        }
        thread::sleep(Duration::from_millis(30));
        dev.emit(&[down(Key::KEY_C)])?;
        thread::sleep(Duration::from_millis(40));
        dev.emit(&[up(Key::KEY_C)])?;
        thread::sleep(Duration::from_millis(15));
        if advanced {
            dev.emit(&[up(Key::KEY_LEFTALT)])?;
        }
        dev.emit(&[up(Key::KEY_LEFTCTRL)])?;
        Ok(())
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::InputSynth;

    pub struct UinputSynth;

    impl UinputSynth {
        pub fn build() -> Result<Self, String> {
            Err("input synthesis is only implemented on Linux".into())
        }
    }

    impl InputSynth for UinputSynth {
        fn synth_copy(&self, _advanced: bool) -> Result<(), String> {
            Err("input synthesis is only implemented on Linux".into())
        }
    }
}
