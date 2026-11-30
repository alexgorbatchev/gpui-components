//! The tooltip of the row that the pointer or the keyboard rests on.

use std::time::Duration;

use ely_core::{
    motion,
    theme::{ActiveTheme as _, Elevation, Radius, TextSize},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, AvailableSpace, Bounds, Entity, IntoElement,
    ParentElement, Pixels, Point, Role, SharedString, Size, Styled, Task, canvas, div, point,
    prelude::*,
};

use super::{
    model::Menu,
    open::{Open, Place},
};

/// How long a row is rested on before its tooltip shows, as Ely's do.
pub(super) const DELAY: Duration = Duration::from_millis(400);

/// The space a tooltip leaves to what it stands beside.
const GAP: Pixels = motion::NUDGE;

/// The row rested on, where it is, and whether its tooltip shows yet.
#[derive(Default)]
pub(super) struct Tip {
    pub row: Option<Place>,
    pub bounds: Bounds<Pixels>,
    shown: bool,
    _pending: Option<Task<()>>,
}

/// `row` is rested on from now, or no row.
pub(super) fn rest(state: &Entity<Open>, row: Option<Place>, cx: &mut App) {
    state.update(cx, |open, cx| {
        if open.tip.row == row {
            return;
        }
        let pending = row.map(|_| {
            cx.spawn(async move |open, cx| {
                cx.background_executor().timer(DELAY).await;
                let shown = open.update(cx, |open, cx| {
                    open.tip.shown = true;
                    cx.notify();
                });
                // The menu left the window meanwhile.
                shown.ok();
            })
        });
        open.tip = Tip {
            row,
            _pending: pending,
            ..Tip::default()
        };
        cx.notify();
    });
}

/// The tooltip that shows, to be drawn over the panels of `menu`.
pub(super) fn draw(menu: &Menu, state: &Entity<Open>, cx: &App) -> Option<AnyElement> {
    let open = state.read(cx);
    let place = open.tip.row.filter(|_| open.tip.shown)?;
    let text = open.row(menu, place)?.tooltip.clone()?;
    let state = state.clone();
    let tip = canvas(
        move |_, window, cx| {
            let mut tip = body(text, place, cx);
            let size = tip.layout_as_root(AvailableSpace::min_size(), window, cx);
            let open = state.read(cx);
            let panels: Vec<_> = open.levels.iter().map(|level| level.panel).collect();
            let at = beside(
                size,
                open.tip.bounds,
                &panels,
                place.0,
                window.viewport_size(),
            )?;
            tip.prepaint_at(at, window, cx);
            Some(tip)
        },
        |_, tip, window, cx| {
            if let Some(mut tip) = tip {
                tip.paint(window, cx);
            }
        },
    );
    Some(tip.absolute().size_0().into_any_element())
}

fn body(text: SharedString, (depth, at): Place, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id("tooltip")
        .role(Role::Tooltip)
        .debug_selector(|| "menu-tooltip".into())
        .max_w(theme.tooltip_max_width())
        .px_2()
        .py_1()
        .rounded(theme.radius(Radius::Md))
        .bg(theme.colors.tooltip_bg)
        .text_color(theme.colors.tooltip_fg)
        .text_size(theme.text_size(TextSize::Sm))
        .shadow(theme.elevation(Elevation::Floating))
        .child(text)
        .with_animation(
            SharedString::from(format!("tooltip-{depth}-{at}")),
            Animation::new(motion::duration(motion::FAST, cx)).with_easing(motion::ease_out_cubic),
            |tip, t| tip.opacity(t),
        )
        .into_any_element()
}

