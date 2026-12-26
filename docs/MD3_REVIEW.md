# MD3 verification record

2026-12-26

## Changes

- Upgraded to official `gpui 0.3.0` (`zed-industries/gpui`) and refreshed Material 3 tokens to v41.1.19+ (`androidx@3dba9d2e51fe`, all 121 Compose token modules consumed)
- Implemented `core::spacing` (`tokens::measurement`), `TopAppBar::search` (M3 Expressive search app bar), and `Chip::avatar` for input chips
- Added dual-track motion (`shared::tween::DualTrack` and `shared::presence::style_presence`) so `Md3` follows Flutter 3.50.3 timed curves while `M3e` runs physics springs, fixed exit-curve inversion in `style_presence`, and kept docked `Search` visible under reduced motion
- Added five extended MD2 and Flutter widgets outside the M3 web catalog: `Autocomplete`, `MaterialBanner`, `DataTable`, `RefreshIndicator` and `Stepper`, plus `MenuBar`, cascading submenus, expandable/reorderable/swipe-to-reveal lists and floating-pill navigation toolbars
- Improved `MaterialBanner` surface separation (`SurfaceContainerHigh` with top and bottom dividers) and responsive wide-desktop inline action layout
- Expanded the gallery to seven scenes by adding the categorized `Components` sandbox, wired `Mail` pull-to-refresh to the list `ScrollHandle`, added presence animation for the `Settings` standard side sheet, and gated M3 Expressive-only demos cleanly in `Md3`
- Hardened component interactions: `capture_any_mouse_down` calls `window.refresh()` on drag/swipe start, `ColorSpec::Spec2026` is covered by WCAG contrast tests, and `CATALOG` variants match all implemented variants

## Verification

- Workspace tests, architecture checks, rustfmt and clippy with warnings denied
- Library cross-checks for Windows MSVC and macOS ARM64, plus a build without default features
- Catalog audit reports 37 upstream component families and 37 registered implementations, alongside 5 documented MD2 and Flutter extension modules
- Token, embedded font and gallery artwork checks
- Seven scenes (Mail, Photos, Music, Settings, Trips, Theme and Components) checked across both styles and both brightness modes
- Desktop feedback regressions exercise 27 targets in both styles, including held feedback visibility, repeated pointer jitter, one release action, nested targets and outside cancellation
- Contrast assertions cover all scheme configurations including `ColorSpec::Spec2026` and 14 foreground/background pairs per configuration
- Performance bench checks full rebuilds and requested idle frames, static scenes remain at zero recurring idle animation and reduced motion stops looping indicators

These timings cover CPU layout and painting into the scene rather than GPU presentation, and vary with machine load

## Limits

Catalog coverage is not a certification of every component state against every specification diagram

Windows and macOS were compile-checked here, their native rendering still needs testing on those systems

Icon rotation uses embedded Material Symbol outlines, without `embed-icons` GPUI's installed-font fallback remains unrotated

The rounded feedback clip limits state layers and ripples, it is not a general text or image mask

## Official sources

- [App bars overview](https://m3.material.io/components/app-bars/overview) and [specs](https://m3.material.io/components/app-bars/specs)
- [Split button overview](https://m3.material.io/components/split-button/overview), [specs](https://m3.material.io/components/split-button/specs) and [motion guidelines](https://m3.material.io/components/split-button/guidelines)
- [Color roles and pairing](https://m3.material.io/styles/color/roles) and [spacing tokens](https://m3.material.io/styles/spacing/tokens)
- [Applying interaction states](https://m3.material.io/foundations/interaction/states/applying-states)
- [Flutter desktop InkRipple implementation](https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/ink_ripple.dart)
- [Flutter switch implementation](https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/switch.dart), [slider implementation](https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/slider.dart) and [banner implementation](https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/banner.dart)
- [Switch specs](https://m3.material.io/components/switch/specs), [slider specs](https://m3.material.io/components/sliders/specs), [chip specs](https://m3.material.io/components/chips/specs) and [text field specs](https://m3.material.io/components/text-fields/specs)
- [Date picker specs](https://m3.material.io/components/date-pickers/specs), [time picker specs](https://m3.material.io/components/time-pickers/specs) and [bottom sheet specs](https://m3.material.io/components/bottom-sheets/specs)
- [Search overview](https://m3.material.io/components/search/overview) and [specs](https://m3.material.io/components/search/specs)
- [Tooltip overview](https://m3.material.io/components/tooltips/overview) and [specs](https://m3.material.io/components/tooltips/specs)
