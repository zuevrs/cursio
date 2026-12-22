//! What the person chose on the card of what another agent would receive, the parts that they pinned or left out and the notes that they left out of this one switch, when the card that stands is pointed at
//! another agent (`chat_ui/handoff_preview.rs`, `handoff/payload.rs`): it is the same request for the same work, so all of it stays, a rule goes along as it always does, and what was written down is asked
//! again for the agent that the card is now for. The request ends where the card is put away, and the next card begins with nothing chosen. The keepers are stand-ins that the test holds, and no agent is
//! started.

use super::order::{at_its_limit_with_two_to_choose_from, card_is_for};
use super::*;
use crate::handoff::HandoffMode;
use crate::handoff::payload::{Choices, Part};

/// What the tests choose on a card: the messages that were asked after the first pinned, where it stopped left out, and the note `small-commits` left out of this switch.
fn the_choice() -> Choices {
    let mut choice = Choices::default();
    choice.toggle_pin(Part::Asked);
    choice.toggle_removal(Part::Last);
    choice.toggle_record("small-commits");
    choice
}

/// The presses that make `the_choice` on the card that stands.
fn choose_on_the_card(cx: &mut TestAppContext, scene: &Scene) {
    for control in ["chat-handoff-pin-asked", "chat-handoff-leave-last", "chat-handoff-leave-record-small-commits"] {
        leave_out(cx, scene, control);
    }
}

/// What is chosen in the Thread now, which is what the window makes the next payload from.
fn chosen(cx: &mut TestAppContext, scene: &Scene) -> Choices {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_choice_with(HandoffMode::Full, cx).1.choices)
}

/// The parts that the card says are pinned, by their keys.
fn pins_on_the_card(cx: &mut TestAppContext, scene: &Scene) -> String {
    let chat = chat_of(cx, scene);
    let lines = cx.update(|cx| chat.read(cx).handoff_describe());
    lines.iter().find_map(|line| line.strip_prefix("handoff pins: ")).map(|pins| pins.trim_end().to_string()).unwrap_or_default()
}

/// The rule and the note that the tests keep, by the words that tell them apart in a brief.
fn a_rule_and_a_note(rule: &str, note_words: &str) -> Arc<Notes> {
    Notes::of(vec![note("no-force-push", Kind::Constraint, rule), note("small-commits", Kind::Memory, note_words)])
}

#[gpui_kit::test]
fn a_card_pointed_at_another_agent_keeps_the_parts_and_notes_chosen_on_it_and_the_switch_sends_what_it_shows(cx: &mut TestAppContext) {
    let _store = no_accounts("parts-repoint");
    let marker = "Marker parts-repoint: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "parts-repoint", marker);
    keeping(cx, &scene, &a_rule_and_a_note("Never force-push PRTA-RULE to main.", "Prefer small commits PRTA-NOTE."));

    look_at(cx, &scene, "Codex");
    assert_eq!(chosen(cx, &scene), Choices::default(), "a card that is asked for anew has nothing pinned and nothing left out");
    choose_on_the_card(cx, &scene);
    assert_eq!(chosen(cx, &scene), the_choice(), "the later messages are pinned, and where it stopped and the note are left out");
    assert_eq!(pins_on_the_card(cx, &scene), "asked");
    let chat = chat_of(cx, &scene);
    assert_eq!(cx.update(|cx| chat.read(cx).handoff_card_standing("last")).as_deref(), Some("left out"));
    let for_codex = shown(cx, &scene).expect("the card has words");

    // The card that stands is pointed at the other agent. It is the same request for the same work: what was pinned and left out of it is still pinned and left out, and the rule is in.
    look_at(cx, &scene, "Gemini CLI");
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Gemini CLI"), "one card stands, now for the other agent");
    assert_eq!(chosen(cx, &scene), the_choice(), "nothing that was chosen is lost");
    assert_eq!(pins_on_the_card(cx, &scene), "asked", "the card says that the part is pinned");
    assert_eq!(cx.update(|cx| chat.read(cx).handoff_card_standing("last")).as_deref(), Some("left out"), "and that where it stopped is left out");
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/none"], "the rule is in and the note is out");
    let words = shown(cx, &scene).expect("the card has words");
    assert!(words.contains("PRTA-RULE") && !words.contains("PRTA-NOTE"), "the rule is in the words and the note that was left out is not:\n{words}");
    assert!(!words.contains("The lexer is next.") && words.contains("Left out at the person's request") && words.contains("where it stopped"), "where it stopped is left out, and the brief says so:\n{words}");
    assert!(words.contains("Then the lexer, same way"), "the part that was pinned is in:\n{words}");
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-handoff-leave-record-no-force-push:"), "a rule has no button to leave it out, whichever agent the card is for:\n{seen}");

    // Pointed at the same agent again it changes nothing, and pointed back at the first agent it is the very card that stood for it.
    look_at(cx, &scene, "Gemini CLI");
    assert_eq!((chosen(cx, &scene), shown(cx, &scene)), (the_choice(), Some(words.clone())), "the same agent again is the same card");
    look_at(cx, &scene, "Codex");
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Codex"));
    assert_eq!((chosen(cx, &scene), shown(cx, &scene)), (the_choice(), Some(for_codex)), "back at the first agent it is the card that was there");

    // The switch sends exactly what the card shows for the agent that it was last pointed at.
    look_at(cx, &scene, "Gemini CLI");
    let words = shown(cx, &scene).expect("the card has words");
    press_go(cx, &scene);
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Gemini CLI") && !continued_with(&rows, "Codex"), "the Thread went on with the agent the card was last pointed at: {rows:?}");
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("PRTA-NOTE").is_empty(), "the note that was left out went to neither agent");
}

