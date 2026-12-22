//! What was written down for the work, on the card of a switch and in the words that the switch sends (`chat_ui/handoff_preview.rs`, `handoff/recall.rs`): what applies to this Project and this account
//! and nothing else, a note that is left out of one switch only and a rule that cannot be, a change between the look and the press that is a different payload, and a keeper that cannot be read. The
//! keepers are stand-ins that the test holds: no store of notes exists yet, and no agent is started.

use super::handoff_preview_window_tests::{after_two_asks, asks, chat_of, continued_with, look_at, pick, press_go, shown, stands, tell, who_and_panes, written_with};
use super::limit_continue_window_tests::{LIMIT, Scene, at_its_limit_after, controls, no_accounts, settle, thread_now};
use super::popover_kit::click;
use crate::assistants::id::ProjectId;
use crate::chat::{Event, How};
use crate::handoff::recall::{Ask, Keeper, Kind, Link, Origin, Reach, Record, Spot, Unread};
use gpui_kit::TestAppContext;
use std::path::Path;
use std::sync::{Arc, Mutex};

mod none;
mod order;
mod parts;

/// The notes that a test says were written down. It may change what it says between the look and the press, and it keeps the last question that it was asked.
struct Notes {
    says: Mutex<Result<Vec<Record>, Unread>>,
    asked: Mutex<Option<Ask>>,
}

impl Notes {
    fn of(records: Vec<Record>) -> Arc<Notes> {
        Arc::new(Notes { says: Mutex::new(Ok(records)), asked: Mutex::new(None) })
    }

    fn say(&self, now: Result<Vec<Record>, Unread>) {
        *self.says.lock().unwrap_or_else(|held| held.into_inner()) = now;
    }

    fn last_asked(&self) -> Option<Ask> {
        self.asked.lock().unwrap_or_else(|held| held.into_inner()).clone()
    }
}

impl Keeper for Notes {
    fn read(&self, ask: &Ask) -> Result<Vec<Record>, Unread> {
        *self.asked.lock().unwrap_or_else(|held| held.into_inner()) = Some(ask.clone());
        self.says.lock().unwrap_or_else(|held| held.into_inner()).clone()
    }
}

fn note(id: &str, kind: Kind, text: &str) -> Record {
    Record { id: id.into(), revision: 1, kind, text: text.into(), reach: Reach::default(), origin: None }
}

/// The record as said in an earlier Thread, whose place can or cannot be found now.
fn said_in(record: Record, link: Link) -> Record {
    let spot = Spot { marks: Vec::new(), nth: 0, of: 1, before: 0 };
    Record { origin: Some(Origin { agent: "Claude Code".into(), session: "an-earlier-session".into(), title: "The earlier Thread".into(), spot, link }), ..record }
}

/// The window asks these notes, and no others, what applies to a switch.
fn keeping(cx: &mut TestAppContext, scene: &Scene, notes: &Arc<Notes>) {
    let notes = notes.clone();
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.assistants.keeper = notes));
}

fn records_on_the_card(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_card_records())
}

