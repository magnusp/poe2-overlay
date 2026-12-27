//! Linux platform adapters behind small interfaces.
//!
//! The hotkey/capture flows depend on the traits, not the OS calls, so their
//! behavior is tested with fakes.

pub mod capture;
pub mod clipboard;
pub mod synth;

pub use capture::{Capturer, Frame, ReadStatus, ReadTabResult, TabCapture, read_tab_once};
pub use clipboard::{ClipboardRead, ClipboardWrite, SystemClipboard, X11Clipboard};
pub use synth::{InputSynth, UinputSynth};
