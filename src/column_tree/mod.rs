mod keys;
mod lines;
mod row;
mod sections;
#[cfg(test)]
mod tests;

use std::{fmt, rc::Rc};

use ely_core::theme::{ActiveTheme as _, ControlSize, TextSize};
use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, IntoElement, Pixels, Point, RenderOnce, Role,
    ScrollStrategy, SharedString, StyleRefinement, UniformListScrollHandle, Window, div,
    prelude::*, uniform_list,
};

use self::{
    keys::Move,
    sections::{Held, Item},
};

pub use self::sections::Sections;

type Content = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;
type Behind = Rc<dyn Fn(usize, &mut Window, &mut App) -> Option<AnyElement>>;
type Cells = Rc<dyn Fn(usize, usize, &mut Window, &mut App) -> AnyElement>;
type Head = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OnRow = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type OnSecondary = Rc<dyn Fn(usize, Point<Pixels>, &mut Window, &mut App)>;
type Chosen = Rc<dyn Fn(usize) -> bool>;
type OnHover = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;
type OnToggle = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;

/// One visible row of a [`ColumnTree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    key: SharedString,
    name: SharedString,
    depth: usize,
    open: Option<bool>,
}

impl TreeRow {
    /// A row that does not open, `depth` levels down. `key` identifies it among
    /// all rows; `name` is what assistive technology reads.
    pub fn leaf(key: impl Into<SharedString>, name: impl Into<SharedString>, depth: usize) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            depth,
            open: None,
        }
    }

    /// A row that opens, and whether it is open. The rows under an open one
    /// follow it.
    pub fn branch(
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        depth: usize,
        open: bool,
    ) -> Self {
        Self {
            open: Some(open),
            ..Self::leaf(key, name, depth)
        }
    }
}

/// Where a column sets its title and cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// At the start.
    #[default]
    Start,
    /// At the end, as numbers sit.
    End,
}

/// A column of fixed width. Its style applies to its title.
#[derive(Clone)]
pub struct Column {
    title: SharedString,
    head: Option<Head>,
    width: Pixels,
    align: Align,
    style: StyleRefinement,
}

impl Column {
    /// A column titled `title`, `width` wide.
    pub fn new(title: impl Into<SharedString>, width: impl Into<Pixels>) -> Self {
        Self {
            title: title.into(),
            head: None,
            width: width.into(),
            align: Align::Start,
            style: StyleRefinement::default(),
        }
    }

    /// Draws what stands for its title, such as a button that sorts by it.
    pub fn head(mut self, head: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.head = Some(Rc::new(head));
        self
    }

    /// Where its title and cells sit.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// A box as wide as the column.
    fn sized(&self) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .w(self.width)
            .h_full()
            .overflow_hidden()
            .when(self.align == Align::End, |cell| cell.justify_end())
    }
}

impl fmt::Debug for Column {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Column")
            .field("title", &self.title)
            .field("head", &self.head.is_some())
            .field("width", &self.width)
            .field("align", &self.align)
            .field("style", &self.style)
            .finish()
    }
}

impl Styled for Column {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Ely's tree with columns, controlled by its owner.
///
/// Ely's `Tree` keeps what is open to itself and draws one label a row. This
/// one takes the visible rows with their depth, draws whatever the owner puts
/// in each row and column, and reports every press. Lines join each row to its
/// parent. The owner keeps what is open and selected, so rows can come and go
/// between frames without losing either.
///
/// Only rows in view are drawn. Give it a height.
///
/// ```
/// use gpui::{IntoElement, ParentElement, Styled, div, px};
/// use gpui_components::{Column, ColumnTree, TreeRow};
///
/// let rows = [
///     TreeRow::branch("src", "src", 0, true),
///     TreeRow::leaf("main", "main.rs", 1),
/// ];
/// let names = ["src", "main.rs"];
/// let sizes = ["2 KB", "1 KB"];
/// let tree = ColumnTree::new("files", rows)
///     .title("Name", |title| title)
///     .columns([Column::new("Size", px(80.))])
///     .label(move |row, _, _| div().child(names[row]).into_any_element())
///     .cell(move |row, _, _, _| div().child(sizes[row]).into_any_element())
///     .selected(Some(1))
///     .on_toggle(|_row, _open, _, _| {})
///     .h(px(320.));
/// ```
#[derive(IntoElement)]
pub struct ColumnTree {
    id: ElementId,
    base: Div,
    rows: Rc<[TreeRow]>,
    title: Option<Div>,
    columns: Rc<[Column]>,
    label: Option<Content>,
    cell: Option<Cells>,
    leading: Option<(Pixels, Content)>,
    sections: Option<Held>,
    behind: Option<Behind>,
    selected: Option<usize>,
    also_selected: Option<Chosen>,
    row_height: Option<Pixels>,
    flush_start: bool,
    scroll: Option<UniformListScrollHandle>,
    focus: Option<FocusHandle>,
    on_select: Option<OnRow>,
    on_toggle: Option<OnToggle>,
    on_activate: Option<OnRow>,
    activates_branches: bool,
    on_secondary: Option<OnSecondary>,
    on_hover: Option<OnHover>,
}

impl ColumnTree {
    /// A tree under `id` of the visible `rows`, depth first.
    pub fn new(id: impl Into<ElementId>, rows: impl Into<Rc<[TreeRow]>>) -> Self {
        Self {
            id: id.into(),
            base: div(),
            rows: rows.into(),
            title: None,
            columns: Rc::new([]),
            label: None,
            cell: None,
            leading: None,
            sections: None,
            behind: None,
            selected: None,
            also_selected: None,
            row_height: None,
            flush_start: false,
            scroll: None,
            focus: None,
            on_select: None,
            on_toggle: None,
            on_activate: None,
            activates_branches: false,
            on_secondary: None,
            on_hover: None,
        }
    }

