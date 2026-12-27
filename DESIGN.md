# Design

The overlay borrows PoE2's item-tooltip vocabulary so it reads as part of the game,
not a desktop app. This document defines toolkit-agnostic design tokens and the
component shapes; the gpui implementation maps these tokens to its own theme types.
No token depends on CSS, a webview, or a particular UI framework; the gpui shell
maps every token in `crates/overlay/src/ui/theme.rs`.

## Design principles

- **The answer first.** A price, danger level or rate is readable in the first
  second; filters and listings come after it.
- **Native to the game.** Tooltip vocabulary only: black ground, bronze and gold
  edges, the game's serif, rarity colours, mod blue.
- **Readable over chaos.** A solid panel; nothing depends on the scene behind it.
- **Standard controls.** Checkboxes, tabs, selects and buttons; the game lends the
  type, palette and density, never the controls.
- **Nothing hidden.** A listing left out of the verdict is named; a danger level is
  always a word.
- **A changed price stays marked.** After "Search again" the old range stays beside
  the new one, struck through, until the next check.

## Layout

The **Rail**: one 528×640 framed panel. A 58px tool
rail on the left switches between five tools (Price, Craft, Sheet, Waystone, Regex) and
holds Hide at the bottom. The active tool shows a header plate and a body that scrolls; a
status line at the bottom carries the league picker and the div and chaos rates on
every tool. A price check opens Price, a waystone opens Waystone, `Ctrl+Alt+E` opens
Craft, `Ctrl+Alt+F` opens Sheet; each tool keeps its last content while another is shown.

**Craft** lays the Waystone pattern over the wish list: the plate carries the
level (Craft, Maybe, Skip) at the verdict's size, the slot and profile, and on Skip the
price line; the body lists the reasons with a level tag each, then the slot's wish list
(two lines a mod: label, Must/Nice toggle, minimum tier and remove; then the tier on the
item, the best it reaches and the worn tier), the add-a-mod search, the worn pieces, the
moves by group, and the profile and mod data controls last. The read-tab key (`Ctrl+Alt+R`)
also opens Craft, its capture's outcome as a note at the top of the body.

## Theme

Dark, warm, near-black with bronze/gold chrome. The panel sits over a bright game
scene, so backgrounds are solid (a translucent panel washed out — ADR-0007) and
text contrast is kept ≥ 4.5:1.

## Design tokens

Token names are semantic and framework-neutral. Values below are the reference dark
theme; components consume tokens rather than raw values. Dimensions are logical pixels.

### Color — surfaces and chrome

