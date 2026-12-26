//! Expressive shape library and shape morphing
//!
//! Specs:
//! - <https://m3.material.io/styles/shape/overview-principles>
//! - <https://m3.material.io/styles/shape/shape-morph>
//!
//! ## Scope
//!
//! The full M3 Expressive shape library defines 35 shapes in Compose `MaterialShapes`. This module
//! intentionally exposes the 8-shape subset currently used by components (specifically the morphing
//! sequence of [`crate::features::loading_indicator::LoadingIndicator`] — or [`MaterialShape::ALL`]
//! for general decorative/avatar reuse). Additional Compose `MaterialShapes` presets can be added
//! here on demand without changing existing variants.
//!
//! Vertex and rounding data are taken from Compose `MaterialShapes` (androidx@1608250). Shapes are
//! rebuilt as rounded polygons with circular fillets, then described by their radius at fixed
//! angles around the center. Every shape used here is star-convex about its center, so a morph is
//! a per-angle interpolation of radii. This keeps vertices exact, and the in-between frames are
//! close to, but not identical with, androidx `Morph`, which matches cubic features instead

use std::f32::consts::{PI, TAU};

use super::geometry::Pt;

/// Number of angular samples describing a shape outline
pub const SAMPLES: usize = 180;

/// A vertex with its corner rounding radius, in the unit box `0..1` centered on `(0.5, 0.5)`
#[derive(Debug, Clone, Copy)]
struct Vertex {
    p: Pt,
    r: f32,
}

/// The 8-shape subset of the 35-shape M3 Expressive `MaterialShapes` library used by components
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialShape {
    /// Unit circle
    Circle,
    /// Circle scaled to 64% height and rotated -45 degrees
    Oval,
    /// Rounded capsule
    Pill,
    /// Softly rounded five-sided polygon
    Pentagon,
    /// Eight-pointed rounded star
    Sunny,
    /// Four-lobed rounded scallop
    Cookie4Sided,
    /// Nine-lobed rounded scallop
    Cookie9Sided,
    /// Ten-pointed soft starburst
    SoftBurst,
}

impl MaterialShape {
    /// All 8 shapes currently exposed by this module
    pub const ALL: [Self; 8] =
        [Self::Circle, Self::Oval, Self::Pill, Self::Pentagon, Self::Sunny, Self::Cookie4Sided, Self::Cookie9Sided, Self::SoftBurst];

    /// Cached shape profile, built once because profiles never change
    pub fn profile(self) -> &'static [f32] {
        static CACHE: std::sync::OnceLock<Vec<Vec<f32>>> = std::sync::OnceLock::new();
        let all = CACHE.get_or_init(|| Self::ALL.iter().map(|s| s.compute()).collect());
        &all[Self::ALL.iter().position(|s| *s == self).expect("listed in ALL")]
    }

    /// Radii at [`SAMPLES`] evenly spaced angles, starting at angle 0 (pointing right) and going
    /// clockwise on screen, scaled so the shape's bounding box fits the unit box
    fn compute(self) -> Vec<f32> {
        let outline = match self {
            Self::Circle => return vec![0.5; SAMPLES],
            Self::Oval => {
                // Circle scaled to 64% height, then rotated -45 degrees
                let pts: Vec<Pt> = (0..SAMPLES * 2)
                    .map(|i| {
                        let a = i as f32 / (SAMPLES * 2) as f32 * TAU;
                        let (x, y) = (a.cos() * 0.5, a.sin() * 0.5 * 0.64);
                        let r = -PI / 4.0;
                        (x * r.cos() - y * r.sin(), x * r.sin() + y * r.cos())
                    })
                    .collect();
                return fit(radial(&pts));
            }
            Self::Pill => custom(&[((0.961, 0.039), 0.426), ((1.001, 0.428), 0.0), ((1.000, 0.609), 1.0)], 2, true),
            Self::Pentagon => custom(&[((0.500, -0.009), 0.172), ((1.030, 0.365), 0.164), ((0.828, 0.970), 0.169)], 1, true),
            Self::Sunny => star(8, 0.8, 0.15, 0.0),
            Self::Cookie4Sided => custom(&[((1.237, 1.236), 0.258), ((0.500, 0.918), 0.233)], 4, false),
            Self::Cookie9Sided => star(9, 0.8, 0.5, -PI / 2.0),
            Self::SoftBurst => custom(&[((0.193, 0.277), 0.053), ((0.176, 0.055), 0.053)], 10, false),
        };
        fit(radial(&round(&outline)))
    }
}

