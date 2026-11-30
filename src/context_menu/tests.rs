use std::{cell::RefCell, rc::Rc, time::Duration};

use ely_core::{
    primitives::{FocusScope, IconName},
    theme::Theme,
};
use gpui::{
    Context, Element as _, FocusHandle, KeyUpEvent, Keystroke, Modifiers, Render, Role,
    TestAppContext, VisualTestContext, accesskit::Node, point, px, size,
};

use super::*;

const TIP: &str = "Asks the process to exit.";

/// An owner whose region opens a menu, and what it hears.
struct Owner {
    focus: FocusHandle,
    menu: Menu,
    /// A request, where the region does not open the menu itself.
    asked: Option<Option<(u64, Point<Pixels>)>>,
    above: Rc<RefCell<Vec<String>>>,
}

impl Render for Owner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let above = self.above.clone();
        let menu = ContextMenu::new("region", self.menu.clone());
        let menu = match self.asked {
            Some(asked) => menu.manual(asked),
            None => menu,
        };
        div()
            .size_full()
            .on_key_down(move |event, _, _| above.borrow_mut().push(event.keystroke.key.clone()))
            .child(
                FocusScope::new(&self.focus)
                    .size_full()
                    .child(menu.w(px(700.)).h(px(580.)).child(div().size_full())),
            )
    }
}

type Heard = Rc<RefCell<Vec<&'static str>>>;

fn run(heard: &Heard, label: &'static str) -> MenuItem {
    let heard = heard.clone();
    MenuItem::new(label).on_click(move |_, _| heard.borrow_mut().push(label))
}

/// Two submenus among plain rows.
fn menu(heard: &Heard) -> Menu {
    let item = |label| run(heard, label);
    let copy = Menu::new().item(item("Name")).item(item("Path"));
    let kill = Menu::new()
        .item(
            item("Terminate")
                .icon(IconName::X)
                .trailing("SIGTERM")
                .tooltip(TIP),
        )
        .item(item("Abort").trailing("SIGABRT").disabled(true))
        .item(item("Interrupt").trailing("SIGINT").tooltip("Stops it."))
        .separator()
        .item(item("Pause").trailing("SIGSTOP"));
    Menu::new()
        .item(item("Expand").tooltip("Opens the row."))
        .item(
            item("Gone")
                .disabled(true)
                .tooltip("It left.")
                .trailing("x"),
        )
        .separator()
        .item(MenuItem::submenu("Copy", copy).icon(IconName::Copy))
        .item(MenuItem::submenu("Kill", kill).tooltip("Sends a signal."))
        .item(item("Last"))
}

struct Desk<'a> {
    owner: Entity<Owner>,
    heard: Heard,
    cx: &'a mut VisualTestContext,
}

impl Desk<'_> {
    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    /// Presses and releases each key.
    fn type_keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            self.settle();
            let keystroke = Keystroke::parse(key).expect("a key");
            self.cx.simulate_event(KeyUpEvent { keystroke });
            self.settle();
        }
    }

    fn press(&mut self, button: MouseButton, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.cx.simulate_mouse_down(at, button, Modifiers::none());
        self.cx.simulate_mouse_up(at, button, Modifiers::none());
        self.settle();
    }

    fn open(&mut self, x: f32, y: f32) {
        self.press(MouseButton::Right, point(px(x), px(y)));
    }

    fn click(&mut self, label: &str) {
        let at = self.row(label).center();
        self.press(MouseButton::Left, at);
    }

    fn point(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.settle();
    }

    fn wait(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.settle();
    }

    fn find(&mut self, name: &str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(name.to_string().leak())
    }

    fn row(&mut self, label: &str) -> Bounds<Pixels> {
        let row = self.find(&format!("menu-row-{label}"));
        row.unwrap_or_else(|| panic!("no {label}"))
    }

    fn shows(&mut self, label: &str) -> bool {
        self.find(&format!("menu-row-{label}")).is_some()
    }

    fn tip(&mut self) -> Option<Bounds<Pixels>> {
        self.find("menu-tooltip")
    }

    fn heard(&mut self) -> Vec<&'static str> {
        self.heard.take()
    }

    /// Lets panels slide into place, which takes real time.
    fn slide(&mut self) {
        let time = self.cx.update(|_, cx| motion::duration(motion::FAST, cx));
        std::thread::sleep(time);
        self.settle();
    }

    /// Opens a submenu by resting on its row.
    fn rest_on(&mut self, label: &str) {
        let at = self.row(label).center();
        self.point(at);
        self.wait(aim::OPEN);
    }
}

