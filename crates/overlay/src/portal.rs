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
use ashpd::zbus::Connection;
use ashpd::{register_host_app_with_connection, AppID};
use futures_util::StreamExt;

use crate::app::{self, Services};
use crate::cli::Flag;

/// Desktop application id registered with the host portal.
pub const APP_ID: &str = "io.olund.poe2overlay";

/// Parse the app id for portal host registration.
pub fn app_id() -> AppID {
    APP_ID.parse().expect("valid desktop app id")
}


/// Minimal desktop entry content for the host app id. The portal registry
/// resolves `<app-id>.desktop` in the XDG application directories.
pub fn desktop_entry_contents(exec: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=PoE2 Overlay\nComment=Wayland Path of Exile 2 trade overlay\nExec=\"{exec}\"\nIcon={APP_ID}\nTerminal=false\nNoDisplay=true\nCategories=Utility;\nStartupWMClass={APP_ID}\n"
    )
}

fn user_desktop_entry_path() -> Option<std::path::PathBuf> {
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        if !data_home.is_empty() {
            return Some(
                std::path::PathBuf::from(data_home)
                    .join("applications")
                    .join(format!("{APP_ID}.desktop")),
            );
        }
    }
    std::env::var_os("HOME").map(|home| {
        std::path::PathBuf::from(home)
            .join(".local/share/applications")
            .join(format!("{APP_ID}.desktop"))
    })
}

fn desktop_entry_exists() -> bool {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        dirs.push(std::path::PathBuf::from(data_home));
    } else if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".local/share"));
    }
    if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(std::env::split_paths(&data_dirs));
    } else {
        dirs.push(std::path::PathBuf::from("/usr/local/share"));
        dirs.push(std::path::PathBuf::from("/usr/share"));
    }
    dirs.iter().any(|dir| {
        dir.join("applications")
            .join(format!("{APP_ID}.desktop"))
            .is_file()
    })
}

/// Ensure a desktop entry exists for the host app id so the portal can resolve
/// app info. The installer ships the full entry; this is the fallback for a
/// binary launched from a bare symlink.
fn ensure_desktop_entry() {
    if ashpd::is_sandboxed() || desktop_entry_exists() {
        return;
    }
    let Some(path) = user_desktop_entry_path() else { return };
    if let Some(parent) = path.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!(
                "[portal] could not create applications folder {} ({error})",
                parent.display()
            );
            return;
        }
    }
    let exec = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.to_str().map(str::to_string))
        .unwrap_or_else(|| "poe2-overlay".to_string());
    if let Err(error) = std::fs::write(&path, desktop_entry_contents(&exec)) {
        eprintln!(
            "[portal] could not write desktop entry {} ({error})",
            path.display()
        );
    }
}

/// Open a session-bus connection and register this unsandboxed host app with
/// the portal registry so portals that require an app id accept requests on
/// this connection. Registration is best-effort; portals that do not need it
/// still work if the registry interface is missing.
pub(crate) async fn connect_app() -> Result<Connection, ashpd::Error> {
    ensure_desktop_entry();
    let connection = Connection::session().await?;
    if let Err(error) =
        register_host_app_with_connection(connection.clone(), app_id()).await
    {
        eprintln!("[portal] host app registration unavailable ({error})");
    }
    Ok(connection)
}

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
    let connection = connect_app().await?;
    let portal = GlobalShortcuts::with_connection(connection).await?;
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

    #[test]
    fn desktop_entry_is_named_for_the_app_id_and_has_required_fields() {
        let entry = desktop_entry_contents("/usr/bin/poe2-overlay");
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("Type=Application\n"));
        assert!(entry.contains("Name=PoE2 Overlay\n"));
        assert!(entry.contains("Exec=\"/usr/bin/poe2-overlay\"\n"));
        assert!(entry.contains("StartupWMClass=io.olund.poe2overlay\n"));
        let path = user_desktop_entry_path().expect("a user data dir");
        assert!(path.ends_with("applications/io.olund.poe2overlay.desktop"));
    }
}
