use super::TreeRow;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    /// Select a row.
    To(usize),
    /// Open or close a branch.
    Toggle(usize, bool),
    /// Toggle a branch, or act on a leaf.
    Activate(usize),
}

/// What `key` does with the row `at` selected, where a page holds `page` rows.
pub(super) fn step(rows: &[TreeRow], at: Option<usize>, key: &str, page: usize) -> Option<Move> {
    let last = rows.len().checked_sub(1)?;
    let Some(at) = at.map(|at| at.min(last)) else {
        // Nothing is selected yet: movement starts at an end.
        return match key {
            "down" | "home" | "pagedown" => Some(Move::To(0)),
            "up" | "end" | "pageup" => Some(Move::To(last)),
            _ => None,
        };
    };
    let row = &rows[at];
    match key {
        "up" => Some(Move::To(at.saturating_sub(1))),
        "down" => Some(Move::To((at + 1).min(last))),
        "home" => Some(Move::To(0)),
        "end" => Some(Move::To(last)),
        "pageup" => Some(Move::To(at.saturating_sub(page))),
        "pagedown" => Some(Move::To((at + page).min(last))),
        "enter" => Some(Move::Activate(at)),
        "left" if row.open == Some(true) => Some(Move::Toggle(at, false)),
        "left" => rows[..at]
            .iter()
            .rposition(|above| above.depth < row.depth)
            .map(Move::To),
        "right" if row.open == Some(false) => Some(Move::Toggle(at, true)),
        "right" if row.open == Some(true) => rows
            .get(at + 1)
            .filter(|below| below.depth > row.depth)
            .map(|_| Move::To(at + 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> [TreeRow; 5] {
        [
            TreeRow::branch("a", "a", 0, true),
            TreeRow::branch("b", "b", 1, true),
            TreeRow::leaf("c", "c", 2),
            TreeRow::leaf("d", "d", 1),
            TreeRow::branch("e", "e", 0, false),
        ]
    }

    #[test]
    fn movement_stops_at_the_ends() {
        let rows = rows();
        for (at, key, to) in [
            (0, "up", 0),
            (0, "down", 1),
            (4, "down", 4),
            (2, "home", 0),
            (2, "end", 4),
            (4, "pageup", 1),
            (1, "pageup", 0),
            (0, "pagedown", 3),
            (3, "pagedown", 4),
        ] {
            assert_eq!(
                step(&rows, Some(at), key, 3),
                Some(Move::To(to)),
                "{key} {at}"
            );
        }
    }

    #[test]
    fn sideways_keys_open_close_and_climb() {
        let rows = rows();
        for (at, key, then) in [
            (0, "left", Some(Move::Toggle(0, false))),
            (2, "left", Some(Move::To(1))),
            (3, "left", Some(Move::To(0))),
            (4, "left", None),
            (4, "right", Some(Move::Toggle(4, true))),
            (1, "right", Some(Move::To(2))),
            (2, "right", None),
        ] {
            assert_eq!(step(&rows, Some(at), key, 1), then, "{key} {at}");
        }
        let empty = [
            TreeRow::branch("a", "a", 0, true),
            TreeRow::leaf("b", "b", 0),
        ];
        assert_eq!(step(&empty, Some(0), "right", 1), None, "nothing under it");
    }

    #[test]
    fn enter_activates_and_other_keys_pass() {
        let rows = rows();
        assert_eq!(step(&rows, Some(2), "enter", 1), Some(Move::Activate(2)));
        assert_eq!(step(&rows, Some(2), "q", 1), None);
    }

    #[test]
    fn without_a_selection_movement_starts_at_an_end() {
        let rows = rows();
        assert_eq!(step(&rows, None, "down", 1), Some(Move::To(0)));
        assert_eq!(step(&rows, None, "end", 1), Some(Move::To(4)));
        assert_eq!(step(&rows, None, "enter", 1), None);
        assert_eq!(step(&[], Some(3), "down", 1), None);
        assert_eq!(
            step(&rows, Some(9), "up", 1),
            Some(Move::To(3)),
            "rows left"
        );
    }
}
