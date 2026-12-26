# MD3 verification record

2026-11-13

## Changes

- Split buttons use dedicated menu icon sizes, a standard motion scheme for 180 degree rotation, selected state layers and animated hover and focus corners
- Shared interaction feedback honors reduced motion, clears cancelled and disabled presses, and stops requesting frames after a held ripple finishes growing
- Desktop ripples follow Flutter `InkRipple` on user request, with slow held expansion, acceleration on release and separate cancellation timing
- Shared presses belong to the innermost target, preventing nested cards and chip actions from starting two gestures
- Switch feedback covers the whole track and follows the thumb, while sliders show animated hover, focus and held overlays
- Text field trailing actions, chip deletion, calendar month switching and time selector buttons share the same feedback path
- Slider and time dial input respects occluding surfaces, and unrelated mouse-button releases no longer end left-button drags
- Search result hover layers and held ripples intersect the actual rounded ancestor bounds, including scrolled results
- Theme exposes semantic color roles and six HCT tonal palettes in separate tabs, with responsive grids, hexadecimal inspection and readable sample labels
- Color schemes retain the palettes from the same dynamic scheme used to resolve roles and compute only the requested brightness
- Tooltip geometry and presence are created while showing or exiting, tonal samples are cached by color configuration
- KDE accent parsing rejects malformed channels rather than shifting them
- Token checks format through stdin, propagate formatter failures and leave no temporary candidate file
- Removed 91 old incremental build caches, about 3.5 GiB, and the obsolete token-check temporary file

## Verification

- Workspace tests, architecture checks, rustfmt and clippy with warnings denied
- Library cross-checks for Windows MSVC and macOS ARM64, plus a build without default features
- Catalog audit reports 36 upstream component families and 36 registered implementations
- Token, embedded font and gallery artwork checks
- Six scenes across both styles and both brightness modes, plus narrow and wide Theme layouts
- Search first and last row hover, expanding and held ripples, baseline search and scrolled results
- Desktop feedback regressions exercise 27 targets in both styles, including held feedback visibility, repeated pointer jitter, one release action, nested targets and outside cancellation
- Dedicated regressions cover slider occlusion, unrelated mouse-button release, dragging outside, disable and re-enable, plus text field trailing feedback and focus ownership
- Native Linux gallery startup checked for 8 seconds and ended by timeout without a startup error
- Contrast assertions cover 432 scheme configurations and 14 foreground/background pairs per configuration
- Performance bench checks full rebuilds and requested idle frames, static scenes remain at zero recurring idle animation and reduced motion stops looping indicators

Theme adds approximately 0.6 ms of full-rebuild CPU work for its additional controls and inspection in an alternating local comparison, about 1.9 ms versus 1.3 ms before the changes

These timings cover CPU layout and painting into the scene rather than GPU presentation, and vary with machine load

## Limits

Catalog coverage is not a certification of every component state against every specification diagram

Windows and macOS were compile-checked here, their native rendering still needs testing on those systems

Icon rotation uses embedded Material Symbol outlines, without `embed-icons` GPUI's installed-font fallback remains unrotated

The rounded feedback clip limits state layers and ripples, it is not a general text or image mask

## Official sources

- [Split button overview](https://m3.material.io/components/split-button/overview), [specs](https://m3.material.io/components/split-button/specs) and [motion guidelines](https://m3.material.io/components/split-button/guidelines)
- [Color roles and pairing](https://m3.material.io/styles/color/roles)
- [Applying interaction states](https://m3.material.io/foundations/interaction/states/applying-states)
- [Flutter desktop InkRipple implementation](https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/ink_ripple.dart)
- [Flutter switch implementation](https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/switch.dart), [slider implementation](https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/material/slider.dart) and [slider overlay](https://api.flutter.dev/flutter/material/RoundSliderOverlayShape-class.html)
- [Switch specs](https://m3.material.io/components/switch/specs), [slider specs](https://m3.material.io/components/sliders/specs), [chip specs](https://m3.material.io/components/chips/specs) and [text field specs](https://m3.material.io/components/text-fields/specs)
- [Date picker specs](https://m3.material.io/components/date-pickers/specs), [time picker specs](https://m3.material.io/components/time-pickers/specs) and [bottom sheet specs](https://m3.material.io/components/bottom-sheets/specs)
- [Search overview](https://m3.material.io/components/search/overview) and [specs](https://m3.material.io/components/search/specs)
- [Tooltip overview](https://m3.material.io/components/tooltips/overview) and [specs](https://m3.material.io/components/tooltips/specs)
