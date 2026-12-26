//! Small 2D geometry helpers for custom painting
//!
//! GPUI clips content to rectangles only, so shapes that must stay inside a rounded container
//! (ripples) are built as polygons and clipped here

use gpui::{Bounds, Pixels, Point, point, px};

use crate::core::tokens::Corners;

pub type Pt = (f32, f32);

/// Polygon approximating a circle, counter-clockwise in screen space
pub fn circle(center: Pt, radius: f32, segments: usize) -> Vec<Pt> {
    (0..segments)
        .map(|i| {
            let a = i as f32 / segments as f32 * std::f32::consts::TAU;
            (center.0 + radius * a.cos(), center.1 + radius * a.sin())
        })
        .collect()
}

/// Polygon of a rounded rectangle at `(x, y, w, h)`, corners already resolved to fit
pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, c: Corners, segments_per_corner: usize) -> Vec<Pt> {
    let mut out = Vec::new();
    let mut arc = |cx: f32, cy: f32, r: f32, start: f32| {
        if r <= 0.0 {
            out.push((cx, cy));
            return;
        }
        for i in 0..=segments_per_corner {
            let a = start + i as f32 / segments_per_corner as f32 * std::f32::consts::FRAC_PI_2;
            out.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    };
    use std::f32::consts::PI;
    // Same winding as `circle`: angles increase, walking bottom-end, bottom-start, top-start, top-end
    arc(x + w - c.bottom_end, y + h - c.bottom_end, c.bottom_end, 0.0);
    arc(x + c.bottom_start, y + h - c.bottom_start, c.bottom_start, PI / 2.0);
    arc(x + c.top_start, y + c.top_start, c.top_start, PI);
    arc(x + w - c.top_end, y + c.top_end, c.top_end, PI * 1.5);
    // Fully rounded sides collapse to zero length; drop the near-duplicate vertices they leave
    dedup(out)
}

fn dedup(mut pts: Vec<Pt>) -> Vec<Pt> {
    let close = |a: Pt, b: Pt| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
    pts.dedup_by(|b, a| close(*a, *b));
    while pts.len() > 1 && close(pts[0], pts[pts.len() - 1]) {
        pts.pop();
    }
    pts
}

fn cross(a: Pt, b: Pt, p: Pt) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

/// Sutherland-Hodgman: clip `subject` by the convex polygon `clip` (same winding as `circle`)
pub fn clip_convex(subject: &[Pt], clip: &[Pt]) -> Vec<Pt> {
    let mut out = subject.to_vec();
    for i in 0..clip.len() {
        if out.is_empty() {
            break;
        }
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        // A degenerate edge has no meaningful direction, its half-plane test would be noise
        if (b.0 - a.0).abs() + (b.1 - a.1).abs() < 1e-4 {
            continue;
        }
        let input = std::mem::take(&mut out);
        for j in 0..input.len() {
            let (p, q) = (input[j], input[(j + 1) % input.len()]);
            let (pin, qin) = (cross(a, b, p) >= 0.0, cross(a, b, q) >= 0.0);
            if pin {
                out.push(p);
            }
            if pin != qin {
                let (dp, dq) = (cross(a, b, p), cross(a, b, q));
                let t = dp / (dp - dq);
                out.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
            }
        }
    }
    out
}

/// Fill a closed polygon
pub fn fill_polygon(window: &mut gpui::Window, pts: &[Pt], color: impl Into<gpui::Background>) {
    if pts.len() < 3 {
        return;
    }
    let mut path = gpui::PathBuilder::fill();
    path.move_to(to_point(pts[0]));
    for p in &pts[1..] {
        path.line_to(to_point(*p));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Stroke an open polyline with round caps
///
/// GPUI strokes end flat, so each end gets a disc of the stroke's width. The discs overlap the
/// stroke, which only shows with a translucent color
pub fn stroke_polyline(window: &mut gpui::Window, pts: &[Pt], width: f32, color: impl Into<gpui::Background>) {
    if pts.len() < 2 {
        return;
    }
    let color = color.into();
    let mut path = gpui::PathBuilder::stroke(px(width));
    path.move_to(to_point(pts[0]));
    for p in &pts[1..] {
        path.line_to(to_point(*p));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
    for end in [pts[0], pts[pts.len() - 1]] {
        fill_polygon(window, &circle(end, width / 2.0, CAP_SEGMENTS), color);
    }
}

/// Stroke a closed outline, such as a ring or a rounded rectangle from [`rounded_rect`]
///
/// Thin borders drawn by GPUI's quad shader look uneven on round shapes at fractional scale
/// factors; a stroked path is tessellated and multisampled like the other painted shapes
pub fn stroke_closed(window: &mut gpui::Window, pts: &[Pt], width: f32, color: impl Into<gpui::Background>) {
    if pts.len() < 3 {
        return;
    }
    let mut path = gpui::PathBuilder::stroke(px(width));
    path.move_to(to_point(pts[0]));
    for p in &pts[1..] {
        path.line_to(to_point(*p));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color.into());
    }
}

/// Outline of a box with these corners, the stroke `width` lying just inside its edge, for
/// [`stroke_closed`]
pub fn rounded_outline(b: Bounds<Pixels>, width: f32, corners: Corners) -> Vec<Pt> {
    let (x, y, w, h) = rect(b);
    let i = width / 2.0;
    let c = corners.resolve(w, h);
    let inset = |r: f32| (r - i).max(0.0);
    let c = Corners::new(inset(c.top_start), inset(c.top_end), inset(c.bottom_end), inset(c.bottom_start));
    // Enough segments per quarter for a 40 dp circle to stay round at 2x
    rounded_rect(x + i, y + i, w - width, h - width, c, 16)
}

/// Outline of a fully rounded box, see [`rounded_outline`]
pub fn pill_outline(b: Bounds<Pixels>, width: f32) -> Vec<Pt> {
    rounded_outline(b, width, Corners::FULL)
}

/// Enough segments for a cap a few pixels across to look round
const CAP_SEGMENTS: usize = 12;

pub fn to_point(p: Pt) -> Point<Pixels> {
    point(px(p.0), px(p.1))
}

/// Bounds as `(x, y, w, h)` in f32 pixels
pub fn rect(b: Bounds<Pixels>) -> (f32, f32, f32, f32) {
    (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height))
}

pub fn lerp_corners(a: Corners, b: Corners, t: f32) -> Corners {
    let l = |x: f32, y: f32| x + (y - x) * t;
    Corners::new(l(a.top_start, b.top_start), l(a.top_end, b.top_end), l(a.bottom_end, b.bottom_end), l(a.bottom_start, b.bottom_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[Pt]) -> f32 {
        (0..p.len()).map(|i| cross((0.0, 0.0), p[i], p[(i + 1) % p.len()])).sum::<f32>().abs() / 2.0
    }

    #[test]
    fn clipping_keeps_inside_and_drops_outside() {
        let rect = rounded_rect(0.0, 0.0, 100.0, 40.0, Corners::all(20.0), 8);
        let small = circle((50.0, 20.0), 10.0, 32);
        let inside = clip_convex(&small, &rect);
        assert!((area(&inside) - area(&small)).abs() < 1.0, "{} vs {} ({} pts)", area(&inside), area(&small), inside.len());
        let big = circle((50.0, 20.0), 500.0, 64);
        let clipped = clip_convex(&big, &rect);
        assert!((area(&clipped) - area(&rect)).abs() < 1.0);
        assert!(clipped.iter().all(|&(x, y)| (-0.01..=100.01).contains(&x) && (-0.01..=40.01).contains(&y)));
        assert!(clip_convex(&circle((500.0, 500.0), 5.0, 16), &rect).is_empty());
    }
}
