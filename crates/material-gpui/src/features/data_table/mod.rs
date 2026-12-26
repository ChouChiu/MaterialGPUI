//! Data Table: sortable columns, selectable rows with tri-state header checkbox and pagination
//!
//! Extended component originating from MD2 and Flutter Material (no official M3 component spec
//! page); color roles and motion follow the active theme.
//! Flutter reference: <https://github.com/flutter/flutter/blob/3.50.3/packages/flutter/lib/src/material/data_table.dart>

mod style;

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::core::motion::{TimedSpec, curve, settle};
use crate::core::theme::ActiveTheme;
use crate::core::tokens::{ColorRole, Corners, MotionKey, TypeRole};
use crate::features::checkbox::{CheckState, Checkbox};
use crate::features::divider::Divider;
use crate::features::icon_button::IconButton;
use crate::shared::feedback_clip;
use crate::shared::icon::Icon;
use crate::shared::interaction::{Outline, Surface, child_id, interactive, outline_layer, round};
use crate::shared::scroll::SmoothScroll;
use crate::shared::text::Typeset;
use crate::shared::tween::DualTrack;

use style::*;

/// Callback fired when a sortable column header is clicked: `(column_index, ascending)`
pub type SortHandler = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;
/// Callback fired when a row's checkbox is toggled: `(row_index, selected)`
pub type RowSelectHandler = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;
/// Callback fired when the header select-all checkbox is toggled: `select_all`
pub type SelectAllHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// Callback fired when pagination page changes: `new_page_index`
pub type PageChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Column specification for [`DataTable`]
pub struct DataColumn {
    pub label: SharedString,
    pub numeric: bool,
    pub sortable: bool,
    pub min_width: f32,
}

impl DataColumn {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), numeric: false, sortable: false, min_width: DEFAULT_COL_MIN_WIDTH }
    }

    pub fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }

    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
}

/// One cell inside a [`DataRow`]
pub enum DataCell {
    Text(SharedString),
    Element(AnyElement),
}

impl From<&str> for DataCell {
    fn from(s: &str) -> Self {
        Self::Text(s.to_string().into())
    }
}

impl From<String> for DataCell {
    fn from(s: String) -> Self {
        Self::Text(s.into())
    }
}

impl From<SharedString> for DataCell {
    fn from(s: SharedString) -> Self {
        Self::Text(s)
    }
}

/// One data row in a [`DataTable`]
pub struct DataRow {
    pub cells: Vec<DataCell>,
    pub selected: bool,
}

impl DataRow {
    pub fn new(cells: impl IntoIterator<Item = impl Into<DataCell>>) -> Self {
        Self { cells: cells.into_iter().map(Into::into).collect(), selected: false }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// Optional pagination configuration matching Flutter `PaginatedDataTable`
#[derive(Debug, Clone, Copy)]
pub struct Pagination {
    pub page: usize,
    pub rows_per_page: usize,
    pub total_rows: usize,
}

impl Pagination {
    pub fn new(page: usize, rows_per_page: usize, total_rows: usize) -> Self {
        Self { page, rows_per_page: rows_per_page.max(1), total_rows }
    }

    pub fn page_count(&self) -> usize {
        self.total_rows.div_ceil(self.rows_per_page).max(1)
    }

    pub fn range(&self) -> (usize, usize) {
        if self.total_rows == 0 {
            return (0, 0);
        }
        let start = (self.page * self.rows_per_page).min(self.total_rows);
        let end = (start + self.rows_per_page).min(self.total_rows);
        (start, end)
    }
}

/// Material data table with column sorting, row selection checkboxes and optional pagination
#[derive(IntoElement)]
pub struct DataTable {
    id: ElementId,
    columns: Vec<DataColumn>,
    rows: Vec<DataRow>,
    selectable: bool,
    sort_column: Option<usize>,
    sort_ascending: bool,
    pagination: Option<Pagination>,
    on_sort: Option<SortHandler>,
    on_row_select: Option<RowSelectHandler>,
    on_select_all: Option<SelectAllHandler>,
    on_page_change: Option<PageChangeHandler>,
}

impl DataTable {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: Vec::new(),
            rows: Vec::new(),
            selectable: false,
            sort_column: None,
            sort_ascending: true,
            pagination: None,
            on_sort: None,
            on_row_select: None,
            on_select_all: None,
            on_page_change: None,
        }
    }

    pub fn column(mut self, col: DataColumn) -> Self {
        self.columns.push(col);
        self
    }

    pub fn columns(mut self, cols: impl IntoIterator<Item = DataColumn>) -> Self {
        self.columns.extend(cols);
        self
    }

