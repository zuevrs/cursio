//! The first message of a Thread that was continued in its own pane (`build77_thread_first`, t3): when a message is the card and when it is a person's
//! own box, what the card says, where its brief may be opened from, and that the find does not look at it. Pure: no window and no agent.

use crate::chat::Item;
use crate::chat_ui::carried::{self, CONTINUED, Facts};
use crate::chat_ui::find;
use crate::handoff::{self, Where};
use std::path::{Path, PathBuf};

const BRIEF: &str = "/data/handoffs/2026-10-27-claude-code-to-codex.md";

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn note(text: &str) -> Item {
    Item::Note { text: text.into(), bad: false }
}

fn pointer() -> String {
    handoff::first_prompt("Claude Code", "/work/app", Where::File(Path::new(BRIEF)))
}

/// A Thread as it stands after the switch: three turns of the old agent, the note, and the pointer the new agent was given.
fn switched() -> Vec<Item> {
    vec![
        user("why does the parser fail?"),
        Item::Said("The parser drops a newline.".into()),
        user("fix it"),
        Item::Said("Done.".into()),
        user("and the tests?"),
        Item::Said("Passing.".into()),
        note("Continued with Codex \u{b7} Summary"),
        user(&pointer()),
    ]
}

#[test]
fn the_pointer_after_the_note_of_the_switch_is_the_card_with_its_turns_its_level_and_its_file() {
    let items = switched();
    let facts = carried::facts_of(&items, 7).expect("the card");
    assert_eq!(facts, Facts { from: "Claude Code".into(), turns: 3, level: Some("Summary".into()), brief: Some(PathBuf::from(BRIEF)) });
    assert_eq!(carried::words(&facts), "Carried over from Claude Code: 3 turns \u{b7} Summary");
    assert!(carried::is_card(&items, 7));
    for plain in 0..7 {
        assert!(!carried::is_card(&items, plain), "item {plain} is not the card");
    }
}

#[test]
fn the_same_words_without_the_note_are_a_persons_own_box() {
    // Still so of the items (build87, t3): a Thread that was closed and opened again is told the pointer alone, and its log puts the note that it was
    // saved with above the pointer before the row is made (`ChatLog::seam`), so the card is told here by the note that stands over it, as it was. What
    // has no note over it, in a Thread that has no seam, is what this test is of.
    // A hand-off to a new tab types this very pointer as the first message of the new Thread: there it is the person's own message, as it has been.
    let items = vec![user(&pointer())];
    assert_eq!(carried::facts_of(&items, 0), None);
    // The note after the pointer, or far ahead of it, is not the note of this switch.
    let after = vec![user(&pointer()), note("Continued with Codex \u{b7} Summary")];
    assert_eq!(carried::facts_of(&after, 0), None);
    let mut far = vec![note("Continued with Codex \u{b7} Summary")];
    far.extend((0..40).map(|_| Item::Said("x".into())));
    far.push(user(&pointer()));
    assert_eq!(carried::facts_of(&far, 41), None, "a note that is forty items back is some other switch");
    // A note that is a failure, or that says something else, is not it.
    let failed = vec![Item::Note { text: "Continued with Codex \u{b7} Summary".into(), bad: true }, user(&pointer())];
    assert_eq!(carried::facts_of(&failed, 1), None);
    let other = vec![note("Reconnected"), user(&pointer())];
    assert_eq!(carried::facts_of(&other, 1), None);
    // A message that waits for its turn is a message of the person's.
    let queued = vec![note("Continued with Codex \u{b7} Summary"), Item::User { text: pointer(), queued: true, files: Vec::new() }];
    assert_eq!(carried::facts_of(&queued, 1), None);
}

#[test]
fn the_note_over_the_card_is_what_a_thread_is_saved_with_and_nothing_is_made_up() {
    // `seam_of` reads the note that stands over a card: a Thread with none, or with a note that has no card after it, has no seam.
    assert_eq!(carried::seam_of(&switched()), Some("Continued with Codex \u{b7} Summary".to_string()));
    assert_eq!(carried::seam_of(&[user(&pointer())]), None, "the pointer in a Thread that was never switched");
    assert_eq!(carried::seam_of(&[note("Continued with Codex \u{b7} Summary"), user("carry on")]), None, "a note with no card after it");
    assert_eq!(carried::seam_of(&[]), None);
    // A Thread that went on twice is saved with the note over the card of the session that it is in now.
    let mut twice = switched();
    twice.push(Item::Said("Carried on.".into()));
    twice.push(note("Continued with Claude Code \u{b7} Plan"));
    twice.push(user(&handoff::first_prompt("Codex", "/work/app", Where::File(Path::new(BRIEF)))));
    assert_eq!(carried::seam_of(&twice), Some("Continued with Claude Code \u{b7} Plan".to_string()));
}