fn desk_with(
    menu: impl FnOnce(&Heard) -> Menu,
    manual: bool,
    width: f32,
    cx: &mut TestAppContext,
) -> Desk<'_> {
    cx.update(ely_core::init_for_tests);
    let heard = Heard::default();
    let menu = menu(&heard);
    let (owner, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Owner {
            focus,
            menu,
            asked: manual.then_some(None),
            above: Rc::default(),
        }
    });
    cx.simulate_resize(size(px(width), px(600.)));
    let mut desk = Desk { owner, heard, cx };
    desk.settle();
    desk
}

fn desk(cx: &mut TestAppContext) -> Desk<'_> {
    desk_with(menu, false, 1200., cx)
}

#[gpui::test]
fn a_right_press_opens_the_menu_where_it_lands(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    assert!(!desk.shows("Expand"));
    desk.open(60., 80.);
    let panel = desk.find("menu-panel-0").expect("the menu");
    assert!((panel.left() - px(60.)).abs() < px(2.), "{panel:?}");
    assert!((panel.top() - px(80.)).abs() < px(2.), "{panel:?}");
    desk.open(300., 200.);
    let moved = desk.find("menu-panel-0").expect("the menu");
    assert!((moved.left() - px(300.)).abs() < px(2.), "{moved:?}");
    desk.click("Expand");
    assert_eq!(desk.heard(), ["Expand"]);
    assert!(!desk.shows("Expand"), "it closed");
}

#[gpui::test]
fn a_manual_menu_opens_only_from_its_owner(cx: &mut TestAppContext) {
    let mut desk = desk_with(menu, true, 1200., cx);
    desk.open(60., 80.);
    assert!(!desk.shows("Expand"), "a right press opens nothing");
    let ask = |desk: &mut Desk, number, x: f32| {
        let at = point(px(x), px(80.));
        desk.owner.update(desk.cx, |owner, cx| {
            owner.asked = Some(Some((number, at)));
            cx.notify();
        });
        desk.settle();
    };
    ask(&mut desk, 1, 60.);
    assert!(desk.shows("Expand"));
    desk.type_keys("escape");
    ask(&mut desk, 1, 60.);
    assert!(!desk.shows("Expand"), "each request opens once");
    ask(&mut desk, 2, 60.);
    ask(&mut desk, 3, 200.);
    let panel = desk.find("menu-panel-0").expect("the menu");
    assert!((panel.left() - px(200.)).abs() < px(2.), "it moved");
}

#[gpui::test]
fn the_keyboard_walks_past_disabled_rows_and_separators(cx: &mut TestAppContext) {
    for (keys, chosen) in [
        ("down enter", "Expand"),
        ("down down down down enter", "Last"),
        ("down down up space", "Expand"),
        ("up enter", "Last"),
        ("down up enter", "Last"),
        ("up down enter", "Expand"),
        ("end enter", "Last"),
        ("end home enter", "Expand"),
    ] {
        let mut desk = desk(cx);
        desk.open(60., 80.);
        desk.type_keys(keys);
        assert_eq!(desk.heard(), [chosen], "{keys}");
        assert!(!desk.shows("Expand"), "{keys}");
    }
}

#[gpui::test]
fn submenus_open_right_and_close_left(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.type_keys("up up right");
    assert!(desk.shows("Terminate"));
    desk.type_keys("left");
    assert!(!desk.shows("Terminate") && desk.shows("Kill"));
    desk.type_keys("left right right down down left right down enter");
    assert_eq!(desk.heard(), ["Interrupt"], "Abort is disabled");
    desk.open(60., 80.);
    desk.type_keys("up up enter end enter");
    assert_eq!(desk.heard(), ["Pause"], "Enter opens a submenu");
}

#[gpui::test]
fn escape_backs_out_one_level_then_closes(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.type_keys("up up right escape");
    assert!(desk.shows("Kill") && !desk.shows("Terminate"));
    desk.type_keys("escape");
    assert!(!desk.shows("Kill"));
    let above = desk.owner.read_with(desk.cx, |owner, _| owner.above.take());
    assert!(above.is_empty(), "the menu has the keys");
    desk.type_keys("escape");
    let above = desk.owner.read_with(desk.cx, |owner, _| owner.above.take());
    assert_eq!(above, ["escape"], "keys come back once it is closed");
}

