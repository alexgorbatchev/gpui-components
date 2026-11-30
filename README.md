# gpui-components

Components for [GPUI](https://www.gpui.rs) that extend [Ely](https://elygpui.com), for GPUI apps that already use Ely.

![ColumnTree showing a file tree with sizes and dates](docs/column_tree.png)

## What It Does

- Adds components Ely does not have, in Ely's theme, density and fonts.
- Provides `ColumnTree`, a tree with columns. Its owner keeps what is open and selected, one row or several.

## How It Works

1. Pass the rows that are visible, depth first, each with a key, a depth and whether it is open.
2. Draw each label and cell from a row number, and answer presses with `on_select`, `on_toggle` and, for a menu, `on_secondary`.
3. Change your state and render again.

## How it Really Works

- Components are GPUI elements built each frame. `ColumnTree` keeps only a scroll position between frames, and only until you pass your own scroll handle.
- `ColumnTree` draws only rows in view.
- Lines join each row to its parent's and end at the last one. `ColumnTree` reads them from the rows' depths, so pass rows depth first.
- It takes the keyboard only while a focus handle you pass has focus.
- It reads Ely's theme and panics if Ely was not initialized.
- Nothing touches the network, the filesystem or the environment.

## Prerequisites

- Rust 1.95 or newer.
- Ely (`ely-core` 0.2.0) and the GPUI release it requires (`gpui-pre` 0.3.10).
- `ely_core::init(cx)` or `ely_gpui_component::init(cx)` before the first window.

## Installation

```sh
cargo add gpui-components --git https://github.com/alexgorbatchev/gpui-components
```

## Quick Start

```rust
use gpui::{IntoElement, ParentElement, Styled, div, px};
use gpui_components::{Align, Column, ColumnTree, TreeRow};

fn files(open: bool) -> impl IntoElement {
    let mut rows = vec![TreeRow::branch("src", "src", 0, open)];
    if open {
        rows.push(TreeRow::leaf("src/main.rs", "main.rs", 1));
    }
    ColumnTree::new("files", rows)
        .title("Name", |title| title)
        .columns([Column::new("Size", px(80.)).align(Align::End)])
        .cell(|row, _column, _, _| {
            div().child(["2 KB", "1 KB"][row]).into_any_element()
        })
        .on_toggle(|_row, _open, _, _| { /* update your state */ })
        .h(px(320.))
}
```

[`examples/column_tree.rs`](examples/column_tree.rs) is a complete app with selection and the keyboard.

## API

| Export | Description |
| :--- | :--- |
| `ColumnTree` | The tree. `new(id, rows)`, then `title`, `columns`, `label`, `cell`, `leading`, `above`, `behind`, `selected`, `also_selected`, `row_height`, `track_scroll`, `track_focus`, `on_select`, `on_toggle`, `on_activate`, `on_secondary`, `on_hover`, and any GPUI style |
| `TreeRow` | One visible row: `leaf(key, name, depth)` or `branch(key, name, depth, open)` |
| `Column` | A column: `new(title, width)`, `align`, and any GPUI style for its title |
| `Align` | `Start` or `End` |

## Compatibility

macOS and Linux. Ely 0.2 pins one GPUI release, so this crate does too.
