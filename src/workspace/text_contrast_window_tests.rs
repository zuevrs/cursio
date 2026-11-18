//! The window's side of `text_contrast` (b2025): a window that is made with `higher` is dressed in it from its first frame, a window takes it when the setting moves (`set_text_contrast`,
//! the one place that dresses the window again) and puts the look back exactly as it was when the setting goes back to `normal`. The words of the window move; the colours of the
//! terminal's panes do not.

use super::*;
use crate::config::TextContrast;
use crate::theme::{Appearance, contrast, to_hsla};
use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};

/// A window of the test platform whose workspace has no tab and no server (as `door_tests::quiet_workspace` makes it), made with this config.
fn open(cx: &mut TestAppContext, config: Config) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let session = Session::connect(false).expect("test session");
                session.close();
                let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
                let scheme = crate::theme::schemes::default_for(Appearance::Dark);
                let mut ws = Workspace::new(scheme, config, session, crate::config::State::default(), None, machines, window, cx);
                ws._scan = None;
                ws._quiet = None;
                ws._news = None;
                ws.files.watch = None;
                ws.projects.watch = None;
                ws.browser = super::browser_view::Browser::new(cx);
                ws.runs = super::schedules::Runs::default();
                let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
                for id in ids {
                    ws.session.unregister(id);
                }
                ws.tabs.clear();
                ws.panes.clear();
                ws
            })
        })
        .expect("a window")
    });
    (guard, handle, view)
}

fn theme_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Theme {
    cx.update(|cx| workspace.read(cx).theme)
}

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, contrast: TextContrast) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_text_contrast(contrast, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// How far a colour of the window's words is from the window's own ground.
fn reads(theme: &Theme, ink: gpui_kit::Hsla) -> f32 {
    contrast(crate::theme::over(ink, to_hsla(theme.term.bg)), to_hsla(theme.term.bg))
}

#[gpui_kit::test]
fn a_window_takes_the_higher_words_when_the_setting_moves_and_gives_the_look_back_when_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Config::default());
    let normal = theme_of(cx, &workspace);
    ask(cx, handle, &workspace, TextContrast::Higher);
    let higher = theme_of(cx, &workspace);
    for (what, before, after) in [("main", normal.text, higher.text), ("quiet", normal.text_dim, higher.text_dim), ("faintest", normal.text_faint, higher.text_faint)] {
        assert!(reads(&higher, after) > reads(&normal, before), "the {what} words are further from the ground: {:.2} to 1 and not {:.2}", reads(&higher, after), reads(&normal, before));
    }
    assert_eq!(higher.term, normal.term, "the colours of the panes are the terminal's and did not move");
    assert_eq!((higher.accent, higher.danger, higher.focus), (normal.accent, normal.danger, normal.focus), "the colours that the look chooses did not move");
    ask(cx, handle, &workspace, TextContrast::Normal);
    assert_eq!(theme_of(cx, &workspace), normal, "the look is back exactly as it was");
}

#[gpui_kit::test]
fn a_window_that_is_made_with_higher_wears_it_from_its_first_frame(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, Config { text_contrast: TextContrast::Higher, ..Config::default() });
    let made = theme_of(cx, &workspace);
    // The look as the scheme says it, with no window and no setting.
    let plain = Theme::from_scheme(crate::theme::schemes::default_for(Appearance::Dark));
    assert!(reads(&made, made.text) > reads(&plain, plain.text), "the main words of a window made with higher are further from the ground than the look's own");
    assert_eq!(made.text, plain.with_text_contrast(TextContrast::Higher).text, "and are the ones that the theme's own step makes");
}

#[gpui_kit::test]
fn the_same_word_again_dresses_nothing_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Config::default());
    ask(cx, handle, &workspace, TextContrast::Higher);
    let once = theme_of(cx, &workspace);
    ask(cx, handle, &workspace, TextContrast::Higher);
    assert_eq!(theme_of(cx, &workspace), once, "a second Higher is not a step further");
}
