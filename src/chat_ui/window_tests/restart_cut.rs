//! The strip after a restart (`build288_restart_tells_the_truth`, the study of what survives a restart): a Thread that was in a turn when its session server
//! went (the machine was restarted, the program was killed) is carried on, and offers `Continue where it stopped` whatever its agent is, with the line that says
//! the restart cut the turn. The press says the words of going on and checking (b2412) as the person's own message, and nothing is ever said by itself. No agent runs: the Thread is told what the
//! agent would tell, and what it says back is read where the window sends it (`said_so`). The strip of an omp that died in a turn is `continue_where.rs`.

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::continue_where::{CONTINUE, press_words};
use std::collections::BTreeMap;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// What a Thread holds when an agent has gone back to its session: the rows that it told, the last turn of which has no footer (`loaded`), or nothing, for an agent
/// that only goes on from its session and tells none.
fn back(who: &str, loaded: bool) -> Vec<Event> {
    let mut told = vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("old-1".into()) }];
    if loaded {
        told.push(Event::User { text: "fix the build".into(), queued: false, files: Vec::new() });
        told.push(Event::Said { text: "I am reading the build".into(), fresh: true });
    }
    told.push(Event::Resumed { loaded, told: if loaded { 2 } else { 0 } });
    told
}

/// The offer as the carry-on sets it on a pane that it brought back: it was in a turn, and the restart is what cut it (`cut`).
fn offer(cx: &mut TestAppContext, terminal: &Entity<Terminal>, cut: bool) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            terminal.continue_offer = true;
            terminal.restart_cut = cut;
        })
    });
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
fn a_thread_that_a_restart_cut_offers_the_strip_whatever_its_agent_is_and_the_press_says_its_words_once(cx: &mut TestAppContext) {
    forget_told();
    let (_guard, handle, terminal, view) = chat_window(cx, true, back("Codex", true));
    let plain = redrawn(cx, handle, &view);
    assert!(!has_strip(&plain), "a Thread that nothing cut has nothing over its field: {plain:?}");

    offer(cx, &terminal, true);
    let seen = redrawn(cx, handle, &view);
    let (strip, button, field) = (seen["chat-continue-strip"], seen["chat-continue"], seen["chat-field"]);
    assert!(strip.1 + strip.3 <= field.1 + 0.5, "the strip stands over the field, not in it: {strip:?} {field:?}");
    assert!(button.0 >= strip.0 - 0.5 && button.0 + button.2 <= strip.0 + strip.2 + 0.5, "the button is in the strip: {button:?} {strip:?}");
    assert_eq!(CONTINUE, "Continue where it stopped");
    assert!(said_so().is_empty(), "the strip only offers: nothing is said to the agent until a press: {:?}", said_so());

    press(cx, handle, "chat-continue");
    let said = said_so();
    assert_eq!(said.len(), 1, "one press says one thing, once: {said:?}");
    assert!(
        matches!(&said[0], chat::Input::Say { text, files } if text == press_words("Codex") && text.contains("still running") && !text.starts_with('/') && files.is_empty()),
        "the words that go on and ask the agent to check before it repeats, as the person's own message, and not omp's words or a command: {said:?}"
    );
    assert!(!offered(cx, &terminal), "the press is the one try: the offer goes with it");
    assert!(!has_strip(&redrawn(cx, handle, &view)), "and the strip with it");
}

#[gpui_kit::test]
fn an_agent_that_tells_no_rows_is_offered_the_strip_after_a_restart_and_not_after_a_death(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, back("Claude Code", false));
    // The agent's own program ended in a turn (not a restart): the offer is for an agent that told what was said before, and this one told none.
    offer(cx, &terminal, false);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "an agent that told no rows is not offered the strip for a death");
    // A restart cut the turn: the session was gone back to, the agent remembers it whether it shows it or not.
    offer(cx, &terminal, true);
    assert!(has_strip(&redrawn(cx, handle, &view)), "after a restart the strip is there for it too");
}

#[gpui_kit::test]
fn the_offer_waits_for_the_agent_and_goes_when_the_person_says_something_or_a_turn_runs(cx: &mut TestAppContext) {
    // Not up yet: the agent has not said that it can be talked to, so there is nobody to say `continue` to.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Reset, Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: false, session: None }]);
    offer(cx, &terminal, true);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "an agent that is not up is not offered a go on");
    // The rows come one after the other, and the replay is not the person's saying: the offer is not put down by what the load tells.
    hear(cx, &terminal, &view, vec![Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("old-1".into()) }]);
    hear(cx, &terminal, &view, vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Said { text: "reading".into(), fresh: true }]);
    assert!(offered(cx, &terminal), "the rows that the load tells are not a word said since");
    hear(cx, &terminal, &view, vec![Event::Resumed { loaded: true, told: 2 }]);
    assert!(has_strip(&redrawn(cx, handle, &view)), "up, back in its session: the strip is there");

    // A note of the window or of the agent is no word said.
    hear(cx, &terminal, &view, vec![Event::Note { text: "this agent has none of Cursio's tools".into(), bad: false }]);
    assert!(has_strip(&redrawn(cx, handle, &view)), "a note does not take the strip away");

    // The person's own words, or a turn that runs: the offer was for the Thread as it came back.
    hear(cx, &terminal, &view, vec![Event::User { text: "hello".into(), queued: false, files: Vec::new() }, Event::Started]);
    let after = redrawn(cx, handle, &view);
    assert!(!has_strip(&after), "a turn that runs takes the strip away: {after:?}");
    assert!(!offered(cx, &terminal), "and the offer is put down for good, so that a reload of the rows does not bring it back");
    hear(cx, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "the end of that turn does not bring it back");
}

#[gpui_kit::test]
fn a_thread_whose_program_ended_again_after_a_restart_has_no_strip(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, back("Codex", true));
    offer(cx, &terminal, true);
    assert!(has_strip(&redrawn(cx, handle, &view)));
    hear(cx, &terminal, &view, vec![Event::Over]);
    assert!(!has_strip(&redrawn(cx, handle, &view)), "the program ended again: its own band is the way on, and no strip");
}