| Token | Value | Role |
|---|---|---|
| `surface.panel` | `#0c0a07` | panel body, under a faint noise texture |
| `surface.inset` | `#120e08` | inset strips (the Currency sheet's rates) |
| `surface.raised` | `#1b150b` | inputs, selects, checkboxes, kbd chips |
| `surface.chrome` | `#0a0805` | rail and status line, a step darker than the body |
| `border.base` | `#5d4f2e` | primary bronze border, rail selection |
| `border.subtle` | `#3d331e` | quiet borders (inputs, chips, rail and status edges) |
| `border.strong` | `#9a8350` | hover/focus border, corner brackets, ticked checkbox |
| `action.gradient.start` | `#3a2f1a` | button and selected-chip gradient start |
| `action.gradient.end` | `#241c0f` | button and selected-chip gradient end |

### Color — text

| Token | Value | Role |
|---|---|---|
| `text.body` | `#dcd2ba` | body text |
| `text.muted` | `#a39676` | secondary text, labels, unticked lines |
| `text.accent` | `#c8aa6d` | section titles, unit letters, regex text |
| `text.emphasis` | `#ecd9a4` | item name, prices, button text |
| `text.strong` | `#f6ebca` | the verdict, hovered button text |
| `text.mod` | `#a8a8f8` | mod lines (the game's magic-mod blue, lightened) |
| `text.error` | `#ff9a8a` | error text |

### Color — rarity and danger

Rarity on the header plate (tint + name colour); normal and currency keep the neutral
plate. Danger level tints a waystone's plate the same way.

| Token | Value | Role |
|---|---|---|
| `rarity.rare.plate` | `#3d3711` | rare header-plate tint |
| `rarity.rare.text` | `#ffff77` | rare item name |
| `rarity.unique.plate` | `#43240f` | unique header-plate tint |
| `rarity.unique.text` | `#e08040` | unique item name |
| `rarity.magic.plate` | `#1f2350` | magic header-plate tint |
| `rarity.magic.text` | `#9a9aff` | magic item name |
| `danger.safe` | `#8fe3a0` | safe severity, Craft level "Craft" |
| `danger.caution` | `#e8c98a` | caution severity, Craft level "Maybe" |
| `danger.dangerous` | `#ff9d5c` | dangerous severity, Craft level "Skip" |
| `danger.deadly` | `#ff7a7a` | deadly severity |

Severity is always written out; colour only repeats it.

### Typography

| Token | Value | Role |
|---|---|---|
| `font.body` | `Fontin, "Palatino Linotype", Palatino, Georgia, serif` | body text and numbers |
| `font.smallcaps` | `"Fontin SmallCaps", Fontin, "Palatino Linotype", Palatino, Georgia, serif` | labels, section titles, tabs, buttons, severity tags, unit letters |
| `font.mono` | `JetBrains Mono, monospace` | regex patterns only |
| `font.size.body` | `15px` | body text |
| `font.line-height.body` | `1.4` | body text |
| `font.size.item-name` | `20px` | item name on the header plate |
| `font.size.verdict` | `30px` | verdict and Craft level |
| `font.weight.regular` | `400` | regular text |
| `font.weight.bold` | `700` | names, verdict, prices, emphasis |

Use tabular lining numbers for body text. Fontin ships 400/700 only — never use 500/600.
Fontin is the game's own typeface and is **not redistributable**, so
`packaging/install.sh` fetches it from exljbris into `~/.local/share/fonts/fontin/`;
the font stacks degrade to system serifs without it.

### Shape, stroke, and layout

| Token | Value | Role |
|---|---|---|
| `layout.panel.width` | `528px` | Rail panel width |
| `layout.panel.height` | `640px` | Rail panel height |
| `layout.rail.width` | `58px` | left tool rail width |
| `shape.radius` | `0` | squared corners everywhere (PoE UI has no rounding; no pills) |
| `stroke.hairline` | `1px` | frame border, outer keyline, focus and selection borders |
| `decor.bracket.size` | `14px` | gilt corner brackets |
| `decor.bracket.inset` | `3px` | corner-bracket inset from the panel edge |

### Motion

| Token | Value | Role |
|---|---|---|
| `motion.pulse.period` | `1.2s` | loading-text opacity pulse |
| `motion.transition.fast` | `150ms` | border/color transitions on buttons |
| `motion.busy.opacity` | `0.45` | dimmed verdict, axis and listings during a requery |

## Components

- **Frame**: 1px `border.base` border, a 1px black outer keyline, a faint gilt inset,
  and 14px `border.strong` corner brackets inset 3px. Squared corners
  (`shape.radius = 0`).
- **Tool rail**: icon over a small-caps label; the active tool gets a bronze-framed
  gradient tile.
- **Header plate**: a full-width band carrying the centred item name (rare/unique:
  name over base type, split from the backend's `"Name (Base Type)"`), tinted by
  rarity or danger level, closed by a gilt rule with a diamond. The verdict sits in
  the plate, so the answer is the first thing read.
- **Price marks**: a number, a small coin (gold ex, silver div, olive c) and the unit
  players write. Results carry their `E`/`D`/`C` display letters; the view draws the
  coin and unit, and leaves other currencies as text.
- **Verdict**: the range of the cheapest listings that are not stale (`font.size.verdict`
  bold), the listing count, and a caution-coloured line naming what was left out as
  stale. After "Search again" the previous range stays beside it, struck through.
- **Price axis**: a chart of the fetched listings on a log scale, the verdict range
  bracketed and labelled with the plate's own text. Bright marks were listed within
  12 h, dim ones within 3 days; older marks are hollow and caution-ringed, so a stale
  listing reads by shape as well as colour.
- **Filter sentence**: the active filters folded into one line ("Matching 5 of 11
  lines: …", mods in `text.mod`), with Change/Done opening the item lines in place:
  squared custom checkboxes, a kind label on identity lines, one bound field per
  range line (min, or max for a reduced mod).
- **Listings**: two columns, five rows; stale listings in caution with "stale".
- **Buttons**: bronze-framed dark gradient (`action.gradient.start → end`), small-caps
  gold text; the quiet variant (Change, Copy) is border-only.
- **Status line**: league select, `1 div = … ex`, `1 chaos = … ex`; the rates' age
  shows only once it passes the 15-minute refresh (poe.ninja stopped answering).
- **Severity tags**: the level written in small caps in its colour, with a matching
  border, on a dark plate (the map-mod idiom).

## Motion

State-only: a `motion.pulse.period` opacity pulse on loading text,
`motion.transition.fast` border/color transitions on buttons, and the
`motion.busy.opacity` dim on the verdict, axis and listings while a requery runs.
The dim is the one place text drops under 4.5:1, on purpose: those prices are about to
be replaced. Both the pulse and the transitions are disabled when reduced motion is
requested. Nothing is decorative — redraw cost is a real constraint.
