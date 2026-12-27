# poe2-overlay — install & launch (Wayland)

The build-and-package runbook for the overlay itself. For the *PathofTrading*
reference-tool setup see `docs/research/INSTALL.md`; for the architecture see the ADRs
in `docs/adr/` and the glossary in `CONTEXT.md`.

The overlay is a single Rust binary using **gpui 0.3.0**'s Wayland backend. It draws a
fixed 528×640 centered `wlr-layer-shell` surface on the OVERLAY layer over a fullscreen
Proton game. No Node/npm, GTK or WebKitGTK is required.

## 1. Build

```bash
cargo build --release -p poe2-overlay
```

This produces `target/release/poe2-overlay`. Build prerequisites on Arch/CachyOS:

```bash
sudo pacman -S --needed base-devel pkgconf wayland libxkbcommon fontconfig \
  freetype2 openssl wl-clipboard
```

Rust 1.101+ is required. Verify the workspace with:

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

or `mise run compile` / `mise run test`.

## 2. Install

```bash
./packaging/install.sh            # add --dry-run to preview
```

User-level and idempotent (re-run after a rebuild to refresh). It installs:

| What | Where | Purpose |
|---|---|---|
| binary | `~/.local/bin/poe2-overlay` | the app (warm instance + flag forwarders) |
| `io.olund.poe2overlay.desktop` | `~/.local/share/applications/` | app info for the XDG portal registry |
| `poe2-overlay-pricecheck.desktop` | `~/.local/share/applications/` | `Exec=… --price-check` |
| `poe2-overlay-hide.desktop` | `~/.local/share/applications/` | `Exec=… --hide` (panic dismiss) |
| `poe2-overlay-runes.desktop` | `~/.local/share/applications/` | `Exec=… --runes` (price sheet) |
| `poe2-overlay-craft.desktop` | `~/.local/share/applications/` | `Exec=… --craft-check` |
| `poe2-overlay-readtab.desktop` | `~/.local/share/applications/` | `Exec=… --read-tab` |
| `poe2-overlay.desktop` | `~/.config/autostart/` | starts the **warm** instance on login |
| app icon | `~/.local/share/icons/hicolor/128x128/apps/` | desktop entry icon |

Global shortcuts are not written into any desktop-specific config. The warm instance
registers them through the XDG Desktop Portal
(`org.freedesktop.portal.GlobalShortcuts`) on first launch; your desktop may show a
confirmation dialog, and you can change the bindings in its shortcut settings. Defaults
are `Ctrl+Alt+D` price-check, `Ctrl+Alt+E` craft-check, `Ctrl+Alt+R` read-tab, `Ctrl+Alt+F`
price sheet, and `Ctrl+Alt+X` hide. If the portal is unavailable, bind the installed
.desktop launchers in your desktop's shortcut settings.

