//! A spring stepped by hand, for motion that decides what gets built
//!
//! `with_spring` only hands its value to a closure over an element that already exists. When the
//! value picks the children, their sizes or several elements at once (a button group handing
//! width between items, a FAB menu keeping its items until they have left), the component steps
//! the spring itself during render and requests frames while it moves. Time comes from the GPUI
//! executor clock, like every other animation here

use std::time::Instant;

use gpui::{App, SpringConfig, SpringState};

use crate::core::motion::spring;
use crate::core::style::DesignStyle;
use crate::core::tokens::MotionKey;

/// What a stepped spring needs from the current frame: its motion-scheme spring, the executor
/// time, and whether the app reduces motion
///
/// Build one per render with [`frame`] and pass it to [`SteppedSpring::advance`], so every
/// hand-stepped animation reads the same clock and honours `App::reduce_motion` the way GPUI's
/// own `with_spring` does
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub(crate) config: SpringConfig,
    pub(crate) now: Instant,
    pub(crate) reduce_motion: bool,
}

pub fn frame(style: DesignStyle, key: MotionKey, cx: &App) -> Frame {
    Frame { config: spring(style, key).config(), now: cx.background_executor().now(), reduce_motion: cx.reduce_motion() }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SteppedSpring {
    state: SpringState,
    updated: Option<Instant>,
    moving: bool,
}

impl SteppedSpring {
    /// A spring resting at `position`
    pub fn at(position: f32) -> Self {
        Self { state: SpringState { position, velocity: 0.0 }, updated: None, moving: false }
    }

    pub fn position(&self) -> f32 {
        self.state.position
    }

    pub fn velocity(&self) -> f32 {
        self.state.velocity
    }

    /// Advance toward `target` in this frame and report whether the spring is still moving, in
    /// which case the caller requests another frame. With reduced motion the spring is at its
    /// target at once
    pub fn advance(&mut self, frame: &Frame, target: f32, epsilon: f32) -> bool {
        if frame.reduce_motion {
            *self = Self::at(target);
            return false;
        }
        self.step(frame.config, target, epsilon, frame.now)
    }

    /// Advance toward `target` to time `now` and report whether the spring is still moving, in
    /// which case the caller requests another frame
    ///
    /// A spring that was at rest starts from this frame: the time since it was last drawn, which
    /// may be minutes on an idle window, is not part of the motion
    pub fn step(&mut self, config: SpringConfig, target: f32, epsilon: f32, now: Instant) -> bool {
        let dt = match self.updated {
            Some(t) if self.moving => now.saturating_duration_since(t).as_secs_f32(),
            _ => 0.0,
        };
        self.updated = Some(now);
        self.state = config.step(self.state, target, dt);
        self.moving = !config.is_settled(self.state, target, epsilon);
        if !self.moving {
            self.state = SpringState { position: target, velocity: 0.0 };
        }
        self.moving
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn idle_time_before_a_new_target_is_not_stepped() {
        let config = SpringConfig::new(800.0, 2.0 * 800.0f32.sqrt(), 1.0);
        let start = Instant::now();
        let mut s = SteppedSpring::at(0.0);
        assert!(!s.step(config, 0.0, 0.002, start));
        // An hour idle, then the target flips: the first frame must not jump
        let later = start + Duration::from_secs(3600);
        assert!(s.step(config, 1.0, 0.002, later));
        assert_eq!(s.position(), 0.0);
        assert!(s.step(config, 1.0, 0.002, later + Duration::from_millis(16)));
        assert!(s.position() > 0.0 && s.position() < 1.0);
        let mut t = later;
        while s.step(config, 1.0, 0.002, t) {
            t += Duration::from_millis(16);
        }
        assert_eq!((s.position(), s.velocity()), (1.0, 0.0));
    }

    #[test]
    fn reduced_motion_jumps_to_the_target() {
        let config = SpringConfig::new(800.0, 2.0 * 800.0f32.sqrt(), 1.0);
        let mut s = SteppedSpring::at(0.0);
        let frame = Frame { config, now: Instant::now(), reduce_motion: true };
        assert!(!s.advance(&frame, 1.0, 0.002));
        assert_eq!((s.position(), s.velocity()), (1.0, 0.0));
    }
}