    /// Shows a header, with this title over the tree and each column's own.
    pub fn title(mut self, title: impl Into<SharedString>, style: impl FnOnce(Div) -> Div) -> Self {
        self.title = Some(style(div().child(title.into())));
        self
    }

    /// Start rows at the edge of an already padded container. A flat list of
    /// leaves also gives the space for disclosure arrows back to its labels.
    pub fn flush_start(mut self) -> Self {
        self.flush_start = true;
        self
    }

    /// The columns after the tree, which takes the width they leave.
    pub fn columns(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    /// Draws a row's label, after its chevron. A row without one shows its
    /// name.
    pub fn label(
        mut self,
        label: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.label = Some(Rc::new(label));
        self
    }

    /// Draws a cell, given its row and its column.
    pub fn cell(
        mut self,
        cell: impl Fn(usize, usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.cell = Some(Rc::new(cell));
        self
    }

    /// Draws something before each row's tree, such as a cursor, in a space
    /// `width` wide.
    pub fn leading(
        mut self,
        width: impl Into<Pixels>,
        leading: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.leading = Some((width.into(), Rc::new(leading)));
        self
    }

    /// Divides the rows into sections, each with a header that `header` draws, given
    /// the row that starts the section and whether it is held at the top. The held
    /// one is `bar` tall and drawn over the rows, so it fills itself.
    pub fn sections(
        mut self,
        sections: Sections,
        bar: impl Into<Pixels>,
        header: impl Fn(usize, bool, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.sections = (!sections.is_empty()).then(|| Held {
            sections,
            bar: bar.into(),
            header: Rc::new(header),
        });
        self
    }

    /// Draws something behind what some rows hold, as large as the row and over
    /// its own fill.
    pub fn behind(
        mut self,
        behind: impl Fn(usize, &mut Window, &mut App) -> Option<AnyElement> + 'static,
    ) -> Self {
        self.behind = Some(Rc::new(behind));
        self
    }

    /// The row chosen.
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = row;
        self
    }

    /// Whether a row is chosen along with [`Self::selected`], which the keyboard
    /// moves from.
    pub fn also_selected(mut self, chosen: impl Fn(usize) -> bool + 'static) -> Self {
        self.also_selected = Some(Rc::new(chosen));
        self
    }

    /// How tall the header and each row are; the theme's control height unless
    /// set.
    pub fn row_height(mut self, height: impl Into<Pixels>) -> Self {
        self.row_height = Some(height.into());
        self
    }

    /// Tracks the list's scroll, so the owner can read and move it.
    pub fn track_scroll(mut self, scroll: &UniformListScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }

    /// Takes the keyboard while `focus` has it, and takes focus when pressed.
    /// Up, Down, Home, End, Page Up and Page Down select; Right opens a row or
    /// steps into it; Left closes it or climbs; Enter toggles a branch or
    /// activates a leaf. Without it, keys stay with the owner.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// Gets a row that was pressed or that the keyboard moved to. The window's
    /// modifiers tell a press that extends what is chosen.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Gets a branch and whether to open it, from its chevron, a double press
    /// or the keyboard.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Gets a leaf that was pressed twice, or Enter on one.
    pub fn on_activate(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }

    /// Whether a branch pressed twice is activated as a leaf is, rather than opened or
    /// closed, which its chevron still does.
    pub fn activates_branches(mut self, activates: bool) -> Self {
        self.activates_branches = activates;
        self
    }

    /// Gets a row pressed with the secondary button, and where in the window,
    /// as for a menu. It does not select the row.
    pub fn on_secondary(
        mut self,
        handler: impl Fn(usize, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_secondary = Some(Rc::new(handler));
        self
    }
}

impl ColumnTree {
    /// Gets a row the pointer comes over, with `true`, or leaves. A row left for
    /// another one may be told after that one.
    pub fn on_hover(
        mut self,
        handler: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover = Some(Rc::new(handler));
        self
    }
}

impl Styled for ColumnTree {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for ColumnTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let height = self.row_height.unwrap_or_else(|| {
            theme
                .control_height(ControlSize::Md)
                .to_pixels(window.rem_size())
        });
        let text_size = theme.text_size(TextSize::Sm);
        let state = window.use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| {
            UniformListScrollHandle::new()
        });
        let scroll = self.scroll.unwrap_or_else(|| state.read(cx).clone());
        let leading = self.leading.as_ref().map(|(width, _)| *width);
        let (sections, held) = match &self.sections {
            Some(held) => (held.sections.clone(), Some((held.bar, held.header.clone()))),
            None => Default::default(),
        };
        let bar = held.as_ref().map_or(Pixels::ZERO, |(bar, _)| *bar);
        let header = self
            .title
            .map(|title| header(title, leading, &self.columns, height, window, cx));
        let toggle: OnToggle = self.on_toggle.unwrap_or_else(|| Rc::new(|_, _, _, _| {}));
        let select: OnRow = self.on_select.unwrap_or_else(|| Rc::new(|_, _, _| {}));
        let activate: OnRow = {
            let (rows, toggle) = (self.rows.clone(), toggle.clone());
            let (on_activate, branches) = (self.on_activate, self.activates_branches);
            Rc::new(move |at, window, cx| match (rows[at].open, &on_activate) {
                (Some(open), _) if !branches => toggle(at, !open, window, cx),
                (_, Some(on_activate)) => on_activate(at, window, cx),
                (_, None) => {}
            })
        };
        let drawn = row::Rows {
            id: self.id.clone(),
            flush_start: self.flush_start,
            outline: !self.flush_start
                || self
                    .rows
                    .iter()
                    .any(|row| row.open.is_some() || row.depth > 0),
            rows: self.rows.clone(),
            columns: self.columns,
            label: self.label,
            cell: self.cell,
            leading: self.leading,
            behind: self.behind,
            selected: self.selected,
            also_selected: self.also_selected,
            height,
            select: select.clone(),
            toggle: toggle.clone(),
            activate: activate.clone(),
            secondary: self.on_secondary,
            hover: self.on_hover,
        };
        let list = uniform_list(
            (self.id.clone(), "rows"),
            sections.places(self.rows.len()),
            {
                let sections = sections.clone();
                move |range, window, cx| {
                    range
                        .map(|place| match (sections.item(place), &held) {
                            (Item::Header(start), Some((_, header))) => div()
                                .debug_selector(move || format!("column-tree-header-{start}"))
                                .w_full()
                                .h(height)
                                .child(header(start, false, window, cx))
                                .into_any_element(),
                            (Item::Row(at) | Item::Header(at), _) => drawn.draw(at, window, cx),
                        })
                        .collect()
                }
            },
        )
        .track_scroll(&scroll)
        .flex_1()
        .min_h_0()
        .w_full()
        .pt(bar);
        let list = match self.sections {
            Some(held) => list.with_decoration(held),
            None => list,
        };
        let (rows, selected) = (self.rows, self.selected);
        self.base
            .id(self.id)
            .role(Role::Tree)
            .flex()
            .flex_col()
            .text_size(text_size)
            .when_some(self.focus, |tree, focus| {
                tree.track_focus(&focus)
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let page = page(&scroll, bar, height);
                        match keys::step(&rows, selected, event.keystroke.key.as_str(), page) {
                            Some(Move::To(to)) => {
                                select(to, window, cx);
                                scroll.scroll_to_item(sections.place(to), ScrollStrategy::Nearest);
                            }
                            Some(Move::Toggle(at, open)) => toggle(at, open, window, cx),
                            Some(Move::Activate(at)) => activate(at, window, cx),
                            None => return,
                        }
                        cx.stop_propagation();
                    })
            })
            .children(header)
            .child(list)
    }
}

/// Rows a page holds: those in view, or one before the first frame.
fn page(scroll: &UniformListScrollHandle, bar: Pixels, height: Pixels) -> usize {
    let view = scroll.0.borrow().base_handle.bounds().size.height - bar;
    ((view / height).floor() as usize).max(1)
}

/// The titles, over the columns they name.
fn header(
    title: Div,
    leading: Option<Pixels>,
    columns: &[Column],
    height: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(height)
        .whitespace_nowrap()
        .child(div().flex_none().w(leading.unwrap_or_default()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(title.truncate()),
        )
        .children(columns.iter().map(|column| {
            let mut title = match &column.head {
                Some(head) => div().child(head(window, cx)),
                None => div().child(column.title.clone()),
            };
            *title.style() = column.style.clone();
            column.sized().child(title)
        }))
}
