//! Portable, framework-free domain logic for the PoE2 overlay.
//!
//! This crate owns parsed items, pricing, danger analysis, cheat-sheet data,
//! craft verdict glue, market/status models, price verdicts, price-axis
//! geometry, rate-source selection, and IPC contract types. It has no UI
//! framework, Wayland, or OS dependencies.

pub use item_engine;

pub mod cheatsheet;
pub mod craft;
pub mod danger;
pub mod mod_data;
pub mod price_axis;
pub mod rate_source;
pub mod routing;
pub mod status_line;
pub mod trade;
pub mod view_model;

pub use routing::{route_price_check, PriceCheckRoute};
pub use status_line::{RatesDisplay, StatusLineModel};
