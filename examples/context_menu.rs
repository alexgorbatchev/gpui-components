//! A process with a menu of signals.
//!
//! `cargo run --example context_menu` opens it in a window, where a right press opens
//! the menu; `cargo run --example context_menu -- menu.png` draws it to a file.

use std::{path::PathBuf, sync::Arc, time::Duration};

use anyhow::Context as _;
use ely_core::{
    primitives::IconName,
    theme::{ActiveTheme as _, Mode, Theme},
};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, FocusHandle, HeadlessAppContext,
    IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    ParentElement, PlatformInput, Render, SharedString, Styled, Window, WindowBounds,
    WindowOptions, div, point, prelude::*, px, size,
};
use gpui_components::{ContextMenu, Menu, MenuItem};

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

/// Draws the window once the menu is open on the row that keys lead to.
fn draw(file: PathBuf) -> anyhow::Result<()> {
    let platform = gpui_platform::current_platform(true);
    let mut cx = HeadlessAppContext::with_platform(
        platform.text_system(),
        Arc::new(ely_core::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(init)?;
    let window: AnyWindowHandle = cx
        .open_window(size(px(820.), px(280.)), |window, cx| {
            cx.new(|cx| Process::new(window, cx))
        })?
        .into();
    cx.run_until_parked();
    let mut events = vec![PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Right,
        position: point(px(24.), px(56.)),
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    })];
    for key in ["up", "right"] {
        let keystroke = Keystroke::parse(key)?;
        events.push(PlatformInput::KeyDown(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        }));
        events.push(PlatformInput::KeyUp(KeyUpEvent { keystroke }));
    }
    let refresh = |cx: &mut HeadlessAppContext| {
        cx.update(|cx| window.update(cx, |_, window, _| window.refresh()))?;
        cx.run_until_parked();
        anyhow::Ok(())
    };
    for event in events {
        cx.update(|cx| window.update(cx, |_, window, cx| window.dispatch_event(event, cx)))?;
        refresh(&mut cx)?;
    }
    // The tooltip waits by the app's clock, and fades in by the real one.
    cx.advance_clock(Duration::from_secs(1));
    refresh(&mut cx)?;
    std::thread::sleep(Duration::from_millis(300));
    refresh(&mut cx)?;
    cx.capture_screenshot(window)?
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
            let bounds = Bounds::centered(None, size(px(820.), px(280.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| cx.new(|cx| Process::new(window, cx)))
                .expect("the window opens");
        });
    Ok(())
}