The installer also fetches **Fontin** (exljbris, PoE's UI typeface) into
`~/.local/share/fonts/fontin/` — free for personal and commercial *use* but not
redistributable, so it is downloaded from the author's site rather than shipped in this
repo. Purely cosmetic: the theme falls back to system serifs when absent.

**Why autostart matters:** shortcut activations and desktop launchers forward their flag
to the *already-running* warm instance over `$XDG_RUNTIME_DIR/poe2-overlay.sock`. The XDG
autostart entry provides that warm instance. Starting an action with no warm instance
prints a clean "no warm poe2-overlay is listening" error.

## 3. /dev/uinput access (only if needed)

The in-game copy is a `uinput` virtual keyboard (preferring ydotool when its daemon socket
is present), which needs write access to `/dev/uinput` (no `input` group — the session ACL
is enough; ADR-0002). Check:

```bash
getfacl /dev/uinput   # want a line like  user:<you>:rw-
```

If it's not writable, `install.sh` prints the privileged fix (run it yourself):

```bash
sudo install -m644 packaging/99-poe2-overlay-uinput.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

## 4. Activate

Log out and back in so the XDG autostart entry brings the warm instance up, or start it
by hand now:

```bash
~/.local/bin/poe2-overlay &
```

On first launch the app asks the desktop portal to bind its global shortcuts. The overlay
starts hidden; any action shows it.

## 5. Use

1. Launch PoE2 (Steam/Proton).
2. Hover an item and trigger **price-check** (`Ctrl+Alt+D`) — the Price tool leads with
   one price range over the listings (or, over a **waystone**, a Safe/Caution/Dangerous/
   Deadly mod verdict, ADR-0005).
3. **Change** opens the item lines: toggle them and edit bounds, then **Search again**.
   The **league** picker is in the status line at the bottom.
4. **Craft** (`Ctrl+Alt+E`), **Sheet** (`Ctrl+Alt+F`), **Waystone** and **Regex** are on
   the tool rail; **Read tab** (`Ctrl+Alt+R`) captures the active window once and notes
   the result in Craft.
5. **Hide** on the rail, `Esc`, or the hide shortcut dismisses the overlay.
6. **Read tab** uses the desktop portal screenshot; the portal's temporary file is
   deleted immediately after the frame is read into memory.

Currency/stackables price via poe.ninja (no GGG quota); gear hits the GGG trade2 API,
which self-throttles on its rate-limit headers (ADR-0004).

## Troubleshooting

- **Shortcut does nothing** — confirm the warm instance runs (`pgrep -x poe2-overlay`),
  and check the shortcut binding in your desktop's shortcut settings / portal dialog.
  Invoking `~/.local/bin/poe2-overlay --hide` should exit 0; a missing warm instance says
  no server is listening.
- **"no item under the cursor" / empty** — the app polls the Wayland clipboard
  (`wl-paste`) after synthesizing the copy; make sure `wl-clipboard` is installed and
  you're hovering an item when you press the key. XWayland is not supported; the game
  must run as a Wayland client so both sides share the Wayland clipboard.
- **Overlay doesn't appear over the game** — it works over borderless/windowed
  fullscreen; if *exclusive* fullscreen hides it on your compositor, use borderless
  fullscreen or a compositor layer-shell rule (ADR-0001 / manual gate).
- **Read tab does nothing or asks for permission** — the read-tab key uses the
  XDG Desktop Portal `Screenshot` interface. A portal backend may ask for permission
  on the first capture, and that dialog can open behind the focused game; approve it
  once from the desktop/portal prompt (or the portal's permission settings). The request times out
  after 15 seconds and releases the hotkey guard so you can press it again. A black or
  failed capture is reported once and never retried. On portal version 2 it captures
  the screen; version 3 can target the active window.
- **Item copy disabled** — `/dev/uinput` not writable (step 3); the app logs
  `cannot open /dev/uinput` or `input synth unavailable`.
- **League rollover** — the status line names the league in use. The overlay picks the
  challenge league by name; while the league list has none it re-checks every 10 minutes,
  so a warm instance moves to a new league on its own. A list that still names a challenge
  league is kept for 24 hours, so if one league ends and the next starts while the overlay
  runs, restart it (`pkill -x poe2-overlay; ~/.local/bin/poe2-overlay &`). A league picked
  by hand in the status line is dropped once it leaves the list.
- **`GGG` next to the rates** — poe.ninja has no data for the league yet (the first hours
  of a new league), so the rates come from GGG's hourly Currency Exchange digest. It
  covers completed hours only, so it trails the market by up to a few hours.
- **No rates in the status line** — neither poe.ninja nor GGG's digest has trades for
  the league yet. Prices convert with built-in seed rates meanwhile, and a currency check
  poe.ninja can't price falls back to a trade2 search.

## Uninstall

```bash
rm -f ~/.local/bin/poe2-overlay \
      ~/.local/share/applications/poe2-overlay-{pricecheck,hide,runes,craft,readtab}.desktop \
      ~/.config/autostart/poe2-overlay.desktop \
      ~/.local/share/icons/hicolor/128x128/apps/io.olund.poe2overlay.png
# Shortcut bindings are owned by the portal; remove them in the desktop's shortcut
# settings if it keeps a stale entry. Remove the udev rule too if you added it:
#   sudo rm -f /etc/udev/rules.d/99-poe2-overlay-uinput.rules
```
