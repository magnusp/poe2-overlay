---
status: accepted
---

# 0001 — Build a Wayland-native PoE2 trade overlay as a clean Rust/gpui layer-shell app (ExileWatch as reference, not a fork)

**Implemented by:** `feat/gpui-shell` stages 1–5

We build our own Path of Exile 2 trade overlay for Wayland desktops as a single Rust
binary using **gpui 0.3.0** with its Wayland backend. The overlay is a gpui
`WindowKind::LayerShell` surface on the OVERLAY layer; item copy uses an XDG Desktop
Portal global shortcut (or a desktop launcher) plus a `uinput`-synthesized Ctrl+C and a
clipboard read; pricing hits the GGG trade2 API + poe.ninja. We treat ExileWatch,
PathofTrading, and Waystone as references and reimplement — we do not fork any of them.

## Context

On native Wayland compositors the popular X11-oriented overlays (Exiled-Exchange-2,
awakened-poe-trade, Sidekick) fail: their `electron-overlay-window` mechanism is
X11-only and cannot draw over a fullscreen Proton game, lands on the wrong monitor,
or steals input (see `docs/research/RESEARCH.md`). The compositor-agnostic mechanism
that works is a `wlr-layer-shell` OVERLAY-layer surface, demonstrated in Rust by
ExileWatch and other layer-shell overlay clients. PathofTrading's per-keypress Python process also makes pricing
feel slow (no warm HTTP/DNS between checks; ~200ms fixed overhead is dwarfed by
the GGG round-trip). The strongest Rust reference, **ExileWatch, ships no license
(all rights reserved)** — so forking its tree is not permitted; only its
techniques (uncopyrightable) may inform our own code.

The overlay was originally built as Rust + Tauri 2 + Vue/WebKitGTK with
gtk-layer-shell promoting the Tauri GTK window. That stack is replaced by gpui:
gpui 0.3.0 exposes `WindowKind::LayerShell(LayerShellOptions)` (namespace, layer,
anchors, margins, exclusive zone/edge, keyboard interactivity), transparent
windows, `Window::set_input_region`, output selection, and native Rust UI, so the
webview, JS bridge, GTK/WebKitGTK dependencies and their rendering quirks are no
longer needed. `magnusp/wl-poe2` is the reference for this style of gpui overlay.

## Decision

- **Clean build, not a fork of the references.** This repository is a fork of
  `andre-lund/poe2-overlay` under GPL-3.0-or-later (see `NOTICE`); ExileWatch /
  PathofTrading (GPLv3) / Waystone (AGPL) are read as references only.
- **Stack:** one Rust binary using **gpui 0.3.0** (with its Wayland backend) for
  the window host and UI, drawn natively in Rust. No Tauri, Vue/Vite, Node/npm,
  WebKitGTK, GTK 3 or gtk-layer-shell.
- **Overlay mechanism:** a gpui `WindowKind::LayerShell` surface on
  `Layer::Overlay` (the compositor composites it above fullscreen), transparent, fixed-size
  and centered on the selected output (never full-output), with click-through
  outside interactive areas via `Window::set_input_region` and on-demand keyboard
  interactivity (ADR-0007).
- **Input:** an XDG Desktop Portal GlobalShortcuts binding (or a desktop launcher)
  triggers `poe2-overlay --price-check` (ADR-0002); the warm instance receives it over
  app-owned single-instance IPC, in-game copy is synthesized via a `uinput` virtual
  device, and the clipboard is read/written through the Wayland clipboard
  (`wl-paste`/`wl-copy`). XWayland is not supported; the game runs as a Wayland client.
- **Pricing:** bulk/stackables via poe.ninja (zero GGG quota); gear/waystones via
  the GGG trade2 search+fetch API, honoring `X-Rate-Limit` headers; results are
  delivered to gpui views in-process (ADR-0004).
- **Persistent app** (not process-per-keypress) so the HTTP client + DNS stay warm
  between checks — the latency win over PathofTrading.
- **Build:** Cargo only. No `GDK_BACKEND` or `WEBKIT_DISABLE_DMABUF_RENDERER`
  environment setup is required.

## Consequences

- The project remains GPL-3.0-or-later, preserving the fork's and PathofTrading's
  GPL lineage (see `NOTICE`).
- More upfront work than a `git clone` fork, but the target scope (price-check +
  map/atlas + regex) diverges enough that most code would be ours regardless.
- Build depends on gpui's Wayland/graphics dependencies instead of
  `webkit2gtk-4.1`, `gtk3` and `gtk-layer-shell`; input still needs `/dev/uinput`
  access (session ACL, no `input` group).
- The Vue UI and CSS theme are rebuilt as gpui views from `DESIGN.md`; the Rust
  pricing, danger, craft and inventory code is reused.
- Layer-shell over *exclusive* fullscreen depends on the compositor's layer-shell
  policy; borderless / windowed-fullscreen is the safe fallback (manual gate).
- Compositor-agnostic desktop integration uses the XDG Desktop Portal
  GlobalShortcuts interface; a portal backend that lacks it falls back to desktop
  entries with a logged error.
- Map/atlas danger-checker and regex helpers are in scope but sequenced after the
  price-check MVP.
