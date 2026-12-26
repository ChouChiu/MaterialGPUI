# material-gpui

Material Design components for [GPUI](https://gpui.rs), aiming to cover every component and variant in the official catalog

- Styles: Material 3 baseline and Material 3 Expressive, switchable at runtime, with room for MD1 and MD2
- Dynamic color from a seed or the system accent color (XDG portal, KDE, Windows, macOS), with all scheme variants and three contrast levels
- Component tokens generated from Google's published Material 3 token set, pinned by commit and hash and downloaded on demand, no upstream sources are kept in the repository
- Linux, Windows and macOS

## Status

All 37 component families on m3.material.io are implemented and registered in `features::CATALOG`, `cargo xtask spec-audit` diffs the catalog against the site

| Area | State |
| :--- | :--- |
| Tokens, color, type, motion, theme | Done (all 121 Compose Material 3 token modules consumed) |
| Interaction: state layers, clipped ripple, focus ring, spring press morph, desktop scrollbar | Done |
| Shape library and morphing for loading indicators | Done |
| System accent color | Linux tested, Windows and macOS compile |
| Buttons, icon buttons, FAB, extended FAB, FAB menu, button groups, split and segmented buttons | Done |
| Checkbox, radio button, switch, chips, sliders, menus, menu bar and cascading submenus | Done |
| Badges, banners, dividers, cards, lists (expandable, reorderable, swipe-to-reveal), data table, carousel, linear and circular progress, loading and refresh indicators | Done |
| Text fields (with desktop context menu), autocomplete, scroll fields, search, date and time pickers | Done |
| Tooltips, snackbar (swipe-to-dismiss and queue), dialogs, bottom and side sheets, stepper | Done |
| App bars (small, center-aligned, search, medium, large with scroll-linked collapse), toolbars, tabs, navigation bar, rail and drawer | Done |
| Material Symbols and Roboto Flex bundling | Done |

The color spec follows the design style: M3 uses the 2021 color rules and M3 Expressive the 2025 ones, `Theme::spec` overrides it

## Gallery

`cargo run -p gallery` opens a demo app with a navigation rail and seven scenes built only from this crate: Mail, Photos, Music, Settings, Trips, Theme and a categorized Components catalog sandbox, where every component family appears in at least one scene and Theme switches the design style, brightness, source color, scheme variant and contrast for the whole app

Photos and album covers are CC0 photography and public domain paintings from Wikimedia Commons, pinned in `xtask/art.lock` and credited in [CREDITS.md](crates/gallery/assets/art/CREDITS.md)

Theme separates semantic color roles from the six HCT tonal palettes, adapts the swatch grid to the window width, and shows hexadecimal values on hover with label contrast for role samples

The Motion control switches reduced motion for the whole gallery, including static press feedback and still loading indicators

See [the MD3 verification record](docs/MD3_REVIEW.md) for the latest scope, evidence and known limitations

## Usage

```rust
use material_gpui::prelude::*;

gpui_platform::application().run(|cx| {
    material_gpui::init(cx);
    // open a window whose root view calls material_gpui::follow_window(window, cx)
});

Button::filled("save", "Save").size(ButtonSize::Medium).on_click(|_, _, _| {});
```

Apps must enable the `wayland` and `x11` features of `gpui_platform` on Linux

Icons are Material Symbols names such as `IconButton::filled("fav", "favorite")`, see <https://fonts.google.com/icons>

| Feature | Default | Bundles |
| --- | --- | --- |
| `embed-fonts` | on | Roboto Flex at weights 400, 500 and 700, about 290 KB |
| `embed-icons` | on | Material Symbols Outlined, outlined and filled, about 2.8 MB |

With a feature off the same family names resolve to installed fonts, text falls back to the system UI font and icon names show as text when no Material Symbols font is installed

## Desktop interaction

Wrap each window root in `material_gpui::focus_navigation` and give the root a focus handle to use when the window opens

- Tab and Shift+Tab move between controls, Enter and Space activate buttons
- Keyboard input shows focus rings, pointer clicks retain focus and ripple feedback
- Arrow keys move within tabs and date grids, Left and Right move through actionable carousel items, Home and End jump to its ends
- Up and Down adjust the focused time value, Escape dismisses the focused menu or dialog
- Give icon actions and indicators contextual names with `accessible_label`, and use `item_accessible_label` after adding a carousel item whose caption can disappear

The app follows the desktop reduced motion preference by default, and `set_reduce_motion_preference` can override it or restore the system setting

## Development

```bash
cargo run -p gallery
cargo run -p gallery --example snapshot -- mail out.png --click 452,800
cargo test --workspace
cargo xtask tokens gen
cargo xtask fonts build
cargo xtask spec-audit
```

Read `AGENTS.md` and `HANDOFF.md` before contributing

## License

Apache-2.0, see `LICENSE` and `NOTICE`