    pub fn row(mut self, row: DataRow) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = DataRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    pub fn sort(mut self, column: Option<usize>, ascending: bool) -> Self {
        self.sort_column = column;
        self.sort_ascending = ascending;
        self
    }

    pub fn pagination(mut self, pagination: Pagination) -> Self {
        self.pagination = Some(pagination);
        self
    }

    pub fn on_sort(mut self, f: impl Fn(usize, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }

    pub fn on_row_select(mut self, f: impl Fn(usize, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_row_select = Some(Rc::new(f));
        self
    }

    pub fn on_select_all(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_select_all = Some(Rc::new(f));
        self
    }

    pub fn on_page_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_page_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for DataTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        let style = theme.style;
        let typo = &theme.typography;

        let selected_count = self.rows.iter().filter(|r| r.selected).count();
        let all_state = if selected_count == 0 {
            CheckState::Unchecked
        } else if selected_count == self.rows.len() {
            CheckState::Checked
        } else {
            CheckState::Indeterminate
        };

        let mut header =
            div().id(child_id(&self.id, "header")).role(gpui::Role::Row).flex().items_center().w_full().min_h(px(HEADER_HEIGHT));
        if self.selectable {
            let next_all = all_state != CheckState::Checked;
            let mut cb = Checkbox::new(child_id(&self.id, "select-all"), all_state).accessible_label("Select all rows");
            if let Some(f) = self.on_select_all.clone() {
                cb = cb.on_click(move |_, w, cx| f(next_all, w, cx));
            }
            header = header.child(div().flex().flex_none().items_center().justify_center().w(px(CHECKBOX_COL_WIDTH)).child(cb));
        }

        let sort_spec = TimedSpec::symmetric(SORT_ANIM_MS, curve::FAST_OUT_SLOW_IN);
        for (i, col) in self.columns.iter().enumerate() {
            let active = self.sort_column == Some(i);
            let arrow_target = if active && !self.sort_ascending { 1.0 } else { 0.0 };
            let arrow_anim = window.use_keyed_state(child_id(&self.id, format!("sort-{i}")), cx, |_, _| DualTrack::at(arrow_target));
            if arrow_anim.update(cx, |s, cx| s.advance(style, arrow_target, MotionKey::FastSpatial, settle::PROGRESS, sort_spec, cx)) {
                window.request_animation_frame();
            }
            let rot = std::f32::consts::PI * arrow_anim.read(cx).value().clamp(0.0, 1.0);
            let col_id = child_id(&self.id, format!("col-{i}"));
            let mut cell = div()
                .id(col_id.clone())
                .role(gpui::Role::ColumnHeader)
                .aria_label(col.label.clone())
                .flex()
                .flex_1()
                .min_w(px(col.min_width))
                .h(px(HEADER_HEIGHT))
                .items_center()
                .gap(px(SORT_ICON_GAP))
                .px(px(CELL_HORIZONTAL_PADDING))
                .text_color(theme.color(HEADER_TEXT_COLOR))
                .typeset(TypeRole::TitleSmall, typo);
            if col.numeric {
                cell = cell.justify_end();
            }
            let icon = active.then(|| Icon::new("arrow_upward").size(SORT_ICON_SIZE).color(theme.color(HEADER_TEXT_COLOR)).rotation(rot));
            if col.numeric {
                cell = cell.children(icon).child(col.label.clone());
            } else {
                cell = cell.child(col.label.clone()).children(icon);
            }
            if col.sortable
                && let Some(on_sort) = self.on_sort.clone()
            {
                let next_asc = if active { !self.sort_ascending } else { true };
                let cell = cell.cursor_pointer().on_click(move |_: &ClickEvent, w, cx| on_sort(i, next_asc, w, cx));
                let surface = Surface {
                    style,
                    layer: theme.color(HEADER_TEXT_COLOR),
                    corners: Corners::all(0.0),
                    pressed: None,
                    height: HEADER_HEIGHT,
                    disabled: false,
                    focus_ring: Some(theme.color(ColorRole::Secondary)),
                    elevation: None,
                    outline: None,
                };
                header = header.child(interactive(cell, col_id, surface, window, cx));
            } else {
                header = header.child(cell);
            }
        }

        let mut body = div().flex().flex_col().w_full().child(header).child(Divider::horizontal());
        let row_count = self.rows.len();
        let has_pagination = self.pagination.is_some();
        let outer_r = CONTAINER_SHAPE.corners().top_start;
        for (r_idx, row) in self.rows.into_iter().enumerate() {
            let row_id = child_id(&self.id, format!("row-{r_idx}"));
            let bg = if row.selected { theme.color(SELECTED_ROW_COLOR).opacity(SELECTED_ROW_OPACITY) } else { gpui::transparent_black() };
            let is_last_without_footer = !has_pagination && r_idx + 1 == row_count;
            let row_corners = if is_last_without_footer { Corners::new(0.0, 0.0, outer_r, outer_r) } else { Corners::all(0.0) };
            let mut line = div().id(row_id.clone()).role(gpui::Role::Row).flex().items_center().w_full().min_h(px(ROW_HEIGHT)).bg(bg);
            if self.selectable {
                let next = !row.selected;
                let mut cb = Checkbox::checked(child_id(&row_id, "cb"), row.selected).accessible_label(format!("Select row {}", r_idx + 1));
                if let Some(f) = self.on_row_select.clone() {
                    cb = cb.on_click(move |_, w, cx| f(r_idx, next, w, cx));
                }
                line = line.child(div().flex().flex_none().items_center().justify_center().w(px(CHECKBOX_COL_WIDTH)).child(cb));
            }
            for (c_idx, cell) in row.cells.into_iter().enumerate() {
                let (numeric, min_w) = self.columns.get(c_idx).map_or((false, DEFAULT_COL_MIN_WIDTH), |c| (c.numeric, c.min_width));
                let mut box_ = div()
                    .id(child_id(&row_id, format!("cell-{c_idx}")))
                    .role(gpui::Role::Cell)
                    .flex()
                    .flex_1()
                    .min_w(px(min_w))
                    .items_center()
                    .px(px(CELL_HORIZONTAL_PADDING))
                    .text_color(theme.color(CELL_TEXT_COLOR))
                    .typeset(TypeRole::BodyMedium, typo);
                if numeric {
                    box_ = box_.justify_end();
                }
                box_ = match cell {
                    DataCell::Text(t) => box_.child(t),
                    DataCell::Element(e) => box_.child(e),
                };
                line = line.child(box_);
            }
            if self.selectable
                && let Some(f) = self.on_row_select.clone()
            {
                let next = !row.selected;
                let line = line.cursor_pointer().on_click(move |_, w, cx| f(r_idx, next, w, cx));
                let surface = Surface {
                    style,
                    layer: theme.color(CELL_TEXT_COLOR),
                    corners: row_corners,
                    pressed: None,
                    height: ROW_HEIGHT,
                    disabled: false,
                    focus_ring: Some(theme.color(ColorRole::Secondary)),
                    elevation: None,
                    outline: None,
                };
                body = body.child(interactive(line, row_id, surface, window, cx));
            } else {
                body = body.child(round(line, row_corners));
            }
            if r_idx + 1 < row_count {
                body = body.child(Divider::horizontal());
            }
        }

        let mut table = div()
            .id(self.id.clone())
            .role(gpui::Role::Table)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .bg(theme.color(CONTAINER_COLOR))
            .overflow_hidden()
            .child(SmoothScroll::horizontal(child_id(&self.id, "hscroll")).child(body));

        if let Some(p) = self.pagination {
            let (start, end) = p.range();
            let pages = p.page_count();
            let range_text = if p.total_rows == 0 { "0 of 0".to_string() } else { format!("{}–{} of {}", start + 1, end, p.total_rows) };
            let mut prev = IconButton::standard(child_id(&self.id, "prev-page"), "chevron_left")
                .accessible_label("Previous page")
                .disabled(p.page == 0);
            let mut next = IconButton::standard(child_id(&self.id, "next-page"), "chevron_right")
                .accessible_label("Next page")
                .disabled(p.page + 1 >= pages);
            if let Some(cb) = self.on_page_change {
                let cb_prev = cb.clone();
                if p.page > 0 {
                    prev = prev.on_click(move |_, w, cx| cb_prev(p.page - 1, w, cx));
                }
                if p.page + 1 < pages {
                    next = next.on_click(move |_, w, cx| cb(p.page + 1, w, cx));
                }
            }
            table = table.child(Divider::horizontal()).child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(FOOTER_GAP))
                    .h(px(FOOTER_HEIGHT))
                    .px(px(CELL_HORIZONTAL_PADDING))
                    .text_color(theme.color(SECONDARY_TEXT_COLOR))
                    .typeset(TypeRole::BodySmall, typo)
                    .child(range_text)
                    .child(prev)
                    .child(next),
            );
        }

        let outline = Outline::new(theme.color(BORDER_COLOR), OUTLINE_WIDTH);
        feedback_clip::rounded(
            CONTAINER_SHAPE.corners(),
            round(table, CONTAINER_SHAPE.corners()).child(outline_layer(CONTAINER_SHAPE.corners(), outline)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_computes_bounds_cleanly() {
        let p = Pagination::new(1, 5, 12);
        assert_eq!(p.page_count(), 3);
        assert_eq!(p.range(), (5, 10));
        let last = Pagination::new(2, 5, 12);
        assert_eq!(last.range(), (10, 12));
    }
}
