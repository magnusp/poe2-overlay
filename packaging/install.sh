#!/usr/bin/env bash
# poe2-overlay installer — Wayland desktop (XDG portal integration).
#
# User-level and idempotent: re-run after a rebuild to refresh the binary and
# desktop entries. It writes only to your home (~/.local, ~/.config); the one
# privileged step (a /dev/uinput udev rule, only if your session ACL doesn't
# already grant access) is PRINTED for you to run, never executed here.
#
# It installs:
#   - the built binary         -> ~/.local/bin/poe2-overlay
#   - action launchers         -> ~/.local/share/applications/poe2-overlay-*.desktop
#   - an XDG autostart entry   -> ~/.config/autostart/poe2-overlay.desktop (warm instance)
#   - the app icon             -> ~/.local/share/icons/hicolor/128x128/apps/
#
# Global shortcuts are registered by the warm instance through the XDG Desktop
# Portal org.freedesktop.portal.GlobalShortcuts on first launch; the installer
# never edits desktop-specific shortcut files.
set -euo pipefail

DRY_RUN="${POE2_OVERLAY_DRY_RUN:-0}"
if [[ "${1:-}" == "--dry-run" ]]; then
    DRY_RUN=1
fi

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$DATA_HOME/applications"
AUTOSTART_DIR="$CONFIG_HOME/autostart"
ICON_DIR="$DATA_HOME/icons/hicolor/128x128/apps"
BIN="$BIN_DIR/poe2-overlay"
APPID="io.olund.poe2overlay"
RELEASE_BIN="$REPO/target/release/poe2-overlay"
ICON_SRC="$REPO/crates/overlay/assets/128x128.png"

run() {
    if [[ "$DRY_RUN" == "1" ]]; then
        printf '[dry-run] %s\n' "$*"
    else
        "$@"
    fi
}

write_file() {
    local path="$1"
    if [[ "$DRY_RUN" == "1" ]]; then
        printf '[dry-run] write %s\n' "$path"
        cat >/dev/null
    else
        mkdir -p "$(dirname "$path")"
        cat >"$path"
    fi
}

if [[ ! -x "$RELEASE_BIN" ]]; then
    echo "✗ No build found at $RELEASE_BIN. Build first: cargo build --release -p poe2-overlay" >&2
    exit 1
fi

run mkdir -p "$BIN_DIR" "$APP_DIR" "$AUTOSTART_DIR" "$ICON_DIR"

# 1. Install the built artifact and icon.
run install -m755 "$RELEASE_BIN" "$BIN"
echo "✓ Installed binary    → $BIN"
if [[ -f "$ICON_SRC" ]]; then
    run install -m644 "$ICON_SRC" "$ICON_DIR/$APPID.png"
fi

# 2. Standard XDG desktop entry for the app id (the portal registry resolves
#    app info from <app-id>.desktop), action launchers + the autostart entry.
#    Each action forwards its flag to the warm instance over the app's Unix
#    socket.
write_file "$APP_DIR/$APPID.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay
Comment=Wayland Path of Exile 2 trade overlay
Exec="$BIN"
Icon=$APPID
Terminal=false
NoDisplay=true
Categories=Utility;
StartupWMClass=$APPID
DESKTOP
write_file "$APP_DIR/poe2-overlay-pricecheck.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay Price Check
Comment=Trigger a PoE2 price check (forwards --price-check to the running overlay)
Exec="$BIN" --price-check
Icon=$APPID
Terminal=false
NoDisplay=true
DESKTOP
write_file "$APP_DIR/poe2-overlay-hide.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay Hide
Comment=Hide the PoE2 overlay (panic dismiss; forwards --hide to the running overlay)
Exec="$BIN" --hide
Icon=$APPID
Terminal=false
NoDisplay=true
DESKTOP
write_file "$APP_DIR/poe2-overlay-runes.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay Price Sheet
Comment=Show the price sheet (forwards --runes to the running overlay)
Exec="$BIN" --runes
Icon=$APPID
Terminal=false
NoDisplay=true
DESKTOP
write_file "$APP_DIR/poe2-overlay-craft.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay Craft Check
Comment=Judge the hovered item for crafting (forwards --craft-check to the running overlay)
Exec="$BIN" --craft-check
Icon=$APPID
Terminal=false
NoDisplay=true
DESKTOP
write_file "$APP_DIR/poe2-overlay-readtab.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay Read Tab
Comment=Capture the open stash tab once (forwards --read-tab to the running overlay)
Exec="$BIN" --read-tab
Icon=$APPID
Terminal=false
NoDisplay=true
DESKTOP
write_file "$AUTOSTART_DIR/poe2-overlay.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=PoE2 Overlay
Comment=Warm PoE2 trade overlay (starts hidden; actions show it)
Exec="$BIN"
Icon=$APPID
Terminal=false
X-GNOME-Autostart-enabled=true
DESKTOP
echo "✓ Wrote XDG launchers + autostart in $APP_DIR / $AUTOSTART_DIR"