#[gpui::test]
fn rows_are_chosen_when_the_key_is_let_go(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.type_keys("down");
    desk.cx.simulate_keystrokes("enter");
    desk.settle();
    assert!(desk.heard().is_empty() && desk.shows("Expand"));
    desk.type_keys("ctrl-enter shift-space");
    assert!(
        desk.heard().is_empty(),
        "keys with modifiers choose nothing"
    );
    desk.type_keys("enter");
    assert_eq!(desk.heard(), ["Expand"]);
    let above = desk.owner.read_with(desk.cx, |owner, _| owner.above.take());
    assert_eq!(above, ["enter", "space"], "those with modifiers");
}

#[gpui::test]
fn presses_outside_close_it(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    for (at, what) in [
        (point(px(1000.), px(590.)), "outside"),
        (point(px(650.), px(500.)), "in the region"),
    ] {
        desk.open(60., 80.);
        assert!(desk.shows("Expand"));
        desk.press(MouseButton::Left, at);
        assert!(!desk.shows("Expand"), "{what}");
    }
    desk.open(60., 80.);
    let panel = desk.find("menu-panel-0").expect("the menu");
    let edge = point(panel.left() + px(2.), panel.center().y);
    desk.press(MouseButton::Left, edge);
    assert!(desk.shows("Expand"), "its own edge");
    desk.click("Gone");
    assert!(desk.heard().is_empty() && desk.shows("Expand"), "disabled");
    desk.click("Kill");
    desk.click("Terminate");
    assert_eq!(desk.heard(), ["Terminate"]);
}

#[gpui::test]
fn it_closes_when_focus_goes_elsewhere(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    let focus = desk
        .owner
        .read_with(desk.cx, |owner, _| owner.focus.clone());
    desk.cx.update(|window, cx| window.focus(&focus, cx));
    desk.settle();
    assert!(!desk.shows("Expand"));
}

#[gpui::test]
fn rows_that_change_leave_the_menu_usable(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.type_keys("down down right");
    assert!(desk.shows("Name"));
    let replace = |desk: &mut Desk, menu: Menu| {
        desk.owner.update(desk.cx, |owner, cx| {
            owner.menu = menu;
            cx.notify();
        });
        desk.settle();
    };
    let other = run(&desk.heard, "Other");
    replace(&mut desk, Menu::new().item(other.clone()));
    assert!(desk.shows("Other") && !desk.shows("Name"));
    desk.type_keys("enter");
    assert!(desk.heard().is_empty(), "no mark is left");
    desk.type_keys("down");
    replace(&mut desk, Menu::new().item(other.clone().disabled(true)));
    desk.type_keys("enter down home");
    assert!(desk.heard().is_empty(), "nothing can be chosen");
    replace(&mut desk, Menu::new().item(other));
    desk.type_keys("down enter");
    assert_eq!(desk.heard(), ["Other"]);
}

#[gpui::test]
fn a_submenu_opens_after_the_pointer_rests(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    let copy = desk.row("Copy");
    desk.point(copy.center());
    assert!(!desk.shows("Name"), "not yet");
    desk.wait(aim::OPEN / 2);
    // Inside the panel, beside the row.
    desk.point(point(copy.left() - px(3.), copy.center().y));
    desk.wait(aim::OPEN);
    assert!(!desk.shows("Name"), "beside the row");
    desk.point(copy.center());
    desk.wait(aim::OPEN / 2);
    let gone = desk.row("Gone").center();
    desk.point(gone);
    desk.wait(aim::OPEN);
    assert!(!desk.shows("Name"), "on a disabled row");
    desk.rest_on("Copy");
    assert!(desk.shows("Name"));
    desk.slide();
    let name = desk.row("Name");
    let panel = desk.find("menu-panel-1").expect("the submenu");
    let parent = desk.find("menu-panel-0").expect("the menu");
    assert_eq!(panel.left(), parent.right() + GAP, "beside its border");
    assert_eq!(name.top(), copy.top(), "in line with the row");
    desk.click("Path");
    assert_eq!(desk.heard(), ["Path"]);
}

#[gpui::test]
fn aiming_at_a_submenu_holds_it_across_rows(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.rest_on("Copy");
    let kill = desk.row("Kill");
    let crossed = point(kill.right() - px(16.), kill.center().y);
    desk.point(crossed);
    desk.wait(aim::HOLD / 2);
    assert!(desk.shows("Name"), "crossing a row keeps it");
    let path = desk.row("Path").center();
    desk.point(path);
    desk.wait(aim::HOLD);
    assert!(desk.shows("Name") && !desk.shows("Terminate"), "reached");
    let copy = desk.row("Copy").center();
    desk.point(copy);
    desk.point(crossed);
    desk.wait(aim::HOLD);
    assert!(desk.shows("Terminate") && !desk.shows("Name"), "rested on");
    let copy = point(
        desk.row("Kill").left() + px(4.),
        desk.row("Copy").center().y,
    );
    let away = desk.row("Kill").center();
    desk.point(away);
    desk.point(copy);
    assert!(!desk.shows("Terminate"), "away from it switches at once");
}

