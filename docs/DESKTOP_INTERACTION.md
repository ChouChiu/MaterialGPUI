# Desktop interaction and verification

2026-11-14

## Shared responsibilities

- `shared::interaction` owns focus and gestures, with ink timing and painting in its private `ripple` module
- `shared::text_input` owns text edits, history and IME, with platform bindings and rendering in separate modules
- `shared::progress` owns the accessible range for progress and loading indicators
- Carousel layout computes visible slots, its scroll module owns wheel input and keyboard focus handoff, and the component assembles the view
- Calendar date arithmetic lives separately from its controls, public imports stay available through the original modules

## Keyboard and accessibility behavior

| Control | Keyboard and focus | Accessible information |
| --- | --- | --- |
| Actionable carousel | Left and Right navigate items, Home and End reach the ends, Enter and Space activate | Item name and position in the set |
| Calendar | One Tab stop for days or years, arrows move within the grid, selecting a year restores focus to the month toggle | Full dates, selected state and expanded year menu |
| Time picker | Up and Down adjust the focused value, 12-hour values stay in their AM or PM period | Hour and minute values with increment and decrement actions |
| FAB menu | Tab moves from the toggle to the first action, Escape restores the toggle when closing | Action names and expanded state |
| Text field | Existing editing shortcuts and IME are retained, the focused caret stays steady when motion is reduced | Supporting description, named trailing action and editable value action |
| Progress and loading | Progress is read without adding Tab stops | Task label and optional numeric range |

## Motion and measurements

- Baseline indeterminate linear and circular timelines follow [Flutter 3.50 Material](https://github.com/flutter/flutter/blob/3.50.0/packages/flutter/lib/src/material/progress_indicator.dart)
- Expressive wave behavior and the existing Material drawing tokens are retained
- Automated keyboard regressions cover carousel ends, day changes across months, year selection, time adjustment and FAB menu focus
- 104 workspace tests, architecture checks, rustfmt, clippy, component audit and checked assets
- Linux AT-SPI verifies native progress values and named calendar and text field controls
- The six gallery scenes average roughly 0.9–2.3 ms of CPU work per forced rebuild in the local release benchmark
- Only Photos and Music request recurring frames normally, all six scenes request 0% with reduced motion
- Windows MSVC and macOS ARM64 checks cover compilation, native assistive technology remains to be verified on those systems

## References

- [Flutter calendar date picker](https://github.com/flutter/flutter/blob/3.50.0/packages/flutter/lib/src/material/calendar_date_picker.dart)
- [Flutter time picker](https://github.com/flutter/flutter/blob/3.50.0/packages/flutter/lib/src/material/time_picker.dart)
- [Material FAB menu accessibility](https://m3.material.io/components/fab-menu/accessibility)
