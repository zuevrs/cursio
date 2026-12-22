//! The card of what another agent would receive when it is asked for more than once before the first answer has come back (`chat_ui/handoff_request.rs`, `handoff_preview.rs` of the window): the answers of two asks
//! come back in either order, and the card is for the agent that was asked for last, with what the person left out of this switch, the rules that must be kept and the way to where a note was said, and the
//! press that follows is held against exactly that. Nothing is started and the keepers are stand-ins that the test holds. The window's own answers are given in the order that a test names where the order is what
//! is looked at, for the order in which the background of a test finishes two jobs is not the test's to choose.

use super::*;
use gpui_kit::AppContext as _;
use crate::chat_ui::ChatEvent;
use crate::chat_ui::handoff_preview::{PreviewAsk, Switch};
use crate::chat_ui::handoff_request::Request;
use crate::handoff::back::{Plan, Start};
use crate::handoff::payload::{Basis, Choices, Part, Payload, prepare};
use crate::handoff::{Brief, DEFAULT_LIMIT, Extras, HandoffMode};
use crate::running::{Left, StopState};
use crate::workspace::handoff_preview_window_tests::id_of;

/// A Thread of Claude Code that was asked twice and stopped at its limit on the second, in a window that has the two other agents here, so that the card can be pointed at either.
pub(super) fn at_its_limit_with_two_to_choose_from(cx: &mut TestAppContext, name: &str, marker: &str) -> Scene {
    let scene = at_its_limit_after(cx, name, "Claude Code", &TWO_TO_CHOOSE_FROM, false, Some(marker));
    tell(cx, &scene, &[asks("Then the lexer, same way"), Event::Said { text: "The lexer is next.".into(), fresh: true }, Event::Started, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 1 }]);
    scene
}

/// Shift was held on the row of `name`, and the window has not had the time to answer: the next press comes before the answer does.
fn ask_at_once(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let id = id_of(cx, scene, name);
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::HandoffPreview { switch: Switch::asked(&id), ask: PreviewAsk::Open })));
}

/// Whom the card says would receive the words.
pub(super) fn card_is_for(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    let chat = chat_of(cx, scene);
    let lines = cx.update(|cx| chat.read(cx).handoff_describe());
    let line = lines.first()?.strip_prefix("handoff card: to=")?;
    Some(line.split(" route=").next()?.split(" nothing goes along").next()?.to_string())
}

fn switch_to(cx: &mut TestAppContext, scene: &Scene, name: &str) -> Switch {
    Switch { to: name.to_string(), id: id_of(cx, scene, name), model: None, from_tabs: false }
}

/// What the window makes for `to` away from the keys, as it makes it for a card, with only `goal` to tell one from another.
fn made_for(to: &str, goal: &str) -> Payload {
    let brief = Brief {
        origin: crate::handoff::Origin { product: "Claude Code".into(), ..Default::default() },
        goal: goal.into(),
        asked: vec![goal.into()],
        asks: 1,
        touched: Vec::new(),
        plan: Vec::new(),
        last: String::new(),
        last_len: 0,
    };
    prepare(&Basis { brief: &brief, mode: HandoffMode::Full, extras: &Extras::default(), limit: DEFAULT_LIMIT, to, trip: &Plan { start: Start::First, delta: None }, context: &[] })
}

/// The window is told that what it made for the ask `request` is there, as it is where the job of the background ends.
fn ready(cx: &mut TestAppContext, scene: &Scene, request: Request, switch: &Switch, payload: Payload) {
    let (ws, switch, pane) = (scene.ws.clone(), switch.clone(), cx.update(|cx| scene.ws.read(cx).tabs[0].focused));
    cx.update_window(scene.handle, |_, window, cx| ws.update(cx, |ws, cx| ws.handoff_preview_ready(pane, request, switch, Some(payload), window, cx))).unwrap();
    settle(cx, scene.handle);
}

/// The same for a switch that was made again at the press and was not what the person approved.
fn changed(cx: &mut TestAppContext, scene: &Scene, request: Request, switch: &Switch, payload: Payload, choices: Choices) {
    let (ws, switch, pane) = (scene.ws.clone(), switch.clone(), cx.update(|cx| scene.ws.read(cx).tabs[0].focused));
    cx.update_window(scene.handle, |_, window, cx| ws.update(cx, |ws, cx| ws.handoff_preview_changed(pane, request, switch, payload, choices, window, cx))).unwrap();
    settle(cx, scene.handle);
}