#[test]
fn a_message_that_is_not_one_is_never_the_card() {
    let items = vec![note("Continued with Codex \u{b7} Summary"), user("carry on"), Item::Said(pointer()), note(&pointer())];
    for ix in 0..items.len() + 2 {
        assert_eq!(carried::facts_of(&items, ix), None, "item {ix}");
    }
}

#[test]
fn what_the_card_says_leaves_out_what_is_not_known_and_counts_one_turn_as_one() {
    let facts = |turns, level: Option<&str>| Facts { from: "Codex".into(), turns, level: level.map(str::to_string), brief: None };
    assert_eq!(carried::words(&facts(14, Some("Summary"))), "Carried over from Codex: 14 turns \u{b7} Summary");
    assert_eq!(carried::words(&facts(1, Some("Plan"))), "Carried over from Codex: 1 turn \u{b7} Plan");
    assert_eq!(carried::words(&facts(0, Some("Everything"))), "Carried over from Codex \u{b7} Everything");
    assert_eq!(carried::words(&facts(2, None)), "Carried over from Codex: 2 turns");
    assert_eq!(carried::words(&facts(0, None)), "Carried over from Codex");
}

#[test]
fn the_note_without_a_level_gives_a_card_without_one() {
    let items = vec![user("one"), note(&format!("{CONTINUED}Codex")), user(&pointer())];
    let facts = carried::facts_of(&items, 2).expect("the card");
    assert_eq!((facts.level, facts.turns), (None, 1));
}

#[test]
fn turns_do_not_count_an_earlier_card() {
    // A Thread that was switched twice: the first card is a message that was told to the agent, and is not a turn of the person's.
    let mut items = switched();
    items.push(Item::Said("Carried on.".into()));
    items.push(user("one more thing"));
    items.push(note("Continued with Claude Code \u{b7} Plan"));
    items.push(user(&handoff::first_prompt("Codex", "/work/app", Where::File(Path::new(BRIEF)))));
    let facts = carried::facts_of(&items, items.len() - 1).expect("the second card");
    assert_eq!((facts.from.as_str(), facts.turns, facts.level.as_deref()), ("Codex", 4, Some("Plan")), "four messages of the person's came before it");
}

#[test]
fn the_brief_is_offered_only_from_the_folder_the_window_keeps_its_briefs_in() {
    let dir = Path::new("/data/handoffs");
    let facts = |path: &str| Facts { from: "Codex".into(), turns: 0, level: None, brief: Some(PathBuf::from(path)) };
    assert_eq!(carried::brief_link(&facts(BRIEF), dir), Some(PathBuf::from(BRIEF)));
    assert_eq!(carried::brief_link(&facts("/etc/passwd"), dir), None, "a path from the words of a conversation is not opened on its say");
    assert_eq!(carried::brief_link(&facts("/data/handoffs/../secret.md"), dir), None, "a way out of the folder is none");
    assert_eq!(carried::brief_link(&facts("/data/handoffs-other/x.md"), dir), None, "a folder that begins with the same letters is another folder");
    assert_eq!(carried::brief_link(&Facts { brief: None, ..facts(BRIEF) }, dir), None);
}

#[test]
fn the_find_does_not_look_at_the_card_but_looks_at_the_note_and_at_what_the_person_said() {
    let items = switched();
    assert_eq!(find::matches(&items, "handoff brief"), Vec::<usize>::new(), "the pointer is the window's words");
    assert_eq!(find::matches(&items, "continuing work"), Vec::<usize>::new());
    assert_eq!(find::matches(&items, "continued with"), [6], "the note is a note");
    assert_eq!(find::matches(&items, "parser"), [0, 1], "what the person asked and what was said stays found");
    // The same words in a Thread that has no note are the person's, and are found.
    assert_eq!(find::matches(&[user(&pointer())], "handoff brief"), [0]);
    // And a find over several lines skips it as well.
    assert_eq!(find::matches(&items, "Summary\nYou are continuing"), Vec::<usize>::new());
}

