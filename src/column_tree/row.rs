use std::rc::Rc;

use ely_core::{
    primitives::Disclosure,
    theme::{ActiveTheme as _, Radius},
    typography::Ellipsis,
};
use gpui::{
    AnyElement, App, ElementId, IntoElement, MouseButton, Pixels, Role, Window, div, prelude::*,
};

use super::{
    Behind, Cells, Chosen, Column, Content, OnHover, OnRow, OnSecondary, OnToggle, TreeRow, lines,
};

/// What drawing rows needs, shared by every range the list asks for.
pub(super) struct Rows {
    pub id: ElementId,
    pub flush_start: bool,
    pub outline: bool,
    pub rows: Rc<[TreeRow]>,
    pub columns: Rc<[Column]>,
    pub label: Option<Content>,
    pub cell: Option<Cells>,
    pub leading: Option<(Pixels, Content)>,
    pub behind: Option<Behind>,
    pub selected: Option<usize>,
    pub also_selected: Option<Chosen>,
    pub height: Pixels,
    pub select: OnRow,
    pub toggle: OnToggle,
    pub activate: OnRow,
    pub secondary: Option<OnSecondary>,
    pub hover: Option<OnHover>,
}

impl Rows {
    pub fn draw(&self, at: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let row = &self.rows[at];
        let leading = self
            .leading
            .as_ref()
            .map(|(width, leading)| div().flex_none().w(*width).child(leading(at, window, cx)));
        let behind = self.behind.as_ref().and_then(|behind| {
            let place = div().absolute().inset_0();
            Some(place.child(behind(at, window, cx)?))
        });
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
        let also = self.also_selected.as_ref();
        let selected = self.selected == Some(at) || also.is_some_and(|chosen| chosen(at));
        let theme = cx.theme();
        let colors = &theme.colors;
        let (select, activate) = (self.select.clone(), self.activate.clone());
        let (name, chosen) = (row.key.clone(), row.key.clone());
        div()
            .id((self.id.clone(), format!("row-{}", row.key)))
            .debug_selector(move || format!("column-tree-row-{name}"))
            .role(Role::TreeItem)
            .aria_label(row.name.clone())
            .aria_level(row.depth + 1)
            .aria_selected(selected)
            .when_some(row.open, |row, open| row.aria_expanded(open))
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(self.height)
            .rounded(theme.radius(Radius::Sm))
            .text_color(colors.fg)
            .when(selected, |row| row.bg(colors.active))
            .when(!selected, |row| row.hover(|style| style.bg(colors.hover)))
            .children(behind)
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
                    .pr_2()
                    .when(!self.flush_start, |cell| cell.pl_2())
                    .when(self.outline, |cell| {
                        cell.child(guides(&self.rows, at, self.flush_start, cx))
                            .child(self.chevron(at, cx))
                    })
                    .child(
                        div()
                            .when(selected, |label| {
                                label.debug_selector(move || format!("column-tree-chosen-{chosen}"))
                            })
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(label),
                    ),
            )
            .children(cells)
            .on_click(move |event, window, cx| {
                if event.click_count() == 2 {
                    activate(at, window, cx);
                } else {
                    select(at, window, cx);
                }
            })
            .when_some(self.hover.clone(), |row, hover| {
                row.on_hover(move |over, window, cx| hover(at, *over, window, cx))
            })
            .when_some(self.secondary.clone(), |row, secondary| {
                row.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    cx.stop_propagation();
                    secondary(at, event.position, window, cx);
                })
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

/// The lines that join a row to its parent and pass it by.
fn guides(rows: &[TreeRow], at: usize, flush_start: bool, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    // Translucent, so it shows as much on a selected row.
    let color = theme.colors.fg_subtle.opacity(0.45);
    let row = &rows[at];
    let branch = row.open.is_some();
    div()
        .absolute()
        .inset_0()
        .when(!flush_start, |lines| lines.pl_2())
        .flex()
        .children(
            lines::lines(rows, at)
                .into_iter()
                .enumerate()
                .map(|(level, line)| {
                    let slot = div().flex_none().w(theme.tree_indent()).h_full();
                    let Some(line) = line else {
                        return slot;
                    };
                    let name = row.key.clone();
                    slot.debug_selector(move || {
                        format!("column-tree-{}-{name}-{level}", line.name())
                    })
                    .child(lines::draw(line, branch, color))
                }),
        )
}
