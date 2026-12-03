//! A file tree with sizes and dates.
//!
//! `cargo run --example column_tree` opens it in a window;
//! `cargo run --example column_tree -- tree.png` draws it to a file.

use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Duration};

use anyhow::Context as _;
use ely_core::theme::{ActiveTheme as _, Mode, Theme};
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, FontWeight, HeadlessAppContext,
    IntoElement, ParentElement, Render, Styled, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, size,
};
use gpui_components::{Align, Column, ColumnTree, TreeRow};

/// A path's depth, name, size, and date. Folders have no size of their own.
type File = (usize, &'static str, Option<&'static str>, &'static str);

const FILES: &[File] = &[
    (0, "gpui-components", None, "Nov 28"),
    (1, "src", None, "Nov 28"),
    (2, "column_tree", None, "Nov 28"),
    (3, "keys.rs", Some("4 KB"), "Nov 28"),
    (3, "mod.rs", Some("11 KB"), "Nov 28"),
    (3, "row.rs", Some("5 KB"), "Nov 28"),
    (2, "lib.rs", Some("1 KB"), "Nov 27"),
    (1, "Cargo.toml", Some("1 KB"), "Nov 27"),
    (0, "notes", None, "Nov 20"),
    (1, "ideas.md", Some("2 KB"), "Nov 20"),
    (0, "README.md", Some("3 KB"), "Nov 26"),
];

struct Files {
    open: HashSet<usize>,
    selected: Option<usize>,
    focus: FocusHandle,
}

impl Files {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            open: HashSet::from([0, 1, 2]),
            selected: Some(4),
            focus,
        }
    }

    /// The files whose folders are all open.
    fn visible(&self) -> Vec<usize> {
        let mut shown_to = usize::MAX;
        let mut visible = Vec::new();
        for (at, (depth, _, bytes, _)) in FILES.iter().enumerate() {
            if *depth > shown_to {
                continue;
            }
            visible.push(at);
            let shut = bytes.is_none() && !self.open.contains(&at);
            shown_to = if shut { *depth } else { usize::MAX };
        }
        visible
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let visible = self.visible();
        let rows: Vec<_> = visible
            .iter()
            .map(|&at| match FILES[at] {
                (depth, name, None, _) => {
                    TreeRow::branch(at.to_string(), name, depth, self.open.contains(&at))
                }
                (depth, name, Some(_), _) => TreeRow::leaf(at.to_string(), name, depth),
            })
            .collect();
        let selected = self
            .selected
            .and_then(|file| visible.iter().position(|at| *at == file));
        let (select, toggle) = (cx.entity(), cx.entity());
        let (selects, toggles) = (visible.clone(), visible.clone());
        let heading = |column: Column| column.text_color(colors.fg_muted);
        let muted = colors.fg_muted;
        div().size_full().p_4().bg(colors.bg).child(
            ColumnTree::new("files", rows)
                .flush_start()
                .title("Name", move |title| {
                    title.text_color(muted).font_weight(FontWeight::MEDIUM)
                })
                .columns([
                    heading(Column::new("Size", px(80.)).align(Align::End)),
                    heading(Column::new("Changed", px(100.)).align(Align::End)).pr_2(),
                ])
                .cell(move |row, column, _, _| {
                    let (_, _, bytes, changed) = FILES[visible[row]];
                    let text = [bytes.unwrap_or("—"), changed][column];
                    div()
                        .when(column == 1, |cell| cell.pr_2())
                        .text_color(muted)
                        .child(text)
                        .into_any_element()
                })
                .selected(selected)
                .track_focus(&self.focus)
                .on_select(move |row, _, cx| {
                    select.update(cx, |files, cx| {
                        files.selected = Some(selects[row]);
                        cx.notify();
                    })
                })
                .on_toggle(move |row, open, _, cx| {
                    toggle.update(cx, |files, cx| {
                        let file = toggles[row];
                        if open {
                            files.open.insert(file);
                        } else {
                            files.open.remove(&file);
                        }
                        files.selected = Some(file);
                        cx.notify();
                    })
                })
                .size_full(),
        )
    }
}

fn init(cx: &mut App) -> anyhow::Result<()> {
    ely_core::init(cx)?;
    Theme::set_mode_now(Mode::Dark, cx);
    Ok(())
}

fn draw(file: PathBuf) -> anyhow::Result<()> {
    let platform = gpui_platform::current_platform(true);
    let mut cx = HeadlessAppContext::with_platform(
        platform.text_system(),
        Arc::new(ely_core::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(init)?;
    let window = cx.open_window(size(px(560.), px(380.)), |window, cx| {
        cx.new(|cx| Files::new(window, cx))
    })?;
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(300));
    cx.update(|cx| window.update(cx, |_, _, cx| cx.notify()))?;
    cx.run_until_parked();
    cx.capture_screenshot(window.into())?
        .save(&file)
        .with_context(|| format!("write {}", file.display()))
}

fn main() -> anyhow::Result<()> {
    if let Some(file) = std::env::args_os().nth(1) {
        return draw(file.into());
    }
    gpui_platform::application()
        .with_assets(ely_core::Assets)
        .run(|cx| {
            init(cx).expect("Ely starts");
            let bounds = Bounds::centered(None, size(px(560.), px(380.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| cx.new(|cx| Files::new(window, cx)))
                .expect("the window opens");
        });
    Ok(())
}
