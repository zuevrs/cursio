//! The window when the editor of a colour scheme has written a look (`Workspace::keep_saved_look`): a window that follows the system keeps the look for the side that its kind belongs to and goes on
//! following the system, any other window wears it and keeps it as its own, and a look that is gone by then puts the window back. The file is written by the shell, from the pick that the window
//! says, so here only the pick is heard and what the window does once the shell has taken the file up.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab of one stand-in pane, wearing Cursio's own dark look, with the file saying nothing of the looks.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn worn(cx: &mut TestAppContext, view: &Entity<Workspace>) -> &'static str {
    cx.update(|cx| view.read(cx).theme.scheme)
}

fn follows(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).follows_the_system())
}

/// What the window asks the shell to write, as picks.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    (heard, listening)
}

/// The colours of a look worn as the editor's preview is: tried, with nothing written.
fn tried(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: &str) {
    let look = *crate::theme::schemes::find(id).expect("a look of the list");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.try_colours(&look, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn saved(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.keep_saved_look(id, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// What the shell does once it has written a pick of the pair and read the file: the window is told the config as it is now, and the side the system is on. Whether the window changed its look.
fn shell_takes_up(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, light: ThemeChoice, dark: ThemeChoice, system: Appearance) -> bool {
    let changed = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |ws, cx| {
                let config = Config { theme_light: light, theme_dark: dark, ..ws.config.clone() };
                ws.apply_config(&config, cx);
                ws.follow_system(system, window, cx)
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    changed
}

#[gpui_kit::test]
fn a_window_that_follows_the_system_keeps_a_saved_look_for_the_side_of_its_kind_and_goes_on_following_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (heard, _listening) = listen(cx, &view);
    let began = worn(cx, &view);
    assert!(follows(cx, &view), "a window with a file that says nothing of the looks follows the system");
    tried(cx, handle, &view, "nord");
    assert_eq!(worn(cx, &view), "nord", "the sheet's colours are on the window");
    saved(cx, handle, &view, "dracula");
    assert_eq!(*heard.borrow(), [Pick::ThemeDark(ThemeChoice::from_word("dracula"))], "a dark look is kept for the dark side, and the single look of the window is not written");
    assert_eq!(worn(cx, &view), began, "the sheet's colours are put away: the window wears what the file said until the shell has taken the file up");
    assert!(follows(cx, &view), "and it still follows the system");
    // The shell takes the file up with the system dark: the window wears the look. Then the system turns light, and the window goes to its own light look and keeps the dark one for later.
    assert!(shell_takes_up(cx, handle, &view, ThemeChoice::Auto, ThemeChoice::from_word("dracula"), Appearance::Dark));
    assert_eq!(worn(cx, &view), "dracula");
    assert!(shell_takes_up(cx, handle, &view, ThemeChoice::Auto, ThemeChoice::from_word("dracula"), Appearance::Light));
    assert_eq!(worn(cx, &view), crate::theme::schemes::default_for(Appearance::Light).id);
    assert!(follows(cx, &view), "the system's turning is still followed");
}

#[gpui_kit::test]
fn a_saved_look_of_the_light_kind_is_kept_for_the_light_side(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (heard, _listening) = listen(cx, &view);
    tried(cx, handle, &view, "nord");
    saved(cx, handle, &view, "one-light");
    assert_eq!(*heard.borrow(), [Pick::ThemeLight(ThemeChoice::from_word("one-light"))]);
    assert!(follows(cx, &view));
}

#[gpui_kit::test]
fn a_window_that_does_not_follow_the_system_wears_the_saved_look_and_keeps_it_as_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (heard, _listening) = listen(cx, &view);
    cx.update(|cx| view.update(cx, |ws, _| ws.config.theme = ThemeChoice::Dark));
    assert!(!follows(cx, &view), "a window with a look of its own does not follow the system");
    tried(cx, handle, &view, "nord");
    saved(cx, handle, &view, "dracula");
    assert_eq!(worn(cx, &view), "dracula", "the window keeps the look it was shown");
    assert_eq!(*heard.borrow(), [Pick::Theme(ThemeChoice::from_word("dracula"))], "as its own, which is what a save of this window wrote before");
}

#[gpui_kit::test]
fn a_saved_look_that_is_gone_by_then_puts_the_window_back_and_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (heard, _listening) = listen(cx, &view);
    let began = worn(cx, &view);
    tried(cx, handle, &view, "nord");
    saved(cx, handle, &view, "a-look-that-is-not-there");
    assert_eq!(worn(cx, &view), began, "the window is back in the look it wore");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}