fn leave_out(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    click(cx, scene.handle, "chat-handoff-preview", name);
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

#[gpui_kit::test]
fn what_applies_is_on_the_card_and_in_the_words_and_what_does_not_is_neither(cx: &mut TestAppContext) {
    let _store = no_accounts("records-apply");
    let marker = "Marker records-apply: split the parser";
    let scene = after_two_asks(cx, "records-apply", marker);
    let elsewhere = Reach { project: Some(ProjectId::of("", Path::new("/a/project/that/is/not/this/one"))), account: None };
    let notes = Notes::of(vec![
        note("no-force-push", Kind::Constraint, "Never force-push RECA-RULE to main."),
        note("small-commits", Kind::Memory, "Prefer small commits RECA-NOTE."),
        Record { reach: elsewhere, ..note("other-project", Kind::Memory, "Belongs to another project RECA-OTHER-PROJECT.") },
        Record { reach: Reach { project: None, account: Some("someone-else".into()) }, ..note("other-account", Kind::Memory, "Belongs to another account RECA-OTHER-ACCOUNT.") },
    ]);
    keeping(cx, &scene, &notes);
    look_at(cx, &scene, "Codex");

    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=in/none"], "the rule and the note that apply, and no other");
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-handoff-name-record-no-force-push:") && seen.contains("chat-handoff-name-record-small-commits:"), "a row for each:\n{seen}");
    assert!(!seen.contains("other-project") && !seen.contains("other-account"), "nothing of another Project or another account is a row:\n{seen}");
    assert!(!seen.contains("chat-handoff-leave-record-no-force-push:"), "a rule has no button to leave it out:\n{seen}");
    assert!(seen.contains("chat-handoff-leave-record-small-commits:"), "a note has:\n{seen}");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("RECA-RULE") && words.contains("RECA-NOTE"), "what applies is in what would be sent:\n{words}");
    assert!(!words.contains("RECA-OTHER"), "what does not apply is not:\n{words}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("RECA-OTHER").is_empty(), "no file that was written for another agent has what did not apply");
}

#[gpui_kit::test]
fn a_note_is_left_out_of_this_switch_only_and_a_rule_is_not_among_what_can_be_left_out(cx: &mut TestAppContext) {
    let _store = no_accounts("records-leave");
    let marker = "Marker records-leave: split the parser";
    let scene = after_two_asks(cx, "records-leave", marker);
    let notes = Notes::of(vec![note("no-force-push", Kind::Constraint, "Never force-push RECB-RULE to main."), note("small-commits", Kind::Memory, "Prefer small commits RECB-NOTE.")]);
    keeping(cx, &scene, &notes);

    look_at(cx, &scene, "Codex");
    leave_out(cx, &scene, "chat-handoff-leave-record-small-commits");
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/none"], "the note is out, the rule is in");
    let words = shown(cx, &scene).expect("the card has words");
    assert!(words.contains("RECB-RULE") && !words.contains("RECB-NOTE"), "a note that is left out is in no word that would be sent:\n{words}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed after the choice");
    assert!(written_with("RECB-NOTE").is_empty(), "the note that was left out is in no file at all, not in the brief and not in any other");
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"));
}

#[gpui_kit::test]
fn what_was_left_out_of_one_card_is_back_on_the_next_and_in_a_plain_switch(cx: &mut TestAppContext) {
    let _store = no_accounts("records-once");
    let marker = "Marker records-once: split the parser";
    let scene = after_two_asks(cx, "records-once", marker);
    let notes = Notes::of(vec![note("small-commits", Kind::Memory, "Prefer small commits RECC-NOTE.")]);
    keeping(cx, &scene, &notes);

    look_at(cx, &scene, "Codex");
    leave_out(cx, &scene, "chat-handoff-leave-record-small-commits");
    assert_eq!(records_on_the_card(cx, &scene), ["memory:small-commits=out/none"]);
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, scene.handle);
    assert!(!stands(cx, &scene));

    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), ["memory:small-commits=in/none"], "a new card starts with nothing left out: the choice was for the one request");
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, scene.handle);

    pick(cx, &scene, "Codex");
    let written = written_with(marker);
    assert_eq!(written.len(), 1);
    assert!(written[0].contains("RECC-NOTE"), "a plain switch is made from what applies, with nothing left out that nobody left out now:\n{}", written[0]);
}

/// The Thread's own agent and two that are here, so that one card can be pointed at one of them and then at the other.
const TWO_TO_CHOOSE_FROM: [(&str, &str); 3] = [("Claude Code", crate::testkit::PROGRAM_HERE), ("Codex", crate::testkit::PROGRAM_HERE), ("Gemini CLI", crate::testkit::PROGRAM_HERE)];

#[gpui_kit::test]
fn a_note_left_out_stays_left_out_when_the_card_is_pointed_at_another_agent_and_a_rule_goes_with_it(cx: &mut TestAppContext) {
    let _store = no_accounts("records-repoint");
    let marker = "Marker records-repoint: split the parser";
    let scene = at_its_limit_after(cx, "records-repoint", "Claude Code", &TWO_TO_CHOOSE_FROM, false, Some(marker));
    tell(cx, &scene, &[asks("Then the lexer, same way"), Event::Said { text: "The lexer is next.".into(), fresh: true }, Event::Started, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 1 }]);
    let notes = Notes::of(vec![note("no-force-push", Kind::Constraint, "Never force-push RECG-RULE to main."), note("small-commits", Kind::Memory, "Prefer small commits RECG-NOTE.")]);
    keeping(cx, &scene, &notes);

    look_at(cx, &scene, "Codex");
    leave_out(cx, &scene, "chat-handoff-leave-record-small-commits");
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/none"], "the note is out of what Codex would receive");

    // The card that stands is pointed at another agent. It is the same request for the same work, so the note that the person left out is still out, and the rule is in.
    look_at(cx, &scene, "Gemini CLI");
    assert!(stands(cx, &scene), "one card stands, now for the other agent");
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/none"], "the note is still out of what the other agent would receive");
    let words = shown(cx, &scene).expect("the card has words");
    assert!(words.contains("RECG-RULE") && !words.contains("RECG-NOTE"), "the rule is in the words and the note that was left out is not:\n{words}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed for the agent it was last pointed at");
    assert!(written_with("RECG-NOTE").is_empty(), "the note that was left out went to neither agent");
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Gemini CLI") && !continued_with(&rows, "Codex"), "the Thread went on with the agent the card was last pointed at: {rows:?}");
}