/// The Thread has begun to wait for the answers of these asks, the last of them the newest.
fn asked(cx: &mut TestAppContext, scene: &Scene, requests: &[Request]) {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.update(cx, |chat, _| requests.iter().for_each(|request| chat.handoff_asked(*request))));
}

#[gpui_kit::test]
fn the_answer_of_an_older_ask_does_not_replace_the_card_of_the_newest_whichever_comes_back_last(cx: &mut TestAppContext) {
    let _store = no_accounts("order-last");
    let marker = "Marker order-last: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "order-last", marker);
    let (codex, gemini) = (switch_to(cx, &scene, "Codex"), switch_to(cx, &scene, "Gemini CLI"));

    // The card was pointed at Codex and then at Gemini, and the answer for Codex comes back last.
    let (older, newer) = (Request::next(), Request::next());
    asked(cx, &scene, &[older, newer]);
    ready(cx, &scene, newer, &gemini, made_for("Gemini CLI", "ORD-GOAL-GEMINI"));
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Gemini CLI"), "the card is for the agent that was asked for last");
    ready(cx, &scene, older, &codex, made_for("Codex", "ORD-GOAL-CODEX"));
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Gemini CLI"), "the answer that came last was for the ask before, and it changed nothing");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("ORD-GOAL-GEMINI") && !words.contains("ORD-GOAL-CODEX"), "the words are the newest ask's and no other's:\n{words}");

    // The same the other way, on a card that was put away: the older answer comes first and shows nothing, and the newer one that comes after it does.
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, scene.handle);
    assert!(!stands(cx, &scene), "Cancel put the card away");
    let (older, newer) = (Request::next(), Request::next());
    asked(cx, &scene, &[older, newer]);
    ready(cx, &scene, older, &gemini, made_for("Gemini CLI", "ORD-GOAL-GEMINI-AGAIN"));
    assert!(!stands(cx, &scene), "an answer for an ask that the person has asked past brings no card up");
    ready(cx, &scene, newer, &codex, made_for("Codex", "ORD-GOAL-CODEX-AGAIN"));
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Codex"), "the newest ask's answer is still wanted after the older one has come");
    assert!(written_with(marker).is_empty(), "nothing was written for any agent to read");
}

#[gpui_kit::test]
fn a_change_found_at_the_press_is_shown_only_for_the_ask_that_the_press_was(cx: &mut TestAppContext) {
    let _store = no_accounts("order-changed");
    let marker = "Marker order-changed: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "order-changed", marker);
    let codex = switch_to(cx, &scene, "Codex");
    look_at(cx, &scene, "Codex");
    let before = shown(cx, &scene).expect("the card is up");
    let chat = chat_of(cx, &scene);

    // `Switch to Codex` was pressed (its switch is begun), and the person asked for another card before the payload of the press came back, not as approved.
    assert!(cx.update(|cx| chat.update(cx, |chat, _| chat.begin_handoff_switch())));
    let (press, newer) = (Request::next(), Request::next());
    asked(cx, &scene, &[press, newer]);
    let mut stale = Choices::default();
    stale.toggle_removal(Part::Last);
    changed(cx, &scene, press, &codex, made_for("Codex", "ORD-GOAL-STALE"), stale);
    assert_eq!(shown(cx, &scene), Some(before.clone()), "the card is what the newest ask will show, and not what the press found");
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_none(), "and it says nothing of a change, for the person is on to another card");
    assert!(cx.update(|cx| chat.read(cx).handoff_choice_with(HandoffMode::Full, cx).1.choices.is_empty()), "what was chosen for the press is not taken back over what is chosen now");
    assert!(cx.update(|cx| chat.update(cx, |chat, _| chat.begin_handoff_switch())), "the switch that was begun is over whatever was asked since, so the next may begin");
    cx.update(|cx| chat.update(cx, |chat, _| chat.end_handoff_switch()));

    // Where nothing newer was asked, the change is shown, with what was chosen, as it always was.
    let (press, mut keep) = (Request::next(), Choices::default());
    keep.toggle_removal(Part::Last);
    asked(cx, &scene, &[press]);
    changed(cx, &scene, press, &codex, made_for("Codex", "ORD-GOAL-NOW"), keep.clone());
    assert!(shown(cx, &scene).is_some_and(|words| words.contains("ORD-GOAL-NOW")), "the card is made again with what is true now");
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("Something changed")), "and says that something changed");
    assert!(cx.update(|cx| chat.read(cx).handoff_choice_with(HandoffMode::Full, cx).1.choices == keep), "with what the person had chosen");
    assert!(written_with(marker).is_empty(), "nothing was written");
}