#[gpui_kit::test]
fn a_card_put_away_after_it_was_pointed_at_another_agent_ends_the_request_and_the_next_card_begins_afresh(cx: &mut TestAppContext) {
    let _store = no_accounts("parts-cancel");
    let marker = "Marker parts-cancel: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "parts-cancel", marker);
    keeping(cx, &scene, &a_rule_and_a_note("Never force-push PRTB-RULE to main.", "Prefer small commits PRTB-NOTE."));

    look_at(cx, &scene, "Codex");
    choose_on_the_card(cx, &scene);
    look_at(cx, &scene, "Gemini CLI");
    assert_eq!(chosen(cx, &scene), the_choice(), "the choice went with the card");

    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, scene.handle);
    assert!(!stands(cx, &scene), "Cancel puts the card away");
    assert_eq!(chosen(cx, &scene), Choices::default(), "and ends the request: nothing that was pinned or left out is chosen any more");

    // A card that is asked for anew, for either agent, begins with nothing pinned and nothing left out.
    let chat = chat_of(cx, &scene);
    for name in ["Gemini CLI", "Codex"] {
        look_at(cx, &scene, name);
        assert_eq!(card_is_for(cx, &scene).as_deref(), Some(name));
        assert_eq!(chosen(cx, &scene), Choices::default(), "{name}: the choice was for the one request");
        assert_eq!(pins_on_the_card(cx, &scene), "", "{name}: nothing is pinned");
        assert_ne!(cx.update(|cx| chat.read(cx).handoff_card_standing("last")).as_deref(), Some("left out"), "{name}: where it stopped is back");
        assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=in/none"], "{name}: the note is back");
        let words = shown(cx, &scene).expect("the card has words");
        assert!(words.contains("The lexer is next.") && words.contains("PRTB-NOTE") && !words.contains("Left out at the person's request"), "{name}: nothing is left out:\n{words}");
    }

    // A plain choice of the agent after the card was put away is made from what applies, with nothing left out that nobody left out now.
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, scene.handle);
    pick(cx, &scene, "Codex");
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "a plain choice switches");
    let written = written_with(marker);
    assert_eq!(written.len(), 1);
    assert!(
        written[0].contains("The lexer is next.") && written[0].contains("PRTB-NOTE") && !written[0].contains("Left out at the person's request"),
        "nothing that was chosen on the card that went away is in it:\n{}",
        written[0]
    );
}

