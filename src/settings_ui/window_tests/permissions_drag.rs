//! The icon of Cursio that is dragged into the list of System Settings (b5210, `permissions_drag`): the rows of Screen Recording and Accessibility carry it while the thing is not allowed and the program runs from
//! an app, a press on it starts the drag of the app and asks macOS nothing, and no other row has it. `Fake` is the Mac: it says which app it is part of and keeps what was dragged, so no drag is started.

#![cfg(target_os = "macos")]

use super::permissions::{NONE, SCREEN_ONLY, page};
use super::*;
use crate::settings_ui::permissions_page::Fake;
use crate::speech;
use std::path::PathBuf;

fn app() -> PathBuf {
    PathBuf::from("/Applications/Cursio.app")
}

fn from_an_app(fake: &Rc<RefCell<Fake>>) {
    fake.borrow_mut().bundle = Some(app());
}

#[gpui_kit::test]
fn the_screen_and_the_keyboard_carry_the_icon_while_not_allowed_and_no_other_row_does(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Undecided, None);
    from_an_app(&fake);
    let (_guard, handle, _view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    for word in ["screen-recording", "accessibility"] {
        let (icon, standing) = (boxes.at(&format!("permission-{word}-drag")), boxes.at(&format!("permission-{word}-standing")));
        assert!(icon.w >= 20.0 && icon.h >= 20.0, "{word}: the icon is a picture to take hold of: {icon:?}");
        assert!(same(icon.middle(), standing.middle()), "{word}: the icon is on the line of the word and the button: {icon:?} {standing:?}");
        assert!(icon.right() <= standing.x + 0.5, "{word}: the icon stands left of the word that says how macOS stands: {icon:?} {standing:?}");
    }
    for word in ["microphone", "notifications"] {
        assert!(!boxes.has(&format!("permission-{word}-drag")), "{word}: its list takes no app that is dragged in");
    }
}

#[gpui_kit::test]
fn a_thing_that_is_allowed_has_no_icon(cx: &mut TestAppContext) {
    let fake = Fake::saying(SCREEN_ONLY, speech::Access::Ready, Some(2));
    from_an_app(&fake);
    let (_guard, handle, _view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("permission-screen-recording-drag"), "the screen is allowed, so there is nothing to put in a list");
    assert!(boxes.has("permission-accessibility-drag"), "the keyboard is not");
}

// One window to a test: the windows of the tests take turns, so a second one opened while the first is held would wait for it for ever.
#[gpui_kit::test]
fn a_program_that_runs_from_no_app_has_no_icon_for_it_has_no_app_to_hand_over(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    let (_guard, handle, _view) = page(cx, &fake);
    let boxes = drawn(cx, handle);
    for word in ["screen-recording", "accessibility"] {
        assert!(!boxes.has(&format!("permission-{word}-drag")), "{word}: a build that is not an app has no app to hand over");
    }
}

#[gpui_kit::test]
fn a_press_on_the_icon_starts_the_drag_of_the_app_and_nothing_else_happens(cx: &mut TestAppContext) {
    let fake = Fake::saying(NONE, speech::Access::Ready, Some(2));
    from_an_app(&fake);
    let (_guard, handle, _view) = page(cx, &fake);
    click(cx, handle, "permission-screen-recording-drag");
    assert_eq!(fake.borrow().dragged, [app()], "the app that the program is part of is what is dragged, once");
    assert!(fake.borrow().asked.is_empty() && fake.borrow().opened.is_empty(), "the icon asks macOS nothing and opens no pane: that is the button's");
    click(cx, handle, "permission-accessibility-drag");
    assert_eq!(fake.borrow().dragged, [app(), app()]);
}
