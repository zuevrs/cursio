//! The bar over a pane's history (`terminal.scrollbar`) in a window of GPUI's test platform: `always` lays the library's bar over the pane with a show
//! mode of its own, `never` and `automatic` do not lay that layer (`automatic` is the library's own `vertical_scrollbar`, as it always was, and `never`
//! has none), and a change while the pane is open is taken up by the next frame. The thumb and its fade are the library's, pinned there.

use super::*;
use crate::config::ScrollbarSetting;
use crate::osc::{self, Taps};
use crate::probe::WindowGuard;
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<TerminalView>,
}

impl Scene {
    /// A pane with a hundred rows of history, with this setting for its bar, drawn.
    fn open(cx: &mut TestAppContext, setting: ScrollbarSetting) -> Scene {
        let guard = crate::probe::lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { cwd: Some("/Users/me/project".into()), ..pane_info_for_test(90) };
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
        session.unregister(90);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx)))
                .expect("a window")
        });
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        let text: String = (1..=100).map(|n| format!("row {n}\r\n")).collect();
        cx.update(|cx| {
            terminal.update(cx, |terminal, _| {
                osc::advance(&mut parser, &mut *terminal.term.lock(), &mut taps, None, text.as_bytes());
                terminal.grid_changed();
            });
        });
        cx.update(|cx| view.update(cx, |view, cx| view.set_scrollbar(setting, cx)));
        let scene = Scene { _guard: guard, handle, view };
        scene.draw(cx);
        scene
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The box of the layer that `always` lays, if one is drawn.
    fn layer(&self) -> Option<(f32, f32, f32, f32)> {
        crate::probe::drawn_of("terminal-scrollbar").map(|(x, y, w, h, ..)| (x, y, w, h))
    }
}

#[gpui_kit::test]
fn always_lays_the_libraries_bar_over_the_whole_pane(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, ScrollbarSetting::Always);
    let (_, _, width, height) = scene.layer().expect("the layer is drawn");
    let bounds = cx.update(|cx| scene.view.read(cx).geometry.bounds);
    assert!(width >= f32::from(bounds.size.width) - 1.0 && height >= f32::from(bounds.size.height) - 1.0, "the layer covers the pane: {width} x {height} over {bounds:?}");
}

#[gpui_kit::test]
fn automatic_and_never_lay_no_such_layer_and_the_pane_still_draws(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, ScrollbarSetting::Automatic);
    for setting in [ScrollbarSetting::Automatic, ScrollbarSetting::Never] {
        cx.update(|cx| scene.view.update(cx, |view, cx| view.set_scrollbar(setting, cx)));
        scene.draw(cx);
        assert_eq!(scene.layer(), None, "{setting:?}");
        assert!(cx.update(|cx| scene.view.read(cx).geometry.bounds.size.width) > px(100.0), "{setting:?}: the pane has its text");
    }
}

/// The system hides its bars again when the test is over, however it ends: the next test of a window finds it as a test's is (`access::bars_kept` is off).
struct BarsHidden;

impl Drop for BarsHidden {
    fn drop(&mut self) {
        crate::access::set_bars(true);
    }
}

// `build207` c4 (G27): where the system asks for scroll bars that stay (Windows with "Always show scroll bars"), the pane's `automatic` is the bar that stays, as `always` is; the
// person's `never` and `always` are not moved by it. The system is a word that a test says (`access::set_bars`, true for "hide them"), each of its two values.
#[gpui_kit::test]
fn automatic_is_the_bar_that_stays_while_the_system_keeps_its_bars_and_never_and_always_are_what_they_were(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, ScrollbarSetting::Automatic);
    let _hidden = BarsHidden;
    assert_eq!(scene.layer(), None, "a test's system hides its bars: automatic is the library's own layer, as it always was");
    for (setting, auto_hide, laid) in [
        (ScrollbarSetting::Automatic, false, true),
        (ScrollbarSetting::Automatic, true, false),
        (ScrollbarSetting::Always, true, true),
        (ScrollbarSetting::Always, false, true),
        (ScrollbarSetting::Never, false, false),
        (ScrollbarSetting::Never, true, false),
        (ScrollbarSetting::Automatic, false, true),
    ] {
        crate::access::set_bars(auto_hide);
        cx.update(|cx| scene.view.update(cx, |view, cx| view.set_scrollbar(setting, cx)));
        scene.draw(cx);
        let system = if auto_hide { "hides its bars" } else { "keeps its bars" };
        assert_eq!(scene.layer().is_some(), laid, "{setting:?}, the system {system}");
    }
}

#[gpui_kit::test]
fn a_system_that_changes_its_mind_while_the_pane_is_open_is_taken_up_by_the_next_frame(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, ScrollbarSetting::Automatic);
    let _hidden = BarsHidden;
    for (auto_hide, laid) in [(false, true), (true, false), (false, true)] {
        crate::access::set_bars(auto_hide);
        scene.draw(cx);
        assert_eq!(scene.layer().is_some(), laid, "auto_hide {auto_hide}: the setting of the pane did not change, the system did");
    }
}

#[gpui_kit::test]
fn a_change_while_the_pane_is_open_is_taken_up_by_the_next_frame_each_way(cx: &mut TestAppContext) {
    let scene = Scene::open(cx, ScrollbarSetting::Automatic);
    assert!(scene.layer().is_none());
    for (setting, laid) in [
        (ScrollbarSetting::Always, true),
        (ScrollbarSetting::Never, false),
        (ScrollbarSetting::Always, true),
        (ScrollbarSetting::Automatic, false),
    ] {
        cx.update(|cx| scene.view.update(cx, |view, cx| view.set_scrollbar(setting, cx)));
        scene.draw(cx);
        assert_eq!(scene.layer().is_some(), laid, "{setting:?}");
    }
}
