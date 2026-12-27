# PoE2 Overlay — agent notes

Read this file first. Then, if `AGENTS.local.md` exists at the repository root, read
it and apply it as a per-user append/overlay for this checkout. `AGENTS.local.md` is
gitignored and must not be committed; project-wide rules in this file take precedence
where they conflict.

Architecture decisions live in `docs/adr/`; design principles, tokens and visual
rules in `DESIGN.md`; the glossary in `CONTEXT.md`.

## Plans and work tracking

GitHub Discussions are the plan of record. GitHub Issues are the executable units
of work.

- **Plan:** keep each plan in a GitHub Discussion, never in repo files (`docs/plans/`
  is not a plan store).
- **Execute:** open one Issue per verifiable task or slice. Link the parent
  Discussion at the top of the Issue body.
- **Link both ways:** maintain a linked Issue index in the Discussion, and update its
  status as each Issue opens, blocks, closes, or is replaced. An Issue without its
  Discussion link, or a Discussion without its Issue index, is incomplete.
- **CLI:** run GitHub operations through mise: `mise exec -- gh ...`.

## Product constraints

- **Setting:** a PoE2 player mid-map on a Linux Wayland desktop, game fullscreen in
  a dark room lit by the game. The overlay appears briefly over bright, chaotic
  gameplay, answers one question (price check, waystone verdict, price sheet), then
  disappears.
- **Success:** the answer is readable in under two seconds without leaving the game.
- **Tone:** in-world, quiet and trustworthy; it reads as part of PoE2's own UI, not
  a desktop app.
- **Anti-references:** slick SaaS overlays (blue accents, Inter, glassy rounded
  cards), Overwolf-style ad chrome, and translucent panels that wash out over the
  scene.
- **Never fight the game:** no idle keyboard capture, no full-output input traps, no
  decoration that costs frame time.
- **Accessibility:** body text at least 4.5:1 on the panel (only the brief busy dim
  on prices about to be replaced), danger severity never colour-only, reduced motion
  honoured.
