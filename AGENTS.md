# AGENTS.md

Rules for every agent and contributor working on material-gpui, a Material Design component library for GPUI

## Eight Honors and Eight Shames

1. Shame on guessing APIs, honor in reading the docs carefully
2. Shame on vague execution, honor in seeking confirmation
3. Shame on imagining business logic, honor in human confirmation
4. Shame on inventing interfaces, honor in reusing what exists
5. Shame on skipping verification, honor in proactive testing
6. Shame on breaking the architecture, honor in following conventions
7. Shame on pretending to understand, honor in honest ignorance
8. Shame on blind edits, honor in careful refactoring

## Working Rules

1. Think from first principles: confirm the real goal, constraints and success criteria before acting, do not copy convention by habit
2. Answer simple questions directly, use the answer-me-with-html skill for complex explanations
3. Record every pitfall in `HANDOFF.md` and read it before starting any new task
4. For release, deployment or production work, treat performance cost as part of the design and the acceptance criteria
5. UI: avoid unnecessary secondary labels and descriptions, let the layout do the explaining

## Project Goal

- The most complete Material Design component library for GPUI
- Styles: `DesignStyle::Md3` (M3 baseline) and `DesignStyle::M3e` (M3 Expressive) ship first, `Md1` and `Md2` are reserved and must stay addable without touching component APIs
- Dynamic color from a seed color or the system accent color (KDE, XDG portal, Windows, macOS), live refresh on change
- Builds on Linux, Windows and macOS, with a gallery demo app whose scenes use every component family

## Layout (feature-driven)

```
crates/material-gpui/src/
  core/        theme global, design style, color scheme, typography, shape, elevation, motion, spacing, generated tokens
  platform/    system accent color sources and watchers
  shared/      cross-component primitives: interaction state, state layer, ripple, focus ring, overlay, icon, text
  features/    one directory per component family (button, fab, chip, ...), public API in its mod.rs, sizes, colors and shapes in its style.rs
crates/gallery/src/
  app/         window, navigation, theme controls
  features/    one demo scene per page (mail, photos, music, settings, trips, theme, components)
xtask/src/     token generation, spec audit, font subsetting
```

Dependency direction is `core` <- `platform` / `shared` <- `features`, never the reverse

- `core`, `platform` and `shared` must not import anything from `features`
- A feature may use another feature only through items re-exported from that feature's `mod.rs`, never its private modules
- `tests/architecture.rs` enforces these rules, keep it passing

## Conventions

- GPUI is pinned to an exact `gpui` version (`=0.3.0` from `zed-industries/gpui`), upgrade it in a dedicated commit
- Do not depend on gpui-component, gpui-kit or gpui-m3, every primitive is our own
- Add dependencies with `cargo add` so the latest stable version is used, do not hand-write versions
- Clickable surfaces go through `shared::interaction::interactive`, which owns hover, press, ripple, focus ring, press morph and animated elevation; nested clickable parts call `cx.stop_propagation()`
- Looping animations read `shared::clock::elapsed` (executor time), never `Instant::now()`
- Stateless components are `RenderOnce` builders, stateful components are entities; builders follow `Button::filled(id, label).icon(..).size(..).on_click(..)`
- Components read colors, sizes and shapes only from theme tokens, never literals; style-specific values live in the feature's `style.rs`, branched on `DesignStyle`
- Files under `core/tokens/generated` are produced by `cargo xtask tokens gen`, never edit them by hand
- Upstream sources are never committed: `xtask/tokens.lock` and `xtask/fonts.lock` pin them by commit and sha256, and xtask downloads them into `target/`
- Springs come from `core::motion::spring` and settle at a `core::motion::settle` threshold; hand-stepped springs advance through `shared::spring::frame`, which honours `App::reduce_motion`
- Surfaces that come and go (dialogs, sheets, menus, tooltips, snackbars) take their enter and exit progress from `shared::presence::presence` or `shared::presence::style_presence` (backed by `shared::tween::DualTrack` for `Md3` timed curves and `M3e` springs)
- Fonts under `assets/fonts` are produced by `cargo xtask fonts build` from the sources pinned in `xtask/fonts.lock`, never replace them by hand
- Gallery images under `crates/gallery/assets/art` are produced by `cargo xtask art build` from CC0 or public domain sources pinned in `xtask/art.lock`, each with a `credit` line; add images only through the lock
- Icons are Material Symbols names drawn through `shared::icon::Icon`, never literal glyph characters
- Before implementing or changing a component, read its official overview and specs through the MD3-Docs MCP or `https://m3.material.io/search_api?q=...`, cite the spec page in the module docs
- Register each component in `features::CATALOG` with its spec slug, styles and variants, `cargo xtask spec-audit` diffs it against m3.material.io
- Commits follow Conventional Commits 1.0.0 in English: `<type>(<scope>)!: <description>`, scope and `!` optional
  - Types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert
  - Scope is the area touched, for example `button`, `theme`, `gallery`, `xtask`
  - Description is imperative and lowercase with no trailing period, body explains why, footers use `BREAKING CHANGE: ...` and `Refs: ...`
  - One logical change per commit; commits are GPG signed, never bypass signing
- Markdown docs use no full stops and no emoji

## Verification

```bash
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p material-gpui --target x86_64-pc-windows-msvc
cargo run -p gallery
cargo run -p gallery --example snapshot -- <page> out.png [--press X,Y] [--click X,Y] [--focus-tab N] [--style m3] [--dark]
cargo xtask spec-audit
cargo xtask tokens check
cargo xtask fonts check
cargo xtask art check
cargo run --release -p gallery --example bench -- [--style m3] [--reduce-motion] [page]...
```

Check UI changes visually with the snapshot example rather than real input, it renders offscreen and is deterministic

Check performance changes with the bench example: frame time of a forced full rebuild per page, and the share of idle frames a page requests by itself, which must stay 0% except on pages with looping indicators
