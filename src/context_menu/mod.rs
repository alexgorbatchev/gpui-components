//! A context menu that follows Ely's (MIT, Copyright (c) 2026 Ely GPUI Component
//! contributors) and adds trailing text and tooltips to its rows.

mod aim;
mod draw;
mod model;
mod open;
#[cfg(test)]
mod tests;
mod tip;

use ely_core::{
    motion,
    primitives::{raise, take_focus},
    theme::ActiveTheme as _,
};
use gpui::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, Bounds, Div, ElementId, Entity,
    IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, ParentElement, Pixels,
    Point, RenderOnce, StyleRefinement, Styled, Window, anchored, div, point, prelude::*, px,
};

pub use self::model::{Menu, MenuItem};
use self::{
    draw::measure,
    open::{Open, press, settled},
};

/// Its children, and a menu that opens at the pointer on a right press. Its style
/// sizes the host of the children, so that a list inside can fill it.
///
/// ```
/// use gpui::{ParentElement, div};
/// use gpui_components::{ContextMenu, Menu, MenuItem};
///
/// let stop = MenuItem::new("Stop")
///     .trailing("SIGTERM")
///     .tooltip("Asks the process to exit.")
///     .on_click(|_, _| {});
/// let process = ContextMenu::new("process", Menu::new().item(stop)).child(div());
/// ```
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    menu: Menu,
    request: Option<Option<(u64, Point<Pixels>)>>,
    children: Vec<AnyElement>,
    base: Div,
}

impl ContextMenu {
    /// Children under `id` that open `menu` on a right press.
    pub fn new(id: impl Into<ElementId>, menu: Menu) -> Self {
        Self {
            id: id.into(),
            menu,
            request: None,
            children: Vec::new(),
            base: div(),
        }
    }

    /// Opens at the place of the owner's request rather than on a right press. Each
    /// number opens it once.
    pub fn manual(mut self, request: Option<(u64, Point<Pixels>)>) -> Self {
        self.request = Some(request);
        self
    }
}

impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "menu"), cx, |_, _| Open::default());
        if let Some(Some((number, at))) = self.request {
            let asked = window.use_keyed_state((self.id.clone(), "asked"), cx, |_, _| None);
            if *asked.read(cx) != Some(number) {
                asked.update(cx, |asked, _| *asked = Some(number));
                Open::show(&state, at, cx);
            }
        }
        let (opens, shuts) = (state.clone(), state.clone());
        self.base
            .id(self.id.clone())
            .relative()
            .when(self.request.is_none(), |host| {
                host.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    window.prevent_default();
                    Open::show(&opens, event.position, cx);
                })
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if shuts.read(cx).spot.is_some() {
                    window.prevent_default();
                    Open::close(&shuts, window, cx);
                }
            })
            .children(self.children)
            .child(measure(&state, |open| Some(&mut open.host)))
            .children(hang(&self.id, &self.menu, &state, window, cx))
    }
}

/// The open menu. It has focus while it is open.
fn hang(
    id: &ElementId,
    menu: &Menu,
    state: &Entity<Open>,
    window: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement> {
    let spot = state.read(cx).spot?;
    let takeover = take_focus((id.clone(), "takeover"), window, cx);
    let focus = takeover.read(cx).focus.clone();
    if state.read(cx).takeover.is_none() {
        state.update(cx, |open, _| open.takeover = Some(takeover));
    }
    if !focus.contains_focused(window, cx) {
        Open::close(state, window, cx);
        return None;
    }
    let levels = settled(menu, state.read(cx).levels.clone());
    if levels != state.read(cx).levels {
        state.update(cx, |open, _| {
            open.levels = levels;
            open.tip = Default::default();
        });
    }
    let enter =
        Animation::new(motion::duration(motion::FAST, cx)).with_easing(motion::ease_out_cubic);
    // Inside the focused panel, where a reader hears a submenu's mark.
    let subs: Vec<_> = (1..state.read(cx).levels.len())
        .filter_map(|depth| submenu(id, menu, state, depth, &enter, window, cx))
        .collect();
    let (down, up, out) = (state.clone(), state.clone(), state.clone());
    let (down_menu, up_menu) = (menu.clone(), menu.clone());
    let root = draw::panel(id, menu, state, 0, cx)
        .track_focus(&focus)
        .children(subs)
        .children(tip::draw(menu, state, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            let taken = match key {
                // They choose on release.
                "enter" | "space" => !event.keystroke.modifiers.modified(),
                _ => press(&down, &down_menu, key, window, cx),
            };
            if taken {
                cx.stop_propagation();
            }
        })
        .on_key_up(move |event: &KeyUpEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            if matches!(key, "enter" | "space")
                && !event.keystroke.modifiers.modified()
                && press(&up, &up_menu, key, window, cx)
            {
                cx.stop_propagation();
            }
        })
        .on_mouse_down_out(move |event: &MouseDownEvent, window, cx| {
            let open = out.read(cx);
            let mut panels = open.levels.iter().map(|level| level.panel);
            // Presses on the host are the host's.
            let kept = open.host.contains(&event.position)
                || panels.any(|panel| panel.contains(&event.position));
            if !kept {
                Open::close(&out, window, cx);
            }
        });
    let placed = anchored()
        .position(spot)
        .snap_to_window_with_margin(MARGIN)
        .child(root.with_animation((id.clone(), "in"), enter, |root, t| root.opacity(t)));
    Some(raise((id.clone(), "panel"), placed).with_priority(1))
}

/// Between a panel and the edge of the window.
const MARGIN: Pixels = px(4.);
/// Between a panel and its submenu.
const GAP: Pixels = px(2.);

/// The panel at `depth`, beside the row that opened it once it is known where that is.
fn submenu(
    id: &ElementId,
    menu: &Menu,
    state: &Entity<Open>,
    depth: usize,
    enter: &Animation,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let levels = &state.read(cx).levels;
    let row = levels[depth - 1].row;
    if row == Bounds::default() {
        return None;
    }
    let width = match levels[depth].panel.size.width {
        Pixels::ZERO => cx.theme().menu_width().to_pixels(window.rem_size()),
        width => width,
    };
    // From a row to its panel's outer edge, which is as far above a panel's first row.
    let inset = draw::PADDING.to_pixels(window.rem_size()) + draw::BORDER;
    let reach = inset + GAP;
    let room = reach + width + MARGIN;
    let left = row.right() + room > window.viewport_size().width && row.left() >= room;
    let (corner, from, slide) = match left {
        true => (Anchor::TopRight, row.origin - point(reach, inset), -1.),
        false => (Anchor::TopLeft, row.top_right() + point(reach, -inset), 1.),
    };
    let panel = draw::panel(id, menu, state, depth, cx).with_animation(
        (id.clone(), format!("sub-{depth}")),
        enter.clone(),
        move |panel, t| panel.opacity(t).left(motion::NUDGE * (t - 1.) * slide),
    );
    let placed = anchored()
        .anchor(corner)
        .position(from)
        .snap_to_window_with_margin(MARGIN);
    Some(placed.child(panel).into_any_element())
}
