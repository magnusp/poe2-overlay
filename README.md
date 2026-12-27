# PoE2 Overlay

A Wayland-native **Path of Exile 2 trade overlay** built as one Rust binary on
**gpui 0.3.0** (Wayland backend). It draws over a fullscreen Proton game as a fixed
528×640 centered `wlr-layer-shell` OVERLAY surface, reads the hovered item through
the clipboard, and prices it against the GGG trade2 API and poe.ninja. There is no
There is no webview, Node, GTK or WebKit in the build or runtime.

## What it does

One warm background instance handles every action; shortcut invocations forward
their flag over `$XDG_RUNTIME_DIR/poe2-overlay.sock` and exit. The Rail has five
tools (Price, Craft, Sheet, Waystone, Regex), a header plate, and a status line
with the league picker and div/chaos rates.

- **Price check** (`--price-check`, price-check hotkey): copy the hovered item,
  parse it, and price it. Gear uses a GGG trade2 search+fetch; currency and bulk
  items use poe.ninja (zero GGG quota). The verdict is the range of the cheaper
  half of listings after leaving out prices under 60% of the median as stale (the
  stale count and cheapest stale listing are always named). A log price axis and
  the listings sit under the verdict; filters fold into one sentence and can be
  toggled or edited before an explicit Search again. Weapons and armour also
  search their property block (total/physical/elemental DPS, defences, block,
  spirit, waystone tier, corrupted state) normalized to 20% quality as trade2
  indexes them. Rate-limit headers are honoured so a mashed hotkey cannot get you
  IP-banned.
- **Waystone danger check** (same `--price-check` over a waystone): a local,
  instant Safe/Caution/Dangerous/Deadly verdict with the flagged map mods, a
  count of unflagged mods, and no pricing call.
- **Craft** (`--craft-check`, craft hotkey): advanced copy, judge the item
  against the slot's wish list (Craft/Maybe/Skip verdict, reasons, wish-list
  rows, moves by group, worn pieces, profiles and mod-data refresh).
- **Price sheet** (`--runes`, sheet hotkey): browsable poe.ninja catalogue for
  currency, runes, gems, uniques, tablets and more, grouped with a name filter.
  The Currency category carries the div/chaos/ex rates.
- **Read tab** (`--read-tab`, read-tab hotkey): one XDG Desktop Portal Screenshot
  capture per press (active window when the portal supports it, otherwise screen),
  decoded in memory and its temporary file deleted immediately, reported as a note in
  Craft; never retried.
- **Regex** (`--regex`): pointer-only cheat-sheet with a Copy button per pattern
  that writes the Wayland clipboard for pasting into the game's search box.
- **Hide** (`--hide`, hide hotkey, rail Hide, Esc): hides the overlay; the
  compositor-level hide shortcut works without focus.

The surface uses `KeyboardInteractivity::OnDemand`, so the game keeps the
keyboard until you click the panel, and `set_input_region` keeps clicks outside
the panel click-through. Global shortcuts are registered through the XDG Desktop
Portal (`org.freedesktop.portal.GlobalShortcuts`) on startup.

## Why this exists / how it works

See `docs/adr/` for the decisions and `docs/research/` for the landscape study
(why X11 overlays fail on native Wayland). `CONTEXT.md` is the glossary and
`DESIGN.md` defines the token palette, layout and motion rules.

Target stack: any Wayland desktop with wlr-layer-shell and XDG Desktop Portal
(GlobalShortcuts + Screenshot), developed on umbriel + noctalia, with PoE2 via Steam
Proton on Wayland. Both the app and the game use the Wayland clipboard
(`wl-paste`/`wl-copy`); XWayland is not supported. The overlay needs `/dev/uinput`
write access for the in-game copy; it never reads `/dev/input` and needs no `input`
group.

## Build prerequisites (Arch/CachyOS)

```bash
sudo pacman -S --needed base-devel pkgconf wayland libxkbcommon fontconfig \
  freetype2 openssl wl-clipboard
# Rust 1.101+ and Cargo. Optional: Fontin font (installer fetches it best-effort).
```

## Build, test and install

```bash
cargo build --release -p poe2-overlay   # -> target/release/poe2-overlay
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
./packaging/install.sh                  # -> ~/.local/bin/poe2-overlay + XDG entries + autostart
```

`packaging/install.sh` is user-level and idempotent; `--dry-run` prints what it
would write. Full runbook — `/dev/uinput`, portal shortcuts, Fontin, troubleshooting,
uninstall — is in **`docs/INSTALL.md`**. `mise run compile` and `mise run test`
wrap the workspace build/test commands.

## Workspace layout

- `crates/overlay-core`: portable domain logic (parsing, pricing, verdicts,
  danger analysis, craft state, price axis, rate sources, status-line model, IPC
  contract types), with no UI/framework dependencies.
- `crates/overlay`: the `poe2-overlay` gpui shell, Rail views/state, tile theme,
  CLI parsing, Unix-socket IPC, portal shortcuts, and Linux platform adapters.
- `crates/item-engine`: the mod table and crafting rules behind Craft.

## License & attribution

**GPL-3.0-or-later** (see `LICENSE`). This repository is a fork of
[andre-lund/poe2-overlay](https://github.com/andre-lund/poe2-overlay), originally by
André Lund under the same license; see `NOTICE` for the preserved lineage and
attribution. The pricing core reimplements techniques from
[PathofTrading](https://github.com/brendancohan/PathofTrading) by brendancohan
(GPLv3). ExileWatch and other overlays were studied as behavioral references only
(see ADR-0001); no code from them is included.

Not affiliated with Grinding Gear Games. The overlay uses the public trade2 API and
poe.ninja, and self-throttles against GGG's `X-Rate-Limit` headers (ADR-0004).
