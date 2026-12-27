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
  is not a plan store). Include `Status:` and `Branch:` lines and an explicit
  `## Issue index` section listing linked Issues as `#N`; keep the section present
  even when the index is empty.
- **Execute:** open one Issue per verifiable task or slice. Link the parent
  Discussion at the top of the Issue body, within the first 10 non-empty lines,
  using its URL or `Discussion #N`.
- **Link both ways:** maintain a linked Issue index in the Discussion, and update its
  status as each Issue opens, blocks, closes, or is replaced. An Issue without its
  Discussion link, or a Discussion without its Issue index, is incomplete.
- **Comments:** treat plan Discussion comments as review threads. For each
  comment, make the plan change or open an Issue, reply to the comment with the
  resolution (commit, Issue link, or reason), then minimize the comment as
  `RESOLVED` (or `OUTDATED` when superseded). Minimized top-level comments are
  closed; non-minimized top-level comments are open feedback. Do not delete
  comments.
- **Track:** LLMs and coding agents consume `.github/scripts/track-plans.py` through
  `mise run plans` for the JSON report and `mise run plans-check` for the same JSON
  with exit `1` when findings exist. The report is sorted, timestamp-free JSON with
  top-level `summary`, `plans`, `schema_version`, `repository`, and `ok`; each plan
  carries `plan_state`, `issues`, `comments`, `findings`, and `url`, and each finding
  carries `severity`, `code`, and `message`. Each comment carries its `author`,
  `body`, `url`, `status` (`open` or `closed`), `is_minimized`,
  `minimized_reason`, and `replies`. Exit `0` means success, `1` means
  `plans-check` found inconsistencies or open comments, and `2` means invalid
  arguments or a GitHub/CLI failure. Run `plans-check` before starting work and
  after changing a plan or Issue link. Fix findings by correcting the Discussion
  index or Issue backlink, or by replying to an open comment and minimizing it.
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
- **Build:** Cargo only; the app is one Rust gpui binary with no Node/npm,
  WebKit, GTK or legacy shell in the workspace.
- **Accessibility:** body text at least 4.5:1 on the panel (only the brief busy dim
  on prices about to be replaced), danger severity never colour-only, reduced motion
  honoured.