#[gpui::test]
fn a_submenu_without_room_opens_on_the_left(cx: &mut TestAppContext) {
    let mut desk = desk_with(menu, false, 700., cx);
    desk.open(690., 80.);
    desk.rest_on("Kill");
    desk.slide();
    let parent = desk.find("menu-panel-0").expect("the menu");
    let sub = desk.find("menu-panel-1").expect("the submenu");
    assert_eq!(sub.right(), parent.left() - GAP, "beside its border");
    assert_eq!(desk.row("Terminate").top(), desk.row("Kill").top());
}

#[gpui::test]
fn a_submenu_never_covers_its_menu_where_a_side_has_room(cx: &mut TestAppContext) {
    let mut desk = desk_with(menu, false, 700., cx);
    desk.cx
        .update(|_, cx| Theme::update(cx, |theme| theme.reduced_motion = true));
    for x in (200..500).step_by(3) {
        desk.open(x as f32, 80.);
        desk.rest_on("Kill");
        desk.slide();
        let parent = desk.find("menu-panel-0").expect("the menu");
        let sub = desk.find("menu-panel-1").expect("the submenu");
        assert!(!parent.intersects(&sub), "{x}: {parent:?} {sub:?}");
        desk.type_keys("escape escape");
    }
}

#[gpui::test]
fn panels_keep_clear_of_the_edge_of_the_window(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 579.);
    desk.rest_on("Kill");
    for panel in ["menu-panel-0", "menu-panel-1"] {
        let panel = desk.find(panel).expect("a panel");
        assert!(panel.bottom() <= px(600.) - MARGIN, "{panel:?}");
    }
}

#[gpui::test]
fn trailing_text_is_at_the_end_of_rows_of_any_length(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.rest_on("Kill");
    let end = |desk: &mut Desk, label: &str, text: &str| {
        let row = desk.row(label);
        let trailing = desk.find(&format!("menu-trailing-{text}"));
        let trailing = trailing.expect("trailing text");
        assert!(row.left() + px(40.) < trailing.left());
        assert!(row.top() <= trailing.top() && trailing.bottom() <= row.bottom());
        row.right() - trailing.right()
    };
    let first = end(&mut desk, "Terminate", "SIGTERM");
    assert!(px(0.) < first && first <= px(8.), "{first:?}");
    for (label, text) in [
        ("Abort", "SIGABRT"),
        ("Interrupt", "SIGINT"),
        ("Pause", "SIGSTOP"),
    ] {
        assert_eq!(end(&mut desk, label, text), first, "{label}");
    }
}

#[gpui::test]
fn a_tooltip_shows_where_the_pointer_rests(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.rest_on("Kill");
    let row = desk.row("Terminate");
    desk.point(row.center());
    assert!(desk.tip().is_none(), "not yet");
    desk.wait(tip::DELAY);
    let tip = desk.tip().expect("the tooltip");
    for panel in ["menu-panel-0", "menu-panel-1"] {
        let panel = desk.find(panel).expect("a panel");
        assert!(!panel.intersects(&tip), "{panel:?} {tip:?}");
    }
    assert_eq!(tip.top(), row.top(), "beside its row");

    let pause = desk.row("Pause").center();
    desk.point(pause);
    assert!(desk.tip().is_none(), "another row");
    desk.wait(tip::DELAY);
    assert!(desk.tip().is_none(), "which has none");
    desk.point(row.center());
    desk.wait(tip::DELAY);
    assert!(desk.tip().is_some());
    desk.point(point(px(1100.), px(590.)));
    assert!(desk.tip().is_none(), "off the menu");
}

#[gpui::test]
fn a_tooltip_of_a_row_keeps_clear_of_its_submenu(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.rest_on("Kill");
    desk.wait(tip::DELAY);
    let tip = desk.tip().expect("the tooltip");
    let (kill, sub) = (desk.row("Kill"), desk.find("menu-panel-1"));
    let sub = sub.expect("the submenu");
    assert!(!sub.intersects(&tip) && !kill.intersects(&tip));
    // Pressing the row takes it away, as elsewhere.
    desk.click("Kill");
    assert!(desk.tip().is_none());
}