#[gpui_kit::test]
fn a_pin_that_does_not_fit_is_still_in_the_way_when_the_card_is_pointed_at_another_agent(cx: &mut TestAppContext) {
    let _store = no_accounts("parts-pin");
    let marker = "Marker parts-pin: split the parser";
    let scene = at_its_limit_after(cx, "parts-pin", "Claude Code", &TWO_TO_CHOOSE_FROM, false, Some(marker));
    // Five long messages: whole, they are far more than the brief has room for; cut, they fit.
    let long = "word ".repeat(600);
    let said: Vec<Event> = (0..5).flat_map(|n| [asks(&format!("{long} {n}")), Event::Said { text: "Noted.".into(), fresh: true }, Event::Started, Event::Done { how: How::Fine, words: "Done".into(), secs: 1 }]).collect();
    tell(cx, &scene, &said);
    look_at(cx, &scene, "Codex");
    let chat = chat_of(cx, &scene);
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()), "nothing pinned: it is cut to fit and may be sent");

    leave_out(cx, &scene, "chat-handoff-pin-asked");
    assert!(cx.update(|cx| chat.read(cx).handoff_card_blocked()), "what was pinned does not fit, so the switch is blocked");

    // Pointed at the other agent the pin is still there, so the card is still held back: it is not made to fit by taking the pin off.
    look_at(cx, &scene, "Gemini CLI");
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Gemini CLI"));
    assert_eq!(pins_on_the_card(cx, &scene), "asked", "the part is still pinned");
    assert!(cx.update(|cx| chat.read(cx).handoff_card_blocked()), "and still does not fit, so the switch is still blocked");
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-handoff-go:") && seen.contains("chat-handoff-cancel:"), "there is no way to switch with it, and nothing was dropped to make room:\n{seen}");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1));
    assert!(written_with(marker).is_empty());

    // Unpinned by the person, it may go.
    leave_out(cx, &scene, "chat-handoff-pin-asked");
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()));
    assert!(controls(cx, &scene).contains("chat-handoff-go:"));
}

#[gpui_kit::test]
fn a_look_that_the_window_refuses_leaves_the_parts_chosen_on_the_card_that_stands(cx: &mut TestAppContext) {
    let _store = no_accounts("parts-refused");
    let marker = "Marker parts-refused: split the parser";
    let scene = after_two_asks(cx, "parts-refused", marker);
    look_at(cx, &scene, "Codex");
    leave_out(cx, &scene, "chat-handoff-pin-asked");
    leave_out(cx, &scene, "chat-handoff-leave-last");
    let mut expected = Choices::default();
    expected.toggle_pin(Part::Asked);
    expected.toggle_removal(Part::Last);
    assert_eq!(chosen(cx, &scene), expected, "the later messages are pinned and where it stopped is left out");
    let approved = shown(cx, &scene).expect("the card has words");

    // Shift on the row of an agent that is not on this computer, and on the row of the agent that the Thread is with already: the window looks at neither, and the card is as it was.
    for name in ["Gemini CLI", "Claude Code"] {
        look_at(cx, &scene, name);
        assert!(stands(cx, &scene), "{name}: the card stands");
        assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Codex"), "{name}: and is for the agent it was for");
        assert_eq!(chosen(cx, &scene), expected, "{name}: with what was chosen on it");
        assert_eq!(shown(cx, &scene), Some(approved.clone()), "{name}: and the words that were shown");
        assert_eq!(pins_on_the_card(cx, &scene), "asked", "{name}: the part is still pinned");
    }
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1), "no agent was changed");
    assert!(written_with(marker).is_empty(), "and nothing was written");
}