#[gpui_kit::test]
fn an_answer_that_was_on_its_way_when_switch_was_pressed_brings_no_card_back(cx: &mut TestAppContext) {
    let _store = no_accounts("order-go");
    let marker = "Marker order-go: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "order-go", marker);
    let left = vec![Left { pid: 4101, name: "npm run dev".into(), folder: Some("/work/web".into()), since: 0, tail: Vec::new(), stop: StopState::Running }];
    tell(cx, &scene, &[Event::Running { items: left }]);
    let codex = switch_to(cx, &scene, "Codex");
    look_at(cx, &scene, "Codex");

    // A pin was pressed on the card, and then `Switch to Codex` before the answer to the pin came back; the programs that the old agent left running are asked about first.
    let late = Request::next();
    asked(cx, &scene, &[late]);
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-go");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    assert!(controls(cx, &scene).contains("chat-leaving-switch:"), "the programs are asked about first, as for any switch");
    assert!(!stands(cx, &scene), "the card that was pressed on is gone");
    ready(cx, &scene, late, &codex, made_for("Codex", "ORD-GOAL-LATE"));
    assert!(!stands(cx, &scene), "the answer was for that card, and no other card comes up for it");
    assert!(written_with(marker).is_empty(), "nothing is written while the person decides");
}

#[gpui_kit::test]
fn a_look_that_the_window_refuses_leaves_what_was_chosen_on_the_card_that_stands(cx: &mut TestAppContext) {
    let _store = no_accounts("order-refused");
    let marker = "Marker order-refused: split the parser";
    let scene = after_two_asks(cx, "order-refused", marker);
    look_at(cx, &scene, "Codex");
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-leave-last");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let chat = chat_of(cx, &scene);
    assert_eq!(cx.update(|cx| chat.read(cx).handoff_card_standing("last")).as_deref(), Some("left out"), "what the agent said last is left out of this switch");
    let approved = shown(cx, &scene).expect("the card has words");

    // Shift on the row of the agent that the Thread is with already: the window does not look at it, and the card is as it was, not made afresh with nothing left out.
    look_at(cx, &scene, "Claude Code");
    assert!(stands(cx, &scene), "the card stands");
    assert_eq!(cx.update(|cx| chat.read(cx).handoff_card_standing("last")).as_deref(), Some("left out"), "and what was left out is still left out");
    assert_eq!(shown(cx, &scene), Some(approved.clone()), "with the words that were shown");

    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the press is for what the card showed, so nothing changed under it");
    assert_eq!(written_with(marker), vec![approved], "and what was written is what the card showed");
}

#[gpui_kit::test]
fn two_looks_that_answer_in_either_order_leave_the_card_of_the_last_with_what_was_chosen(cx: &mut TestAppContext) {
    let _store = no_accounts("order-overlap");
    let marker = "Marker order-overlap: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "order-overlap", marker);
    let notes = Notes::of(vec![
        note("no-force-push", Kind::Constraint, "Never force-push ORDA-RULE to main."),
        said_in(note("small-commits", Kind::Memory, "Prefer small commits ORDA-NOTE."), Link::Exact),
    ]);
    keeping(cx, &scene, &notes);

    // A card stands for Codex, and the person left the note out of this switch.
    look_at(cx, &scene, "Codex");
    leave_out(cx, &scene, "chat-handoff-leave-record-small-commits");
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/exact"]);

    // The card is pointed at one agent and then at the other before either answer has come back. Which of the two comes back last is the background's to say, so it is asked again, each way round.
    for round in 0..6 {
        let (older, newer) = if round % 2 == 0 { ("Gemini CLI", "Codex") } else { ("Codex", "Gemini CLI") };
        ask_at_once(cx, &scene, older);
        ask_at_once(cx, &scene, newer);
        settle(cx, scene.handle);
        settle(cx, scene.handle);
        assert_eq!(card_is_for(cx, &scene).as_deref(), Some(newer), "round {round}: the card is for the agent that was asked for last");
        assert_eq!(
            records_on_the_card(cx, &scene),
            ["constraint:no-force-push=in/none", "memory:small-commits=out/exact"],
            "round {round}: the rule is in, the note that was left out of this switch is still out and the place it was said in is kept"
        );
        let words = shown(cx, &scene).expect("the card has the words");
        assert!(words.contains("ORDA-RULE") && !words.contains("ORDA-NOTE"), "round {round}: the words are the last agent's, with the rule and without the note:\n{words}");
        let seen = controls(cx, &scene);
        assert!(seen.contains("chat-handoff-source-small-commits:"), "round {round}: the way to where the note was said is still on the card:\n{seen}");
        assert!(!seen.contains("chat-handoff-leave-record-no-force-push:"), "round {round}: a rule still has no button to leave it out:\n{seen}");
    }

    // The press is held against exactly what the card shows, for the agent that it was last pointed at.
    let words = shown(cx, &scene).expect("the card has the words");
    press_go(cx, &scene);
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Gemini CLI") && !continued_with(&rows, "Codex"), "the Thread went on with the agent that was asked for last: {rows:?}");
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("ORDA-NOTE").is_empty(), "the note that was left out went to neither agent");
}

