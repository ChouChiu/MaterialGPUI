//! Loading indicator: a morphing, rotating shape for waits under five seconds
//!
//! Spec: <https://m3.material.io/components/loading-indicator/specs>
//!
//! Expressive only. Follows Compose `LoadingIndicator`: the indeterminate form steps through
//! SoftBurst, Cookie9Sided, Pentagon, Pill, Sunny, Cookie4Sided and Oval, starting a spring morph
//! (damping 0.6, stiffness 200) every 650 ms that also turns the shape a quarter, while the whole
//! indicator rotates once every 4666 ms. The determinate form morphs a circle into SoftBurst as
//! progress grows and turns back half a revolution

mod style;

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use gpui::{App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, SpringState, Styled, Window, canvas, px};

use crate::core::theme::ActiveTheme;
use crate::core::tokens::loading_indicator as li;
use crate::shared::geometry::fill_polygon;
use crate::shared::shapes::{MaterialShape, morph, points};
use crate::shared::{clock, progress};

use style::*;

const SEQUENCE: [MaterialShape; 7] = [
    MaterialShape::SoftBurst,
    MaterialShape::Cookie9Sided,
    MaterialShape::Pentagon,
    MaterialShape::Pill,
    MaterialShape::Sunny,
    MaterialShape::Cookie4Sided,
    MaterialShape::Oval,
];

#[derive(IntoElement)]
pub struct LoadingIndicator {
    id: ElementId,
    contained: bool,
    progress: Option<f32>,
    label: Option<SharedString>,
}

impl LoadingIndicator {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into(), contained: false, progress: None, label: None }
    }

    /// Draw on a primary container circle
    pub fn contained(mut self, contained: bool) -> Self {
        self.contained = contained;
        self
    }

    /// Name the task being loaded
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Determinate progress in `0..=1`
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress::fraction(progress);
        self
    }
}

/// Shape profile and rotation (radians) of the indeterminate indicator at time `t`
pub fn indeterminate_frame(t: Duration) -> (Vec<f32>, f32) {
    let ms = t.as_millis() as u64;
    let interval = MORPH_INTERVAL.as_millis() as u64;
    let step = ms / interval;
    let local = (ms % interval) as f32 / 1000.0;
    let p = MORPH_SPRING.config().step(SpringState { position: 0.0, velocity: 0.0 }, 1.0, local).position;
    let i = (step % SEQUENCE.len() as u64) as usize;
    let profile = morph(SEQUENCE[i].profile(), SEQUENCE[(i + 1) % SEQUENCE.len()].profile(), p);
    let global = (ms % GLOBAL_ROTATION.as_millis() as u64) as f32 / GLOBAL_ROTATION.as_millis() as f32 * TAU;
    let quarter = ((step % 4) as f32 + p) * PI / 2.0;
    (profile, global + quarter)
}

impl RenderOnce for LoadingIndicator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (color, bg) = if self.contained {
            (theme.color(li::CONTAINED_ACTIVE_COLOR), Some(theme.color(li::CONTAINED_CONTAINER_COLOR)))
        } else {
            (theme.color(li::ACTIVE_INDICATOR_COLOR), None)
        };
        let (elapsed, looping) =
            if self.progress.is_none() { clock::looping(&self.id, Duration::ZERO, window, cx) } else { (Duration::ZERO, false) };
        let progress = self.progress;
        let shape = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let (profile, rotation) = match progress {
                    None => indeterminate_frame(elapsed),
                    Some(v) => (morph(MaterialShape::Circle.profile(), MaterialShape::SoftBurst.profile(), v), PI / 10.0 - v * PI),
                };
                let c = bounds.center();
                let pts = points(&profile, (f32::from(c.x), f32::from(c.y)), li::ACTIVE_SIZE, rotation);
                fill_polygon(window, &pts, color);
                if looping {
                    window.request_animation_frame();
                }
            },
        )
        .size_full();
        let mut el = progress::indicator(self.id, progress, self.label).flex_none().size(px(li::CONTAINER_WIDTH)).child(shape);
        if let Some(bg) = bg {
            el = el.rounded_full().bg(bg);
        }
        el
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morph_settles_within_its_interval() {
        let p = MORPH_SPRING.config().step(SpringState::default(), 1.0, 0.649).position;
        assert!((p - 1.0).abs() < 0.12, "{p}");
        let (_, r0) = indeterminate_frame(Duration::ZERO);
        let (_, r1) = indeterminate_frame(Duration::from_millis(649));
        assert!(r1 > r0);
    }
}