#[test]
fn the_level_is_one_word_to_a_line_so_that_a_short_room_drops_it_whole_and_never_cuts_it() {
    // The card draws `shown`: the card's own words, with the dot and the level held together by a space that a line does not break at. A line that
    // has not the room for `Everything` leaves it for the next line (where the card hides it) and never ends in `Everythi...`.
    let one = Facts { from: "Alpha".into(), turns: 1, level: Some("Everything".into()), brief: None };
    let shown = carried::shown(&one);
    assert_eq!(shown, "Carried over from Alpha: 1 turn \u{b7}\u{a0}Everything");
    assert_eq!(shown.replace('\u{a0}', " "), carried::words(&one), "the words are the card's words; only where a line may break is told");
    // Nothing after the first plain space of the level's group may be a plain space: `\u{b7}` and the level are one word.
    let after_dot = shown.split_once('\u{b7}').map(|(_, rest)| rest).unwrap();
    assert!(!after_dot.contains(' '), "no place to break between the dot and the level: {after_dot:?}");
    // A level of two words stays whole too, and a card with no level or no turns has nothing to hold.
    let spaced = Facts { level: Some("Plan only".into()), ..one.clone() };
    assert_eq!(carried::shown(&spaced), "Carried over from Alpha: 1 turn \u{b7}\u{a0}Plan\u{a0}only");
    let none = Facts { level: None, turns: 0, ..one };
    assert_eq!(carried::shown(&none), "Carried over from Alpha");
}

/// The note that a switch leaves is kept in English, which the card and the files of a session know it by; a window that speaks another language draws it, and the level on the
/// card, in its own words. An English window draws the note as it was kept.
#[test]
fn the_note_and_the_card_of_a_switch_are_said_in_the_language_of_the_window_and_kept_in_english() {
    use crate::i18n::Lang;
    let kept = "Continued with Codex \u{b7} Summary";
    let facts = carried::facts_of(&switched(), 7).expect("the card");
    assert_eq!(carried::note_shown(kept), None, "an English window draws the note as it was kept");
    assert_eq!(carried::words(&facts), "Carried over from Claude Code: 3 turns \u{b7} Summary");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for level in ["Everything", "Summary", "Plan"] {
        let said = carried::note_shown(&format!("{CONTINUED}Codex \u{b7} {level}")).expect("the note of a switch is said in the window's words");
        assert_eq!(said, format!("{} \u{b7} {}", tr_f!("Continued with {agent}", agent = "Codex"), tr!(level)));
        assert_ne!(said, format!("{CONTINUED}Codex \u{b7} {level}"), "the table has the words of the note and of {level}");
    }
    // The card reads the level back from the note, which keeps the English word, and says it in the window's words.
    assert_eq!(facts.level.as_deref(), Some("Summary"));
    assert!(carried::words(&facts).ends_with(&format!(" \u{b7} {}", tr!("Summary"))));
    assert_ne!(carried::words(&facts), "Carried over from Claude Code: 3 turns \u{b7} Summary");
    assert!(carried::shown(&facts).ends_with(&tr!("Summary").replace(' ', "\u{a0}")));
    // What is none of the levels is said as it was kept: an older note ended with a sentence of its own, and a note may have no level at all.
    let older = carried::note_shown("Continued with Codex \u{b7} the brief is in the card above").expect("the note");
    assert!(older.ends_with(" \u{b7} the brief is in the card above"), "{older}");
    assert_eq!(carried::note_shown("Continued with Codex"), Some(tr_f!("Continued with {agent}", agent = "Codex")));
    // A note of another kind is not drawn by it.
    assert_eq!(carried::note_shown("Reconnected"), None);
}

/// The door of a hand-off and the note of a fork say what goes along in the window's words; the words that the brief keeps for the agent stay English in every window.
#[test]
fn the_levels_of_a_hand_off_are_said_in_the_language_of_the_window_where_the_window_shows_them() {
    use crate::handoff::{HandoffMode, door_note};
    use crate::i18n::Lang;
    for mode in HandoffMode::ALL {
        assert_eq!(door_note(mode, true), mode.note(), "an English window says what the brief says");
    }
    let far = door_note(HandoffMode::SummaryAndDiff, false);
    assert!(far.starts_with(HandoffMode::SummaryAndDiff.note()) && far.contains("not read"), "{far}");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for mode in HandoffMode::ALL {
        assert_ne!(tr!(mode.word()), mode.word(), "{mode:?}: the switch of the door has a word of its own");
        assert_ne!(tr!(mode.label()), mode.label(), "{mode:?}: the note of a fork has a word of its own");
        assert_ne!(door_note(mode, true), mode.note(), "{mode:?}: what the level carries is said in the window's words");
        assert_eq!(door_note(mode, true), tr!(mode.note()));
    }
    let far = door_note(HandoffMode::SummaryAndDiff, false);
    assert!(far.starts_with(tr!(HandoffMode::SummaryAndDiff.note())), "{far}");
    assert!(!far.contains("not read"), "the sentence about another computer is said in the window's words too: {far}");
    // What the brief says of the level is for the agent, and the language of the window is none of its business.
    assert_eq!(HandoffMode::ALL.map(HandoffMode::label), ["Full Context", "Summary + Git Diff", "Plan & To-dos Only"]);
    assert_eq!(HandoffMode::ALL.map(HandoffMode::word), ["Everything", "Summary", "Plan"]);
}
