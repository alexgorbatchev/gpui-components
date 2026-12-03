use std::cell::RefCell;

use gpui::{
    Bounds, Context, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Render, TestAppContext,
    VisualTestContext, point, px, size,
};

use super::*;

const HEIGHT: Pixels = px(20.);
const BAR: Pixels = px(6.);

#[derive(Clone, Debug, PartialEq)]
enum Heard {
    Select(usize),
    Toggle(usize, bool),
    Activate(usize),
    Secondary(usize, Point<Pixels>),
}

/// An owner with a fixed set of rows, which notes what it hears.
struct Owner {
    rows: Vec<TreeRow>,
    selected: Option<usize>,
    also: Vec<usize>,
    starts: Vec<usize>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    decorated: bool,
    activates: bool,
    flush: bool,
    heard: Rc<RefCell<Vec<Heard>>>,
    hovered: Rc<RefCell<Vec<(usize, bool)>>>,
}

impl Render for Owner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hear = |heard: &Rc<RefCell<Vec<Heard>>>| heard.clone();
        let (selects, toggles, activates, secondaries) = (
            hear(&self.heard),
            hear(&self.heard),
            hear(&self.heard),
            hear(&self.heard),
        );
        let (owner, also) = (cx.entity(), self.also.clone());
        let tree = ColumnTree::new("tree", self.rows.clone())
            .selected(self.selected)
            .also_selected(move |at| also.contains(&at))
            .row_height(HEIGHT)
            .when(self.flush, |tree| tree.flush_start())
            .track_focus(&self.focus)
            .track_scroll(&self.scroll)
            .on_select(move |at, _, cx| {
                selects.borrow_mut().push(Heard::Select(at));
                owner.update(cx, |owner, cx| {
                    owner.selected = Some(at);
                    cx.notify();
                });
            })
            .on_toggle(move |at, open, _, _| toggles.borrow_mut().push(Heard::Toggle(at, open)))
            .activates_branches(self.activates)
            .on_activate(move |at, _, _| activates.borrow_mut().push(Heard::Activate(at)))
            .on_secondary(move |at, position, _, _| {
                secondaries
                    .borrow_mut()
                    .push(Heard::Secondary(at, position))
            })
            .size_full();
        let hovers = self.hovered.clone();
        if !self.decorated {
            return tree;
        }
        tree.title("Name", |title| title)
            .columns([
                Column::new("Kind", px(60.)),
                Column::new("Size", px(40.))
                    .align(Align::End)
                    .opacity(0.5)
                    .head(|_, _| {
                        let head = div().debug_selector(|| "head".into());
                        head.size(px(20.)).into_any_element()
                    }),
            ])
            .leading(px(30.), |_, _, _| {
                div().debug_selector(|| "leading".into()).into_any_element()
            })
            .label(|at, _, _| {
                div()
                    .debug_selector(move || format!("label-{at}"))
                    .child(format!("row {at}"))
                    .into_any_element()
            })
            .on_hover(move |at, over, _, _| hovers.borrow_mut().push((at, over)))
            .behind(|at, _, _| {
                let fill = div().debug_selector(move || format!("behind-{at}"));
                (at == 1).then(|| fill.size_full().into_any_element())
            })
            .sections(
                Sections::new(self.starts.clone()),
                BAR,
                |start, held, _, _| {
                    let name = format!("header-{start}-{held}");
                    div()
                        .debug_selector(move || name.clone())
                        .size_full()
                        .into_any_element()
                },
            )
            .cell(|at, column, _, _| {
                div()
                    .debug_selector(move || format!("cell-{at}-{column}"))
                    .w(px(10.))
                    .child("x")
                    .into_any_element()
            })
    }
}

fn open(
    rows: Vec<TreeRow>,
    decorated: bool,
    cx: &mut TestAppContext,
) -> (
    Rc<RefCell<Vec<Heard>>>,
    gpui::Entity<Owner>,
    &mut VisualTestContext,
) {
    cx.update(ely_core::init_for_tests);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let notes = heard.clone();
    let (owner, cx) = cx.add_window_view(|_, cx| Owner {
        rows,
        selected: None,
        also: Vec::new(),
        starts: vec![0, 2],
        scroll: UniformListScrollHandle::new(),
        focus: cx.focus_handle(),
        decorated,
        activates: false,
        flush: false,
        heard: notes,
        hovered: Rc::default(),
    });
    cx.simulate_resize(size(px(400.), px(200.)));
    cx.run_until_parked();
    (heard, owner, cx)
}

fn sample() -> Vec<TreeRow> {
    vec![
        TreeRow::branch("a", "a", 0, true),
        TreeRow::branch("b", "b", 1, false),
        TreeRow::leaf("c", "c", 1),
        TreeRow::leaf("d", "d", 0),
    ]
}

