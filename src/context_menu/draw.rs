//! How rows and panels look, which is as in Ely's menus.

use ely_core::{
    forms::surface,
    i18n,
    primitives::{Icon, IconName},
    theme::{ActiveTheme as _, ControlSize, IconSize, Radius},
};
use gpui::{
    App, Bounds, Div, ElementId, Entity, IntoElement, MouseButton, ParentElement, Pixels, Rems,
    Role, SharedString, Stateful, Styled, accesskit::Action, canvas, div, prelude::*, px, rems,
};

use super::{
    aim,
    model::{Entry, Menu, MenuItem},
    open::{Open, Place, choose, menu_at},
    tip,
};

/// Between a panel's border and its rows.
pub(super) const PADDING: Rems = rems(0.25);
/// The border of Ely's surface.
pub(super) const BORDER: Pixels = px(1.);

/// A row as it looks, and as assistive technology reads it.
pub(super) fn row(item: &MenuItem, at: usize, current: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    let colors = &theme.colors;
    let (fg, icon_color, quiet) = match item.disabled {
        true => (colors.fg_disabled, colors.fg_disabled, colors.fg_disabled),
        false => (colors.fg, colors.fg_muted, colors.fg_subtle),
    };
    let name = match &item.trailing {
        Some(trailing) => SharedString::from(format!("{} {trailing}", item.label)),
        None => item.label.clone(),
    };
    let unavailable = (item.disabled).then(|| i18n::text(cx, "state.unavailable", &[]));
    let told: Vec<_> = unavailable
        .into_iter()
        .chain(item.tooltip.clone())
        .collect();
    div()
        .id(("row", at))
        .role(Role::MenuItem)
        .aria_label(name)
        .aria_selected(current)
        .when(!told.is_empty(), |row| {
            row.aria_description(told.join(". "))
        })
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .h(theme.control_height(ControlSize::Md))
        .px_2()
        .rounded(theme.radius(Radius::Md))
        .text_color(fg)
        .when(current && !item.disabled, |row| row.bg(colors.hover))
        .when(!item.disabled, |row| row.cursor_pointer())
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(theme.icon_size(IconSize::Sm))
                .when_some(item.icon, |slot, icon| {
                    slot.child(Icon::new(icon).size(IconSize::Sm).color(icon_color))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(item.label.clone()),
        )
        .when_some(item.trailing.clone(), |row, text| {
            let named = text.clone();
            row.child(
                div()
                    .debug_selector(move || format!("menu-trailing-{named}"))
                    .flex_none()
                    .pl_4()
                    .text_color(quiet)
                    .child(text),
            )
        })
        .when(item.opens(), |row| {
            row.child(
                Icon::new(IconName::ChevronRight)
                    .size(IconSize::Xs)
                    .color(colors.fg_subtle),
            )
        })
}

/// The panel at `depth`.
pub(super) fn panel(
    id: &ElementId,
    menu: &Menu,
    state: &Entity<Open>,
    depth: usize,
    cx: &App,
) -> Stateful<Div> {
    let open = state.read(cx);
    let here = menu_at(menu, &open.levels, depth).expect("settled levels follow submenu rows");
    let colors = &cx.theme().colors;
    let rows = here.entries.iter().enumerate().map(|(at, entry)| {
        let Entry::Item(item) = entry else {
            let line = div().h_px().my_1().bg(colors.border);
            return line.into_any_element();
        };
        interactive(item, menu, state, (depth, at), cx).into_any_element()
    });
    surface((id.clone(), format!("panel-{depth}")), cx)
        .role(Role::Menu)
        .debug_selector(move || format!("menu-panel-{depth}"))
        .relative()
        // Rows under this panel take no hover.
        .occlude()
        // Presses here are the menu's, not its host's.
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .min_w(cx.theme().menu_width())
        .p(PADDING)
        .flex()
        .flex_col()
        .children(rows)
        .child(measure(state, move |open| {
            Some(&mut open.levels.get_mut(depth)?.panel)
        }))
}

/// A row that answers the pointer.
fn interactive(
    item: &MenuItem,
    menu: &Menu,
    state: &Entity<Open>,
    place: Place,
    cx: &App,
) -> Stateful<Div> {
    let (depth, at) = place;
    let open = state.read(cx);
    let level = &open.levels[depth];
    let marked = level.at == Some(at);
    // Only the deepest panel's mark is what a reader hears.
    let heard = marked && depth + 1 == open.levels.len();
    let label = item.label.clone();
    let left = state.clone();
    row(item, at, marked, cx)
        .debug_selector(move || format!("menu-row-{label}"))
        .when(heard, |row| row.aria_active_descendant())
        .when(item.opens(), |row| {
            row.aria_expanded(marked && depth + 1 < open.levels.len())
        })
        .on_hover(move |hovered, _, cx| {
            if !hovered {
                aim::leave(&left, place, cx);
            }
        })
        .map(|row| {
            if item.disabled {
                let state = state.clone();
                return row.on_mouse_move(move |_, _, cx| aim::pass(&state, place, cx));
            }
            let (moved, pressed, read) = (state.clone(), state.clone(), state.clone());
            let (moved_menu, pressed_menu, read_menu) = (menu.clone(), menu.clone(), menu.clone());
            row.on_mouse_move(move |event, _, cx| {
                aim::hover(&moved, &moved_menu, place, event.position, cx)
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                tip::rest(&pressed, None, cx);
                choose(&pressed, &pressed_menu, place, window, cx);
            })
            .on_a11y_action(Action::Click, move |_, window, cx| {
                choose(&read, &read_menu, place, window, cx)
            })
        })
        .when(marked && item.opens(), |row| {
            row.child(measure(state, move |open| {
                Some(&mut open.levels.get_mut(depth)?.row)
            }))
        })
        .when(open.tip.row == Some(place), |row| {
            row.child(measure(state, |open| Some(&mut open.tip.bounds)))
        })
}

/// Notes where its parent is.
pub(super) fn measure(
    state: &Entity<Open>,
    noted: impl Fn(&mut Open) -> Option<&mut Bounds<Pixels>> + 'static,
) -> impl IntoElement {
    let state = state.clone();
    canvas(
        move |bounds, window, cx| {
            let changed = state.update(cx, |open, _| match noted(open) {
                Some(noted) => std::mem::replace(noted, bounds) != bounds,
                None => false,
            });
            if changed {
                state.update(cx, |_, cx| cx.notify());
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
