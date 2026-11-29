//! The lines that join rows to their parents.

use gpui::{
    BorderStyle, Bounds, Corners, Edges, Hsla, Pixels, Window, canvas, fill, point, prelude::*, px,
    quad, size, transparent_black,
};

use super::TreeRow;

/// Room an open or shut chevron takes on each side of its center.
const CHEVRON: Pixels = px(6.);
/// How round the turn into a last row is.
const TURN: Pixels = px(4.);

/// What a row draws at one level of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// Passes by, to a later row.
    Through,
    /// Reaches this row and goes on to the next one beside it.
    Fork,
    /// Ends at this row, the last under its parent.
    Last,
    /// Starts under this row's chevron, to the rows below it.
    Stem,
}

impl Line {
    pub fn name(self) -> &'static str {
        match self {
            Self::Through => "through",
            Self::Fork => "fork",
            Self::Last => "last",
            Self::Stem => "stem",
        }
    }
}

/// The lines in row `at`, a level each from the outermost.
pub(super) fn lines(rows: &[TreeRow], at: usize) -> Vec<Option<Line>> {
    let row = &rows[at];
    let depth = row.depth;
    // Whether the line at each level has another row to reach.
    let mut more = vec![false; depth];
    let mut undecided = depth;
    for next in &rows[at + 1..] {
        if undecided == 0 {
            break;
        }
        if next.depth <= undecided {
            undecided = next.depth.saturating_sub(1);
            if next.depth > 0 {
                more[undecided] = true;
            }
        }
    }
    let mut lines: Vec<_> = more
        .into_iter()
        .enumerate()
        .map(|(level, more)| match (level + 1 == depth, more) {
            (true, true) => Some(Line::Fork),
            (true, false) => Some(Line::Last),
            (false, true) => Some(Line::Through),
            (false, false) => None,
        })
        .collect();
    let parent = rows.get(at + 1).is_some_and(|next| next.depth > depth);
    if row.open == Some(true) && parent {
        lines.push(Some(Line::Stem));
    }
    lines
}

/// A piece of a line: a straight one, or a turn from its top to its right.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stroke {
    Straight(Bounds<Pixels>),
    Turn(Bounds<Pixels>),
}

/// Draws `line` in a box as wide as a level and as tall as a row. `branch` says
/// whether the row it reaches has a chevron to stop at.
pub(super) fn draw(line: Line, branch: bool, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for stroke in strokes(line, branch, bounds, window.scale_factor()) {
                paint(stroke, color, window);
            }
        },
    )
    .size_full()
}

fn paint(stroke: Stroke, color: Hsla, window: &mut Window) {
    match stroke {
        Stroke::Straight(bounds) => window.paint_quad(fill(bounds, color)),
        Stroke::Turn(bounds) => {
            let width = hairline(window.scale_factor());
            window.paint_quad(quad(
                bounds,
                Corners {
                    bottom_left: TURN,
                    ..Default::default()
                },
                transparent_black(),
                Edges {
                    left: width,
                    bottom: width,
                    ..Default::default()
                },
                color,
                BorderStyle::Solid,
            ));
        }
    }
}

/// Where a line's pieces go. They never overlap, so a translucent color stays
/// even, and they start and end where the rows above and below leave off.
fn strokes(line: Line, branch: bool, level: Bounds<Pixels>, scale: f32) -> Vec<Stroke> {
    let width = hairline(scale);
    let center = level.center();
    let x = snap(center.x - width / 2., scale);
    let y = snap(center.y - width / 2., scale);
    let (top, bottom) = (snap(level.top(), scale), snap(level.bottom(), scale));
    // The row's own level is the next one over.
    let end = snap(
        if branch {
            center.x + level.size.width - CHEVRON
        } else {
            level.right() + level.size.width
        },
        scale,
    );
    let down = |from: Pixels| {
        Stroke::Straight(Bounds {
            origin: point(x, from),
            size: size(width, bottom - from),
        })
    };
    match line {
        Line::Through => vec![down(top)],
        Line::Fork => vec![
            down(top),
            Stroke::Straight(Bounds {
                origin: point(x + width, y),
                size: size(end - x - width, width),
            }),
        ],
        Line::Last => vec![Stroke::Turn(Bounds {
            origin: point(x, top),
            size: size(end - x, y + width - top),
        })],
        Line::Stem => vec![down(snap(center.y + CHEVRON, scale))],
    }
}

