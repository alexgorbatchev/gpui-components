//! A file tree with sizes and dates.
//!
//! `just example column_tree` opens it in a window.
//! `just screenshots column_tree capture .tmp/after` renders it to a PNG.

use std::{collections::HashSet, time::Duration};

use ely_core::theme::{ActiveTheme as _, Mode, Theme};
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, FontWeight, IntoElement, ParentElement,
    Render, Styled, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_components::{Align, Column, ColumnTree, TreeRow};
use gpui_screenshots::{Runner, Scene};

#[cfg(test)]
#[path = "tests/column_tree.rs"]
mod tests;

const WIDTH: f32 = 560.;
const HEIGHT: f32 = 380.;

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

fn screenshots() -> Runner<(), Files> {
    Runner::new("column_tree")
        .assets(ely_core::Assets)
        .init(init)
        .on_appearance(|appearance, cx| {
            Theme::set_mode_now(Mode::from(appearance), cx);
        })
        .scene(
            Scene::new("column_tree")
                .size(WIDTH, HEIGHT)
                .view(|_, window, cx| cx.new(|cx| Files::new(window, cx)))
                .step(|driver, _| {
                    driver.sleep(Duration::from_millis(300));
                    Ok(())
                }),
        )
}

fn main() -> anyhow::Result<()> {
    if std::env::args_os().nth(1).is_some() {
        return screenshots().run();
    }
    gpui_platform::application()
        .with_assets(ely_core::Assets)
        .run(|cx| {
            init(cx).expect("Ely starts");
            let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| cx.new(|cx| Files::new(window, cx)))
                .expect("the window opens");
        });
    Ok(())
}
