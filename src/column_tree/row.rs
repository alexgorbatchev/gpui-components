use std::rc::Rc;

use ely_core::{
    primitives::Disclosure,
    theme::{ActiveTheme as _, Radius},
    typography::Ellipsis,
};
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, Hsla, IntoElement, Pixels, Role, Window, canvas, div,
    fill, point, prelude::*, px, size,
};

use super::{Cells, Column, Content, OnRow, OnToggle, TreeRow};

/// What drawing rows needs, shared by every range the list asks for.
pub(super) struct Rows {
    pub id: ElementId,
    pub rows: Rc<[TreeRow]>,
    pub columns: Rc<[Column]>,
    pub label: Option<Content>,
    pub cell: Option<Cells>,
    pub leading: Option<(Pixels, Content)>,
    pub selected: Option<usize>,
    pub height: Pixels,
    pub select: OnRow,
    pub toggle: OnToggle,
    pub activate: OnRow,
}

impl Rows {
    pub fn draw(&self, at: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let row = &self.rows[at];
        let leading = self
            .leading
            .as_ref()
            .map(|(width, leading)| div().flex_none().w(*width).child(leading(at, window, cx)));
        let label = match &self.label {
            Some(label) => label(at, window, cx),
            None => Ellipsis::new(row.name.clone()).into_any_element(),
        };
        let cells: Vec<_> = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let cell = self.cell.as_ref().map(|cell| cell(at, index, window, cx));
                column.sized().children(cell)
            })
            .collect();
        let selected = self.selected == Some(at);
        let theme = cx.theme();
        let colors = &theme.colors;
        let (select, activate) = (self.select.clone(), self.activate.clone());
        let name = row.key.clone();
        div()
            .id((self.id.clone(), format!("row-{}", row.key)))
            .debug_selector(move || format!("column-tree-row-{name}"))
            .role(Role::TreeItem)
            .aria_label(row.name.clone())
            .aria_level(row.depth + 1)
            .aria_selected(selected)
            .when_some(row.open, |row, open| row.aria_expanded(open))
            .flex()
            .items_center()
            .w_full()
            .h(self.height)
            .rounded(theme.radius(Radius::Sm))
            .text_color(colors.fg)
            .when(selected, |row| row.bg(colors.active))
            .when(!selected, |row| row.hover(|style| style.bg(colors.hover)))
            .children(leading)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .h_full()
                    .px_2()
                    .child(guides(row, cx))
                    .child(self.chevron(at, cx))
                    .child(div().flex_1().min_w_0().overflow_hidden().child(label)),
            )
            .children(cells)
            .on_click(move |event, window, cx| {
                if event.click_count() == 2 {
                    activate(at, window, cx);
                } else {
                    select(at, window, cx);
                }
            })
            .into_any_element()
    }

    /// A row's indent and the space its chevron takes, whether it has one.
    fn chevron(&self, at: usize, cx: &App) -> impl IntoElement + use<> {
        let row = &self.rows[at];
        let indent = cx.theme().tree_indent();
        let toggle = self.toggle.clone();
        let name = row.key.clone();
        div()
            .id((self.id.clone(), format!("chevron-{}", row.key)))
            .debug_selector(move || format!("column-tree-chevron-{name}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(indent)
            .h_full()
            .ml(indent * row.depth as f32)
            .when_some(row.open, |slot, open| {
                slot.cursor_pointer()
                    .child(Disclosure::new(
                        (self.id.clone(), format!("disclosure-{}", row.key)),
                        open,
                    ))
                    .on_click(move |_, window, cx| {
                        // Its own press, not the row's.
                        cx.stop_propagation();
                        toggle(at, !open, window, cx);
                    })
            })
    }
}

/// A faint line down each level a row sits under.
fn guides(row: &TreeRow, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .absolute()
        .inset_0()
        .px_2()
        .flex()
        .children((0..row.depth).map(|level| {
            let name = row.key.clone();
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w(theme.tree_indent())
                .h_full()
                .child(
                    hairline(theme.colors.border)
                        .debug_selector(move || format!("column-tree-guide-{name}-{level}")),
                )
        }))
}

/// A vertical line one pixel wide, on whole device pixels: one that straddles
/// two can vanish.
fn hairline(color: Hsla) -> Div {
    div().w(px(1.)).h_full().child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let line = Bounds {
                    origin: point(snap(bounds.left(), window.scale_factor()), bounds.top()),
                    size: size(px(1.), bounds.size.height),
                };
                window.paint_quad(fill(line, color));
            },
        )
        .size_full(),
    )
}

/// The whole device pixel at or before `at`.
fn snap(at: Pixels, scale: f32) -> Pixels {
    (at * scale).floor() / scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_land_on_device_pixels() {
        assert_eq!(snap(px(12.7), 1.), px(12.));
        assert_eq!(snap(px(12.7), 2.), px(12.5));
        assert_eq!(snap(px(12.), 1.5), px(12.));
    }
}
