//! The settings in GPUI's test context: where the cards, the pictures to choose a look by and the lines that open the advanced
//! settings are drawn at the sizes the window comes in, and what a click on them does. Nothing is started and nothing is written.

use super::*;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};
use std::collections::BTreeMap;

/// The window's controls are known to one registry for the whole process: one window at a time reads it.
static WINDOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Where each named control was drawn: x, y, width, height.
type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// The settings on `page`, in a window of this size, with the config as it comes with nothing written.
fn settings_window(
    cx: &mut TestAppContext,
    page: Page,
    (width, height): (f32, f32),
    appearance: Appearance,
) -> (std::sync::MutexGuard<'static, ()>, AnyWindowHandle, Entity<SettingsView>) {
    let guard = WINDOW_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let theme = Theme::new(appearance);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| SettingsView::new(&Config::default(), theme, ThemeChoice::Auto, window, cx))
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        view.update(cx, |view, cx| view.go(page, window, cx));
    })
    .expect("the window is open");
    (guard, handle, view)
}

/// A frame is drawn twice (a scrolled body knows its length one frame late), and the controls it drew are read.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .expect("the window is open");
    crate::probe::all()
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(": ")?;
            let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
            Some((name.to_string(), (nums.next()?, nums.next()?, nums.next()?, nums.next()?)))
        })
        .collect()
}

#[gpui_kit::test]
fn explore(cx: &mut TestAppContext) {
    for size in [(1130.0, 700.0), (1180.0, 760.0)] {
        let (_guard, handle, _view) = settings_window(cx, Page::Appearance, size, Appearance::Dark);
        let seen = cx.update_window(handle, |_, window, _| crate::scale::viewport(window)).unwrap();
        eprintln!("asked {size:?}, viewport {seen:?}");
        let boxes = drawn(cx, handle);
        for (name, (x, y, w, h)) in &boxes {
            eprintln!("{name}: {x:.0} {y:.0} {w:.0} {h:.0}");
        }
    }
}
