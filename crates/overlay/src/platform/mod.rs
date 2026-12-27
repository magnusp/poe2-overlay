//! Linux platform adapters behind small interfaces.
//!
//! The hotkey flows depend on the traits, not the OS calls, so their behavior
//! is tested with fakes.

pub mod clipboard;
pub(crate) mod process;
pub mod synth;

pub use clipboard::{ClipboardRead, ClipboardWrite, SystemClipboard, WaylandClipboard};
pub use synth::{InputSynth, UinputSynth};