fn leaves(count: usize) -> Vec<TreeRow> {
    (0..count)
        .map(|at| TreeRow::leaf(format!("k{at}"), format!("row {at}"), 0))
        .collect()
}

fn drawn(selector: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(selector.to_owned().leak())
}

fn press(selector: &str, times: usize, cx: &mut VisualTestContext) {
    let position = drawn(selector, cx).expect(selector).center();
    for click_count in 1..=times {
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count,
            ..Default::default()
        });
    }
}

#[gpui::test]
fn a_secondary_press_names_its_row_and_place(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(sample(), false, cx);
    // Chevrons and labels are the row's too.
    for (at, selector) in [(2, "column-tree-row-c"), (1, "column-tree-chevron-b")] {
        let position = drawn(selector, cx).expect(selector).center();
        cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::none());
        assert_eq!(heard.take(), [Heard::Secondary(at, position)]);
    }
}

#[gpui::test]
fn several_rows_can_be_chosen(cx: &mut TestAppContext) {
    let (_, owner, cx) = open(sample(), false, cx);
    let chosen = |cx: &mut VisualTestContext| {
        ["a", "b", "c", "d"].map(|key| drawn(&format!("column-tree-chosen-{key}"), cx).is_some())
    };
    assert_eq!(chosen(cx), [false; 4]);
    owner.update(cx, |owner, cx| {
        owner.selected = Some(0);
        owner.also = vec![2, 3];
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(chosen(cx), [true, false, true, true]);
    // The keyboard moves from the one row.
    let focus = owner.read_with(cx, |owner, _| owner.focus.clone());
    cx.update(|window, cx| window.focus(&focus, cx));
    cx.simulate_keystrokes("down");
    assert_eq!(owner.read_with(cx, |owner, _| owner.selected), Some(1));
}

#[gpui::test]
fn flush_rows_use_the_first_column_edge(cx: &mut TestAppContext) {
    let (_, owner, cx) = open(leaves(2), true, cx);
    owner.update(cx, |owner, cx| {
        owner.flush = true;
        cx.notify();
    });
    cx.run_until_parked();
    let edge = drawn("leading", cx).unwrap().right();
    assert_eq!(drawn("label-0", cx).unwrap().left(), edge);
    assert!(drawn("column-tree-chevron-k0", cx).is_none());

    owner.update(cx, |owner, cx| {
        owner.rows = sample();
        cx.notify();
    });
    cx.run_until_parked();
    let root = drawn("column-tree-chevron-a", cx).unwrap();
    let child = drawn("column-tree-chevron-b", cx).unwrap();
    assert_eq!(root.left(), edge);
    assert_eq!(child.left(), root.right());
    assert_eq!(
        drawn("column-tree-stem-a-0", cx).unwrap().center().x,
        root.center().x
    );
}

#[gpui::test]
fn lines_and_chevrons_follow_depth(cx: &mut TestAppContext) {
    let (_, _, cx) = open(sample(), false, cx);
    let root = drawn("column-tree-chevron-a", cx).unwrap();
    let child = drawn("column-tree-chevron-b", cx).unwrap();
    assert_eq!(child.left() - root.left(), root.size.width);
    // Each child joins its parent's line, which ends at the last.
    let line = |name: &str, cx: &mut VisualTestContext| drawn(&format!("column-tree-{name}"), cx);
    let stem = line("stem-a-0", cx).expect("a line starts under the parent");
    let fork = line("fork-b-0", cx).expect("the first child's goes on");
    let last = line("last-c-0", cx).expect("the last child's ends");
    assert_eq!((stem.left(), stem.bottom()), (fork.left(), fork.top()));
    assert_eq!((fork.left(), fork.bottom()), (last.left(), last.top()));
    assert_eq!(stem.center().x, root.center().x, "under the chevron");
    for name in ["through", "fork", "last", "stem"] {
        assert!(line(&format!("{name}-d-0"), cx).is_none(), "{name}");
    }
}

#[gpui::test]
fn presses_select_toggle_and_activate(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(sample(), false, cx);
    let hears = |selector: &str, times, expected: &[Heard], cx: &mut VisualTestContext| {
        press(selector, times, cx);
        assert_eq!(heard.take(), expected, "{selector}");
    };
    hears("column-tree-row-c", 1, &[Heard::Select(2)], cx);
    hears(
        "column-tree-row-c",
        2,
        &[Heard::Select(2), Heard::Activate(2)],
        cx,
    );
    hears(
        "column-tree-row-b",
        2,
        &[Heard::Select(1), Heard::Toggle(1, true)],
        cx,
    );
    hears("column-tree-chevron-a", 1, &[Heard::Toggle(0, false)], cx);
    hears("column-tree-chevron-b", 1, &[Heard::Toggle(1, true)], cx);
    // A leaf's empty chevron space is part of its row.
    hears("column-tree-chevron-d", 1, &[Heard::Select(3)], cx);
}

#[gpui::test]
fn branches_are_activated_where_that_is_wanted(cx: &mut TestAppContext) {
    let (heard, owner, cx) = open(sample(), false, cx);
    owner.update(cx, |owner, cx| {
        owner.activates = true;
        cx.notify();
    });
    cx.run_until_parked();
    press("column-tree-row-b", 2, cx);
    assert_eq!(heard.take(), [Heard::Select(1), Heard::Activate(1)]);
    press("column-tree-chevron-b", 1, cx);
    assert_eq!(heard.take(), [Heard::Toggle(1, true)]);
}

#[gpui::test]
fn a_press_dragged_away_does_nothing(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(sample(), false, cx);
    let chevron = drawn("column-tree-chevron-a", cx).unwrap().center();
    cx.simulate_mouse_down(chevron, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(
        point(px(390.), px(190.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(heard.take(), []);
}

#[gpui::test]
fn the_keyboard_works_once_focused(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(sample(), false, cx);
    cx.simulate_keystrokes("down");
    assert_eq!(heard.take(), [], "not focused");
    press("column-tree-row-a", 1, cx);
    heard.take();
    cx.simulate_keystrokes("down right down enter left left cmd-down q");
    assert_eq!(
        heard.take(),
        [
            Heard::Select(1),
            Heard::Toggle(1, true),
            Heard::Select(2),
            Heard::Activate(2),
            Heard::Select(0),
            Heard::Toggle(0, false),
        ]
    );
}

#[gpui::test]
fn only_rows_in_view_are_drawn_and_keys_bring_them_in(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(leaves(500), false, cx);
    assert!(drawn("column-tree-row-k9", cx).is_some());
    assert!(drawn("column-tree-row-k40", cx).is_none());
    press("column-tree-row-k0", 1, cx);
    heard.take();
    cx.simulate_keystrokes("pagedown");
    assert_eq!(
        heard.take(),
        [Heard::Select(10)],
        "a page is what is in view"
    );
    cx.simulate_keystrokes("end");
    let last = drawn("column-tree-row-k499", cx).expect("scrolled to");
    assert!(last.bottom() <= px(200.5), "{last:?}");
}

#[gpui::test]
fn the_wheel_scrolls(cx: &mut TestAppContext) {
    let (_, _, cx) = open(leaves(500), false, cx);
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(100.), px(100.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), -HEIGHT * 50.)),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(drawn("column-tree-row-k50", cx).is_some());
    assert!(drawn("column-tree-row-k0", cx).is_none());
}

#[gpui::test]
fn columns_line_up_and_the_tree_takes_the_rest(cx: &mut TestAppContext) {
    let (_, _, cx) = open(sample(), true, cx);
    let row = drawn("column-tree-row-a", cx).unwrap();
    assert_eq!(row.top(), HEIGHT + BAR, "under the header");
    assert_eq!(row.size, size(px(400.), HEIGHT));
    let (kind, number) = (
        drawn("cell-0-0", cx).unwrap(),
        drawn("cell-0-1", cx).unwrap(),
    );
    assert_eq!(kind.left(), px(300.), "at the column's start");
    assert_eq!(number.right(), px(400.), "at the column's end");
    assert_eq!(drawn("cell-2-0", cx).unwrap().left(), kind.left());
    let head = drawn("head", cx).expect("it stands for the title");
    assert_eq!(
        (head.right(), head.top()),
        (px(400.), (HEIGHT - px(20.)) / 2.)
    );
    assert!(drawn("leading", cx).is_some());
    let label = drawn("label-1", cx).unwrap();
    let chevron = drawn("column-tree-chevron-b", cx).unwrap();
    assert!(chevron.left() >= px(30.) && label.left() >= chevron.right());
}

#[gpui::test]
fn sections_have_headers_and_the_first_is_held(cx: &mut TestAppContext) {
    let (heard, owner, cx) = open(sample(), true, cx);
    let held = drawn("header-0-true", cx).expect("the first section's");
    assert_eq!(
        (held.top(), held.size.height),
        (HEIGHT, BAR),
        "under the titles"
    );
    assert!(
        drawn("header-0-false", cx).is_none(),
        "it is not among the rows"
    );
    let (b, header, c) = (
        drawn("column-tree-row-b", cx).unwrap(),
        drawn("header-2-false", cx).unwrap(),
        drawn("column-tree-row-c", cx).unwrap(),
    );
    assert_eq!((b.bottom(), header.bottom()), (header.top(), c.top()));
    assert_eq!(header.size, c.size);
    cx.simulate_click(header.center(), Modifiers::none());
    assert_eq!(heard.take(), [], "a header is no row");
    owner.update(cx, |owner, cx| {
        owner.starts = Vec::new();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(drawn("header-0-true", cx).is_none());
    let row = drawn("column-tree-row-a", cx).unwrap();
    assert_eq!(row.top(), HEIGHT, "nothing is kept free without sections");
}

#[gpui::test]
fn the_held_header_changes_as_rows_scroll_under_it(cx: &mut TestAppContext) {
    let (heard, owner, cx) = open(leaves(60), true, cx);
    owner.update(cx, |owner, cx| {
        owner.starts = vec![0, 10, 40];
        cx.notify();
    });
    cx.run_until_parked();
    let mut scroll = |rows: f32| {
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), -HEIGHT * rows)),
            ..Default::default()
        });
        cx.run_until_parked();
        ["header-0-true", "header-10-true", "header-40-true"]
            .map(|name| drawn(name, cx).map(|held| held.top()))
    };
    assert_eq!(scroll(5.), [Some(HEIGHT), None, None]);
    // Its header is among the rows no more than a moment later.
    assert_eq!(scroll(10.), [None, Some(HEIGHT), None]);
    assert_eq!(scroll(30.), [None, None, Some(HEIGHT)]);
    // A press on it is not one on the row under it.
    cx.simulate_click(point(px(60.), HEIGHT + px(3.)), Modifiers::none());
    assert_eq!(heard.take(), []);
    // Keys reveal rows past the headers.
    press("column-tree-row-k50", 1, cx);
    cx.simulate_keystrokes("end");
    let last = drawn("column-tree-row-k59", cx).expect("revealed");
    assert!(last.bottom() <= px(200.5), "{last:?}");
}

#[gpui::test]
fn what_is_behind_a_row_fills_it(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(sample(), true, cx);
    let row = drawn("column-tree-row-b", cx).unwrap();
    assert_eq!(drawn("behind-1", cx), Some(row));
    assert!(drawn("behind-0", cx).is_none());
    press("behind-1", 1, cx);
    assert_eq!(heard.take().last(), Some(&Heard::Select(1)));
}

#[gpui::test]
fn the_pointer_is_told_over_rows(cx: &mut TestAppContext) {
    let (_, owner, cx) = open(sample(), true, cx);
    let hovered = owner.read_with(cx, |owner, _| owner.hovered.clone());
    let mut hover = |selector: &str| {
        let at = drawn(selector, cx).expect(selector).center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        hovered.take()
    };
    assert_eq!(hover("column-tree-row-a"), [(0, true)]);
    assert!(hover("label-0").is_empty(), "still in the row");
    let mut moved = hover("column-tree-row-b");
    moved.sort_by_key(|(_, over)| *over);
    assert_eq!(moved, [(0, false), (1, true)]);
    let outside = point(px(200.), px(195.));
    cx.simulate_mouse_move(outside, None, Modifiers::none());
    assert_eq!(hovered.take(), [(1, false)]);
}

#[gpui::test]
fn a_page_leaves_out_the_held_header(cx: &mut TestAppContext) {
    let (heard, _, cx) = open(leaves(500), true, cx);
    press("column-tree-row-k0", 1, cx);
    heard.take();
    cx.simulate_keystrokes("pagedown");
    // The 174 that the titles and the bar leave of 200.
    assert_eq!(heard.take(), [Heard::Select(8)]);
}

#[gpui::test]
fn rows_can_leave_while_scrolled(cx: &mut TestAppContext) {
    let (_, owner, cx) = open(leaves(500), false, cx);
    press("column-tree-row-k0", 1, cx);
    cx.simulate_keystrokes("end");
    owner.update(cx, |owner, cx| {
        owner.rows = leaves(3);
        owner.selected = Some(2);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(drawn("column-tree-row-k0", cx).unwrap().top(), px(0.));
    cx.simulate_keystrokes("up");
    assert!(drawn("column-tree-row-k2", cx).is_some());
}

/// Everything a tree can go without.
struct Bare;

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ColumnTree::new("bare", sample())
            .columns([Column::new("Empty", px(50.))])
            .size_full()
    }
}

#[gpui::test]
fn a_tree_needs_nothing_but_rows(cx: &mut TestAppContext) {
    cx.update(ely_core::init_for_tests);
    let (_, cx) = cx.add_window_view(|_, _| Bare);
    cx.run_until_parked();
    press("column-tree-row-c", 2, cx);
    press("column-tree-chevron-a", 1, cx);
    let row = drawn("column-tree-row-a", cx).unwrap();
    assert!(row.size.height > px(0.), "the theme's height");
}

#[test]
fn a_column_tells_what_it_is() {
    let column = Column::new("Size", px(40.)).head(|_, _| div().into_any_element());
    let told = format!("{column:?}");
    assert!(
        told.contains("Size") && told.contains("head: true"),
        "{told}"
    );
}
