//! A process with a menu of signals.
//!
//! `just example context_menu` opens a window with a right-click menu.
//! `just screenshots context_menu capture .tmp/after` renders the open submenu to a PNG.

use std::time::Duration;

use ely_core::{
    primitives::IconName,
    theme::{ActiveTheme as _, Mode, Theme},
};
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_components::{ContextMenu, Menu, MenuItem};
use gpui_screenshots::{Runner, Scene};

#[cfg(test)]
#[path = "tests/context_menu.rs"]
mod tests;

const WIDTH: f32 = 820.;
const HEIGHT: f32 = 280.;

struct Process {
    focus: FocusHandle,
    asked: SharedString,
}

impl Process {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            asked: "Right-press for the menu".into(),
        }
    }

    fn menu(&self, cx: &mut Context<Self>) -> Menu {
        let item = |label: &'static str| {
            let view = cx.entity();
            MenuItem::new(label).on_click(move |_, cx| {
                view.update(cx, |process, cx| {
                    process.asked = label.into();
                    cx.notify();
                })
            })
        };
        let kill = Menu::new()
            .item(
                item("Terminate")
                    .icon(IconName::X)
                    .trailing("SIGTERM")
                    .tooltip("Asks the process to exit. Most programs clean up first."),
            )
            .item(
                item("Force Quit")
                    .icon(IconName::OctagonAlert)
                    .trailing("SIGKILL")
                    .tooltip("Ends the process at once. It cannot clean up."),
            )
            .separator()
            .item(item("Pause").icon(IconName::Pause).trailing("SIGSTOP"))
            .item(
                item("Resume")
                    .icon(IconName::Play)
                    .trailing("SIGCONT")
                    .disabled(true)
                    .tooltip("Nothing is paused."),
            );
        Menu::new()
            .item(item("Copy Name").icon(IconName::Copy))
            .item(item("Open Folder").icon(IconName::FolderOpen))
            .separator()
            .item(MenuItem::submenu("Kill", kill).icon(IconName::Zap))
    }
}

impl Render for Process {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu(cx);
        let colors = &cx.theme().colors;
        div()
            .size_full()
            .track_focus(&self.focus)
            .bg(colors.bg)
            .text_color(colors.fg)
            .child(
                ContextMenu::new("process", menu)
                    .size_full()
                    .child(div().p_4().child(self.asked.clone())),
            )
    }
}

fn init(cx: &mut App) -> anyhow::Result<()> {
    ely_core::init(cx)?;
    Theme::set_mode_now(Mode::Dark, cx);
    Ok(())
}

fn screenshots() -> Runner<(), Process> {
    Runner::new("context_menu")
        .assets(ely_core::Assets)
        .init(init)
        .on_appearance(|appearance, cx| {
            Theme::set_mode_now(Mode::from(appearance), cx);
        })
        .scene(
            Scene::new("context_menu")
                .size(WIDTH, HEIGHT)
                .view(|_, window, cx| cx.new(|cx| Process::new(window, cx)))
                .step(|driver, _| driver.right_click(24., 56.))
                .step(|driver, _| driver.press("up"))
                .step(|driver, _| driver.press("right"))
                .step(|driver, _| {
                    // The tooltip waits by the app's clock, and fades in by the real one.
                    driver.advance(Duration::from_secs(1));
                    driver.refresh()?;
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
            cx.open_window(options, |window, cx| cx.new(|cx| Process::new(window, cx)))
                .expect("the window opens");
        });
    Ok(())
}