# Refresh the desktop entry database when the helper is present (generic XDG).
if [[ "$DRY_RUN" != "1" ]] && command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

# 3. /dev/uinput access (needed for the Ctrl+C synth; ADR-0002 — no `input` group on
#    this machine, the session ACL grants it). Only print the privileged fix if missing.
if [[ -w /dev/uinput ]]; then
    echo "✓ /dev/uinput is writable (session ACL) — item-copy synth ready."
else
    echo "! /dev/uinput is NOT writable. Install the udev rule yourself (needs sudo):"
    echo "    sudo install -m644 $REPO/packaging/99-poe2-overlay-uinput.rules /etc/udev/rules.d/"
    echo "    sudo udevadm control --reload-rules && sudo udevadm trigger"
fi

# 4. Fontin — the PoE UI typeface the overlay's theme prefers (free for personal and
#    commercial USE, but not redistributable, so it can't ship in this repo; fetched
#    best-effort from the author's site instead). The theme falls back to system
#    serifs when absent, so failure here is cosmetic only.
FONT_DIR="$HOME/.local/share/fonts/fontin"
if [[ -f "$FONT_DIR/Fontin-Regular.ttf" ]]; then
    echo "✓ Fontin already installed → $FONT_DIR"
elif [[ "$DRY_RUN" == "1" ]]; then
    echo "[dry-run] would fetch Fontin into $FONT_DIR"
elif command -v curl >/dev/null && command -v unzip >/dev/null; then
    tmp_zip="$(mktemp "${TMPDIR:-/tmp}/fontin_pc.XXXXXX.zip")"
    if curl -fsL --max-time 30 -o "$tmp_zip" "https://www.exljbris.com/dl/fontin2_pc.zip" 2>/dev/null; then
        mkdir -p "$FONT_DIR"
        unzip -o -q "$tmp_zip" -d "$FONT_DIR" && fc-cache -f "$FONT_DIR" >/dev/null
        echo "✓ Installed Fontin (exljbris, free) → $FONT_DIR"
    else
        echo "! Could not fetch Fontin (offline?) — overlay falls back to system serifs."
    fi
    rm -f "$tmp_zip"
else
    echo "! curl/unzip missing — skipping Fontin; overlay falls back to system serifs."
fi

echo
echo "Almost done. Global shortcuts are registered by the warm instance through the"
echo "XDG Desktop Portal (GlobalShortcuts) on first launch; your desktop may ask you"
echo "to confirm them, and you can change them in the desktop's shortcut settings."
echo "  1. Log out and back in so the autostart entry starts the warm instance, or"
echo "     start it now:  $BIN &"
echo "  2. In-game: Ctrl+Alt+D price-checks (waystones danger-check), Ctrl+Alt+E judges"
echo "     for crafting, Ctrl+Alt+R captures the stash tab, Ctrl+Alt+F opens the price"
echo "     sheet, Ctrl+Alt+X hides the overlay."
