//! Embedded fonts: Roboto Flex for text and Material Symbols Outlined for icons
//!
//! Static instances built by `cargo xtask fonts build` from pinned variable sources, see
//! `xtask/fonts.lock`. GPUI cannot set variation axes, so each needed axis position is its own
//! file: Roboto Flex at weights 400, 500 and 700, Material Symbols at opsz 24 and weight 400, once
//! outlined and once filled. With the `embed-fonts` or `embed-icons` feature off nothing is
//! bundled and the same family names resolve to installed fonts, if any

use std::borrow::Cow;

use gpui::App;

pub use crate::core::typography::ROBOTO_FLEX;
/// Icon families; icons are drawn as ligatures of their Material Symbols name
pub const SYMBOLS_OUTLINED: &str = "Material Symbols Outlined";
pub const SYMBOLS_FILLED: &str = "Material Symbols Outlined Filled";

#[cfg(feature = "embed-fonts")]
const TEXT: [&[u8]; 3] = [
    include_bytes!("../../assets/fonts/RobotoFlex-Regular.ttf"),
    include_bytes!("../../assets/fonts/RobotoFlex-Medium.ttf"),
    include_bytes!("../../assets/fonts/RobotoFlex-Bold.ttf"),
];
#[cfg(not(feature = "embed-fonts"))]
const TEXT: [&[u8]; 0] = [];

#[cfg(feature = "embed-icons")]
const ICONS: [&[u8]; 2] = [
    include_bytes!("../../assets/fonts/MaterialSymbolsOutlined.ttf"),
    include_bytes!("../../assets/fonts/MaterialSymbolsOutlinedFilled.ttf"),
];
#[cfg(not(feature = "embed-icons"))]
const ICONS: [&[u8]; 0] = [];

/// Register the embedded fonts with the GPUI text system; [`crate::init`] calls this
///
/// The bytes are borrowed from the binary, registration copies nothing
pub fn register(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = TEXT.iter().chain(ICONS.iter()).map(|b| Cow::Borrowed(*b)).collect();
    if fonts.is_empty() {
        return;
    }
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        log::warn!("material-gpui: embedded fonts not registered: {err}");
    }
}
