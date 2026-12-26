//! Cached outlines of the embedded Material Symbols, for transforms GPUI text cannot paint

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Mutex, OnceLock};

use harfrust::{Buffer, Font, ShapeOptions, ShaperFont};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
};

type Cache = HashMap<(String, bool), Option<Arc<str>>>;

pub(super) fn svg(name: &str, filled: bool) -> Option<Arc<str>> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner());
    cache.entry((name.to_owned(), filled)).or_insert_with(|| build(name, filled).map(Arc::from)).clone()
}

fn build(name: &str, filled: bool) -> Option<String> {
    let bytes: &'static [u8] = if filled {
        include_bytes!("../../../assets/fonts/MaterialSymbolsOutlinedFilled.ttf")
    } else {
        include_bytes!("../../../assets/fonts/MaterialSymbolsOutlined.ttf")
    };
    let harf_font = Font::new(bytes.to_vec(), 0)?;
    let shaper = ShaperFont::new(&harf_font);
    let mut buffer = Buffer::new();
    buffer.push_str(name);
    buffer.guess_segment_properties();
    harfrust::shape(&shaper, &mut buffer, ShapeOptions::default()).ok()?;
    // An unknown name is text, not a symbol; keep the same font fallback as unrotated icons
    let [glyph] = buffer.glyph_infos() else { return None };
    if glyph.glyph_id == 0 {
        return None;
    }
    let font = FontRef::new(bytes).ok()?;
    let size = Size::unscaled();
    let location = LocationRef::default();
    let mut path = Path(String::new());
    font.outline_glyphs().get(GlyphId::new(glyph.glyph_id))?.draw(DrawSettings::unhinted(size, location), &mut path).ok()?;
    let em = font.metrics(size, location).units_per_em;
    // Material Symbols use a square em with the baseline at its bottom
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {em} {em}\"><path transform=\"translate(0 {em}) scale(1 -1)\" d=\"{}\"/></svg>",
        path.0
    ))
}

struct Path(String);

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "M{x} {y}");
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "L{x} {y}");
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let _ = write!(self.0, "Q{x1} {y1} {x} {y}");
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let _ = write!(self.0, "C{x1} {y1} {x2} {y2} {x} {y}");
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_symbols_have_cached_outlines_and_unknown_names_fall_back() {
        for filled in [false, true] {
            let a = svg("keyboard_arrow_down", filled).expect("embedded menu symbol");
            assert!(a.contains("L"));
            assert!(Arc::ptr_eq(&a, &svg("keyboard_arrow_down", filled).unwrap()));
        }
        assert!(svg("not_a_material_symbol", false).is_none());
    }
}
