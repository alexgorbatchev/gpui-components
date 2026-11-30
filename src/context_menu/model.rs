use std::rc::Rc;

use ely_core::primitives::IconName;
use gpui::{App, SharedString, Window};

pub(super) type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a row does when chosen.
#[derive(Clone)]
pub(super) enum Kind {
    Run(Option<Run>),
    Sub(Menu),
}

/// One row of a [`Menu`].
#[derive(Clone)]
pub struct MenuItem {
    pub(super) label: SharedString,
    pub(super) icon: Option<IconName>,
    pub(super) trailing: Option<SharedString>,
    pub(super) tooltip: Option<SharedString>,
    pub(super) disabled: bool,
    pub(super) kind: Kind,
}

impl MenuItem {
    fn with(label: impl Into<SharedString>, kind: Kind) -> Self {
        Self {
            label: label.into(),
            icon: None,
            trailing: None,
            tooltip: None,
            disabled: false,
            kind,
        }
    }

    /// A row that reads `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self::with(label, Kind::Run(None))
    }

    /// A row that opens `menu` beside it.
    pub fn submenu(label: impl Into<SharedString>, menu: Menu) -> Self {
        Self::with(label, Kind::Sub(menu))
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Quiet text at the row's end.
    pub fn trailing(mut self, text: impl Into<SharedString>) -> Self {
        self.trailing = Some(text.into());
        self
    }

    /// What the row does, shown beside the menu once the pointer or the keyboard
    /// rests on the row.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Shows the row but takes no press.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs when the row is chosen. A row that opens a submenu only opens it.
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        if let Kind::Run(run) = &mut self.kind {
            *run = Some(Rc::new(handler));
        }
        self
    }

    pub(super) fn opens(&self) -> bool {
        matches!(self.kind, Kind::Sub(_))
    }
}

#[derive(Clone)]
pub(super) enum Entry {
    Item(MenuItem),
    Separator,
}

/// Rows and separators of a [`ContextMenu`](super::ContextMenu).
#[derive(Clone, Default)]
pub struct Menu {
    pub(super) entries: Vec<Entry>,
}

impl Menu {
    /// An empty menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a row.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    /// Adds a hairline.
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    pub(super) fn get(&self, at: usize) -> Option<&MenuItem> {
        match self.entries.get(at) {
            Some(Entry::Item(item)) => Some(item),
            _ => None,
        }
    }

    /// The next enabled row from `from`, stepping by `by` and wrapping.
    pub(super) fn step(&self, from: Option<usize>, by: isize) -> Option<usize> {
        let count = self.entries.len() as isize;
        let mut at = from.map_or(if by > 0 { -1 } else { count }, |at| at as isize);
        for _ in 0..count {
            at = (at + by).rem_euclid(count);
            if self.get(at as usize).is_some_and(|item| !item.disabled) {
                return Some(at as usize);
            }
        }
        None
    }
}
