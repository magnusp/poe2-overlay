//! Screen capture for the "read tab" key (ADR-0009), through the XDG Desktop
//! Portal `org.freedesktop.portal.Screenshot` interface so it works across
//! Wayland compositors.
//!
//! One press of the read-tab shortcut (`--read-tab`) asks the portal for one
//! non-interactive capture, reads its PNG into memory, and deletes the portal's
//! temporary file immediately. The frame is used once and never polled. A
//! failed or black capture is reported once, never retried: GGG allows one
//! screen read per manual key press.

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;

pub use platform::Capturer;

/// One captured window or screen as packed RGB rows: 3 bytes a pixel, no padding.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl Frame {
    /// No channel brighter than near-black anywhere: what a capture that missed the game's
    /// picture gives.
    pub fn is_blank(&self) -> bool {
        self.rgb.iter().all(|&c| c <= 8)
    }
}

/// One capture source behind the adapter seam (the portal in production, a fake in tests).
pub trait TabCapture {
    /// Take exactly one capture. Callers never retry.
    fn active_window(&self) -> Result<Frame, String>;
}

impl TabCapture for Capturer {
    fn active_window(&self) -> Result<Frame, String> {
        Capturer::active_window(self)
    }
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ReadStatus {
    Ok,
    /// The capture came out black.
    Blank,
    /// No capture on this system (the startup probe failed).
    Unavailable,
    Failed,
}

/// The `read-tab-result` event (ADR-0004 contract, camelCase).
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReadTabResult {
    pub status: ReadStatus,
    pub message: String,
    pub width: u32,
    pub height: u32,
    pub millis: u32,
}

/// Take the one capture this key press allows and say what it got. `source` is
/// the startup probe's outcome: `Err` means capture is unavailable on this
/// system, `Ok` is the adapter. A failed capture is reported once, never retried.
pub fn read_tab_once(source: Result<&dyn TabCapture, &str>) -> ReadTabResult {
    let capturer = match source {
        Ok(c) => c,
        Err(e) => return report(Err((ReadStatus::Unavailable, e.to_string())), 0),
    };
    let start = Instant::now();
    let frame = capturer.active_window();
    let millis = start.elapsed().as_millis() as u32;
    report(frame.map_err(|e| (ReadStatus::Failed, e)), millis)
}

fn report(got: Result<Frame, (ReadStatus, String)>, millis: u32) -> ReadTabResult {
    let (status, message, width, height) = match got {
        Ok(f) if f.is_blank() => (
            ReadStatus::Blank,
            format!(
                "The capture of the game window ({}×{}) came out black. Press the key again with the \
                 game in focus; if it stays black, the capture can't see the game.",
                f.width, f.height
            ),
            f.width,
            f.height,
        ),
        Ok(f) => (
            ReadStatus::Ok,
            format!(
                "Captured the game window: {}×{} in {millis} ms. Reading the tab's items is not built yet.",
                f.width, f.height
            ),
            f.width,
            f.height,
        ),
        Err((status, message)) => (status, message, 0, 0),
    };
    ReadTabResult { status, message, width, height, millis }
}

/// Turn a `file://` screenshot URI into a local path, decoding `%XX` escapes.
fn file_uri_to_path(uri: &str) -> Result<PathBuf, String> {
    let rest = uri
        .strip_prefix("file://")
        .ok_or_else(|| format!("The screenshot portal returned a non-file URI ({uri})."))?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(value) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                decoded.push(value);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(decoded)
        .map(PathBuf::from)
        .map_err(|e| format!("The screenshot URI is not UTF-8 ({e})."))
}

/// The XDG Desktop Portal screenshot implementation.
#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    use ashpd::desktop::screenshot::{AvailableTargets, ScreenshotOptions, ScreenshotProxy};
    use ashpd::Error as PortalError;

    use super::{Frame, file_uri_to_path};

    pub struct Capturer {
        /// True only when the portal advertises v3 and the active-window target.
        active_window: bool,
    }

