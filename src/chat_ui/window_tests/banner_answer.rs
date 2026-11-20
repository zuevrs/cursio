//! A yes or a no that was pressed on a banner of the system (`ChatView::banner_line` and `answer_from_banner`): the Thread answers as the
//! buttons of its card do, only for THAT ask and the very words the banner said, only once, and not at all for an ask that has more to it
//! than a line. The Thread is a real one over a session of this process, up where the answer is to go; no agent runs, and what the Thread
//! tells the agent is read from `said_so`.

use super::*;
use crate::workspace::notify_actions::Declined;

const COMMAND: &str = "cargo test --release";

/// A window whose Thread has been asked to run the tests and has been told `asks`, over a session that is up (`up`) or let go of.
fn asked(cx: &mut TestAppContext, up: bool, asks: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(asks);
    let (guard, handle, terminal, view) = chat_window(cx, up, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

fn runs() -> Vec<Event> {
    permission(1, "cargo test", "execute", vec![Detail::Output(format!("$ {COMMAND}"))])
}

/// What was told to the agent as the answer to ask 1: the choices picked (`Allow once` is 0 and `Reject` is 2).
fn answers() -> Vec<Option<usize>> {
    said_so()
        .into_iter()
        .filter_map(|said| match said {
            chat::Input::Answer { ask: 1, choice } => Some(choice),
            _ => None,
        })
        .collect()
}

fn line_of(cx: &mut TestAppContext, (_, handle, _, view): &(WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>), ask: u64) -> Option<String> {
    cx.update_window(*handle, |_, _, cx| view.read(cx).banner_line(ask, cx)).unwrap()
}

fn press(
    cx: &mut TestAppContext,
    (_, handle, _, view): &(WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>),
    ask: u64,
    said: &str,
    allow: bool,
) -> Result<(), Declined> {
    cx.update_window(*handle, |_, window, cx| view.update(cx, |view, cx| view.answer_from_banner(ask, said, allow, window, cx))).unwrap()
}

#[gpui_kit::test]
fn a_yes_from_a_banner_is_the_cards_allow_once_and_a_second_press_while_it_is_on_its_way_is_not_sent(cx: &mut TestAppContext) {
    let o = asked(cx, true, runs());
    let said = line_of(cx, &o, 1).expect("a banner can say this ask whole");
    assert!(said.contains(COMMAND), "the card's own words for what it asks, with the command whole: {said}");
    assert_eq!(press(cx, &o, 1, &said, true), Ok(()));
    assert_eq!(answers(), vec![Some(0)], "Allow once, and never Allow always");
    assert!(cx.update_window(o.1, |_, _, cx| o.3.read(cx).ask.draft.sent).unwrap(), "the card is shut to presses until the agent says it took it");
    // Neither a second yes nor a no after it goes to the agent.
    assert_eq!(press(cx, &o, 1, &said, true), Err(Declined::Answered));
    assert_eq!(press(cx, &o, 1, &said, false), Err(Declined::Answered));
    assert_eq!(answers(), vec![Some(0)], "one answer, the first");
    assert_eq!(line_of(cx, &o, 1), None, "an ask that was answered is not one a banner can be told for again");
}

#[gpui_kit::test]
fn a_no_from_a_banner_is_the_cards_reject_and_is_given_once_as_well(cx: &mut TestAppContext) {
    let o = asked(cx, true, runs());
    let said = line_of(cx, &o, 1).expect("a banner can say this ask whole");
    assert_eq!(press(cx, &o, 1, &said, false), Ok(()));
    assert_eq!(answers(), vec![Some(2)], "Reject");
    assert_eq!(press(cx, &o, 1, &said, true), Err(Declined::Answered), "a yes after a no is not sent");
    assert_eq!(answers(), vec![Some(2)]);
}

#[gpui_kit::test]
fn a_press_is_for_the_ask_the_banner_was_told_for_and_never_for_the_one_that_waits_now(cx: &mut TestAppContext) {
    let o = asked(cx, true, runs());
    let said = line_of(cx, &o, 1).expect("a banner can say this ask whole");
    // The banner was for another number: the ask that waits is not answered by it.
    assert_eq!(press(cx, &o, 7, &said, true), Err(Declined::Gone));
    assert!(answers().is_empty(), "nothing was told to the agent");
    // The ask is answered elsewhere (in the window, from the rail), and the agent asks nothing more.
    cx.update_window(o.1, |_, window, cx| {
        o.2.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 1, label: Some("Allowed".into()), ok: true }], cx));
        o.3.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    assert_eq!(press(cx, &o, 1, &said, true), Err(Declined::Gone), "the banner of an ask that is gone answers nothing");
    assert!(answers().is_empty());
}

