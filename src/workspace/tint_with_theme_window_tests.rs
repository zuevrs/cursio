//! The window's side of `tint_with_theme` (b3480): a window that is made with the tint off is dressed without it from its first frame, a window takes the setting when it moves
//! (`set_tint_with_theme`, which dresses the window again) and puts the look back exactly as it was when the tint is turned on again. The surfaces of the window move; the
//! colours of the panes and of the terminal do not.

use super::*;
use crate::config::InterfaceStyle;
use crate::theme::{Appearance, schemes};
use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};

/// The settings of a window in the Classic style, whatever a person's own window would wear until it is told: the glass lays an alpha over the surfaces that the tests below compare.
fn classic() -> Config {
    Config { interface_style: InterfaceStyle::Classic, ..Config::default() }
}

/// A window of the test platform whose workspace has no tab and no server (as `door_tests::quiet_workspace` makes it), worn in this look and made with this config.
fn open(cx: &mut TestAppContext, config: Config, scheme: &'static crate::theme::Scheme) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let session = Session::connect(false).expect("test session");
                session.close();
                let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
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

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, on: bool) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_tint_with_theme(on, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// A look that is not one of Cursio's two: its surfaces are worked out from its colours, so the tint has something to take away.
fn nord() -> &'static crate::theme::Scheme {
    schemes::find("nord").expect("the list has Nord")
}

#[gpui_kit::test]
fn a_window_takes_cursios_own_surfaces_when_the_tint_goes_off_and_gives_the_look_back_when_it_comes_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, classic(), nord());
    let tinted = theme_of(cx, &workspace);
    let ours = Theme::from_scheme(schemes::default_for(Appearance::Dark));
    assert_ne!(tinted.sidebar, ours.sidebar, "the look has surfaces of its own to take away");
    ask(cx, handle, &workspace, false);
    let neutral = theme_of(cx, &workspace);
    assert_eq!((neutral.ground, neutral.sidebar, neutral.overlay), (ours.ground, ours.sidebar, ours.overlay), "the window is Cursio's own");
    assert_eq!((neutral.term, neutral.raised, neutral.accent), (tinted.term, tinted.raised, tinted.accent), "the panes and the terminal are still the look's");
    assert_eq!(neutral.scheme, "nord", "and it is still Nord that is worn");
    ask(cx, handle, &workspace, true);
    assert_eq!(theme_of(cx, &workspace), tinted, "the look is back exactly as it was");
}

#[gpui_kit::test]
fn a_window_that_is_made_with_the_tint_off_wears_it_from_its_first_frame(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, Config { tint_with_theme: false, ..classic() }, nord());
    let made = theme_of(cx, &workspace);
    let (look, ours) = (Theme::from_scheme(nord()), Theme::from_scheme(schemes::default_for(Appearance::Dark)));
    assert_eq!((made.ground, made.sidebar), (ours.ground, ours.sidebar), "the surfaces of the window are Cursio's own");
    assert_eq!((made.term.bg, made.term.fg, made.term.ansi), (look.term.bg, look.term.fg, look.term.ansi), "the terminal is the look's");
    // The table of colours 16 to 255 is the other thing a window makes of the look (`extended_palette`): it is not what is asked here.
    assert_eq!(made, Theme { term: made.term, ..look.with_neutral_chrome() }, "and the window is the theme's own step, nothing more");
}

#[gpui_kit::test]
fn the_same_word_again_dresses_nothing_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, classic(), nord());
    ask(cx, handle, &workspace, false);
    let once = theme_of(cx, &workspace);
    ask(cx, handle, &workspace, false);
    assert_eq!(theme_of(cx, &workspace), once, "a second Off is not a step further");
}

#[gpui_kit::test]
fn cursio_dark_is_cursios_own_colours_so_it_has_nothing_to_take_away(cx: &mut TestAppContext) {
    let (_guard, handle, own) = open(cx, classic(), schemes::default_for(Appearance::Dark));
    let before = theme_of(cx, &own);
    ask(cx, handle, &own, false);
    assert_eq!(theme_of(cx, &own), before, "the window is the same with no tint");
}
