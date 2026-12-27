# PoE2 Overlay

A Wayland-native Path of Exile 2 trade overlay for KDE Plasma. It draws over a
fullscreen Proton game as a `wlr-layer-shell` surface, reads the hovered item by
synthesizing an in-game copy and reading the clipboard, and prices it against the GGG
trade2 API and poe.ninja. The target stack is a single Rust binary using **gpui
0.3.0** (Wayland backend) with no Tauri, Vue or WebKitGTK; the legacy Tauri 2 + Vue
build is kept only until the gpui port is complete. Informed by ExileWatch /
PathofTrading / Waystone as references (not a fork of those references).

<!-- CONTEXT.md is the single authoritative glossary for this repo. One entry per
     term of art; add as terms emerge. -->

## Language

**gpui** (target):
The native Rust UI toolkit and window host (gpui 0.3.0, Wayland backend) for the gpui
rework. In the target state it renders the Rail in-process as a
`WindowKind::LayerShell` surface with native views and state, with no webview, JS
bridge or Tauri runtime. The current tree still runs the legacy Tauri/Vue build until
the port lands.

**Legacy Tauri shell**:
The pre-gpui host being removed: `src-tauri/` (Tauri 2 host, commands, events, GTK
layer-shell promotion) and the Vue frontend in `src/`. Its Rust domain modules
(`trade/`, `danger`, `cheatsheet`, `craft`, `mod_table`, and the reusable parts of
`hotkey`, `clipboard` and `capture`) move into the gpui app; the Tauri shell, Vue UI
and `overlay.rs` are retired (ADR-0001). `mod_table` and parts of `craft` currently
use Tauri app handles/state and must be decoupled when moved.

**Overlay**:
The layer-shell surface the app draws over the game. The legacy build promotes the
Tauri GTK window with gtk-layer-shell to a fixed 528×640 centered surface on the
OVERLAY layer (`overlay.rs`); the gpui target uses `WindowKind::LayerShell` on
`Layer::Overlay` (ADR-0007). It is not an ordinary top-level window, is never
full-output, and the gpui target restricts pointer input to interactive areas with
`set_input_region` (not yet implemented in the legacy build).
_Avoid_: "window", "HUD", "popup".

**Layer-shell**:
The `wlr-layer-shell` (`zwlr_layer_shell_v1`) protocol on the OVERLAY layer —
the Wayland-native mechanism KWin composites above a fullscreen client. gpui's
Wayland backend exposes it through `LayerShellOptions` (layer, anchors, margins,
exclusive zone/edge, keyboard interactivity). The reason this works where X11
always-on-top overlays fail on native Wayland.
_Avoid_: "always-on-top window", "X11 overlay", "override-redirect".

**Price check**:
The end-to-end flow: hotkey → synthesize copy into the game → read clipboard →
parse item → query pricing → render listings in the overlay.

**Bulk vs gear**:
Two pricing paths. **Bulk** = stackable/currency items priced via poe.ninja
(zero GGG quota). **Gear** = non-bulk equipment (rares, uniques and the like) priced
via the GGG trade2 search+fetch API (rate-limited). Waystones parse through the gear
path but route to the danger-check instead of being priced (see **Waystone**).
_Avoid_: "exchange" for gear; "search" for bulk.

**Proton game**:
PoE2 running under Steam Proton — an XWayland client from the compositor's view.
The overlay is a native Wayland client composited on top of it.

**Waystone**:
A PoE2 map item (item class `Waystones`); its affix mods determine the dangers of the
area it opens. Parsed through the gear path (mods land in the item's stat list), but
**not priced** — a price-check on a waystone runs the danger-check instead.
_Avoid_: "map" (reserve for the area/instance), "scarab", "sextant".

**Danger-check**:
The waystone analysis path: the price-check hotkey, on a waystone, matches its mods
against a build-agnostic ruleset and delivers a danger result (`DangerReport`,
ADR-0005) — a `DangerLevel` (Safe/Caution/Dangerous/Deadly), the matched dangers, and
a count of unflagged mod lines — instead of pricing. Local, instant, zero GGG quota.
_Avoid_: "price" for a waystone; "mod roll" for the danger flags.

**Rail**:
The overlay's layout: one 528×640 panel with a tool rail on the left (Price, Craft,
Sheet, Waystone, Regex), the active tool's header plate and body, and the status line
at the bottom. Each tool keeps its last content while another is shown.
_Avoid_: "tabs" for the tools; "window" for the panel (see **Overlay**).

**Price verdict**:
The one price range a gear price check leads with: listings under 60% of the median
are left out as **stale**, then the range of the cheaper half of the rest
(`trade::verdict`). Distinct from the **danger verdict** of a danger-check.
_Avoid_: "verdict" alone where the two could be confused; "estimate", "value".

**Stale listing**:
A listing the price verdict leaves out for being priced under 60% of the median —
usually an old or bait listing. It is accounted for under the verdict as a count and
the cheapest left-out listing, never silently dropped. (Not the same as a listing's
age, which the price axis shows.)

**Price axis**:
The chart under the price verdict: every fetched listing with a known price
(`exalt_val > 0`) as a mark on a log price scale, the verdict range bracketed; the
mark's fill/outline shows its listed age (bright within 12 h, dim within 3 days,
hollow older).

**Market / status line**:
`Market` is the league, the league list, the div and chaos rates for that league,
their age, and their source (`poe.ninja` or GGG's exchange digest); the **status
line** at the foot of every tool shows the league picker, the rates once a rate
source has answered, and marks GGG-sourced rates `GGG`. Rates are absent until either
source answers — the built-in seed rates convert prices but are never shown as market
rates.

**Property filter**:
A trade2 search filter built from the item's property block rather than its mod
lines: total, physical and elemental DPS, armour, evasion, energy shield, block,
spirit, the waystone tier, and the Corrupted / Mirrored / Sanctified / Unidentified
state (`property_filters` in `trade/gear.rs`, carried as a `BaseProp` with optional
min/max). Physical DPS (including its share of total DPS) and armour/evasion/energy
shield are normalized to 20% quality for uncorrupted items, as trade2 indexes them;
elemental DPS, block and spirit are not scaled, and corrupted items are not scaled.
Total DPS, the corrupted state and the waystone tier are on by default; the rest are
offered off, with the waystone tier pinned to the item's tier.
_Avoid_: "stat" for a property (a **stat** is a mod line).

**Rate source**:
Where the rates that convert prices between ex, div and chaos come from: poe.ninja's
Currency exchange overview for the active league, refreshed every 15 minutes. When
poe.ninja has no rates for the active league and we hold no poe.ninja rates for it,
GGG's hourly Currency Exchange digest takes over: the last three completed hours,
each orb valued through its Divine Orb market, falling back to its Exalted Orb market
when the orb has no divine trades (`trade/exchange.rs`). The status line marks it
`GGG`. Until either source answers, built-in seed rates convert prices and the status
line shows no rates.
_Avoid_: "exchange" for the trade2 gear search (see **Bulk vs gear**).

**Stack value**:
What the copied stack of a bulk item is worth: the unit price times the count from the
copy's `Stack Size` line, or 1 when the line is absent (`StackValue`, attached to
poe.ninja bulk results only).
_Avoid_: "bulk value" (**Bulk** is the pricing path, not an amount).

**Single-instance IPC** (target):
App-owned forwarding for the warm gpui process: a Unix-domain socket at
`$XDG_RUNTIME_DIR/poe2-overlay.sock`; a short-lived `poe2-overlay --price-check`
(or other flag) forwarder sends its arguments and exits (ADR-0002). The legacy build
still uses `tauri-plugin-single-instance`.
