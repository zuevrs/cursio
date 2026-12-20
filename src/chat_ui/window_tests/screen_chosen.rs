//! What the person presses in the list of the screen button is told to the controller of the desktop as they press it: the window that the list drew, and the program that the list showed behind it
//! and when it began, as the list noted them when it was made (and not as they stand when the row is pressed). A controller that can tell who a window is notes it then, so that the yes that follows
//! is to that window and to none that has come to have its number, or its pid, by then. The press gives nothing: the share only asks about it. The controller is the test's own, and the windows are
//! those of a screen that is not there (`window_capture::StandIn`), so no window is looked at and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::screen_list_notes::Reset;
use super::screen_share::{hello, redraw, step};
use super::*;
use crate::chat_ui::attach_window::eyes_in_test;
use crate::screen::Program;
use crate::screen::attended_ui as share;
use crate::window_capture::{Eyes, StandIn};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// A controller of the desktop that writes down what it is asked and what it is told was chosen, and does nothing else.
#[derive(Default)]
struct Told {
    asked: Mutex<Vec<share::Request>>,
    chosen: Mutex<Vec<(String, share::Scope, Option<Program>)>>,
}

impl share::Controller for Told {
    fn request(&self, request: share::Request) {
        self.asked.lock().unwrap().push(request);
    }

    fn chosen(&self, owner: &str, scope: &share::Scope, listed: Option<Program>) {
        self.chosen.lock().unwrap().push((owner.to_string(), scope.clone(), listed));
    }
}

/// The screen that is not there, in which the programs behind the windows can be replaced while a list that was made from it stays open: the pids stay, and every program is another one that began
/// at the time that was last said.
struct Replacing {
    inside: StandIn,
    began: Mutex<u64>,
}

impl Replacing {
    fn began_at(began: u64) -> Arc<Replacing> {
        Arc::new(Replacing { inside: StandIn::sample(), began: Mutex::new(began) })
    }

    /// Every program of the screen is another one now, which began at `began`.
    fn replace_every_program(&self, began: u64) {
        *self.began.lock().unwrap() = began;
    }
}

impl Eyes for Replacing {
    fn may_record(&self) -> bool {
        self.inside.may_record()
    }

    fn front(&self) -> Option<crate::screen::Front> {
        self.inside.front()
    }

    fn windows(&self) -> Result<Vec<crate::screen::Window>, String> {
        self.inside.windows()
    }

    fn picture(&self, window: &crate::screen::Window, out: &Path) -> Result<(), String> {
        self.inside.picture(window, out)
    }

    fn began(&self, pid: i32) -> Option<u64> {
        (pid > 0).then(|| *self.began.lock().unwrap())
    }
}

/// The controller is connected to the desktop for as long as this is held (the desktop's state is the thread's own in a test), and the desktop is as it was when it is dropped.
struct Connected(Arc<Told>);

impl Connected {
    fn held() -> Self {
        crate::testkit::screen::attended_ui::reset();
        let told = Arc::new(Told::default());
        share::connect(told.clone());
        Connected(told)
    }

    fn chosen(&self) -> Vec<(String, share::Scope, Option<Program>)> {
        self.0.chosen.lock().unwrap().clone()
    }

    fn asked(&self) -> usize {
        self.0.asked.lock().unwrap().len()
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        crate::testkit::screen::attended_ui::reset();
    }
}

#[gpui_kit::test]
fn the_press_on_the_window_behind_cursio_is_told_to_the_controller_with_the_program_the_list_showed_and_when_it_began_and_gives_nothing(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-screen-window"), "the list has the window behind Cursio: {:?}", names_with(&open, "chat-screen"));
        assert!(held.chosen().is_empty(), "opening the list chooses nothing: {:?}", held.chosen());
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);

    let told = held.chosen();
    assert!(
        matches!(told.as_slice(), [(owner, share::Scope::Window { id: 102, .. }, Some(program))] if owner.starts_with("thread-") && *program == Program { pid: 4101, started: Some(StandIn::BEGAN) }),
        "the controller was told once, by this Thread, of that window and of the program that stood behind it in the list, and of when that program began: {told:?}"
    );
    assert!(matches!(step(), share::Step::Preview(_)), "the share only asks about it: {:?}", step());
    assert_eq!(held.asked(), 0, "and nothing was asked of the controller");
}

#[gpui_kit::test]
fn a_press_in_a_list_that_is_older_than_the_program_behind_the_window_tells_the_program_that_the_list_showed_and_a_list_that_is_made_again_tells_the_new_one(cx: &mut TestAppContext) {
    const LISTED_AT: u64 = 1_700_000_000_000_000;
    const HANDED_OUT_AGAIN_AT: u64 = 1_700_003_600_000_000;
    let _reset = Reset;
    let held = Connected::held();
    let screen = Replacing::began_at(LISTED_AT);
    eyes_in_test(Some(screen.clone()));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-screen-window"), "the list has the window behind Cursio: {:?}", names_with(&open, "chat-screen"));
        // The list stays open while the program that had the window ends and its pid is handed out again to one that began an hour later: the pid and the window are as the list drew them.
        screen.replace_every_program(HANDED_OUT_AGAIN_AT);
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);
    let listed = Program { pid: 4101, started: Some(LISTED_AT) };
    assert!(matches!(held.chosen().as_slice(), [(_, share::Scope::Window { id: 102, .. }, Some(told))] if *told == listed), "the program that the list showed, and not the one that has the pid now: {:?}", held.chosen());
    assert!(matches!(step(), share::Step::Preview(_)), "the press only asks: {:?}", step());

    // The person takes the question back and opens the list again: it is made from what stands there now, and a press in it tells the program that has the pid now.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(step(), share::Step::Idle, "the question was taken back");
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
        drawn_again(window, cx);
        click_on(window, cx, "chat-screen-window");
    })
    .unwrap();
    cx.run_until_parked();
    redraw(cx);
    let told = held.chosen();
    assert_eq!(told.len(), 2, "each choice is told, as it is made: {told:?}");
    assert_eq!(told[1].2, Some(Program { pid: 4101, started: Some(HANDED_OUT_AGAIN_AT) }), "the list that was made again showed the program that has the pid now: {told:?}");
}

#[gpui_kit::test]
fn choosing_the_window_again_after_the_question_was_taken_back_is_told_again(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    let choose = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, "chat-screen");
            drawn_again(window, cx);
            click_on(window, cx, "chat-screen-window");
        })
        .unwrap();
        cx.run_until_parked();
        redraw(cx);
    };
    choose(cx);
    // A press on the lit button takes the question back: the share is as it was before the first choice.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(step(), share::Step::Idle, "the question was taken back");
    choose(cx);

    let told = held.chosen();
    assert_eq!(told.len(), 2, "each choice is told, as it is made: {told:?}");
    assert_eq!(told[0], told[1], "and the second is of the same window and process as the first");
}
