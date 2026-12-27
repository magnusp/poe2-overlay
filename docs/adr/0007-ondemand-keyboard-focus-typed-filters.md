---
status: accepted
---

# 0007 — On-demand keyboard focus so typed filters work, keeping the dismissal-safety posture

**Implemented by:** `feat/gpui-shell` stages 1–5

The overlay surface uses gpui's Wayland layer-shell **`KeyboardInteractivity::OnDemand`**: it
takes keyboard focus only after a click on the panel, and the game keeps the keyboard at all
other times. The surface is a fixed-size centered rectangle (never full-output) with pointer
input restricted to its interactive areas, and a compositor-level `Ctrl+Alt+X` hide shortcut
remains as a focus-independent escape.

## Context

The overlay must **never** steal focus from the game, and it must **never** become a lockout.
An early full-output layer-shell surface that swallowed every pointer event and relied on its
own ✕/Esc affordances forced a hard restart; the layer-shell surface therefore stays a
**fixed-size, centered, sub-output rectangle** so clicks anywhere outside it reach the
game/desktop. A full-screen input trap is structurally impossible: if sizing or rendering failed
the worst case is an invisible bounded surface, not a screen-covering one. The compositor-level
hide shortcut is the independent second backstop — it works regardless of surface focus,
rendering, or responsiveness.

An earlier version of this decision used keyboard interactivity `None` when the overlay was
pointer-only. Typed inputs (stat min/max bounds, price-sheet filter) then could never receive
keystrokes in-game. `Exclusive` remains rejected because it drops the game out of fullscreen,
and idle focus stealing is unacceptable for an overlay. Icon/checkbox interactions are
focus-independent pointer clicks; a close button stays available.

## Decision

- **`KeyboardInteractivity::OnDemand`** on the gpui layer-shell surface. Idle behavior is
  identical to `None` — the game keeps the keyboard while the overlay is up; focus moves to the
  panel only when the user deliberately clicks it (to type into min/max or the sheet filter),
  and returns to the game when they click back into it.
- **Sized, centered, bounded surface.** Create the gpui `WindowKind::LayerShell` surface with
  explicit window bounds sized to the panel (never anchored/stretched to all edges) and centered
  on the selected output via anchors/margins. Restrict pointer input to the panel/interactive
  rectangles with `Window::set_input_region` so transparent areas and everything outside the
  panel are click-through. The surface must never cover the whole output.
- **Compositor-level escape.** A compositor/portal global shortcut (`Ctrl+Alt+X`)
  launches `poe2-overlay --hide`; the app-owned single-instance IPC (ADR-0002) forwards it
  to the running instance, which hides the surface. Because the desktop/portal owns the
  chord, it reaches the app even if the surface were grabbing all input — dismissal never
  depends on rendering, responsiveness, or the surface holding focus.
- **Focused Esc.** `Esc` dismisses the overlay whenever the panel holds focus; the ✕ click and
  `Ctrl+Alt+X` remain the focus-independent paths.
- **No focus-grabbing mode.** `KeyboardInteractivity::None` is the one-line fallback if a
  fullscreen-Proton focus transition misbehaves; `Exclusive` remains rejected.

## Consequences

- The stat min/max fields (T5) and the sheet name filter (T9) are functional in-game: click the
  field, type, click back into the game.
- While the panel holds focus the game does not see the keyboard — the deliberate trade the user
  makes by clicking a text field; movement/casting resumes on clicking the game.
- **Verification gate (in-game):** confirm that clicking the overlay under a fullscreen Proton
  PoE2 does not knock the game out of fullscreen or trigger a minimize-on-focus-loss, and that
  focus returns cleanly on a game click. If it misbehaves, revert to `KeyboardInteractivity::None`
  and accept mouse-only filters.
- The overlay can no longer lock the user out of the desktop: the bounded surface and the
  compositor shortcut are each independently sufficient against a lockout.
- The price-check trigger (`Ctrl+Alt+D`, ADR-0002) may re-run while the overlay is visible;
  dismissal is a separate key, not a toggle on the trigger.
