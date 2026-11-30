//! Components for GPUI that extend Ely's.
//!
//! They read Ely's theme, so call `ely_core::init` first and they match the
//! Ely components around them.

#![deny(missing_docs)]

mod column_tree;
mod context_menu;

pub use column_tree::{Align, Column, ColumnTree, Sections, TreeRow};
pub use context_menu::{ContextMenu, Menu, MenuItem};
