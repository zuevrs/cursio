//! The reason that the key's refusal gives (`offer`, b2427). The card is asked first and the fork second: an agent whose card has no side is refused for that,
//! whether or not it said that it can fork a session, because that is the fact that does not change; an agent that has a side is refused for the fork until it
//! says it can. Before this the fork was asked first, and a Thread of pi or Grok was told that its agent "did not say it can fork a session", as if a word of its
//! own could open a side for it. One test for each of the cards, with the words that a person is told; `tests.rs` keeps the rest of the order of the reasons.

use super::offer::{Thread, Why, offer};
use crate::chat::{ChatLog, Event};
use crate::vendors::{VendorId, VendorSpec};
use std::path::Path;

/// The line that a Thread of this card is started with: the window gives it the card's name.
fn command_of(card: &VendorSpec) -> String {
    let agent = card.default_acp_command.unwrap_or(card.tui_binary);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {agent}", card.display_name)
}

/// A Thread of the card's agent with a turn behind it; `forkable` is what its agent said of forking a session, if it said anything.
fn thread_log(card: &VendorSpec, forkable: Option<bool>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: card.display_name.into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    if let Some(can) = forkable {
        log.apply(Event::Forkable { can });
    }
    log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    log
}

/// The refusal of a Thread of `vendor`, and the words that go with it, for an agent that said nothing of forking and for one that said it cannot, and then the
/// answer of a Thread whose agent says it can. `has_a_side` is the fact of the card, written here so that the test does not read its own answer off the card.
fn names_the_right_reason(vendor: VendorId, has_a_side: bool) {
    let card = vendor.spec();
    assert_eq!(card.side.is_some(), has_a_side, "{}: the card's own fact is what this test was written for", card.key);
    let (command, who) = (command_of(card), card.display_name);
    let ask = |log: &ChatLog| offer(&Thread { log: Some(log), command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true });
    let (reason, words) = if has_a_side {
        (Why::CannotFork, format!("{who} did not say it can fork a session"))
    } else {
        (Why::NoWay, format!("{who} has no side questions"))
    };
    for (what, log) in [("said nothing of forking", thread_log(card, None)), ("said it cannot fork", thread_log(card, Some(false)))] {
        // MENDED to the new fact (`SideWay::seeded`, `seeded_tests.rs`): a card that says its side may begin with a brief is not refused for the fork; it is offered that side.
        if card.side.is_some_and(|way| way.seeded) {
            let plan = ask(&log).unwrap_or_else(|why| panic!("{who} {what}: no side: {}", why.words(who)));
            assert!(plan.seeded, "{who} {what}: {plan:?}");
            continue;
        }
        let got = ask(&log).err();
        assert_eq!(got, Some(reason), "{who} {what}: refused for {got:?}");
        assert_eq!(reason.words(who), words, "{who}: what a person is told");
    }
    let says = thread_log(card, Some(true));
    if has_a_side {
        assert!(ask(&says).is_ok(), "{who} says it can fork and its card has a side: one is offered");
    } else {
        assert_eq!(ask(&says).err(), Some(Why::NoWay), "{who} has no side whatever it says of forking");
    }
}

/// One test for each card, and the list that the last test reads to see that none is left out.
macro_rules! one_test_for_each_agent {
    ($($name:ident: $vendor:ident has a side $side:literal,)*) => {
        $(
            #[test]
            fn $name() {
                names_the_right_reason(VendorId::$vendor, $side);
            }
        )*

        // Mended to the new fact (the card of Droid): ten cards, and the list said nine.
        const TESTED: [VendorId; 13] = [$(VendorId::$vendor),*];
    };
}

one_test_for_each_agent! {
    claude_code_that_cannot_fork_is_told_so_and_not_that_it_has_no_side: Claude has a side true,
    codex_that_cannot_fork_is_told_so_and_not_that_it_has_no_side: Codex has a side true,
    omp_that_cannot_fork_is_told_so_and_not_that_it_has_no_side: Omp has a side true,
    // Mended to the new fact, over the line: pi has a way now (its own protocol started with the tools that only look), so a Thread of it that did not say it can fork is told that.
    pi_that_cannot_fork_is_told_so_and_not_that_it_has_no_side: Pi has a side true,
    cursor_agent_that_cannot_fork_is_offered_a_side_with_a_brief_and_not_refused: Cursor has a side true,
    opencode_that_cannot_fork_is_told_so_and_not_that_it_has_no_side: OpenCode has a side true,
    // Mended to the new fact: a real Gemini CLI says no `fork` and held its side in the mode `plan` in a session of its own, so its card says the side begins with a brief and it is offered one as Cursor Agent is.
    gemini_cli_that_cannot_fork_is_offered_a_side_with_a_brief_and_not_refused: Gemini has a side true,
    grok_is_told_it_has_no_side_and_not_that_it_did_not_say_it_can_fork: Grok has a side false,
    // Mended to the new fact: a real dsh lists no mode and no fork, so its card has no side (`dsh.rs`) and a Thread of it is told that, as a Thread of Grok is, and not that it "did not say it can fork".
    dsh_is_told_it_has_no_side_and_not_that_it_did_not_say_it_can_fork: Dsh has a side false,
    // Mended to the new fact: Droid's card has a side now (its mode `spec`, and `session/fork` is real), so a Droid that did not say it can fork is told that, as Claude Code is, and not that it has no side.
    droid_that_cannot_fork_is_told_so_and_not_that_it_has_no_side: Droid has a side true,
    // Hermes Agent: its card has no way to ask on the side (`side: NO_SIDE`: no page that was read says one), so it is told that, as Grok is.
    hermes_agent_is_told_it_has_no_side_and_not_that_it_did_not_say_it_can_fork: Hermes has a side false,
    antigravity_is_told_it_has_no_side_and_not_that_it_did_not_say_it_can_fork: Antigravity has a side false,
    // Mended to the new fact: Devin's card has a side now (its mode `ask`, with a brief since its `initialize` says no `fork`), so it is offered one as Cursor Agent is.
    devin_that_cannot_fork_is_offered_a_side_with_a_brief_and_not_refused: Devin has a side true,
}

#[test]
fn every_card_has_its_test_above() {
    for vendor in VendorId::ALL {
        assert!(TESTED.contains(&vendor), "{}: no test of the refusal's reason", vendor.spec().key);
    }
}

#[test]
fn a_thread_with_no_word_yet_is_told_it_has_no_side_where_the_card_has_none_and_to_say_a_word_first_where_it_has_one() {
    // A word typed to ask on the side at the start of a Thread of an agent with no side said "nothing has been said yet", which is a thing that a word would mend: it would not.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let command = command_of(card);
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: card.display_name.into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
        log.apply(Event::Forkable { can: true });
        let got = offer(&Thread { log: Some(&log), command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true }).err();
        let expected = if card.side.is_some() { Why::NothingSaid } else { Why::NoWay };
        assert_eq!(got, Some(expected), "{}: nothing said yet", card.key);
    }
}

#[test]
fn an_agent_that_no_card_knows_is_refused_for_the_card_whatever_it_says_of_forking() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Some Other Agent".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    let command = "\"$CURSIO_BIN\" acp -- /opt/fake/agent";
    let ask = |log: &ChatLog| offer(&Thread { log: Some(log), command: Some(command), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true });
    assert_eq!(ask(&log).err(), Some(Why::NoWay), "it did not say that it can fork, and no card has a side for it");
    log.apply(Event::Forkable { can: true });
    assert_eq!(ask(&log).err(), Some(Why::NoWay), "it says that it can, and still no card has one");
}
