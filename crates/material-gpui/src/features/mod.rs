//! Components, one module per Material component family
//!
//! A feature may use another feature only through items its `mod.rs` re-exports
//!
//! In addition to the 37 official `m3.material.io/components/` families registered in
//! [`CATALOG`], five modules provide MD2 and Flutter Material extensions outside the M3 web
//! catalog: `autocomplete`, `banner`, `data_table`, `refresh_indicator`, and `stepper`

pub mod app_bar;
pub mod autocomplete;
pub mod badge;
pub mod banner;
pub mod bottom_sheet;
pub mod button;
pub mod button_group;
pub mod card;
pub mod carousel;
pub mod checkbox;
pub mod chip;
pub mod data_table;
pub mod date_picker;
pub mod dialog;
pub mod divider;
pub mod fab;
pub mod icon_button;
pub mod list;
pub mod loading_indicator;
pub mod menu;
pub mod navigation_bar;
pub mod navigation_drawer;
pub mod navigation_rail;
pub mod progress_indicator;
pub mod radio_button;
pub mod refresh_indicator;
pub mod scroll_field;
pub mod search;
pub mod segmented_button;
pub mod side_sheet;
pub mod slider;
pub mod snackbar;
pub mod split_button;
pub mod stepper;
pub mod switch;
pub mod tabs;
pub mod text_field;
pub mod time_picker;
pub mod toolbar;
pub mod tooltip;

/// Implementation status of one component family, checked by `cargo xtask spec-audit`
#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    /// Path segment under `https://m3.material.io/components/`
    pub slug: &'static str,
    pub md3: bool,
    pub m3e: bool,
    pub variants: &'static [&'static str],
}

pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        slug: "app-bars",
        md3: true,
        m3e: true,
        variants: &["small", "center-aligned", "search", "medium", "large", "flexible", "subtitle", "bottom"],
    },
    CatalogEntry { slug: "badges", md3: true, m3e: true, variants: &["small", "large"] },
    CatalogEntry { slug: "bottom-sheets", md3: true, m3e: true, variants: &["standard", "modal", "drag-handle"] },
    CatalogEntry { slug: "button-groups", md3: false, m3e: true, variants: &["standard", "connected"] },
    CatalogEntry {
        slug: "buttons",
        md3: true,
        m3e: true,
        variants: &["filled", "tonal", "elevated", "outlined", "text", "toggle", "xs", "s", "m", "l", "xl", "round", "square"],
    },
    CatalogEntry { slug: "cards", md3: true, m3e: true, variants: &["elevated", "filled", "outlined"] },
    CatalogEntry {
        slug: "carousel",
        md3: true,
        m3e: true,
        variants: &["multi-browse", "hero", "center-aligned-hero", "uncontained", "full-screen"],
    },
    CatalogEntry { slug: "checkbox", md3: true, m3e: true, variants: &["unchecked", "checked", "indeterminate", "error"] },
    CatalogEntry { slug: "chips", md3: true, m3e: true, variants: &["assist", "filter", "input", "suggestion", "elevated"] },
    CatalogEntry { slug: "date-pickers", md3: true, m3e: true, variants: &["docked", "modal", "modal-input", "range"] },
    CatalogEntry { slug: "dialogs", md3: true, m3e: true, variants: &["basic", "icon", "full-screen"] },
    CatalogEntry { slug: "divider", md3: true, m3e: true, variants: &["full-width", "inset", "vertical"] },
    CatalogEntry { slug: "extended-fab", md3: true, m3e: true, variants: &["small", "medium", "large"] },
    CatalogEntry { slug: "fab-menu", md3: false, m3e: true, variants: &["primary", "secondary", "tertiary"] },
    CatalogEntry {
        slug: "floating-action-button",
        md3: true,
        m3e: true,
        variants: &["small", "regular", "medium", "large", "container-colors", "solid-colors", "lowered"],
    },
    CatalogEntry {
        slug: "icon-buttons",
        md3: true,
        m3e: true,
        variants: &["standard", "filled", "tonal", "outlined", "toggle", "xs", "s", "m", "l", "xl", "narrow", "default", "wide"],
    },
    CatalogEntry {
        slug: "lists",
        md3: true,
        m3e: true,
        variants: &[
            "standard",
            "segmented",
            "one-line",
            "two-line",
            "three-line",
            "selected",
            "expandable",
            "reorderable",
            "swipe-to-reveal",
        ],
    },
    CatalogEntry { slug: "loading-indicator", md3: false, m3e: true, variants: &["indeterminate", "determinate", "contained"] },
    CatalogEntry {
        slug: "menus",
        md3: true,
        m3e: true,
        variants: &["baseline", "vertical", "standard", "vibrant", "grouped", "dropdown", "segmented", "menu-bar", "submenu"],
    },
    CatalogEntry { slug: "navigation-bar", md3: true, m3e: true, variants: &["vertical-items", "horizontal-items", "badges"] },
    CatalogEntry { slug: "navigation-drawer", md3: true, m3e: true, variants: &["standard", "modal"] },
    CatalogEntry { slug: "navigation-rail", md3: true, m3e: true, variants: &["collapsed", "expanded", "modal"] },
    CatalogEntry {
        slug: "progress-indicators",
        md3: true,
        m3e: true,
        variants: &["linear", "circular", "determinate", "indeterminate", "wavy"],
    },
    CatalogEntry { slug: "radio-button", md3: true, m3e: true, variants: &["selected", "unselected"] },
    CatalogEntry { slug: "scroll-fields", md3: false, m3e: true, variants: &["scroll", "input", "small", "medium", "large"] },
    CatalogEntry { slug: "search", md3: true, m3e: true, variants: &["bar", "docked-view", "full-screen-view"] },
    CatalogEntry { slug: "segmented-buttons", md3: true, m3e: true, variants: &["single-select", "multi-select"] },
    CatalogEntry { slug: "side-sheets", md3: true, m3e: true, variants: &["standard", "modal", "detached"] },
    CatalogEntry {
        slug: "sliders",
        md3: true,
        m3e: true,
        variants: &["standard", "centered", "range", "stops", "value-indicator", "xs", "s", "m", "l", "xl", "vertical", "inset-icon"],
    },
    CatalogEntry {
        slug: "snackbar",
        md3: true,
        m3e: true,
        variants: &["single-line", "action", "close", "long-action", "swipe-to-dismiss", "queue"],
    },
    CatalogEntry {
        slug: "split-button",
        md3: false,
        m3e: true,
        variants: &["filled", "tonal", "elevated", "outlined", "xs", "s", "m", "l", "xl"],
    },
    CatalogEntry { slug: "switch", md3: true, m3e: true, variants: &["plain", "icons"] },
    CatalogEntry { slug: "tabs", md3: true, m3e: true, variants: &["primary", "secondary", "fixed", "scrollable", "icons"] },
    CatalogEntry {
        slug: "text-fields",
        md3: true,
        m3e: true,
        variants: &["filled", "outlined", "icons", "affixes", "counter", "error", "multiline"],
    },
    CatalogEntry {
        slug: "time-pickers",
        md3: true,
        m3e: true,
        variants: &["dial", "input", "scroll", "vertical", "horizontal", "24-hour"],
    },
    CatalogEntry {
        slug: "toolbars",
        md3: false,
        m3e: true,
        variants: &["docked", "floating", "standard", "vibrant", "vertical", "fab", "floating-pill-navigation"],
    },
    CatalogEntry { slug: "tooltips", md3: true, m3e: true, variants: &["plain", "rich", "persistent"] },
];
