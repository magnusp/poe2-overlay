# PoE2 Overlay — agent notes

Architecture decisions live in `docs/adr/`; design principles, tokens and visual
rules in `DESIGN.md`; the glossary in `CONTEXT.md`. Work plans are local scratch and
are not version controlled (`docs/plans/` is ignored).

## Product constraints

- **User and setting:** one user — a PoE2 player on KDE Plasma Wayland, mid-map with
  the game fullscreen, in a dark room lit by the game. The overlay appears for a few
  seconds at a time (price-check, waystone verdict, price sheet), then disappears,
  over bright chaotic gameplay.
- **Success:** the answer is readable in under two seconds without leaving the game.
- **Personality:** in-world, quiet, trustworthy — it reads as part of PoE2's own UI,
  not a desktop app.
- **Anti-references:** slick SaaS overlays (blue accents, Inter, glassy rounded
  cards), Overwolf-style ad chrome, and translucent panels that wash out over the
  game scene.
- **Never fight the game:** no idle keyboard stealing, no full-output input traps, no
  decoration that costs frame time.
- **Accessibility:** body text ≥ 4.5:1 against the panel (the one exception is the
  brief busy dim on prices about to be replaced), danger severity never colour-only,
  reduced motion honoured.
