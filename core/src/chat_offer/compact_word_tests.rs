//! The name that an agent compacts its context by (`Talk::compact_word`), which the row of the ring's tray and the offer to compact a quiet Thread say: `compact` where the agent says it has that
//! command or is one of the five that compact when they are told it, `compress` where that is all it says (Hermes Agent advertises `compress` and no `compact`), and none where it has neither. The
//! two senders are tried in the window (`chat_ui::window_tests::compact_word_door` and `compact_offer`).

use super::grok_antigravity_screen_tests::advertised_in;
use super::screen_lists_tests::{ADVERTISED, thread_of};
use super::*;
use crate::vendors::VendorId;

/// What a real Hermes Agent says it has over its protocol, as the recording of a run of it has it.
fn hermes_says() -> Vec<String> {
    advertised_in("hermes/hermes_read.jsonl")
}

#[test]
fn a_thread_with_the_fourteen_commands_hermes_says_it_has_compacts_and_names_compress() {
    let owned = hermes_says();
    let says: Vec<&str> = owned.iter().map(String::as_str).collect();
    assert_eq!(says.len(), 14, "{says:?}: the commands that a real Hermes Agent says it has");
    assert!(says.contains(&"compress") && !says.contains(&"compact"), "{says:?}");
    let talk = thread_of(VendorId::Hermes.spec(), &says);
    assert!(talk.compacts(), "an agent that has `/compress` compacts when it is told it");
    assert_eq!(talk.compact_word(), Some("compress"));
    // The same through the log of a Thread, as the window makes the facts of it.
    let mut log = ChatLog::default();
    log.apply(crate::chat::Event::Hello { who: "Hermes Agent".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    log.apply(crate::chat::Event::Commands { items: says.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect() });
    assert_eq!(Talk::of(&log, true).compact_word(), Some("compress"));
}

#[test]
fn a_thread_that_says_compact_names_compact_and_one_that_says_neither_does_not_compact() {
    // Hermes Agent is not one of the five that compact when they are told it, so what it says is all that there is.
    let card = VendorId::Hermes.spec();
    for (says, word) in [
        (&["compact"][..], Some("compact")),
        (&["Compact"][..], Some("compact")),
        (&["help", "compact", "usage"][..], Some("compact")),
        (&["compress"][..], Some("compress")),
        (&["COMPRESS"][..], Some("compress")),
        // Both: `compact` is the name that the window has itself, and the one that is used.
        (&["compress", "compact"][..], Some("compact")),
        (&["help", "model", "tools"][..], None),
        // A name that only begins like it is no such command.
        (&["compacted", "compression", "comp"][..], None),
        (&[][..], None),
    ] {
        let talk = thread_of(card, says);
        assert_eq!(talk.compact_word(), word, "{says:?}");
        assert_eq!(talk.compacts(), word.is_some(), "{says:?}");
    }
    assert!(!thread_of(card, &ADVERTISED).compacts(), "the stand-in agent of these tests says neither");
}

#[test]
fn the_five_agents_that_compact_when_they_are_told_name_compact_whatever_they_say() {
    for id in [VendorId::Claude, VendorId::Codex, VendorId::Omp, VendorId::Pi, VendorId::OpenCode] {
        let card = id.spec();
        for says in [&[][..], &["compact"][..], &["compress"][..]] {
            assert_eq!(thread_of(card, says).compact_word(), Some("compact"), "{}: with {says:?}", card.display_name);
        }
    }
    // Every other agent, with nothing said, does not compact.
    for id in [VendorId::Cursor, VendorId::Gemini, VendorId::Grok, VendorId::Dsh, VendorId::Droid, VendorId::Hermes, VendorId::Antigravity, VendorId::Devin] {
        assert_eq!(thread_of(id.spec(), &[]).compact_word(), None, "{}", id.spec().display_name);
    }
}

#[test]
fn the_window_has_its_own_compact_only_for_the_name_compact_and_the_menu_has_compress_as_the_agents() {
    let owned = hermes_says();
    let says: Vec<&str> = owned.iter().map(String::as_str).collect();
    let hermes = thread_of(VendorId::Hermes.spec(), &says);
    assert!(!builtins(&hermes).contains(&Builtin::Compact), "Hermes Agent has no `/compact` for the window's own row to say");
    let rows = offers(&hermes, &[], "comp", usize::MAX);
    assert!(rows.iter().any(|row| matches!(row, Offer::Command(command) if command.name == "compress")), "the row of the agent's own `/compress`: {rows:?}");
    assert!(rows.iter().all(|row| !matches!(row, Offer::Builtin(own) if own.which == Builtin::Compact)), "and no row of the window's for `/compact`: {rows:?}");
    for text in ["/compress", "/compress keep the tests", "/COMPRESS"] {
        assert_eq!(said(&hermes, &[], text), Said::Agent, "{text:?} goes to Hermes Agent as it was typed");
    }
    // An agent that has `/compact` has the window's own row for it, as it had.
    assert!(builtins(&thread_of(VendorId::Claude.spec(), &["compact"])).contains(&Builtin::Compact));
    assert!(builtins(&thread_of(VendorId::Hermes.spec(), &["compact"])).contains(&Builtin::Compact));
}
