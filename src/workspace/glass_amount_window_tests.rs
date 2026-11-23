//! The window's side of `glass_amount`: a window that is made with an amount asks for the glass at it from its first frame, takes the amount when the setting moves (`set_glass_amount`, which
//! dresses the window again where the glass is worn) and gives the look back exactly as it was when the amount goes back to `0`. Where the glass is not worn (a Windows test platform, Reduce
//! transparency, the Classic style) the window keeps the amount for when it is and draws nothing different.

use super::*;
use crate::config::{GlassAmount, InterfaceStyle};
use crate::glass_style::Strength;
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

/// What the window is asked to wear, and whether it can wear it.
fn asked(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Strength, bool) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.look.strength(), ws.look.glassy())
    })
}

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, amount: i32) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_glass_amount(GlassAmount(amount), window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn glass() -> Config {
    Config { interface_style: InterfaceStyle::Glass, ..Config::default() }
}

#[gpui_kit::test]
fn a_window_takes_the_amount_when_the_setting_moves_and_gives_the_look_back_when_it_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, glass());
    let first = theme_of(cx, &workspace);
    let (shipped, worn) = asked(cx, &workspace);
    assert_eq!(shipped, crate::glass_style::strength(), "a window that was asked nothing wears the glass that ships");
    for (steps, more_through) in [(2, true), (-2, false)] {
        ask(cx, handle, &workspace, steps);
        let (strength, _) = asked(cx, &workspace);
        assert_eq!(strength, shipped.moved(steps), "{steps}: the window asks for the glass at the amount");
        assert_ne!(strength, shipped, "{steps}: and that is not the glass it had");
        let moved = theme_of(cx, &workspace);
        if worn {
            // The pane lets more of the desktop through at a step up and less at a step down; nothing else of the look is another one's.
            assert_eq!(moved.card.a < first.card.a, more_through, "{steps}: the card of a pane keeps {} of itself, it kept {}", moved.card.a, first.card.a);
            assert_ne!(moved, first, "{steps}: the glass moved");
        } else {
            assert_eq!(moved, first, "{steps}: a window that does not wear the glass is dressed as it was");
        }
        ask(cx, handle, &workspace, 0);
        assert_eq!(theme_of(cx, &workspace), first, "{steps}: the look is back exactly as it was");
        assert_eq!(asked(cx, &workspace).0, shipped, "{steps}: and so is the glass it asks for");
    }
}

#[gpui_kit::test]
fn a_window_that_is_made_with_an_amount_asks_for_the_glass_at_it_from_its_first_frame(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, Config { glass_amount: GlassAmount(3), ..glass() });
    let (strength, worn) = asked(cx, &workspace);
    assert_eq!(strength, crate::glass_style::strength().moved(3));
    if worn {
        let plain = Theme::from_scheme(crate::theme::schemes::default_for(Appearance::Dark));
        assert_eq!(theme_of(cx, &workspace).card.a, plain.glassy_with(strength).card.a, "the pane is dressed in the amount of the file");
    }
}

#[gpui_kit::test]
fn the_same_amount_again_dresses_nothing_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, glass());
    ask(cx, handle, &workspace, 1);
    let once = theme_of(cx, &workspace);
    ask(cx, handle, &workspace, 1);
    assert_eq!(theme_of(cx, &workspace), once, "a second one of the same is not a step further");
}

#[gpui_kit::test]
fn a_classic_window_keeps_the_amount_for_when_it_is_glass_and_draws_nothing_different(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Config { interface_style: InterfaceStyle::Classic, ..Config::default() });
    let classic = theme_of(cx, &workspace);
    ask(cx, handle, &workspace, 3);
    assert_eq!(theme_of(cx, &workspace), classic, "a solid window does not change with the glass's amount");
    assert_eq!(asked(cx, &workspace).0, crate::glass_style::strength().moved(3), "but it keeps what it was told");
}