#[gpui_kit::test]
fn a_note_that_changed_between_the_look_and_the_press_is_another_payload_and_nothing_is_sent(cx: &mut TestAppContext) {
    let _store = no_accounts("records-changed");
    let marker = "Marker records-changed: split the parser";
    let scene = after_two_asks(cx, "records-changed", marker);
    let rule = note("no-force-push", Kind::Constraint, "Never force-push to main.");
    let notes = Notes::of(vec![rule.clone(), note("small-commits", Kind::Memory, "Prefer small commits RECD-OLD.")]);
    keeping(cx, &scene, &notes);
    look_at(cx, &scene, "Codex");
    assert!(shown(cx, &scene).is_some_and(|words| words.contains("RECD-OLD")));

    notes.say(Ok(vec![rule, Record { revision: 2, ..note("small-commits", Kind::Memory, "Prefer small commits RECD-NEW.") }]));
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "what was approved is not what would be sent now, so nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again with what it is now");
    let now = shown(cx, &scene).expect("words");
    assert!(now.contains("RECD-NEW") && !now.contains("RECD-OLD"), "it says what is true now:\n{now}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![now], "the press that follows is for what was seen");
    assert!(written_with("RECD-OLD").is_empty(), "what the note said before is in no file");
}

#[gpui_kit::test]
fn notes_that_cannot_be_read_block_the_switch_and_say_why(cx: &mut TestAppContext) {
    let _store = no_accounts("records-unread");
    let marker = "Marker records-unread: split the parser";
    let scene = after_two_asks(cx, "records-unread", marker);
    let notes = Notes::of(Vec::new());
    notes.say(Err(Unread { why: "the notes are locked by another program".into() }));
    keeping(cx, &scene, &notes);
    look_at(cx, &scene, "Codex");

    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_blocked()), "what must be kept cannot be told, so nothing may be sent");
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-handoff-go:") && seen.contains("chat-handoff-cancel:"), "no way to switch with it:\n{seen}");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1));
    assert!(written_with(marker).is_empty());

    // Where they can be read again, the same card goes.
    notes.say(Ok(Vec::new()));
    look_at(cx, &scene, "Codex");
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()));
    assert!(controls(cx, &scene).contains("chat-handoff-go:"));
}

#[gpui_kit::test]
fn the_notes_are_asked_for_the_project_and_the_account_of_the_switch_and_held_to_them(cx: &mut TestAppContext) {
    let _store = no_accounts("records-reach");
    let marker = "Marker records-reach: split the parser";
    let scene = after_two_asks(cx, "records-reach", marker);
    let notes = Notes::of(Vec::new());
    keeping(cx, &scene, &notes);
    look_at(cx, &scene, "Codex");
    let ask = notes.last_asked().expect("the window asked what was written down");
    assert!(ask.project.is_some(), "the Project of the folder that the work goes on in is told");
    assert_eq!(ask.account, "", "and the account that the next agent starts with: its own, here");

    let this = Reach { project: ask.project.clone(), account: None };
    let other_account = Reach { project: ask.project.clone(), account: Some("work".into()) };
    notes.say(Ok(vec![
        Record { reach: this, ..note("this-project", Kind::Memory, "RECE-THIS-PROJECT") },
        Record { reach: other_account, ..note("other-account", Kind::Memory, "RECE-OTHER-ACCOUNT") },
        Record { reach: Reach { project: Some(ProjectId::of("", Path::new("/not/this/one"))), account: None }, ..note("other-project", Kind::Memory, "RECE-OTHER-PROJECT") },
    ]));
    look_at(cx, &scene, "Codex");
    assert_eq!(records_on_the_card(cx, &scene), ["memory:this-project=in/none"], "only what is for this Project, and for any account or this one");
}

#[gpui_kit::test]
fn a_way_to_where_a_note_was_said_is_offered_only_where_it_can_be_followed_and_opens_nothing_else(cx: &mut TestAppContext) {
    let _store = no_accounts("records-source");
    let marker = "Marker records-source: split the parser";
    let scene = after_two_asks(cx, "records-source", marker);
    let notes = Notes::of(vec![
        said_in(note("found-note", Kind::Memory, "Said where it can be found RECF-FOUND."), Link::Exact),
        said_in(note("lost-note", Kind::Memory, "Said where it is gone RECF-LOST."), Link::Stale),
        note("typed-note", Kind::Memory, "Written by hand RECF-HAND."),
    ]);
    keeping(cx, &scene, &notes);
    look_at(cx, &scene, "Codex");

    assert_eq!(records_on_the_card(cx, &scene), ["memory:found-note=in/exact", "memory:lost-note=in/stale", "memory:typed-note=in/none"]);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-handoff-source-found-note:"), "the place that can be found has its way:\n{seen}");
    assert!(!seen.contains("chat-handoff-source-lost-note:") && !seen.contains("chat-handoff-source-typed-note:"), "a place that is gone, or none, has none:\n{seen}");
    let words = shown(cx, &scene).expect("words");
    assert!(words.contains("RECF-LOST") && !words.contains("The earlier Thread"), "a note whose place is gone still goes along as it was written, and the brief names no Thread:\n{words}");

    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-source-found-note");
    settle(cx, scene.handle);
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1), "the press opened no other agent's Thread");
    assert!(written_with(marker).is_empty(), "and wrote nothing");
}
