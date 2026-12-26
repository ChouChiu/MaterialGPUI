//! Photos and album covers embedded in the gallery
//!
//! Built by `cargo xtask art build` from the CC0 and public domain sources pinned in
//! `xtask/art.lock`, credited in `assets/art/CREDITS.md`. GPUI decodes each image once on a
//! background thread; until it is ready, or if decoding fails, the slot shows the icon
//! placeholder it showed before, so a page never lays out differently while images load

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use gpui::{
    Div, Hsla, Image, ImageFormat, Img, ObjectFit, ParentElement, SharedString, StyledImage, div, img, linear_color_stop, linear_gradient,
    prelude::*, px,
};
use material_gpui::prelude::*;
use material_gpui::shared::text::Typeset;

macro_rules! embedded {
    ($($name:literal),* $(,)?) => {
        const EMBEDDED: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../../assets/art/", $name, ".webp")))),*];
    };
}

embedded!(
    "memory-kyoto",
    "memory-coast",
    "memory-mountain",
    "memory-city",
    "memory-forest",
    "memory-snow",
    "memory-bridge",
    "memory-lake",
    "photo-landscape",
    "photo-pet",
    "photo-flower",
    "photo-food",
    "photo-bike",
    "photo-sailing",
    "photo-park",
    "photo-sunset",
    "photo-night",
    "photo-hiking",
    "photo-cake",
    "photo-music",
    "photo-fox",
    "photo-glacier",
    "photo-autumn",
    "photo-ocean",
    "cover-1",
    "cover-2",
    "cover-3",
    "cover-4",
    "cover-5",
    "cover-6",
    "cover-7",
);

/// One `Image` per file for the whole run: its id is a hash of the bytes, too costly per frame
fn image(name: &str) -> Arc<Image> {
    static IMAGES: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
    let images = IMAGES
        .get_or_init(|| EMBEDDED.iter().map(|&(n, bytes)| (n, Arc::new(Image::from_bytes(ImageFormat::Webp, bytes.to_vec())))).collect());
    images.get(name).unwrap_or_else(|| panic!("no embedded image `{name}`")).clone()
}

/// The image `name` cropped to fill its box, over placeholder art `i` with `icon` until it is ready
pub fn picture(name: &'static str, i: usize, icon: &'static str, icon_size: f32, theme: &Theme) -> Img {
    let (bg, fg) = super::TONES[i % super::TONES.len()];
    let (bg, fg) = (theme.color(bg), theme.color(fg));
    let placeholder = move || super::art_in(bg, fg, icon, icon_size).into_any_element();
    img(image(name)).size_full().object_fit(ObjectFit::Cover).with_loading(placeholder).with_fallback(placeholder)
}

/// Opacity of the scrim at the bottom edge of a caption, enough for a title over a bright photo
const CAPTION_SCRIM: f32 = 0.6;
/// Photo captions sit on a dark scrim in either scheme, independent of the theme's seed
const CAPTION_CONTENT: Hsla = Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 };

/// A title along the bottom of a picture with corners `radius`, over a scrim that fades out
/// upward so the photo stays visible above it
///
/// The scrim role is dark in both schemes and the caption stays neutral white rather than
/// taking an accent color from the theme. It rounds its own bottom corners, the card's
/// `overflow_hidden` clips to a rectangle
pub fn caption(title: impl Into<SharedString>, role: TypeRole, radius: f32, padding: f32, theme: &Theme) -> Div {
    let scrim = theme.color(ColorRole::Scrim);
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .pt(px(3.0 * padding))
        .px(px(padding))
        .pb(px(padding))
        .rounded_b(px(radius))
        .bg(linear_gradient(180.0, linear_color_stop(scrim.opacity(0.0), 0.0), linear_color_stop(scrim.opacity(CAPTION_SCRIM), 1.0)))
        .text_color(CAPTION_CONTENT)
        .typeset(role, &theme.typography)
        .child(div().truncate().child(title.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_image_is_webp() {
        for (name, bytes) in EMBEDDED {
            assert!(bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP", "{name}");
        }
    }
}
