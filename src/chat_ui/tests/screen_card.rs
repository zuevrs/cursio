//! What the card of a share says before anything is given (`screen_card.rs`): each thing that the person must know is a sentence of its own, only a whole screen is a warning, and a share is
//! named by what it is of. Pure: no window, and no word is pinned, only that each is said and that none is said twice.

use crate::chat_ui::screen_card::{note_words, scope_words, warns};
use crate::screen::attended_ui as share;

fn recipient() -> share::Recipient {
    share::Recipient { agent: "Codex".into(), computer: None }
}

fn window() -> share::Scope {
    share::Scope::Window { id: 102, app: "Notes".into(), title: "Shopping list".into() }
}

fn display() -> share::Scope {
    share::Scope::Display { id: 1, name: "Studio Display".into() }
}

/// Every kind of note, said by a match with no wildcard so that a kind added later has to be given its place here too.
fn every_note() -> Vec<share::Note> {
    let mut all = Vec::new();
    for note in [share::Note::WholeDisplay, share::Note::ViewOnly, share::Note::WorksOneWindow, share::Note::PicturesLeave, share::Note::PasswordsManual] {
        match note {
            share::Note::WholeDisplay | share::Note::ViewOnly | share::Note::WorksOneWindow | share::Note::PicturesLeave | share::Note::PasswordsManual => all.push(note),
        }
    }
    all
}

#[test]
fn each_thing_the_person_must_know_is_a_sentence_of_its_own() {
    let said: Vec<String> = every_note().into_iter().map(|note| note_words(note, "Codex")).collect();
    assert!(said.iter().all(|words| !words.trim().is_empty()), "every note says something: {said:?}");
    let mut once = said.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), said.len(), "no two notes say the same: {said:?}");
}

#[test]
fn a_note_about_what_the_agent_can_do_or_gets_names_the_agent() {
    for note in [share::Note::ViewOnly, share::Note::WorksOneWindow, share::Note::PicturesLeave] {
        assert!(note_words(note, "Codex").contains("Codex"), "{note:?} is about the agent: {}", note_words(note, "Codex"));
    }
}

#[test]
fn only_a_whole_screen_is_a_warning() {
    let preview = |scope: share::Scope, wants: share::Reach| share::Preview::new(recipient(), scope, wants, share::Asked::Person);
    assert!(warns(&preview(display(), share::Reach::Look)), "a whole screen is more than one window");
    assert!(warns(&preview(display(), share::Reach::Work)), "and it is whatever is asked of it, since it is only looked at");
    assert!(!warns(&preview(window(), share::Reach::Look)));
    assert!(!warns(&preview(window(), share::Reach::Work)), "a window that may be worked says how far it reaches in its notes, and is not a warning");
}

#[test]
fn a_share_is_named_by_what_it_is_of_and_always_has_a_name() {
    assert!(scope_words(&window()).contains("Notes"), "{}", scope_words(&window()));
    assert!(scope_words(&display()).contains("Studio Display"), "{}", scope_words(&display()));
    assert!(!scope_words(&share::Scope::Display { id: 3, name: String::new() }).trim().is_empty(), "a screen that has no name is still named");
    assert!(!scope_words(&share::Scope::Window { id: 5, app: String::new(), title: String::new() }).trim().is_empty(), "so is a window that has none");
}