/// Where a tooltip goes for `row` of the panel at `depth`: beside the open panels,
/// else over anything but the row and the panels it opened. Nowhere when the window
/// has no such room.
fn beside(
    tip: Size<Pixels>,
    row: Bounds<Pixels>,
    panels: &[Bounds<Pixels>],
    depth: usize,
    window: Size<Pixels>,
) -> Option<Point<Pixels>> {
    let mut rights: Vec<_> = panels.iter().map(|panel| panel.right() + GAP).collect();
    rights.sort_by(|a, b| a.partial_cmp(b).expect("edges are numbers"));
    let mut lefts: Vec<_> = panels.iter().map(|panel| panel.left() - GAP).collect();
    lefts.sort_by(|a, b| b.partial_cmp(a).expect("edges are numbers"));
    let top = row.top().min(window.height - tip.height).max(Pixels::ZERO);
    let left = row.left().min(window.width - tip.width).max(Pixels::ZERO);
    let sides = rights
        .into_iter()
        .chain(lefts.into_iter().map(|left| left - tip.width))
        .map(|left| point(left, top));
    let places: Vec<_> = sides
        .chain([
            point(left, row.bottom() + GAP),
            point(left, row.top() - GAP - tip.height),
        ])
        .map(|at| Bounds::new(at, tip))
        .filter(|place| {
            let inside = place.right() <= window.width && place.bottom() <= window.height;
            inside && place.left() >= Pixels::ZERO && place.top() >= Pixels::ZERO
        })
        .collect();
    let clear = |of: &[Bounds<Pixels>]| {
        let mut clear = places
            .iter()
            .filter(|place| !of.iter().any(|panel| panel.intersects(place)));
        clear.next().map(|place| place.origin)
    };
    let mut kept = vec![row];
    kept.extend(&panels[(depth + 1).min(panels.len())..]);
    clear(panels).or_else(|| clear(&kept))
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, point, px, size};

    use super::beside;

    fn at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    /// Where a tooltip 100 by 40 goes in a window `width` by 400.
    fn place(
        row: Bounds<Pixels>,
        panels: &[Bounds<Pixels>],
        depth: usize,
        width: f32,
    ) -> Option<(f32, f32)> {
        let tip = size(px(100.), px(40.));
        let window = size(px(width), px(400.));
        let place = beside(tip, row, panels, depth, window)?;
        Some((place.x.into(), place.y.into()))
    }

    #[test]
    fn a_tooltip_keeps_clear_of_the_menu() {
        let root = at(200., 100., 150., 200.);
        let row = at(204., 160., 142., 28.);
        assert_eq!(place(row, &[root], 0, 600.), Some((354., 160.)), "right");
        assert_eq!(place(row, &[root], 0, 400.), Some((96., 160.)), "left");
        let sub = at(346., 156., 200., 100.);
        assert_eq!(
            place(row, &[root, sub], 0, 700.),
            Some((550., 160.)),
            "beyond the row's submenu"
        );
        assert_eq!(
            place(row, &[root, sub], 0, 600.),
            Some((96., 160.)),
            "before both"
        );
        let (before, inner) = (at(54., 156., 150., 100.), at(58., 160., 142., 28.));
        assert_eq!(
            place(inner, &[root, before], 1, 600.),
            Some((354., 160.)),
            "beyond the menu a submenu on its left came from"
        );
        let low = at(204., 380., 142., 28.);
        assert_eq!(
            place(low, &[root], 0, 600.),
            Some((354., 360.)),
            "inside the window"
        );
    }

    #[test]
    fn without_room_beside_a_tooltip_covers_what_the_row_does_not_need() {
        let root = at(0., 100., 150., 200.);
        let sub = at(146., 100., 200., 200.);
        let inner = at(150., 160., 192., 28.);
        assert_eq!(
            place(inner, &[root, sub], 1, 400.),
            Some((42., 160.)),
            "the menu it came from"
        );
        let row = at(4., 160., 142., 28.);
        assert_eq!(
            place(row, &[root], 0, 200.),
            Some((4., 192.)),
            "rows under it"
        );
        let last = at(4., 350., 142., 28.);
        assert_eq!(
            place(last, &[root], 0, 200.),
            Some((4., 306.)),
            "rows over it"
        );
        assert_eq!(
            place(row, &[root, at(0., 192., 200., 200.)], 0, 200.),
            Some((4., 116.)),
            "never its submenu"
        );
        assert_eq!(place(row, &[root], 0, 90.), None, "no room at all");
    }
}
