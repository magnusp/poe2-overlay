---
status: accepted
---

# 0002 — Capture the price-check hotkey via a KDE global shortcut (single-instance IPC), not evdev

**Implemented by:** commit 9a3ee30 (original Tauri build)

The price-check trigger is a **KDE global shortcut** (default `Ctrl+Alt+D`) that runs
`poe2-overlay --price-check`; the warm instance listens on a local Unix-domain socket
(`$XDG_RUNTIME_DIR/poe2-overlay.sock`) and a short-lived forwarder sends the flag and
exits. The running app performs the check. Item copy is a `uinput`-synthesized Ctrl+C
and the clipboard is read from the X11 selection — only the *trigger* mechanism changed
from raw `evdev`.

## Context

The original ADR-0001 chose raw `evdev` to read a global hotkey "compositor-focus-independent."
In testing that broke: `evdev` can *read* keys but cannot *consume* them, so a chord on a
game-bound key (PoE2 binds `D`) leaks to the game and moves the character — confirmed live
(`Alt+D` moved the character). It also required adding the user to the `input` group, a
keylogger-capable privilege. KWin global shortcuts instead intercept the chord *before* any
client sees it — the exact mechanism PathofTrading (validated on this machine, bound to
`Ctrl+Alt+D`) uses. We are KDE-only (ADR-0001), so coupling to KWin's shortcut system is
acceptable. The original Tauri single-instance plugin is gone; the gpui app owns forwarding
itself.

## Decision

- **Trigger:** a KWin global shortcut owns `Ctrl+Alt+D` and launches `poe2-overlay --price-check`.
  KWin consumes the chord, so the game never receives `D` (no movement) and we never read
  `/dev/input`.
- **Forwarding:** app-owned single-instance IPC over a Unix-domain socket in
  `$XDG_RUNTIME_DIR`. A second invocation sends its arguments (`--price-check`, `--hide`,
  `--regex`, `--runes`, `--craft-check`, `--read-tab`) to the warm instance and exits; the
  running app dispatches the flag. No Tauri plugin or extra runtime dependency.
- **Copy + clipboard unchanged:** `uinput` synthesizes Ctrl+C (the `/dev/uinput` session ACL is
  sufficient — no `input` group), then the X11 CLIPBOARD selection is read.
- We take over PathofTrading's `Ctrl+Alt+D` binding and retire its KDE service shortcut.

## Consequences

- No `input` group and no `sudo` for input — only `/dev/uinput` write (already granted by the
  session ACL). Smaller attack surface than evdev.
- The hotkey now depends on a KWin global-shortcut binding, set up by the installer/docs (T6);
  the binding, not the app, owns the key. Acceptable given the KDE-only scope.
- One short-lived forwarder process per keypress (single-instance), far cheaper than
  PathofTrading's per-press Python launch; the main process stays warm.
- `evdev` remains a dependency only for its `uinput` virtual-device API; the device-reading code
  is removed.
