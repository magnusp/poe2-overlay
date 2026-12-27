# PoE2 Overlay

A Wayland-native Path of Exile 2 trade overlay built as a single Rust gpui 0.3.0
(Wayland backend) binary. It draws over a fullscreen Proton game as a
`wlr-layer-shell` surface and prices the hovered item against the GGG trade2 API
and poe.ninja.

<!-- CONTEXT.md is the glossary. Behavioral rules covered by deterministic tests
     live in the test suites; this file keeps terms and rules verified by manual
     or non-deterministic gates. -->

## Language

**gpui**:
The native Rust UI toolkit and window host (gpui 0.3.0, Wayland backend). It
renders the Rail in-process as a `WindowKind::LayerShell` surface with native
views and state; there is no webview, JS bridge, Node, GTK or WebKit in the
build.

**Overlay**:
The layer-shell surface the app draws over the game: a bounded 528×640 centered
surface on the OVERLAY layer, never full-output, with pointer input restricted to
the panel by `set_input_region`. Manual gate: confirm on the live Wayland
compositor that it composites above a fullscreen game, passes clicks outside the
panel through, and takes no idle keyboard focus.
_Avoid_: "window", "HUD", "popup".

**Layer-shell**:
The `wlr-layer-shell` (`zwlr_layer_shell_v1`) protocol the Wayland backend
exposes through `LayerShellOptions` (layer, anchors, margins, exclusive zone/edge,
keyboard interactivity). Manual gate: real Wayland smoke over a fullscreen client.
_Avoid_: "always-on-top window", "X11 overlay", "override-redirect".

**Price check**:
The end-to-end flow: hotkey → synthesize copy into the game → read clipboard →
parse item → route → price or danger-check → render. Manual gate: copy/paste and
Wayland clipboard polling under Proton.

**Bulk vs gear**:
Two pricing paths: **Bulk** = stackables/currency priced via poe.ninja (zero GGG
quota); **Gear** = equipment priced via the GGG trade2 search+fetch API
(rate-limited). Waystones parse through the gear path but route to the danger-check
instead of being priced.
_Avoid_: "exchange" for gear; "search" for bulk.

**Proton game**:
PoE2 running under Steam Proton on Wayland. The overlay is a native Wayland client
composited on top of it. Both sides use the Wayland clipboard (`wl-paste`/`wl-copy`);
XWayland is not supported, and the app does not assume a specific compositor.

**Waystone**:
A PoE2 map item (item class `Waystones`); its affix mods determine the dangers of
the area it opens. It is never priced — a price-check runs the danger-check.
_Avoid_: "map" (reserve for the area/instance), "scarab", "sextant".

**Danger-check**:
The waystone analysis path: matches its mods against a build-agnostic ruleset and
delivers a `DangerReport` — a `DangerLevel` (Safe/Caution/Dangerous/Deadly), the
matched dangers, and a count of unflagged mod lines. Local, instant, zero GGG
quota. Manual gate: severity and flag presentation must remain readable over the
game; colour never carries severity alone.
_Avoid_: "price" for a waystone; "mod roll" for the danger flags.

**Rail**:
The overlay's layout: one 528×640 panel with a 58px tool rail on the left (Price,
Craft, Sheet, Waystone, Regex), the active tool's header plate and body, and the
status line at the bottom. Each tool keeps its last content while another is
shown. Manual gate: visual contrast and layout parity over a bright game scene.
_Avoid_: "tabs" for the tools; "window" for the panel (see **Overlay**).

**Price verdict**:
The one price range a gear price check leads with; distinct from the **danger
verdict** of a danger-check. After "Search again" the previous range stays beside
the new one, struck through, until the next check.
_Avoid_: "verdict" alone where the two could be confused; "estimate", "value".

**Stale listing**:
A listing left out of the price verdict as bait/old; always named under the
verdict rather than silently dropped. (Not the same as a listing's age, which the
price axis shows.)

**Price axis**:
The chart under the price verdict: priced listings on a log scale with the verdict
range bracketed; the mark's fill/outline shows listed age (bright within 12 h, dim
within 3 days, hollow older). Manual gate: visual distinction of the three age
marks.

**Market / status line**:
`Market` is the league, the league list, the div and chaos rates for that league,
their age, and their source (`poe.ninja` or GGG's exchange digest); the status
line at the foot of every tool shows the league picker, the rates once a rate
source has answered, and marks GGG-sourced rates `GGG`. Seed rates convert prices
but are never shown as market rates. Manual gate: legibility of the footer.

**Property filter**:
A trade2 search filter built from the item's property block rather than its mod
lines: total, physical and elemental DPS, armour, evasion, energy shield, block,
spirit, the waystone tier, and the Corrupted / Mirrored / Sanctified /
Unidentified state.
_Avoid_: "stat" for a property (a **stat** is a mod line).

**Rate source**:
Where the rates that convert prices between ex, div and chaos come from:
poe.ninja's Currency exchange overview for the active league, refreshed every 15
minutes, falling back to GGG's hourly Currency Exchange digest when poe.ninja has
no rates for the league.
_Avoid_: "exchange" for the trade2 gear search (see **Bulk vs gear**).

**Stack value**:
What the copied stack of a bulk item is worth, attached to poe.ninja bulk results
only.
_Avoid_: "bulk value" (**Bulk** is the pricing path, not an amount).

**Single-instance IPC**:
App-owned forwarding for the warm process: a Unix-domain socket at
`$XDG_RUNTIME_DIR/poe2-overlay.sock`; a short-lived `poe2-overlay --price-check`
(or other flag) forwarder sends the flag and exits.

## Manual / non-deterministic gates

These remain manual checks rather than deterministic tests:

- Layer-shell over exclusive/borderless fullscreen and fullscreen survival under
  Proton.
- Focus behavior under fullscreen Proton: on-demand focus, keyboard return on
  game click, no idle focus stealing.
- Click-through outside the panel over the game.
- Wayland clipboard read/write (`wl-paste`/`wl-copy`) and paste under Proton on
  Wayland.
- Fontin availability and fallback to system serifs.
- Visual contrast (body text at least 4.5:1 on the panel; busy dim 45% excepted)
  and reduced-motion behavior in the live compositor.
- In-game smoke of every hotkey and all five tools on the live compositor/Proton,
  including portal permission prompts for GlobalShortcuts and Screenshot.
