//! The way back from a recording that macOS has not let Cursio have, walked from end to end at the two places where a person picks a window: the `+` of the field (`attach_window`) and the list of
//! the screen button (`screen_choose`). A no; the switch turned on in Settings while Cursio runs (macOS tells a new program and not this one, so nothing is refused any more and Cursio is to be opened
//! again); a window that closed after it was listed; and a pick made again from a list that is read anew. Recording the screen does not need Accessibility, so each walk is made with it on and with it
//! off and nothing differs but the words of a window, which only come where Cursio may read other apps. The window that is picked is the one that was listed, by its number, its app and its title, and
//! never one that took its place: a window that is gone is said in the system's words, not as a refusal of the screen, and only a pick that is made again goes anywhere. The screen is one that is not
//! there (`Moving`), macOS and the new program are the test's own (`screen::pretend_access`, `screen::pretend_second`) and the controller of the share writes down what it is asked, so no window is looked
//! at, nothing is asked of macOS and no agent runs.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::{drawn_again, names_with, slash_window};
use super::mentions_and_drafts::click_on;
use super::message_time::settle;
use super::screen_list_notes::{Drawn, has, open_the_list as open_the_screen_list};
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::chat_ui::attach_window::{eyes_in_test, setting_in_test};
use crate::chat_ui::screen_offer::outside_in_test;
use crate::screen::attended_ui as share;
use crate::screen::{Access, Front, Leave, Window as Seen};
use crate::testkit::screen::{pretend_access, pretend_build, pretend_second};
use crate::window_capture::{Eyes, Refusal, StandIn};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// What every window shows, where Cursio may read other apps.
const WORDS: &str = "Milk\nEggs\nBread";

/// What the system says of a picture of a window that is not on the screen any more.
fn gone(id: u32) -> String {
    format!("the window {id} could not be pictured (is it minimised, or on another desktop?)")
}

/// What a test says of the file, of the screen and of macOS is taken back when it ends, whatever the thread goes on to do.
struct Back;

impl Drop for Back {
    fn drop(&mut self) {
        setting_in_test(false, false);
        eyes_in_test(None);
        outside_in_test(None);
        pretend_access(None);
        pretend_second(None);
        pretend_build(None);
    }
}

/// A screen that changes while a test goes on: the windows that are on it, what macOS lets Cursio do about recording it, and whether Cursio may read what other apps show. A picture of a window that is no
/// longer on it fails in the words that the Mac's own do, and the eyes count the pictures that were made and the ones that the system refused.
struct Moving {
    windows: Mutex<Vec<Seen>>,
    leave: Mutex<Leave>,
    reading: bool,
    made: AtomicUsize,
    refused: AtomicUsize,
}

impl Moving {
    /// The screen of `StandIn::sample` (Cursio, Notes and Safari), with macOS saying `leave` to the program that makes the pictures.
    fn new(leave: Leave, reading: bool) -> Arc<Moving> {
        Arc::new(Moving { windows: Mutex::new(StandIn::sample().windows), leave: Mutex::new(leave), reading, made: AtomicUsize::new(0), refused: AtomicUsize::new(0) })
    }

    /// macOS says this to the program that makes the pictures from now on.
    fn say(&self, leave: Leave) {
        *self.leave.lock().unwrap() = leave;
    }

    /// The window `id` is closed.
    fn close(&self, id: u32) {
        self.windows.lock().unwrap().retain(|window| window.id != id);
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }

    fn refused(&self) -> usize {
        self.refused.load(Ordering::SeqCst)
    }
}

impl Eyes for Moving {
    fn may_record(&self) -> bool {
        self.leave().lets()
    }

    fn leave(&self) -> Leave {
        self.leave.lock().unwrap().clone()
    }

    fn front(&self) -> Option<Front> {
        None
    }

    fn windows(&self) -> Result<Vec<Seen>, String> {
        Ok(self.windows.lock().unwrap().clone())
    }

