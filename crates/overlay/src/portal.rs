//! XDG Desktop Portal global shortcuts.
//!
//! Registers the overlay's action shortcuts through
//! `org.freedesktop.portal.GlobalShortcuts` and dispatches `Activated` signals
//! through the same flag path as the CLI forwarder. Best-effort: a compositor
//! or portal without GlobalShortcuts leaves the standard desktop entries as the
//! fallback.

use std::sync::Arc;

use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use ashpd::desktop::CreateSessionOptions;
use futures_util::StreamExt;

use crate::app::{self, Services};
use crate::cli::Flag;

/// Shortcut id, description and preferred trigger for each action.
pub const SHORTCUTS: &[(&str, &str, &str, Flag)] = &[
    (
        "price-check",
        "Price-check the hovered item",
        "CTRL+ALT+D",
        Flag::PriceCheck,
    ),
    (
        "craft-check",
        "Judge the hovered item for crafting",
        "CTRL+ALT+E",
        Flag::CraftCheck,
    ),
    (
        "runes",
        "Open the price sheet",
        "CTRL+ALT+F",
        Flag::Runes,
    ),
    (
        "read-tab",
        "Capture the open stash tab once",
        "CTRL+ALT+R",
        Flag::ReadTab,
    ),
    (
        "hide",
        "Hide the overlay",
        "CTRL+ALT+X",
        Flag::Hide,
    ),
];

/// Map an activated portal shortcut id to its flag.
pub fn flag_for_shortcut(id: &str) -> Option<Flag> {
    SHORTCUTS
        .iter()
        .find(|(shortcut_id, ..)| *shortcut_id == id)
        .map(|(_, _, _, flag)| *flag)
}

/// Register the shortcuts on the session's service runtime and listen for
/// activations for the process lifetime.
pub fn start(services: Arc<Services>) {
    std::thread::spawn(move || {
        if let Err(error) = smol::block_on(register_and_listen(services)) {
            eprintln!(
                "[portal] GlobalShortcuts unavailable ({error}); use the installed desktop entries or your desktop's shortcut settings"
            );
        }
    });
}

async fn register_and_listen(services: Arc<Services>) -> Result<(), ashpd::Error> {
    let portal = GlobalShortcuts::new().await?;
    let session = portal
        .create_session(CreateSessionOptions::default())
        .await?;
    let shortcuts: Vec<NewShortcut> = SHORTCUTS
        .iter()
        .map(|(id, description, trigger, _)| {
            NewShortcut::new(*id, *description).preferred_trigger(*trigger)
        })
        .collect();
    let request = portal
        .bind_shortcuts(
            &session,
            &shortcuts,
            None,
            BindShortcutsOptions::default(),
        )
        .await?;
    let bound = request.response()?;
    let names: Vec<String> = bound
        .shortcuts()
        .iter()
        .map(|s| format!("{} ({})", s.id(), s.trigger_description()))
        .collect();
    eprintln!("[portal] global shortcuts: {}", names.join(", "));

    let mut activated = portal.receive_activated().await?;
    while let Some(event) = activated.next().await {
        if let Some(flag) = flag_for_shortcut(event.shortcut_id()) {
            app::dispatch(&services, flag);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_ids_map_to_every_action_flag() {
        let flags: Vec<Flag> = SHORTCUTS
            .iter()
            .filter_map(|(id, ..)| flag_for_shortcut(id))
            .collect();
        for flag in [Flag::PriceCheck, Flag::CraftCheck, Flag::Runes, Flag::ReadTab, Flag::Hide] {
            assert!(flags.contains(&flag), "missing {flag}");
        }
        assert_eq!(flag_for_shortcut("unknown"), None);
    }
}