    /// Feature detection: v3 plus an advertised active-window target. Everything
    /// else uses the v2-compatible screen capture path.
    pub(super) fn supports_active_window(
        version: u32,
        targets: Option<AvailableTargets>,
    ) -> bool {
        version >= 3
            && targets.is_some_and(|targets| targets.contains(AvailableTargets::ACTIVE_WINDOW))
    }

    /// Retry the v2-compatible capture on portal/zbus/version errors, but not
    /// after the user cancelled the portal dialog.
    fn should_fall_back(error: &PortalError) -> bool {
        !matches!(
            error,
            PortalError::Response(ashpd::desktop::ResponseError::Cancelled)
        )
    }

    async fn request_capture(proxy: &ScreenshotProxy, active_window: bool) -> Result<String, PortalError> {
        let mut options = ScreenshotOptions::default().set_interactive(Some(false));
        if active_window {
            options = options.set_target(Some(AvailableTargets::ACTIVE_WINDOW));
        }
        let request = proxy.screenshot(None, options).await?;
        let response = request.response()?;
        Ok(response.uri().as_str().to_string())
    }

    fn decode_frame(uri: &str) -> Result<Frame, String> {
        let path = file_uri_to_path(uri)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("Could not read the screenshot file ({e})."))?;
        let _ = std::fs::remove_file(&path);
        let image = image::load_from_memory(&bytes)
            .map_err(|e| format!("The screenshot was not a readable image ({e})."))?;
        let rgb = image.to_rgb8();
        let (width, height) = rgb.dimensions();
        Ok(Frame {
            width,
            height,
            rgb: rgb.into_raw(),
        })
    }

    impl Capturer {
        /// Check the desktop portal's screenshot interface once, at startup, and
        /// remember whether the v3 active-window target is available.
        pub fn probe() -> Result<Capturer, String> {
            smol::block_on(async {
                let connection = crate::portal::connect_app().await.map_err(|error| {
                    format!("Could not connect to the desktop portal ({error}).")
                })?;
                let proxy = ScreenshotProxy::with_connection(connection).await.map_err(|error| {
                    format!(
                        "Screen capture needs an XDG Desktop Portal Screenshot interface, which didn't answer ({error})."
                    )
                })?;
                let version = proxy.version();
                let targets = if version >= 3 {
                    match proxy.available_targets().await {
                        Ok(targets) => Some(targets),
                        Err(error) => {
                            eprintln!(
                                "[capture] Screenshot v{version} target probe failed ({error}); using screen capture"
                            );
                            None
                        }
                    }
                } else {
                    None
                };
                let active_window = supports_active_window(version, targets);
                eprintln!(
                    "[capture] XDG Desktop Portal Screenshot v{version} (active-window target: {active_window})"
                );
                Ok(Capturer { active_window })
            })
        }

        /// Ask the portal for one non-interactive capture. When feature-detected,
        /// try the v3 active-window target first; if that request fails, fall
        /// back once to the v2-compatible screen capture. The portal's temporary
        /// PNG is read and deleted immediately.
        pub fn active_window(&self) -> Result<Frame, String> {
            const CAPTURE_TIMEOUT: Duration = Duration::from_secs(15);
            smol::block_on(async {
                let capture = async {
                    let connection = crate::portal::connect_app()
                        .await
                        .map_err(|e| format!("No portal connection ({e})."))?;
                    let proxy = ScreenshotProxy::with_connection(connection)
                        .await
                        .map_err(|e| format!("No screenshot portal ({e})."))?;
                    let uri = match request_capture(&proxy, self.active_window).await {
                        Ok(uri) => uri,
                        Err(error) if self.active_window && should_fall_back(&error) => {
                            eprintln!(
                                "[capture] active-window capture failed ({error}); falling back to screen capture"
                            );
                            request_capture(&proxy, false)
                                .await
                                .map_err(|e| format!("The screenshot portal failed ({e})."))?
                        }
                        Err(error) => {
                            return Err(format!("The screenshot portal failed ({error})."));
                        }
                    };
                    decode_frame(&uri)
                };
                let timeout = async {
                    smol::Timer::after(CAPTURE_TIMEOUT).await;
                    Err(format!(
                        "The screenshot portal didn't answer within {}s. A permission prompt may be open behind the game; approve it from your desktop/portal prompt and press the read-tab key again.",
                        CAPTURE_TIMEOUT.as_secs()
                    ))
                };
                smol::future::race(capture, timeout).await
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn active_window_target_is_feature_detected_by_version_and_targets() {
            assert!(!supports_active_window(2, Some(AvailableTargets::ACTIVE_WINDOW)));
            assert!(!supports_active_window(3, None));
            assert!(!supports_active_window(3, Some(AvailableTargets::SCREEN)));
            assert!(supports_active_window(3, Some(AvailableTargets::ACTIVE_WINDOW)));
            assert!(supports_active_window(
                3,
                Some(AvailableTargets::SCREEN | AvailableTargets::ACTIVE_WINDOW)
            ));
        }
    }
}

/// Other systems get their own capture implementation (plan 0002).
#[cfg(not(target_os = "linux"))]
mod platform {
    use super::Frame;

    pub struct Capturer;

    impl Capturer {
        pub fn probe() -> Result<Capturer, String> {
            Err("Screen capture on this system is not built yet.".into())
        }

        pub fn active_window(&self) -> Result<Frame, String> {
            Err("Screen capture on this system is not built yet.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32, rgb: Vec<u8>) -> Frame {
        Frame { width, height, rgb }
    }

    #[test]
    fn file_uris_decode_to_local_paths() {
        assert_eq!(
            file_uri_to_path("file:///tmp/shot%201.png").unwrap(),
            PathBuf::from("/tmp/shot 1.png")
        );
        assert_eq!(
            file_uri_to_path("file://localhost/tmp/shot.png").unwrap(),
            PathBuf::from("/tmp/shot.png")
        );
        assert!(file_uri_to_path("https://example.com/shot.png").is_err());
    }

    #[test]
    fn a_black_frame_is_blank_and_a_dark_one_is_not() {
        assert!(frame(2, 1, vec![0, 0, 0, 8, 3, 0]).is_blank());
        assert!(!frame(2, 1, vec![0, 0, 0, 0, 9, 0]).is_blank());
    }

    #[test]
    fn the_report_says_what_was_captured_in_camel_case() {
        let ok = report(Ok(frame(2, 1, vec![200; 6])), 21);
        assert_eq!(ok.status, ReadStatus::Ok);
        assert_eq!(
            ok.message,
            "Captured the game window: 2×1 in 21 ms. Reading the tab's items is not built yet."
        );
        let json = serde_json::to_value(&ok).unwrap();
        assert_eq!(json, serde_json::json!({
            "status": "ok", "message": ok.message, "width": 2, "height": 1, "millis": 21
        }));

        let black = report(Ok(frame(2, 1, vec![0; 6])), 21);
        assert_eq!((black.status, black.width), (ReadStatus::Blank, 2));
        assert!(black.message.starts_with("The capture of the game window (2×1) came out black."));

        let gone = read_tab_once(Err("No screenshot portal available."));
        let gone_says = (gone.status, gone.message.as_str());
        assert_eq!(gone_says, (ReadStatus::Unavailable, "No screenshot portal available."));
        assert_eq!(serde_json::to_value(gone.status).unwrap(), "unavailable");
    }

    /// Live check: one capture of the active window or screen through the desktop
    /// portal, kept in memory and deleted immediately. `cargo test capture -- --ignored`
    /// on a Wayland desktop with an XDG Desktop Portal Screenshot backend.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn portal_captures_once_without_leaving_a_file() {
        let capturer = Capturer::probe().expect("XDG Desktop Portal Screenshot");
        let frame = capturer.active_window().expect("a capture");
        eprintln!("captured {}×{}", frame.width, frame.height);
        assert!(frame.width > 0 && frame.height > 0);
        assert_eq!(frame.rgb.len(), frame.width as usize * frame.height as usize * 3);
    }
}
