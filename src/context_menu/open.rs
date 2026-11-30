//! What of a menu is open, and what keys and presses do to it.

use ely_core::primitives::{Takeover, give_back};
use gpui::{App, Bounds, Entity, Pixels, Point, SharedString, Task, Window};

use super::{
    model::{Kind, Menu, MenuItem},
    tip::{self, Tip},
};

/// A row: how many submenus deep it is, and its place there.
pub(super) type Place = (usize, usize);

/// A panel that is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Level {
    /// The marked row, and its label.
    pub at: Option<usize>,
    pub name: SharedString,
    /// Where the marked row is, if it opens a submenu.
    pub row: Bounds<Pixels>,
    pub panel: Bounds<Pixels>,
}

impl Level {
    /// Marks row `at` of `menu`.
    fn marking(menu: &Menu, at: Option<usize>) -> Self {
        let name = at.and_then(|at| menu.get(at)).map(|item| &item.label);
        Self {
            at,
            name: name.cloned().unwrap_or_default(),
            ..Self::default()
        }
    }
}

/// An open menu. It is shut where `spot` is `None`.
#[derive(Default)]
pub(super) struct Open {
    pub spot: Option<Point<Pixels>>,
    /// The panels, root first.
    pub levels: Vec<Level>,
    pub host: Bounds<Pixels>,
    pub takeover: Option<Entity<Takeover>>,
    /// The pointer's last place over a row, and that row.
    pub pointer: Option<Point<Pixels>>,
    pub over: Option<Place>,
    /// A mark that waits. Dropping it cancels.
    pub pending: Option<Task<()>>,
    pub tip: Tip,
}

impl Open {
    /// Opens at `spot` with nothing marked.
    pub fn show(state: &Entity<Open>, spot: Point<Pixels>, cx: &mut App) {
        state.update(cx, |open, cx| {
            open.reset();
            open.spot = Some(spot);
            open.levels.push(Level::default());
            cx.notify();
        });
    }

    /// Closes, and hands focus back to what had it.
    pub fn close(state: &Entity<Open>, window: &mut Window, cx: &mut App) {
        let takeover = state.update(cx, |open, cx| {
            open.reset();
            open.spot = None;
            cx.notify();
            open.takeover.take()
        });
        if let Some(takeover) = takeover {
            give_back(&takeover, window, cx);
        }
    }

    fn reset(&mut self) {
        self.levels.clear();
        (self.pointer, self.over, self.pending) = (None, None, None);
        self.tip = Tip::default();
    }

    /// The deepest panel's marked row.
    fn marked(&self) -> Option<Place> {
        let depth = self.levels.len().checked_sub(1)?;
        Some((depth, self.levels[depth].at?))
    }

    /// The row at `place`, where its panel is open.
    pub fn row<'a>(&self, menu: &'a Menu, (depth, at): Place) -> Option<&'a MenuItem> {
        self.levels.get(depth)?;
        menu_at(menu, &self.levels, depth)?.get(at)
    }
}

/// The menu of the panel at `depth`, under the marked rows above it.
pub(super) fn menu_at<'a>(menu: &'a Menu, levels: &[Level], depth: usize) -> Option<&'a Menu> {
    levels.get(..depth)?.iter().try_fold(menu, |menu, level| {
        match level.at.and_then(|at| menu.get(at)).map(|item| &item.kind) {
            Some(Kind::Sub(sub)) => Some(sub),
            _ => None,
        }
    })
}

/// The panels that `menu` as it is now still opens. A mark stays on its row only
/// while that row keeps its place and label.
pub(super) fn settled(menu: &Menu, mut levels: Vec<Level>) -> Vec<Level> {
    for depth in 0..levels.len() {
        let Some(here) = menu_at(menu, &levels, depth) else {
            levels.truncate(depth);
            break;
        };
        let level = &levels[depth];
        let kept = level.at.filter(|at| {
            let item = here.get(*at);
            item.is_some_and(|item| !item.disabled && item.label == level.name)
        });
        levels[depth].at = kept;
    }
    levels
}

/// Marks a row, and opens its submenu where `opens`.
pub(super) fn mark(
    state: &Entity<Open>,
    menu: &Menu,
    (depth, at): Place,
    opens: bool,
    cx: &mut App,
) {
    state.update(cx, |open, cx| {
        let Some(item) = open.row(menu, (depth, at)) else {
            return;
        };
        open.levels.truncate(depth + 1);
        let level = &mut open.levels[depth];
        if level.at != Some(at) {
            level.row = Bounds::default();
        }
        (level.at, level.name) = (Some(at), item.label.clone());
        if opens && item.opens() {
            open.levels.push(Level::default());
        }
        cx.notify();
    });
}

/// Runs a row once the menu is shut, or opens its submenu with the first row marked.
pub(super) fn choose(
    state: &Entity<Open>,
    menu: &Menu,
    place: Place,
    window: &mut Window,
    cx: &mut App,
) {
    let item = state.read(cx).row(menu, place).cloned();
    let Some(item) = item.filter(|item| !item.disabled) else {
        return;
    };
    state.update(cx, |open, _| open.pending = None);
    match &item.kind {
        Kind::Sub(sub) => {
            mark(state, menu, place, false, cx);
            state.update(cx, |open, cx| {
                open.levels.push(Level::marking(sub, sub.step(None, 1)));
                cx.notify();
            });
        }
        Kind::Run(run) => {
            Open::close(state, window, cx);
            if let Some(run) = run {
                run(window, cx);
            }
        }
    }
}

/// What `key` does to the deepest panel. Whether it does anything.
pub(super) fn press(
    state: &Entity<Open>,
    menu: &Menu,
    key: &str,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let open = state.read(cx);
    let Some(depth) = open.levels.len().checked_sub(1) else {
        return false;
    };
    let at = open.levels[depth].at;
    let Some(here) = menu_at(menu, &open.levels, depth) else {
        return false;
    };
    let opens = at.and_then(|at| here.get(at)).is_some_and(MenuItem::opens);
    let to = match key {
        "down" => here.step(at, 1),
        "up" => here.step(at, -1),
        "home" => here.step(None, 1),
        "end" => here.step(None, -1),
        _ => None,
    };
    state.update(cx, |open, _| (open.over, open.pending) = (None, None));
    match (key, at) {
        ("down" | "up" | "home" | "end", _) => {
            if let Some(to) = to {
                mark(state, menu, (depth, to), false, cx);
            }
        }
        ("right", Some(at)) if opens => choose(state, menu, (depth, at), window, cx),
        ("enter" | "space", Some(at)) => choose(state, menu, (depth, at), window, cx),
        ("left" | "escape", _) if depth > 0 => state.update(cx, |open, cx| {
            open.levels.pop();
            cx.notify();
        }),
        ("escape", _) => Open::close(state, window, cx),
        _ => return false,
    }
    let marked = state.read(cx).marked();
    tip::rest(state, marked, cx);
    true
}