#[gpui_kit::test]
fn what_was_written_down_changing_after_two_looks_is_held_against_the_agent_asked_last_and_the_switch_recovers(cx: &mut TestAppContext) {
    let _store = no_accounts("order-access");
    let marker = "Marker order-access: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "order-access", marker);
    let notes = Notes::of(vec![
        note("no-force-push", Kind::Constraint, "Never force-push ORDB-RULE-OLD to main."),
        said_in(note("small-commits", Kind::Memory, "Prefer small commits ORDB-NOTE-OLD."), Link::Exact),
    ]);
    keeping(cx, &scene, &notes);
    look_at(cx, &scene, "Codex");
    leave_out(cx, &scene, "chat-handoff-leave-record-small-commits");
    ask_at_once(cx, &scene, "Gemini CLI");
    ask_at_once(cx, &scene, "Codex");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Codex"), "the card is for the agent that was asked for last");

    // Between the look and the press the rule is worded anew, a second one is written, and the note changes its words: nothing of what was seen is what would be sent.
    let now = vec![
        Record { revision: 2, ..note("no-force-push", Kind::Constraint, "Never force-push ORDB-RULE-NEW to main.") },
        note("run-the-tests", Kind::Constraint, "Run the tests ORDB-RULE-ADDED before a push."),
        Record { revision: 2, ..said_in(note("small-commits", Kind::Memory, "Prefer small commits ORDB-NOTE-NEW."), Link::Exact) },
    ];
    notes.say(Ok(now.clone()));
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex"), "what was approved is not what would be sent now, so nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Codex"), "the card stands again, for the same agent");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("Something changed")), "and says that something changed");
    assert_eq!(
        records_on_the_card(cx, &scene),
        ["constraint:no-force-push=in/none", "constraint:run-the-tests=in/none", "memory:small-commits=out/exact"],
        "both rules are in, the note is still out of this switch, and the place it was said in is kept"
    );
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("ORDB-RULE-NEW") && words.contains("ORDB-RULE-ADDED"), "the rules as they are now are in the words:\n{words}");
    assert!(!words.contains("ORDB-NOTE") && !words.contains("ORDB-RULE-OLD"), "the note that was left out, and what the rule said before, are not:\n{words}");

    // Then what was written down cannot be read at all: the press holds the switch back and says why.
    notes.say(Err(Unread { why: "the notes are locked by another program".into() }));
    press_go(cx, &scene);
    assert!(!continued_with(&thread_now(cx, &scene).1, "Codex") && written_with(marker).is_empty(), "nothing was switched or written");
    assert!(cx.update(|cx| chat.read(cx).handoff_card_blocked()), "what must be kept cannot be told, so nothing may be sent");
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Codex"), "the card is still for the agent that was asked for last");
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-handoff-go:") && seen.contains("chat-handoff-cancel:"), "there is no way to switch with it:\n{seen}");

    // Where it can be read again the card is asked for again, still with the note left out, and the press that follows sends what it shows.
    notes.say(Ok(now));
    look_at(cx, &scene, "Codex");
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()));
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "constraint:run-the-tests=in/none", "memory:small-commits=out/exact"], "the note that was left out of this switch is still out");
    let words = shown(cx, &scene).expect("the card has the words");
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the Thread went on with the agent that was asked for last");
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("ORDB-NOTE").is_empty() && written_with("ORDB-RULE-OLD").is_empty(), "no file has the note that was left out, or what the rule said before");
}
