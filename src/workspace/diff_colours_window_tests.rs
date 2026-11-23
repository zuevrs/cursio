//! The window's side of `diff_colours`: a window that is made with a choice is dressed in it from its first frame, a window takes it when the setting moves (`set_diff_colours`, which
//! dresses the window again) and gives the look back exactly as it was when the setting goes back to `standard`. The colours of a change move; nothing else of the look does.

use super::*;
use crate::config::DiffColours;
use crate::theme::Appearance;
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

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, choice: DiffColours) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_diff_colours(choice, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_window_takes_the_colours_when_the_setting_moves_and_gives_the_look_back_when_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Config::default());
    let standard = theme_of(cx, &workspace);
    assert_eq!((standard.diff_add(), standard.diff_del()), (standard.ok, standard.danger), "a window that was asked nothing draws a change as it always did");
    for choice in [DiffColours::ColourBlind, DiffColours::HighContrast] {
        ask(cx, handle, &workspace, choice);
        let moved = theme_of(cx, &workspace);
        assert_ne!(moved.diff_add(), standard.ok, "{choice:?}: an added line has the colour of the choice");
        assert_ne!(moved.diff_del(), standard.danger, "{choice:?}: and so has a removed one");
        assert_eq!(Theme { diff: None, ..moved }, standard, "{choice:?}: and nothing else of the look moved");
        ask(cx, handle, &workspace, DiffColours::Standard);
        assert_eq!(theme_of(cx, &workspace), standard, "{choice:?}: the look is back exactly as it was");
    }
}

#[gpui_kit::test]
fn a_window_that_is_made_with_a_choice_wears_it_from_its_first_frame(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, Config { diff_colours: DiffColours::ColourBlind, ..Config::default() });
    let made = theme_of(cx, &workspace);
    // The look as the scheme says it, with no window and no setting, and the theme's own step.
    let plain = Theme::from_scheme(crate::theme::schemes::default_for(Appearance::Dark));
    assert_eq!(made.diff, plain.with_diff_colours(DiffColours::ColourBlind).diff, "the colours are the ones that the theme's own step makes");
}

#[gpui_kit::test]
fn the_same_word_again_dresses_nothing_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Config::default());
    ask(cx, handle, &workspace, DiffColours::HighContrast);
    let once = theme_of(cx, &workspace);
    ask(cx, handle, &workspace, DiffColours::HighContrast);
    assert_eq!(theme_of(cx, &workspace), once, "a second one of the same is not a step further");
}