#[gpui_kit::test]
fn a_press_with_other_words_than_the_ask_has_now_is_not_given_and_the_card_is_left_open(cx: &mut TestAppContext) {
    let o = asked(cx, true, runs());
    assert_eq!(press(cx, &o, 1, "Run `ls`", true), Err(Declined::Changed));
    assert_eq!(press(cx, &o, 1, "", false), Err(Declined::Changed));
    assert!(answers().is_empty(), "nothing was told to the agent");
    assert!(!cx.update_window(o.1, |_, _, cx| o.3.read(cx).ask.draft.sent).unwrap(), "and the card was not shut");
    let said = line_of(cx, &o, 1).expect("the ask still waits");
    assert_eq!(press(cx, &o, 1, &said, true), Ok(()));
    assert_eq!(answers(), vec![Some(0)]);
}

#[gpui_kit::test]
fn a_yes_while_the_computer_is_being_reached_again_is_not_waited_for_and_says_why(cx: &mut TestAppContext) {
    let o = asked(cx, false, runs());
    let said = line_of(cx, &o, 1).expect("a banner can say this ask whole");
    assert_eq!(press(cx, &o, 1, &said, true), Err(Declined::NotSent("Not sent: reconnecting")));
    assert!(!cx.update_window(o.1, |_, _, cx| o.3.read(cx).ask.draft.sent).unwrap(), "an answer that did not go is not waited for");
    // It is still asked, so a press that comes when the link is back can be given.
    assert_eq!(line_of(cx, &o, 1).as_deref(), Some(said.as_str()));
}

#[gpui_kit::test]
fn what_a_banner_can_say_whole_is_a_line_of_a_permission_with_a_yes_and_a_no_and_nothing_else(cx: &mut TestAppContext) {
    // A command past the bound of a line.
    let long = format!("{COMMAND} --features {}", "a".repeat(90));
    let o = asked(cx, true, permission(1, "cargo test", "execute", vec![Detail::Output(format!("$ {long}"))]));
    assert_eq!(line_of(cx, &o, 1), None, "the card shows a long command whole in its block; a banner cannot");
    assert_eq!(press(cx, &o, 1, &format!("Run `{long}`"), true), Err(Declined::Changed));
    assert!(answers().is_empty());
}

#[gpui_kit::test]
fn a_change_to_read_is_for_the_card_and_not_for_a_banner(cx: &mut TestAppContext) {
    let change = vec![Detail::File("src/main.rs".into()), Detail::Removed("let old = 1;".into()), Detail::Added("let new = 2;".into())];
    let o = asked(cx, true, permission(1, "Edit src/main.rs", "edit", change));
    assert_eq!(line_of(cx, &o, 1), None);
    assert_eq!(press(cx, &o, 1, "Edit src/main.rs", true), Err(Declined::Changed));
    assert!(answers().is_empty());
}

#[gpui_kit::test]
fn a_question_and_an_ask_with_no_refusal_are_not_a_yes_or_a_no(cx: &mut TestAppContext) {
    let question = vec![Event::Ask {
        id: 1,
        what: AskKind::Question,
        title: "Which database?".into(),
        details: Vec::new(),
        offers: vec!["Postgres".into(), "SQLite".into()],
        shape: chat::Shape::default(),
    }];
    let o = asked(cx, true, question);
    assert_eq!(line_of(cx, &o, 1), None, "a question is answered in the Thread, in its own words");
    assert_eq!(press(cx, &o, 1, "Which database", true), Err(Declined::Changed));
    assert!(answers().is_empty());
}

#[gpui_kit::test]
fn a_banner_says_the_command_and_the_file_as_the_card_does_without_what_turns_a_line_round(cx: &mut TestAppContext) {
    // An agent that writes `echo ok`, an override and the reversed text of another command gets a card that reads as the first and runs as both
    // (`ask_card::bidi_doors_tests`): the line that a yes is pressed for on a banner is read from the left too, in the command and in the file.
    let command = "echo ok\u{202e} && rm -rf ~";
    let o = asked(cx, true, permission(1, "Install the packages", "execute", vec![Detail::Output(format!("$ {command}")), Detail::File("src/\u{2066}main.rs".into())]));
    let said = line_of(cx, &o, 1).expect("a banner can say this ask whole");
    assert!(!said.chars().any(crate::wire::is_turning), "{said:?}");
    assert!(said.contains("`echo ok && rm -rf ~`") && said.contains("src/main.rs"), "the command and the file, as the card says them: {said:?}");
    assert_eq!(press(cx, &o, 1, &said, true), Ok(()), "a yes for the line that the banner said");
    assert_eq!(answers(), vec![Some(0)]);
}

#[gpui_kit::test]
fn a_permission_whose_agent_offers_no_refusal_has_no_no_to_press(cx: &mut TestAppContext) {
    let mut asks = permission(1, "cargo test", "execute", vec![Detail::Output(format!("$ {COMMAND}"))]);
    if let Some(Event::Ask { offers, .. }) = asks.last_mut() {
        *offers = vec!["Allow".into()];
    }
    let o = asked(cx, true, asks);
    assert_eq!(line_of(cx, &o, 1), None, "a banner with a Deny that cannot be given is not told");
    assert_eq!(press(cx, &o, 1, &format!("Run `{COMMAND}`"), false), Err(Declined::Changed));
    assert!(answers().is_empty());
}