#[gpui::test]
fn a_tooltip_shows_for_the_row_the_keyboard_is_on(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.wait(tip::DELAY);
    assert!(desk.tip().is_none(), "no row yet");
    desk.type_keys("down");
    assert!(desk.tip().is_none());
    desk.wait(tip::DELAY);
    let expand = desk.row("Expand");
    assert_eq!(desk.tip().expect("its tooltip").top(), expand.top());
    desk.type_keys("up up right");
    assert!(desk.tip().is_none(), "another row");
    desk.wait(tip::DELAY);
    let terminate = desk.row("Terminate");
    assert_eq!(desk.tip().expect("its tooltip").top(), terminate.top());
    desk.type_keys("left");
    desk.wait(tip::DELAY);
    let kill = desk.row("Kill");
    assert_eq!(desk.tip().expect("its tooltip").top(), kill.top());
    desk.type_keys("escape");
    desk.wait(tip::DELAY);
    assert!(desk.tip().is_none(), "it closed");
}

#[gpui::test]
fn the_keyboard_takes_the_tooltip_from_the_pointer(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    let expand = desk.row("Expand");
    desk.point(expand.center());
    desk.type_keys("end home");
    desk.wait(tip::DELAY);
    assert!(desk.tip().is_some(), "on the row under a still pointer");
    let last = desk.row("Last").center();
    desk.point(last);
    desk.type_keys("up");
    desk.wait(tip::DELAY);
    let kill = desk.row("Kill");
    assert_eq!(desk.tip().expect("its tooltip").top(), kill.top());
    desk.point(point(px(1100.), px(590.)));
    assert!(desk.tip().is_some(), "the pointer was not on its row");
}

#[gpui::test]
fn a_disabled_row_has_its_tooltip(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    let gone = desk.row("Gone");
    desk.point(gone.center());
    desk.wait(tip::DELAY);
    assert_eq!(desk.tip().expect("its tooltip").top(), gone.top());
}

#[gpui::test]
fn a_tooltip_leaves_with_its_row(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    desk.type_keys("down");
    desk.wait(tip::DELAY);
    assert!(desk.tip().is_some());
    desk.owner.update(desk.cx, |owner, cx| {
        let other = MenuItem::new("Other").tooltip("Something else.");
        owner.menu = Menu::new().item(other);
        cx.notify();
    });
    desk.settle();
    assert!(desk.shows("Other") && desk.tip().is_none());
}

#[gpui::test]
fn the_menu_leaves_with_its_host(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    let kill = desk.row("Kill").center();
    desk.point(kill);
    desk.cx.update(|window, _| window.remove_window());
    desk.cx.executor().advance_clock(tip::DELAY);
    desk.cx.run_until_parked();
    assert!(desk.heard().is_empty());
}

#[gpui::test]
fn presses_from_an_older_frame_find_nothing(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.open(60., 80.);
    let menu = desk.owner.read_with(desk.cx, |owner, _| owner.menu.clone());
    let state = desk.cx.update(|_, cx| cx.new(|_| Open::default()));
    desk.cx.update(|window, cx| {
        open::choose(&state, &menu, (1, 0), window, cx);
        open::mark(&state, &menu, (0, 0), false, cx);
        aim::hover(&state, &menu, (0, 0), Point::default(), cx);
        assert!(!press(&state, &menu, "down", window, cx));
        assert!(state.read(cx).levels.is_empty());
        Open::show(&state, Point::default(), cx);
        open::choose(&state, &menu, (0, 1), window, cx);
        assert_eq!(state.read(cx).levels.len(), 1, "disabled meanwhile");
    });
    assert!(desk.heard().is_empty());
}

/// What assistive technology reads of a row.
fn read(item: &MenuItem, cx: &mut TestAppContext) -> Node {
    cx.update(|cx| {
        let row = draw::row(item, 0, true, cx);
        let mut node = Node::new(row.a11y_role().expect("a role"));
        row.write_a11y_info(&mut node);
        node
    })
}

#[gpui::test]
fn rows_are_read_with_all_they_say(cx: &mut TestAppContext) {
    cx.update(ely_core::init_for_tests);
    let item = MenuItem::new("Terminate").trailing("SIGTERM").tooltip(TIP);
    let node = read(&item, cx);
    assert_eq!(node.role(), Role::MenuItem);
    assert_eq!(node.label(), Some("Terminate SIGTERM"));
    assert_eq!(node.description(), Some(TIP));
    assert_eq!(node.is_selected(), Some(true));
    let node = read(&item.disabled(true), cx);
    let description = node.description().expect("a description").to_string();
    assert!(description.ends_with(TIP) && description.len() > TIP.len());
    let node = read(&MenuItem::new("Plain"), cx);
    assert_eq!((node.label(), node.description()), (Some("Plain"), None));
}
