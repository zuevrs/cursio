//! The button under `Also the screen` of the Tools page (`Allow in System Settings`) goes the way that the buttons of the Permissions page go: macOS is asked once for what is missing (`screen::ask_access`), the
//! pane of System Settings is opened, and a pane that this macOS has not is followed by System Settings itself, once. A refusal is never a second ask, and where neither is taken the press is over after
//! the two. macOS is never asked and nothing is opened: `Fake` is the Mac here, and keeps what it was told to open and what it says no to.

use super::tools_calm::tools_window;
use super::*;
use crate::screen::{Access, Need};
use crate::settings_ui::permissions_page::{Fake, SETTINGS_ROOT};
use crate::speech;
use crate::testkit::screen::{asked, pretend_access, pretend_second};

const NONE: Access = Access { recording: false, accessibility: false };
const SCREEN_ONLY: Access = Access { recording: true, accessibility: false };

/// What a press asks first and opens first, for what macOS has allowed: the screen, and then the mouse and the keyboard.
const FIRST_MISSING: [(Access, Need); 2] = [(NONE, Need::Recording), (SCREEN_ONLY, Need::Accessibility)];

/// What a test says of macOS (what it has allowed, what a new program of the same code answers) is of the thread of the test, and is let go when the test is over, however it ends.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        pretend_access(None);
        pretend_second(None);
    }
}

/// The Tools page at the level `Also the screen`, macOS saying `access` to the copy that runs, with `fake` for the Mac that the page opens panes through.
fn page(cx: &mut TestAppContext, access: Access, fake: &Rc<RefCell<Fake>>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    pretend_access(Some(access));
    // A new program of the same code is not let either, so the row says what it always said (`tools_screen` does the same).
    pretend_second(Some(false));
    let opened = tools_window(cx, &Config { tools: config::ToolsConfig { set: config::ToolsSet::Screen }, ..Config::default() });
    cx.update_window(opened.1, |_, _, cx| opened.2.update(cx, |view, _| view.permissions_system = Box::new(fake.clone()))).expect("the window is open");
    drawn(cx, opened.1);
    opened
}

#[gpui_kit::test]
fn a_pane_that_opens_is_the_one_open_of_a_press_and_macos_is_asked_once(cx: &mut TestAppContext) {
    let _reset = Reset;
    for (access, need) in FIRST_MISSING {
        let fake = Fake::saying(access, speech::Access::Ready, Some(2));
        let (_guard, handle, _view) = page(cx, access, &fake);
        let before = asked().len();
        click(cx, handle, "tools-screen-access-allow");
        assert_eq!(asked()[before..], [need], "macOS was asked once, for the first thing missing with {access:?}");
        assert_eq!(fake.borrow().opened, [need.pane_address()], "its pane, and no System Settings after a pane that opened, with {access:?}");
    }
}

#[gpui_kit::test]
fn a_pane_that_this_macos_has_not_is_followed_by_system_settings_itself_once_and_macos_is_not_asked_again(cx: &mut TestAppContext) {
    let _reset = Reset;
    for (access, need) in FIRST_MISSING {
        let fake = Fake::saying(access, speech::Access::Ready, Some(2));
        fake.borrow_mut().refuses = vec![need.pane_address().to_string()];
        let (_guard, handle, _view) = page(cx, access, &fake);
        let before = asked().len();
        click(cx, handle, "tools-screen-access-allow");
        assert_eq!(fake.borrow().opened, [need.pane_address(), SETTINGS_ROOT], "the pane that is not there, and then System Settings itself, with {access:?}");
        assert_eq!(asked()[before..], [need], "the refusal of the pane is no second ask, with {access:?}");
        assert!(drawn(cx, handle).has("tools-screen-access-allow"), "the row keeps its button for the next press, with {access:?}");
    }
}

#[gpui_kit::test]
fn a_press_that_neither_its_pane_nor_system_settings_itself_answers_ends_after_the_two_and_a_press_again_tries_the_same_two(cx: &mut TestAppContext) {
    let _reset = Reset;
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let pane = Need::Recording.pane_address();
    fake.borrow_mut().refuses = vec![pane.to_string(), SETTINGS_ROOT.to_string()];
    let (_guard, handle, _view) = page(cx, NONE, &fake);
    let before = asked().len();
    click(cx, handle, "tools-screen-access-allow");
    assert_eq!(fake.borrow().opened, [pane, SETTINGS_ROOT], "the pane, then System Settings itself, and nothing after the two");
    assert_eq!(asked()[before..], [Need::Recording], "and macOS was asked once");
    click(cx, handle, "tools-screen-access-allow");
    assert_eq!(fake.borrow().opened, [pane, SETTINGS_ROOT, pane, SETTINGS_ROOT], "a press again is the same two and never a loop of its own");
    assert_eq!(asked()[before..], [Need::Recording, Need::Recording], "and one ask for each press, as a press that opened its pane makes");
    assert!(drawn(cx, handle).has("tools-screen-access-allow"), "the row keeps its button");
}
