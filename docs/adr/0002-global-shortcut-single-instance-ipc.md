---
status: accepted
---

# 0002 — Capture global shortcuts through the XDG Desktop Portal (single-instance IPC), not evdev

**Implemented by:** `feat/gpui-shell` stages 1–5

The price-check trigger is a **global shortcut** registered through the XDG Desktop
Portal `org.freedesktop.portal.GlobalShortcuts` interface (default `Ctrl+Alt+D`) that
activity dispatches `poe2-overlay --price-check` semantics; the warm instance listens
on a local Unix-domain socket (`$XDG_RUNTIME_DIR/poe2-overlay.sock`) and a short-lived
forwarder sends its flag and exits. The running app performs the check. Item copy is a
`uinput`-synthesized Ctrl+C and the clipboard is read from the Wayland clipboard —
only the *trigger* mechanism changed from raw `evdev`.

## Context

The original ADR-0001 chose raw `evdev` to read a global hotkey
"compositor-focus-independent." In testing that broke: `evdev` can *read* keys but
cannot *consume* them, so a chord on a game-bound key (PoE2 binds `D`) leaks to the game
and moves the character — confirmed live (`Alt+D` moved the character). It also required
adding the user to the `input` group, a keylogger-capable privilege. A compositor or
desktop portal global shortcut intercepts the chord *before* any client sees it — the
same mechanism PathofTrading uses on Wayland. Coupling to a specific desktop's shortcut
config would not generalize; the XDG GlobalShortcuts portal is the compositor-agnostic
interface. The original Tauri single-instance plugin is gone; the gpui app owns
forwarding itself.

## Decision

- **Trigger:** register the action shortcuts with `org.freedesktop.portal.GlobalShortcuts`
  (the app listens for `Activated` signals and dispatches the matching flag through the
  same path as argv). The compositor/portal owns the chord, so the game never receives it
  and we never read `/dev/input`. XDG desktop launchers are installed as a fallback when
  a portal backend has no GlobalShortcuts implementation.
- **Forwarding:** app-owned single-instance IPC over a Unix-domain socket in
  `$XDG_RUNTIME_DIR`. A second invocation sends its arguments (`--price-check`,
  `--hide`, `--regex`, `--runes`, `--craft-check`, `--read-tab`) to the warm instance and
  exits; the running app dispatches the flag. No plugin or extra runtime dependency.
- **Copy + clipboard:** `uinput` synthesizes Ctrl+C (the `/dev/uinput` session ACL is
  sufficient — no `input` group), preferring ydotool when its daemon is available; then
  the Wayland clipboard is read with `wl-paste`. Regex copy writes the Wayland clipboard
  with `wl-copy`, which the Wayland Proton game pastes from. XWayland is not supported.
- **No desktop-specific config files are written** by the installer or the app.

## Consequences

- No `input` group and no `sudo` for input — only `/dev/uinput` write (already granted by
  the session ACL). Smaller attack surface than evdev.
- Shortcut bindings belong to the desktop/portal and can be changed in its shortcut
  settings; a compositor without GlobalShortcuts falls back to launchers/manual binding.
- One short-lived forwarder process per keypress (single-instance), far cheaper than
  PathofTrading's per-press Python launch; the main process stays warm.
- `evdev` remains a dependency only for its `uinput` virtual-device API; the device-reading code
  is removed.
