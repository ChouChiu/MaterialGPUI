//! Common accessible range for progress and loading indicators

use gpui::{Div, ElementId, InteractiveElement, Role, SharedString, Stateful, StatefulInteractiveElement, div};

/// Interpret NaN as unknown progress, and keep numeric progress in range
pub(crate) fn fraction(value: f32) -> Option<f32> {
    (!value.is_nan()).then(|| value.clamp(0.0, 1.0))
}

pub(crate) fn indicator(id: ElementId, value: Option<f32>, label: Option<SharedString>) -> Stateful<Div> {
    let mut el = div().id(id).role(Role::ProgressIndicator);
    if let Some(label) = label {
        el = el.aria_label(label);
    }
    if let Some(v) = value {
        el = el.aria_min_numeric_value(0.0).aria_max_numeric_value(100.0).aria_numeric_value(f64::from((v * 100.0).round()));
    }
    el
}
