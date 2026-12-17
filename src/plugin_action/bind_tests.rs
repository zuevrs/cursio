//! When an answer is too late for what it was asked about.

use super::bind::{Binding, Stale, draft_revision, words_revision};
use crate::scrollsave::SavedChip;

fn binding() -> Binding {
    Binding { thread: "session-a#1".into(), account: "claude:work".into(), revision: words_revision("fix the build"), selection: Some(4..7) }
}

#[test]
fn a_binding_is_stale_in_the_order_of_what_matters_most() {
    let asked = binding();
    assert_eq!(asked.stale_against(&binding()), None);
    assert_eq!(asked.stale_against(&Binding { thread: "session-b#1".into(), ..binding() }), Some(Stale::Thread));
    assert_eq!(asked.stale_against(&Binding { thread: "session-a#2".into(), ..binding() }), Some(Stale::Thread), "a Thread begun again is another");
    assert_eq!(asked.stale_against(&Binding { account: "claude:home".into(), ..binding() }), Some(Stale::Account));
    assert_eq!(asked.stale_against(&Binding { revision: words_revision("fix the build."), ..binding() }), Some(Stale::Words));
    assert_eq!(asked.stale_against(&Binding { selection: Some(4..8), ..binding() }), Some(Stale::Selection));
    assert_eq!(asked.stale_against(&Binding { selection: None, ..binding() }), Some(Stale::Selection));
    let all_moved = Binding { thread: "x".into(), account: "y".into(), revision: 0, selection: None };
    assert_eq!(asked.stale_against(&all_moved), Some(Stale::Thread), "the Thread is told first");
}

#[test]
fn any_letter_typed_or_taken_out_or_any_chip_moved_is_another_revision() {
    let chip = |start, end| SavedChip { start, end, id: "file:a".into(), label: "a".into() };
    let base = draft_revision("see @a now", &[chip(4, 7)]);
    assert_eq!(base, draft_revision("see @a now", &[chip(4, 7)]));
    assert_ne!(base, draft_revision("see @a now!", &[chip(4, 7)]));
    assert_ne!(base, draft_revision("see @a no", &[chip(4, 7)]));
    assert_ne!(base, draft_revision("see @a now", &[chip(4, 8)]));
    assert_ne!(base, draft_revision("see @a now", &[]));
    assert_ne!(draft_revision("ab", &[]), draft_revision("ba", &[]));
    assert_ne!(words_revision("12"), words_revision("1 2"));
}

#[test]
fn every_staleness_says_in_words_what_was_dropped() {
    for stale in [Stale::Thread, Stale::Account, Stale::Words, Stale::Selection, Stale::Plugin, Stale::Slow] {
        let words = stale.words();
        assert!(!words.is_empty() && words.lines().count() == 1, "{stale:?}: {words}");
    }
}
