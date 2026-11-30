//! What the pointer over a row does: a submenu opens after a pause, and stays while
//! the pointer crosses other rows on its way there.

use std::time::Duration;

use gpui::{App, Bounds, Entity, Pixels, Point};

use super::{
    model::Menu,
    open::{Open, Place, mark},
    tip,
};

/// How long the pointer rests on a row before its submenu opens.
pub(super) const OPEN: Duration = Duration::from_millis(150);
/// How long a row crossed on the way to an open submenu waits.
pub(super) const HOLD: Duration = Duration::from_millis(300);

/// The pointer moved over an enabled row.
pub(super) fn hover(
    state: &Entity<Open>,
    menu: &Menu,
    place: Place,
    at: Point<Pixels>,
    cx: &mut App,
) {
    let (depth, row) = place;
    let open = state.read(cx);
    let Some(item) = open.row(menu, place) else {
        return;
    };
    let (from, opens) = (open.pointer, item.opens());
    let marked = open.levels[depth].at == Some(row);
    let sub = open.levels.get(depth + 1).map(|level| level.panel);
    state.update(cx, |open, _| {
        (open.pointer, open.over) = (Some(at), Some(place));
    });
    tip::rest(state, Some(place), cx);
    if marked {
        if !opens || sub.is_some() {
            state.update(cx, |open, _| open.pending = None);
        } else if state.read(cx).pending.is_none() {
            later(state, menu, place, OPEN, cx);
        }
        return;
    }
    let aimed = from
        .zip(sub.filter(|panel| *panel != Bounds::default()))
        .is_some_and(|(from, panel)| toward(from, at, panel));
    if aimed {
        return later(state, menu, place, HOLD, cx);
    }
    state.update(cx, |open, _| open.pending = None);
    mark(state, menu, place, false, cx);
    if opens {
        later(state, menu, place, OPEN, cx);
    }
}

/// The pointer moved over a disabled row, which only has its tooltip.
pub(super) fn pass(state: &Entity<Open>, place: Place, cx: &mut App) {
    state.update(cx, |open, _| {
        (open.over, open.pending) = (Some(place), None);
    });
    tip::rest(state, Some(place), cx);
}

/// The pointer left a row, and with it what waited there.
pub(super) fn leave(state: &Entity<Open>, place: Place, cx: &mut App) {
    if state.read(cx).over == Some(place) {
        state.update(cx, |open, _| (open.over, open.pending) = (None, None));
        tip::rest(state, None, cx);
    }
}

/// Marks a row after `wait`, if the pointer is still over it.
fn later(state: &Entity<Open>, menu: &Menu, place: Place, wait: Duration, cx: &mut App) {
    let (weak, menu) = (state.downgrade(), menu.clone());
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(wait).await;
        cx.update(|cx| {
            let Some(state) = weak.upgrade() else { return };
            if state.read(cx).over == Some(place) {
                state.update(cx, |open, _| open.pending = None);
                mark(&state, &menu, place, true, cx);
            }
        });
    });
    state.update(cx, |open, _| open.pending = Some(task));
}

/// Whether `to` is between `from` and the near edge of `panel`.
fn toward(from: Point<Pixels>, to: Point<Pixels>, panel: Bounds<Pixels>) -> bool {
    let near = if panel.left() >= from.x {
        panel.left()
    } else {
        panel.right()
    };
    let top = Point::new(near, panel.top());
    let bottom = Point::new(near, panel.bottom());
    let side = |a: Point<Pixels>, b: Point<Pixels>| {
        f32::from(b.x - a.x) * f32::from(to.y - a.y) - f32::from(b.y - a.y) * f32::from(to.x - a.x)
    };
    let sides = [side(from, top), side(top, bottom), side(bottom, from)];
    sides.iter().all(|side| *side >= 0.) || sides.iter().all(|side| *side <= 0.)
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::toward;

    #[test]
    fn the_aim_holds_toward_the_panel_on_either_side() {
        let from = point(px(100.), px(100.));
        let right = Bounds::new(point(px(200.), px(0.)), size(px(100.), px(200.)));
        let left = Bounds::new(point(px(0.), px(0.)), size(px(50.), px(200.)));
        for (to, panel, aimed, what) in [
            (point(px(110.), px(98.)), right, true, "to the right"),
            (point(px(100.), px(130.)), right, false, "straight down"),
            (point(px(90.), px(102.)), left, true, "to the left"),
            (point(px(110.), px(100.)), left, false, "away from it"),
        ] {
            assert_eq!(toward(from, to, panel), aimed, "{what}");
        }
    }
}