#[gpui_kit::test]
fn what_applies_is_asked_again_for_the_agent_the_card_is_pointed_at_and_no_note_follows_it_from_the_one_before(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("parts-reach");
    let _accounts = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    crate::accounts::add_in(&store, crate::sessions::Product::Codex, "work", now).unwrap();
    crate::accounts::use_profile_in(&store, crate::sessions::Product::Codex, "work", now).unwrap();
    let marker = "Marker parts-reach: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "parts-reach", marker);
    let notes = Notes::of(vec![
        note("no-force-push", Kind::Constraint, "Never force-push PRTE-RULE to main."),
        note("small-commits", Kind::Memory, "Prefer small commits PRTE-NOTE."),
        Record { reach: Reach { project: None, account: Some("work".into()) }, ..note("work-only", Kind::Memory, "Only for the work account PRTE-WORK.") },
        Record { reach: Reach { project: Some(ProjectId::of("", Path::new("/not/this/one"))), account: None }, ..note("elsewhere", Kind::Memory, "Belongs to another project PRTE-ELSEWHERE.") },
    ]);
    keeping(cx, &scene, &notes);

    look_at(cx, &scene, "Codex");
    let for_codex = notes.last_asked().expect("the window asked what was written down");
    assert_eq!(for_codex.account, "work", "Codex would start with the work account");
    assert_eq!(
        records_on_the_card(cx, &scene),
        ["constraint:no-force-push=in/none", "memory:small-commits=in/none", "memory:work-only=in/none"],
        "what applies to this Project and to that account, and nothing of another Project"
    );
    choose_on_the_card(cx, &scene);

    // Pointed at the agent that starts with no such account, what was written down is asked again for it: the note that was for the work account does not follow the card, and what was chosen does.
    look_at(cx, &scene, "Gemini CLI");
    let for_gemini = notes.last_asked().expect("the window asked again");
    assert_eq!(
        (for_gemini.project.clone(), for_gemini.account.as_str(), for_gemini.thread.clone()),
        (for_codex.project.clone(), "", for_codex.thread.clone()),
        "the same Project and the same Thread, and the account that the other agent starts with"
    );
    assert_eq!(chosen(cx, &scene), the_choice(), "the parts and the note that were chosen are still chosen");
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/none"], "the rule is in, the note is out, and what is for the work account is not there");
    let words = shown(cx, &scene).expect("the card has words");
    assert!(words.contains("PRTE-RULE"), "the rule is in the words:\n{words}");
    assert!(!words.contains("PRTE-NOTE") && !words.contains("PRTE-WORK") && !words.contains("PRTE-ELSEWHERE"), "and nothing that does not apply to this agent or that was left out is:\n{words}");

    // Pointed back, what is for the work account is there again for the agent that has it, and the choice is the same.
    look_at(cx, &scene, "Codex");
    assert_eq!(notes.last_asked().map(|ask| ask.account), Some("work".to_string()));
    assert_eq!(chosen(cx, &scene), the_choice());
    assert_eq!(records_on_the_card(cx, &scene), ["constraint:no-force-push=in/none", "memory:small-commits=out/none", "memory:work-only=in/none"]);
    let words = shown(cx, &scene).expect("the card has words");
    assert!(words.contains("PRTE-RULE") && words.contains("PRTE-WORK") && !words.contains("PRTE-NOTE"), "the words are the ones for this agent:\n{words}");

    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"));
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("PRTE-NOTE").is_empty() && written_with("PRTE-ELSEWHERE").is_empty(), "no file has the note that was left out or what belongs to another Project");
}

#[gpui_kit::test]
fn a_change_found_at_the_press_shows_the_card_of_the_agent_it_was_pointed_at_again_with_what_was_chosen(cx: &mut TestAppContext) {
    let _store = no_accounts("parts-changed");
    let marker = "Marker parts-changed: split the parser";
    let scene = at_its_limit_with_two_to_choose_from(cx, "parts-changed", marker);
    keeping(cx, &scene, &a_rule_and_a_note("Never force-push PRTF-RULE to main.", "Prefer small commits PRTF-NOTE."));
    look_at(cx, &scene, "Codex");
    choose_on_the_card(cx, &scene);
    look_at(cx, &scene, "Gemini CLI");

    // The folder that the Thread works in is another one by the time the person presses `Switch`.
    let other = crate::testkit::scratch::fresh("parts-changed-folder");
    let terminal = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        ws.panes[&ws.tabs[0].focused].terminal.clone()
    });
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(other)));
    press_go(cx, &scene);

    let (_, rows) = thread_now(cx, &scene);
    assert!(!continued_with(&rows, "Gemini CLI") && !continued_with(&rows, "Codex"), "what was approved is not what would be sent now, so nothing was switched: {rows:?}");
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again");
    assert_eq!(card_is_for(cx, &scene).as_deref(), Some("Gemini CLI"), "for the agent that it was last pointed at");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("Something changed")), "and it says that something changed");
    assert_eq!(chosen(cx, &scene), the_choice(), "with the parts and the note that the person had chosen");
    assert_eq!(pins_on_the_card(cx, &scene), "asked");
    let words = shown(cx, &scene).expect("the card has words");
    assert!(words.contains("PRTF-RULE") && !words.contains("PRTF-NOTE") && !words.contains("The lexer is next."), "the rule is in the words, and what was left out is not:\n{words}");

    // Looked at again, it may be switched by, and what is written is what it shows.
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Gemini CLI"));
    assert_eq!(written_with(marker), vec![words]);
    assert!(written_with("PRTF-NOTE").is_empty(), "the note that was left out is in no file");
}