    fn picture(&self, window: &Seen, out: &Path) -> Result<(), String> {
        let there = self.windows.lock().unwrap().iter().any(|on| on.id == window.id && on.pid == window.pid);
        if !there {
            return Err(gone(window.id));
        }
        self.made.fetch_add(1, Ordering::SeqCst);
        std::fs::write(out, crate::region::placeholder()).map_err(|error| crate::io_words::why(&error))
    }

    fn refused_a_picture(&self) {
        self.refused.fetch_add(1, Ordering::SeqCst);
    }

    fn may_read(&self) -> bool {
        self.reading
    }

    fn text(&self, _: &Seen) -> Option<String> {
        self.reading.then(|| WORDS.to_string())
    }
}

/// The `+` pressed, and what the window draws then.
fn open_the_plus(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "chat-attach");
        drawn_again(window, cx)
    })
    .unwrap()
}

/// A press on one row of the open list of the `+`, and the capture that it starts is let run to its end.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    cx.run_until_parked();
    settle(cx, handle);
    cx.run_until_parked();
}

/// What the Thread has said as a failure, in order.
fn failures(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .expect("a conversation")
            .items
            .iter()
            .filter_map(|item| match item {
                crate::chat::Item::Note { text, bad: true } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The `+` after a no: the Thread says where it is mended and no picture is asked for; after the switch is turned on while Cursio runs, the picture is made; after the window closed, the system's words say
/// that the window is not there and the list is not blamed; and a pick made again from the list as it is then takes the window that is there.
fn the_plus_after_a_no(cx: &mut TestAppContext, reading: bool) {
    let _back = Back;
    setting_in_test(true, true);
    let screen = Moving::new(Leave::Refused, reading);
    eyes_in_test(Some(screen.clone()));
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());

    // A no: nothing is asked of the system for a picture, and the Thread says that recording is what is missing, the same whether Cursio may read other apps or not.
    open_the_plus(cx, handle);
    press(cx, handle, "chat-attach-window");
    let said = failures(cx, &terminal);
    let last = said.last().cloned().unwrap_or_default();
    assert!(last.contains(&Refusal::NeedsRecording.words()), "the Thread says what is missing: {said:?}");
    cx.update(|cx| assert!(view.read(cx).attached().is_empty() && view.read(cx).chips().is_empty(), "no picture: {:?}", view.read(cx).attached()));
    assert_eq!((screen.made(), screen.refused()), (0, 0), "no picture was asked for, so none was refused");

    // The switch is on in Settings and Cursio was not opened again: macOS tells a new program, not this one. Nothing is refused and the picture is made, whether Cursio may read other apps or not.
    screen.say(Leave::Restart);
    open_the_plus(cx, handle);
    press(cx, handle, "chat-attach-window");
    cx.update(|cx| {
        let chat = view.read(cx);
        assert_eq!(chat.chips(), ["window: Notes \u{b7} Shopping list"], "the window that was listed, called by its app and its title");
        assert_eq!(chat.attached().len(), 2, "the picture is a card of the message and the window is the chip beside it: {:?}", chat.attached());
        let under = std::fs::read_to_string(&chat.attached()[1]).expect("the file under the chip");
        assert!(under.contains("App: Notes"), "{under}");
        assert_eq!(under.contains(WORDS), reading, "its words go along only where Cursio may read other apps: {under}");
    });
    assert_eq!((screen.made(), screen.refused()), (1, 0));
    assert_eq!(failures(cx, &terminal), said, "and the Thread says nothing more of a failure");

    // The window closes after the list was made, and the row that was listed is pressed: the system cannot picture it, and the Thread says so in the system's words. The screen is no fault of it, so the
    // person is not sent to Settings, and the eyes are told that a picture was refused, so that no yes of macOS is kept for the next press.
    open_the_plus(cx, handle);
    screen.close(102);
    press(cx, handle, "chat-attach-window");
    let said = failures(cx, &terminal);
    let last = said.last().cloned().unwrap_or_default();
    assert!(last.contains(&Refusal::Failed(gone(102)).words()), "the window that is gone is said in the system's words: {said:?}");
    assert!(!last.contains(&Refusal::NeedsRecording.words()), "and is no matter for the setup of recording: {last}");
    assert_eq!((screen.made(), screen.refused()), (1, 1));
    cx.update(|cx| assert_eq!(view.read(cx).attached().len(), 2, "nothing was added by a window that is gone"));

    // The pick is made again from a list that is read anew: Notes is not in it, the window behind Cursio is Safari now, and it is Safari that is taken, never a window in the place of the one that went.
    let open = open_the_plus(cx, handle);
    assert!(has(&open, "chat-attach-window") && !has(&open, "chat-attach-window-102"), "the list is made again from the screen as it is: {:?}", names_with(&open, "chat-attach"));
    press(cx, handle, "chat-attach-window");
    cx.update(|cx| {
        let chat = view.read(cx);
        let chips = chat.chips();
        assert!(chips.len() == 2 && chips.iter().any(|chip| chip == "window: Safari \u{b7} Cursio docs"), "the window that is there is the second chip: {chips:?}");
        assert!(chat.attached().len() > 2, "with its own picture: {:?}", chat.attached());
    });
    assert_eq!((screen.made(), screen.refused()), (2, 1));
}

#[gpui_kit::test]
fn the_plus_walks_back_from_a_no_to_a_window_that_closed_and_a_pick_made_again_with_accessibility_on(cx: &mut TestAppContext) {
    the_plus_after_a_no(cx, true);
}

#[gpui_kit::test]
fn the_plus_walks_back_from_a_no_to_a_window_that_closed_and_a_pick_made_again_with_accessibility_off(cx: &mut TestAppContext) {
    the_plus_after_a_no(cx, false);
}

/// A press on one control of the screen button's list or card, in a turn of its own, and what the window draws once the share has asked.
fn press_row(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    cx.run_until_parked();
    redraw(cx);
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
}

/// The controller says how the share ended, and the windows draw it.
fn ended(cx: &mut TestAppContext, why: share::EndWhy) {
    share::with(|ui| ui.apply(share::Event::Ended(why)));
    redraw(cx);
    cx.run_until_parked();
}

/// The windows that the controller was asked to show, by number and app, in order.
fn granted(held: &Connected) -> Vec<(u32, String)> {
    held.asked()
        .into_iter()
        .filter_map(|request| match request {
            share::Request::Grant { scope: share::Scope::Window { id, app, .. }, .. } => Some((id, app)),
            _ => None,
        })
        .collect()
}

/// The screen button after a no: the list says so and still offers the window behind Cursio, and what is chosen is told to the controller at the person's yes and not before; after the switch is turned on
/// while Cursio runs the list says that Cursio is to be opened again, and a window that is chosen goes to the controller all the same; after the window closed (the controller says it is not there) the
/// list is made again from the screen as it is, and what the controller hears is the window that was picked then, by its number, its app and its title; and where Cursio was opened again the list says nothing.
fn the_screen_button_after_a_no(cx: &mut TestAppContext, accessibility: bool) {
    let _back = Back;
    let held = Connected::held();
    let screen = Moving::new(Leave::Refused, accessibility);
    eyes_in_test(Some(screen.clone()));
    // macOS says no to the program that runs and to a new program that is asked: the plain refusal.
    pretend_access(Some(Access { recording: false, accessibility }));
    pretend_second(Some(false));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);

    let open = open_the_screen_list(cx, handle);
    for name in ["chat-screen-blind", "chat-screen-permissions", "chat-screen-window"] {
        assert!(has(&open, name), "{name} is in the list: {:?}", names_with(&open, "chat-screen"));
    }
    press_row(cx, handle, "chat-screen-window");
    assert!(granted(&held).is_empty(), "choosing gives nothing to the controller");
    press_row(cx, handle, "chat-screen-go");
    assert_eq!(granted(&held), [(102u32, "Notes".to_string())], "at the person's yes the controller hears of the window that was chosen");
    ended(cx, share::EndWhy::Refused("macOS has not let Cursio record the screen".to_string()));
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Refused(_), .. })), "{:?}", step());

    // The switch is on and Cursio was not opened again: the list says to open it, offers what it offered, and a choice goes to the controller as before.
    pretend_second(Some(true));
    let open = open_the_screen_list(cx, handle);
    assert!(has(&open, "chat-screen-restart") && has(&open, "chat-screen-window"), "{:?}", names_with(&open, "chat-screen"));
    assert!(!has(&open, "chat-screen-blind") && !has(&open, "chat-screen-permissions"), "no refusal and no way to a switch that is on: {:?}", names_with(&open, "chat-screen"));
    press_row(cx, handle, "chat-screen-window");
    press_row(cx, handle, "chat-screen-go");
    assert_eq!(granted(&held), [(102u32, "Notes".to_string()), (102u32, "Notes".to_string())], "the same window, asked for again by a pick of the person's");

    // The window closes: the controller says it is not on the screen, and nothing is sent again of itself.
    screen.close(102);
    ended(cx, share::EndWhy::Refused("the approved window is not on the screen".to_string()));
    assert!(matches!(step(), share::Step::Ended(_)), "{:?}", step());
    assert_eq!(granted(&held).len(), 2, "nothing went to the controller for the window that is gone, but what the person picked");

    // The pick is made again: the list is read anew, Notes is not in it, and the window that is chosen from it is Safari, with its own number, app and title.
    let open = open_the_screen_list(cx, handle);
    assert!(has(&open, "chat-screen-window") && !has(&open, "chat-screen-window-102"), "{:?}", names_with(&open, "chat-screen"));
    press_row(cx, handle, "chat-screen-window");
    let asked_about = step();
    let share::Step::Preview(preview) = &asked_about else { panic!("a window was chosen, so the share is asked about: {asked_about:?}") };
    assert_eq!(preview.scope, share::Scope::Window { id: 103, app: "Safari".to_string(), title: "Cursio docs".to_string() }, "the window that is there, as it was listed");
    assert_eq!(granted(&held).len(), 2, "and nothing reached the controller before the person's yes");
    press_row(cx, handle, "chat-screen-go");
    assert_eq!(granted(&held), [(102u32, "Notes".to_string()), (102u32, "Notes".to_string()), (103u32, "Safari".to_string())]);

    // Cursio is opened again: macOS lets this program, Accessibility as it was, and the list says nothing of recording.
    ended(cx, share::EndWhy::Person);
    pretend_access(Some(Access { recording: true, accessibility }));
    let open = open_the_screen_list(cx, handle);
    for name in ["chat-screen-checking", "chat-screen-restart", "chat-screen-unchecked", "chat-screen-blind", "chat-screen-copy", "chat-screen-permissions"] {
        assert!(!has(&open, name), "{name} is not said where macOS lets Cursio record: {:?}", names_with(&open, "chat-screen"));
    }
    assert!(has(&open, "chat-screen-window"), "{:?}", names_with(&open, "chat-screen"));
}

#[gpui_kit::test]
fn the_screen_button_walks_back_from_a_no_to_a_window_that_closed_and_a_pick_made_again_with_accessibility_on(cx: &mut TestAppContext) {
    the_screen_button_after_a_no(cx, true);
}

#[gpui_kit::test]
fn the_screen_button_walks_back_from_a_no_to_a_window_that_closed_and_a_pick_made_again_with_accessibility_off(cx: &mut TestAppContext) {
    the_screen_button_after_a_no(cx, false);
}