/// Compose `MaterialShapes.customPolygon` with its `doRepeat` rotation and mirroring
fn custom(points: &[((f32, f32), f32)], reps: usize, mirroring: bool) -> Vec<Vertex> {
    let c = (0.5, 0.5);
    let angle = |p: Pt| (p.1 - c.1).atan2(p.0 - c.0);
    let dist = |p: Pt| ((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt();
    let mut out = Vec::new();
    if mirroring {
        let angles: Vec<f32> = points.iter().map(|(p, _)| angle(*p)).collect();
        let dists: Vec<f32> = points.iter().map(|(p, _)| dist(*p)).collect();
        let actual = reps * 2;
        let section = TAU / actual as f32;
        for it in 0..actual {
            for index in 0..points.len() {
                let i = if it % 2 == 0 { index } else { points.len() - 1 - index };
                if i > 0 || it % 2 == 0 {
                    let a = section * it as f32 + if it % 2 == 0 { angles[i] } else { section - angles[i] + 2.0 * angles[0] };
                    out.push(Vertex { p: (c.0 + a.cos() * dists[i], c.1 + a.sin() * dists[i]), r: points[i].1 });
                }
            }
        }
    } else {
        for k in 0..points.len() * reps {
            let ((x, y), r) = points[k % points.len()];
            let a = (k / points.len()) as f32 * TAU / reps as f32;
            let (dx, dy) = (x - c.0, y - c.1);
            out.push(Vertex { p: (c.0 + dx * a.cos() - dy * a.sin(), c.1 + dx * a.sin() + dy * a.cos()), r });
        }
    }
    out
}

/// Compose `RoundedPolygon.star`: alternating outer and inner radius vertices, radius 1, mapped
/// into the unit box (radius 0.5) so rounding is halved too
fn star(n: usize, inner: f32, rounding: f32, rotation: f32) -> Vec<Vertex> {
    (0..n * 2)
        .map(|i| {
            let a = i as f32 * PI / n as f32 + rotation;
            let r = if i % 2 == 0 { 0.5 } else { 0.5 * inner };
            Vertex { p: (0.5 + a.cos() * r, 0.5 + a.sin() * r), r: rounding * 0.5 }
        })
        .collect()
}

/// Replace every vertex with a circular fillet of its rounding radius, clamped so neighbouring
/// fillets never overlap on an edge
fn round(vs: &[Vertex]) -> Vec<Pt> {
    let n = vs.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (prev, v, next) = (vs[(i + n - 1) % n].p, vs[i], vs[(i + 1) % n].p);
        let a = (prev.0 - v.p.0, prev.1 - v.p.1);
        let b = (next.0 - v.p.0, next.1 - v.p.1);
        let (la, lb) = ((a.0 * a.0 + a.1 * a.1).sqrt(), (b.0 * b.0 + b.1 * b.1).sqrt());
        if v.r <= 0.0 || la < 1e-6 || lb < 1e-6 {
            out.push(v.p);
            continue;
        }
        let (ua, ub) = ((a.0 / la, a.1 / la), (b.0 / lb, b.1 / lb));
        let theta = (ua.0 * ub.0 + ua.1 * ub.1).clamp(-1.0, 1.0).acos();
        if theta < 1e-3 || (PI - theta) < 1e-3 {
            out.push(v.p);
            continue;
        }
        // Distance from the vertex to the tangent points, limited to half of each edge
        let mut d = v.r / (theta / 2.0).tan();
        d = d.min(la / 2.0).min(lb / 2.0);
        let r = d * (theta / 2.0).tan();
        let t1 = (v.p.0 + ua.0 * d, v.p.1 + ua.1 * d);
        let t2 = (v.p.0 + ub.0 * d, v.p.1 + ub.1 * d);
        let bis = (ua.0 + ub.0, ua.1 + ub.1);
        let lbis = (bis.0 * bis.0 + bis.1 * bis.1).sqrt();
        let h = r / (theta / 2.0).sin();
        let center = (v.p.0 + bis.0 / lbis * h, v.p.1 + bis.1 / lbis * h);
        let a1 = (t1.1 - center.1).atan2(t1.0 - center.0);
        let mut a2 = (t2.1 - center.1).atan2(t2.0 - center.0);
        // Take the short way round between the two tangent points
        let mut delta = a2 - a1;
        while delta > PI {
            delta -= TAU;
        }
        while delta < -PI {
            delta += TAU;
        }
        a2 = a1 + delta;
        let steps = 8;
        for s in 0..=steps {
            let t = a1 + (a2 - a1) * s as f32 / steps as f32;
            out.push((center.0 + r * t.cos(), center.1 + r * t.sin()));
        }
    }
    out.into_iter().map(|(x, y)| (x - 0.5, y - 0.5)).collect()
}

/// Radius of a closed outline (centered on the origin) along each sample angle
fn radial(outline: &[Pt]) -> Vec<f32> {
    let n = outline.len();
    (0..SAMPLES)
        .map(|k| {
            let a = k as f32 / SAMPLES as f32 * TAU;
            let dir = (a.cos(), a.sin());
            let mut best = 0.0f32;
            for i in 0..n {
                let (p, q) = (outline[i], outline[(i + 1) % n]);
                // Solve origin + t * dir = p + s * (q - p)
                let e = (q.0 - p.0, q.1 - p.1);
                let det = dir.0 * (-e.1) - dir.1 * (-e.0);
                if det.abs() < 1e-9 {
                    continue;
                }
                let t = (p.0 * (-e.1) - p.1 * (-e.0)) / det;
                let s = (dir.0 * p.1 - dir.1 * p.0) / det;
                if t > 0.0 && (-1e-6..=1.0 + 1e-6).contains(&s) {
                    best = best.max(t);
                }
            }
            best
        })
        .collect()
}

/// Scale a profile uniformly so its bounding box's longer side is 1, matching how Compose fits
/// each shape into the indicator's square
fn fit(profile: Vec<f32>) -> Vec<f32> {
    let (mut x0, mut x1, mut y0, mut y1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (k, r) in profile.iter().enumerate() {
        let a = k as f32 / SAMPLES as f32 * TAU;
        let (x, y) = (r * a.cos(), r * a.sin());
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    let extent = (x1 - x0).max(y1 - y0).max(1e-6);
    profile.into_iter().map(|r| r / extent).collect()
}

/// Interpolate two profiles; `t` may overshoot 0..1 for springy morphs
pub fn morph(a: &[f32], b: &[f32], t: f32) -> Vec<f32> {
    a.iter().zip(b).map(|(x, y)| (x + (y - x) * t).max(0.0)).collect()
}

/// Outline points of a profile scaled to `size`, centered on `center` and rotated by `rotation` radians
pub fn points(profile: &[f32], center: Pt, size: f32, rotation: f32) -> Vec<Pt> {
    profile
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let a = k as f32 / profile.len() as f32 * TAU + rotation;
            (center.0 + r * size * a.cos(), center.1 + r * size * a.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_fits_the_unit_box() {
        for s in MaterialShape::ALL {
            let p = s.profile();
            assert_eq!(p.len(), SAMPLES);
            assert!(
                p.iter().all(|r| *r > 0.05 && *r <= 0.75),
                "{s:?}: {:?}",
                p.iter().fold((f32::MAX, 0.0f32), |(a, b), r| (a.min(*r), b.max(*r)))
            );
        }
    }

    #[test]
    fn stars_have_their_point_count() {
        // Count local maxima of the radius around the outline
        let peaks = |s: MaterialShape| {
            let p = s.profile();
            (0..SAMPLES).filter(|&i| p[i] > p[(i + SAMPLES - 1) % SAMPLES] && p[i] >= p[(i + 1) % SAMPLES]).count()
        };
        assert_eq!(peaks(MaterialShape::Sunny), 8);
        assert_eq!(peaks(MaterialShape::Cookie9Sided), 9);
        assert_eq!(peaks(MaterialShape::SoftBurst), 10);
        assert_eq!(peaks(MaterialShape::Cookie4Sided), 4);
    }

    #[test]
    fn morph_endpoints_are_the_shapes() {
        let (a, b) = (MaterialShape::Pentagon.profile(), MaterialShape::Sunny.profile());
        assert_eq!(morph(a, b, 0.0), a);
        assert_eq!(morph(a, b, 1.0), b);
    }
}
