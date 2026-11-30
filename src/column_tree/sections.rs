use std::{ops::Range, rc::Rc};

use gpui::UniformListDecoration;
use gpui::{
    AnyElement, App, Bounds, IntoElement, ParentElement, Pixels, Point, Styled, Window, div,
    prelude::*,
};

/// Draws a section's header, given the row that starts it and whether the header
/// is the one held at the top.
pub(super) type Header = Rc<dyn Fn(usize, bool, &mut Window, &mut App) -> AnyElement>;

/// Where the rows of a [`ColumnTree`](super::ColumnTree) fall into sections.
///
/// Each section but the first has a header among the rows, as tall as a row. The
/// header of the section scrolled to is held at the top, above the rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sections(Rc<[usize]>);

/// What the list has at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Row(usize),
    /// The header of the section that a row starts.
    Header(usize),
}

impl Sections {
    /// Sections that start at these rows, in order. The first starts at the first
    /// row.
    pub fn new(starts: impl IntoIterator<Item = usize>) -> Self {
        Self(starts.into_iter().collect())
    }

    /// Whether rows are not in sections.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A row's place in the list, where headers have places too: what its scroll
    /// handle counts in.
    pub fn place(&self, row: usize) -> usize {
        row + self.headers_until(row)
    }

    /// Headers in the list over a row, its own among them.
    fn headers_until(&self, row: usize) -> usize {
        self.0
            .partition_point(|start| *start <= row)
            .saturating_sub(1)
    }

    /// Places in a list of so many rows.
    pub(super) fn places(&self, rows: usize) -> usize {
        rows + self.0.len().saturating_sub(1)
    }

    pub(super) fn item(&self, place: usize) -> Item {
        // The header of section `n` is at its start, after `n - 1` others.
        let others = self.0.iter().skip(1).enumerate();
        let mut headers = 0;
        for (before, start) in others {
            let at = start + before;
            if at == place {
                return Item::Header(*start);
            }
            if at > place {
                break;
            }
            headers = before + 1;
        }
        Item::Row(place - headers)
    }

    /// The start of the section whose header is held where the list is scrolled
    /// down by `scrolled`, and how far the next header has pushed it up.
    fn held(&self, scrolled: Pixels, row: Pixels, bar: Pixels) -> Option<(usize, Pixels)> {
        let mut held = *self.0.first()?;
        for (before, start) in self.0.iter().skip(1).enumerate() {
            // Where the header is under the top of the list.
            let top = bar + row * (start + before) as f32 - scrolled;
            if top > Pixels::ZERO {
                return Some((held, (bar - top).max(Pixels::ZERO)));
            }
            held = *start;
        }
        Some((held, Pixels::ZERO))
    }
}

/// Holds the header of the section scrolled to at the top of the list.
pub(super) struct Held {
    pub sections: Sections,
    pub header: Header,
    pub bar: Pixels,
}

impl UniformListDecoration for Held {
    fn compute(
        &self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        scrolled: Point<Pixels>,
        row: Pixels,
        _: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let held = self.sections.held(-scrolled.y, row, self.bar);
        div()
            .size_full()
            .children(held.map(|(start, pushed)| {
                // It scrolls with the rows, which start under the bar.
                div()
                    .debug_selector(|| "column-tree-held".into())
                    .absolute()
                    .top(-scrolled.y - self.bar - pushed)
                    .left_0()
                    .w_full()
                    .h(self.bar)
                    .occlude()
                    .child((self.header)(start, true, window, cx))
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn headers_take_places_but_the_first() {
        let sections = Sections::new([0, 2, 3]);
        let items: Vec<_> = (0..sections.places(5))
            .map(|at| sections.item(at))
            .collect();
        let expected = [
            Item::Row(0),
            Item::Row(1),
            Item::Header(2),
            Item::Row(2),
            Item::Header(3),
            Item::Row(3),
            Item::Row(4),
        ];
        assert_eq!(items, expected);
        for (place, item) in items.iter().enumerate() {
            if let Item::Row(row) = item {
                assert_eq!(sections.place(*row), place);
            }
        }
        let none = Sections::default();
        assert!(none.is_empty() && none.held(px(0.), px(20.), px(16.)).is_none());
        assert_eq!((none.places(3), none.item(2)), (3, Item::Row(2)));
    }

    #[test]
    fn the_header_scrolled_to_is_held_until_the_next_pushes_it_off() {
        let sections = Sections::new([0, 2, 3]);
        let held = |scrolled: f32| sections.held(px(scrolled), px(20.), px(16.));
        assert_eq!(held(0.), Some((0, px(0.))));
        // The second header is 56 down: under the bar, over two rows.
        assert_eq!(held(40.), Some((0, px(0.))), "it touches the bar");
        assert_eq!(held(50.), Some((0, px(10.))), "and pushes it up");
        assert_eq!(held(56.), Some((2, px(0.))), "then takes its place");
        assert_eq!(held(90.), Some((2, px(10.))));
        assert_eq!(held(500.), Some((3, px(0.))));
    }
}
