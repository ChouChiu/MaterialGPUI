//! Rounded ancestor clips for interaction state layers and ripples
//!
//! GPUI's content masks are rectangular, even on a rounded div — feedback painted by a child
//! must intersect the ancestor's shape explicitly, including when the child is scrolled

use std::cell::RefCell;

use gpui::{AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window};

use super::geometry::{Pt, clip_convex, rect, rounded_rect};
use crate::core::tokens::Corners;

thread_local! {
    static CLIPS: RefCell<Vec<Vec<Pt>>> = const { RefCell::new(Vec::new()) };
}

/// Limit descendant state layers and ripples to this rounded container's actual painted bounds
///
/// This is a feedback clip, not a general text or image mask — use rectangular overflow clipping
/// as well when the content scrolls
pub fn rounded(corners: Corners, child: impl IntoElement) -> FeedbackClip {
    FeedbackClip { corners, child: child.into_any_element() }
}

pub struct FeedbackClip {
    corners: Corners,
    child: AnyElement,
}

pub(crate) fn active() -> bool {
    CLIPS.with(|clips| !clips.borrow().is_empty())
}

pub(crate) fn polygon(points: &[Pt]) -> Vec<Pt> {
    CLIPS.with(|clips| clips.borrow().iter().fold(points.to_vec(), |p, clip| clip_convex(&p, clip)))
}

struct Scope;

impl Drop for Scope {
    fn drop(&mut self) {
        CLIPS.with(|clips| {
            clips.borrow_mut().pop();
        });
    }
}

impl Element for FeedbackClip {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let (x, y, w, h) = rect(bounds);
        CLIPS.with(|clips| clips.borrow_mut().push(rounded_rect(x, y, w, h, self.corners.resolve(w, h), 16)));
        let _scope = Scope;
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_is_intersected_with_container_corners_and_scope_is_restored() {
        let container = rounded_rect(0.0, 0.0, 360.0, 344.0, Corners::all(12.0), 16);
        CLIPS.with(|c| c.borrow_mut().push(container.clone()));
        {
            let _scope = Scope;
            for y in [0.0, 288.0] {
                let row = rounded_rect(0.0, y, 360.0, 56.0, Corners::all(0.0), 1);
                let result = polygon(&row);
                assert_ne!(result, row);
                assert!(result.iter().all(|&(x, _)| (0.0..=360.0).contains(&x)));
                if y == 0.0 {
                    assert!(!result.contains(&(0.0, y)));
                } else {
                    assert!(!result.contains(&(360.0, y + 56.0)));
                }
            }
        }
        assert!(!active());
    }
}
