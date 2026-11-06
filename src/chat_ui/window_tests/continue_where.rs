//! `Continue where it stopped` (`build156_when_things_go_away`, D5): the Thread of an omp that died in the middle of a turn and was opened again with `Resume
//! Thread` has one quiet strip over its field, and the press says plain words (`Continue where you stopped.`, since a real omp answered omp's own `/retry` with
//! `Nothing to retry.` for a turn cut off inside a tool, 2026-11-05). No agent runs: the Thread is told what the agent would tell, and what it says back is
//! read where the window sends it (`said_so`). The stand-in omp that takes the line is in `acp/tests/omp_continue.rs`.

use super::*;
use crate::chat::Event;
use crate::chat_ui::continue_where::CONTINUE;
use std::collections::BTreeMap;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// What omp's Thread holds when it has just been opened again: the rows that the agent told at the load, the last turn of which has no footer, and the
/// word that the load is done.
fn omp_back() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("old-omp".into()) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I am reading the build".into(), fresh: true },
        Event::Resumed { loaded: true, told: 2 },
    ]
}

fn offer(cx: &mut TestAppContext, terminal: &Entity<Terminal>, on: bool) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.continue_offer = on));
}

fn offered(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| terminal.read(cx).continue_offer)
}

/// The Thread told something more, and synced as the window does when the program speaks.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).expect("the window is open");
}

fn has_strip(seen: &Seen) -> bool {
    seen.keys().any(|name| name.starts_with("chat-continue"))
}

#[gpui_kit::test]
fn an_omp_opened_again_after_it_died_in_a_turn_has_the_strip_over_the_field_and_the_press_says_plain_words_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, omp_back());
    let plain = redrawn(cx, handle, &view);
    assert!(!has_strip(&plain), "a Thread that was not opened again from a death has nothing over its field: {plain:?}");

    offer(cx, &terminal, true);
    let seen = redrawn(cx, handle, &view);
    let (strip, button, field) = (seen["chat-continue-strip"], seen["chat-continue"], seen["chat-field"]);
    assert!(strip.1 + strip.3 <= field.1 + 0.5, "the strip stands over the field, not in it: {strip:?} {field:?}");
    assert!(button.0 >= strip.0 - 0.5 && button.0 + button.2 <= strip.0 + strip.2 + 0.5, "the button is in the strip: {button:?} {strip:?}");
    assert_eq!(CONTINUE, "Continue where it stopped");

    forget_told();
    press(cx, handle, "chat-continue");
    let said = said_so();
    assert_eq!(said.len(), 1, "one press says one thing, once: {said:?}");
    // Plain words as the person's own message, and not omp's `/retry`: that runs again a turn that FAILED, and a real omp (2026-11-05) answered `Nothing to retry.` to it
    // for a turn that was cut off inside a tool, where these words made it run the tool again.
    assert!(matches!(&said[0], chat::Input::Say { text, files } if text == "Continue where you stopped." && files.is_empty()), "the words, and not `/retry`: {said:?}");
    assert!(!offered(cx, &terminal), "the press is the one try: the offer goes with it");
    assert!(!has_strip(&redrawn(cx, handle, &view)), "and the strip with it");
}

#[gpui_kit::test]
fn the_offer_waits_for_the_agent_and_goes_when_a_turn_runs_or_a_message_is_said_in_the_thread(cx: &mut TestAppContext) {
    // Not up yet: the agent has not said that it can be talked to, so there is nobody to say the words to.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: None }]);
    offer(cx, &terminal, true);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "an agent that is not up is not offered a retry");
    hear(cx, &terminal, &view, omp_back());
    assert!(has_strip(&redrawn(cx, handle, &view)), "up, with its rows told: the strip is there");

    // The person's own words, or a turn that runs: the offer was for the Thread as it came back.
    hear(cx, &terminal, &view, vec![Event::User { text: "hello".into(), queued: false, files: Vec::new() }, Event::Started]);
    let after = redrawn(cx, handle, &view);
    assert!(!has_strip(&after), "a turn that runs takes the strip away: {after:?}");
    assert!(!offered(cx, &terminal), "and the offer is put down for good, so that the Thread's rows told again do not bring it back");
    hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "the end of that turn does not bring it back");
}

#[gpui_kit::test]
fn a_question_that_waits_takes_the_strips_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, omp_back());
    offer(cx, &terminal, true);
    assert!(has_strip(&redrawn(cx, handle, &view)));
    // A question stands over the field alone: the strip is not drawn with it.
    hear(cx, &terminal, &view, permission(7, "Run the tests", "execute", Vec::new()));
    let asking = redrawn(cx, handle, &view);
    assert!(!has_strip(&asking), "the card of a question is what stands over the field: {asking:?}");
}

#[gpui_kit::test]
fn a_thread_whose_program_ended_again_has_no_strip(cx: &mut TestAppContext) {
    // A Thread whose program ended has a band in the place of its field and no way to say anything: its own way on is the band's.
    let (_guard, handle, terminal, view) = chat_window(cx, true, omp_back());
    offer(cx, &terminal, true);
    hear(cx, &terminal, &view, vec![Event::Over]);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "the program ended again: no strip");
}