/// About a pixel, in whole device pixels: a line that straddles two can vanish.
fn hairline(scale: f32) -> Pixels {
    px(scale.round().max(1.) / scale)
}

/// The whole device pixel at or before `at`.
fn snap(at: Pixels, scale: f32) -> Pixels {
    (at * scale).floor() / scale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(depth: usize) -> TreeRow {
        TreeRow::branch("k", "k", depth, true)
    }

    fn level(top: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(8.), px(top)),
            size: size(px(16.), px(26.)),
        }
    }

    fn straight(x: f32, y: f32, width: f32, height: f32) -> Stroke {
        Stroke::Straight(Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        })
    }

    #[test]
    fn a_line_goes_on_only_to_a_row_beside_it() {
        use Line::*;
        let rows = [0, 1, 2, 3, 1, 2, 2, 0, 1].map(row);
        let drawn: Vec<_> = (0..rows.len()).map(|at| lines(&rows, at)).collect();
        assert_eq!(
            drawn,
            [
                vec![Some(Stem)],
                vec![Some(Fork), Some(Stem)],
                // Its parent's line goes by, to the next row at depth 1.
                vec![Some(Through), Some(Last), Some(Stem)],
                // Nothing follows at depth 2, so no line passes there.
                vec![Some(Through), None, Some(Last)],
                vec![Some(Last), Some(Stem)],
                vec![None, Some(Fork)],
                vec![None, Some(Last)],
                vec![Some(Stem)],
                vec![Some(Last)],
            ]
        );
    }

    #[test]
    fn a_stem_needs_an_open_row_with_rows_under_it() {
        let shut = [TreeRow::branch("a", "a", 0, false), row(1)];
        assert_eq!(lines(&shut, 0), []);
        assert_eq!(lines(&[row(0), row(0)], 0), []);
        assert_eq!(lines(&[row(0)], 0), []);
    }

    #[test]
    fn lines_reach_their_row_and_end_there() {
        // The center is at 16, 13; the next level's at 32.
        assert_eq!(
            strokes(Line::Through, true, level(0.), 1.),
            [straight(15., 0., 1., 26.)]
        );
        assert_eq!(
            strokes(Line::Fork, true, level(0.), 1.),
            [straight(15., 0., 1., 26.), straight(16., 12., 10., 1.)]
        );
        // Without a chevron, up to the label.
        assert_eq!(
            strokes(Line::Fork, false, level(0.), 1.)[1],
            straight(16., 12., 24., 1.)
        );
        let Stroke::Turn(turn) = strokes(Line::Last, true, level(0.), 1.)[0] else {
            panic!("the last row's line turns");
        };
        assert_eq!((turn.left(), turn.right()), (px(15.), px(26.)));
        assert_eq!((turn.top(), turn.bottom()), (px(0.), px(13.)));
        assert_eq!(
            strokes(Line::Stem, true, level(0.), 1.),
            [straight(15., 19., 1., 7.)]
        );
    }

    #[test]
    fn rows_join_at_any_scroll_and_scale() {
        for scale in [1., 1.25, 1.5, 2.] {
            for top in [0., 0.3, 7.77] {
                let [Stroke::Straight(above)] = strokes(Line::Through, true, level(top), scale)[..]
                else {
                    panic!("one straight line");
                };
                let [Stroke::Straight(below), _] =
                    strokes(Line::Fork, true, level(top + 26.), scale)[..]
                else {
                    panic!("a line and its arm");
                };
                assert_eq!(above.left(), below.left());
                assert!((above.bottom() - below.top()).abs() < px(0.001));
            }
        }
    }

    #[test]
    fn lines_land_on_device_pixels() {
        assert_eq!(snap(px(12.7), 1.), px(12.));
        assert_eq!(snap(px(12.7), 2.), px(12.5));
        assert_eq!(snap(px(12.), 1.5), px(12.));
        assert_eq!(hairline(1.), px(1.));
        assert_eq!(hairline(2.) * 2., px(2.));
        assert_eq!(hairline(0.5), px(2.));
    }
}
