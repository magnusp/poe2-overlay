---
status: accepted
---

# 0009 — The player's crafting inventory comes from one screen read per key press, never from automation

**Implemented by:** _pending_
**Hard to reverse:** H5 — it sets what the app may read from the screen and when, under GGG's tool policy; H1 — the inventory is saved player data.
**Builds on:** [ADR-0002](0002-global-shortcut-single-instance-ipc.md) (hotkeys), [ADR-0008](0008-item-engine-crate-wish-list-target.md) (what the inventory serves)

The overlay learns what crafting items the player owns by reading the open stash tab from one
screenshot, taken only when the player presses a dedicated "read tab" key. It never polls the
screen, never moves the pointer and never sends input because of what it read.

## Status

Accepted 2026-12-10 after the inventory-read grilling session confirmed by the operator.
Research: [docs/research/crafting-helper/inventory-side.md](../research/crafting-helper/inventory-side.md).

## Context

- GGG has no PoE2 stash API: the developer reference marks Account Stashes "(PoE1 only)", the
  PoE2 character `inventory` field is PoE1 only, and new OAuth applications are not accepted.
- GGG's policy since 2026-11-12: "You may only read this information as long as the user is
  aware of what you are doing with that data. Reading from the screen or clipboard may only be
  performed once per manual key press." Macros must be invoked manually and perform one action.
- The specialised stash tabs have one fixed slot per item type; an empty slot shows a dimmed
  icon and a filled one a dark-blue background. Counts are small outlined digits over the icon,
  shortened for large stacks ("39.2K").
- The XDG Desktop Portal Screenshot interface (`org.freedesktop.portal.Screenshot`) is
  compositor-agnostic. Version 3 can request the active-window target where the backend
  supports it; version 2 captures the screen and returns a temporary PNG URI, which the
  app reads and deletes immediately. The first capture may prompt for permission.
- Rejected: auto-hovering each slot and copying it (N inputs and N clipboard reads per press),
  detecting the stash by polling, and memory reading (a ban).

## Decision

- **One capture per press of a dedicated key.** "Read tab" has its own shortcut, separate from
  price check. The frame is decoded in memory and the portal's temporary image file is
  deleted immediately; the app never polls or keeps a screenshot.
- **No screen-triggered behaviour.** Nothing the app reads from the screen causes input to the
  game or a further read.
- **Every read is shown.** The overlay lists what it read, with uncertain counts marked.
- **Owned-or-not is the guarantee; counts are best effort.** A count is stored when read
  confidently, otherwise the item is stored as owned with no count.
- **A read is all-or-nothing per tab.** An unrecognised tab stores nothing; a recognised tab
  with too many unreadable slots is rejected and the previous data kept.
- **Corrections are explicit.** A price check on a currency stack changes the inventory only
  when the player presses "set as owned count"; hand edits are allowed.
- **Saved shape:** one file per league in the overlay's data folder; per tab a read timestamp;
  per item an owned flag, an optional count and how it was set (read, copied, edited).
- **Capture sits behind an interface.** `TabCapture` wraps the XDG Desktop Portal Screenshot
  call. Startup feature-detects the portal version and `AvailableTargets`: v3 with an
  active-window target requests that target, otherwise (or if that request fails) it falls
  back once to the v2-compatible screen capture. Tests use a fake, and other systems can
  supply their own adapter.

## Consequences

- The inventory is always a snapshot with an age; the app does not track spending.
- General slots and the bag are not read; filled general slots are reported as skipped.
- Slot maps and digit templates are tied to the game's layout and are re-checked after patches;
  reference screenshots live in the repo as test fixtures.
- If GGG ships a PoE2 stash API, it would replace the screen read as the source and supersede
  this ADR; the saved shape and the craft tool would stay.
- A further tightening of GGG's policy on screen reading would remove the "read tab" key and
  leave copy and hand edits.
