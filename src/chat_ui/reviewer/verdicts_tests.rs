//! The cards of the reviews as data (item 4 of `build235_review_with_another_agent`): the turn a card is under is told by its place and its request's words, the card shows the
//! answer's first paragraph and not its title nor half a fenced block, a long answer is cut at a whole letter and says so, and a Thread keeps a bounded number of cards.

use super::verdicts::*;
use crate::chat::{How, Item};

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn queued(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: true, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".to_string(), secs: 1 }
}

/// Two turns: rows 0 to 3 ask for the build, rows 4 to 6 ask for the tests, and the second answer is said in two parts with a call between them.
fn thread() -> Vec<Item> {
    vec![user("fix the build"), said("Looking."), said("Fixed the build."), footer(), user("now the tests"), said("Added."), footer()]
}

#[test]
fn a_turn_is_told_by_the_place_of_its_request_and_the_words_of_it() {
    let items = thread();
    let first = TurnKey::of(&items, 2).expect("the first turn");
    let second = TurnKey::of(&items, 5).expect("the second turn");
    assert_eq!((first.n, second.n), (1, 2));
    assert_ne!(first, second);
    // Every row of a turn is of the one key, whatever it is: the answer, a footer after it.
    assert_eq!(TurnKey::of(&items, 1), Some(first));
    assert_eq!(TurnKey::of(&items, 3), Some(first));
    // Nothing was asked before the first row of a Thread that begins with something else.
    assert_eq!(TurnKey::of(&[said("hello")], 0), None);
    // The way the words were spaced or cased is not a different request.
    let again = [user("  Fix   the BUILD "), said("x")];
    assert_eq!(TurnKey::of(&again, 1).map(|key| key.fp), Some(first.fp));
    // The same words asked a second time are another turn: the place tells them.
    let twice = [user("fix the build"), said("a"), footer(), user("fix the build"), said("b"), footer()];
    let (one, two) = (TurnKey::of(&twice, 1).unwrap(), TurnKey::of(&twice, 4).unwrap());
    assert_eq!(one.fp, two.fp);
    assert_ne!(one, two);
}

#[test]
fn a_message_that_waits_in_the_queue_is_no_turn_and_does_not_move_the_places() {
    let mut items = thread();
    items.insert(3, queued("and the docs"));
    assert_eq!(TurnKey::of(&items, 2).map(|key| key.n), Some(1));
    assert_eq!(TurnKey::of(&items, 6).map(|key| key.n), Some(2), "the queued message did not count");
}

#[test]
fn the_row_that_ends_a_turn_is_its_last_answer_and_a_key_of_other_words_names_none() {
    let items = thread();
    let first = TurnKey::of(&items, 2).unwrap();
    let second = TurnKey::of(&items, 5).unwrap();
    assert_eq!(end_row(&items, first), Some(2), "the last of the two answers of the first turn");
    assert_eq!(end_row(&items, second), Some(5));
    // A Thread that was gone back to and asked something else at the same place: the card is not under this turn.
    let other = [user("something else"), said("Fine."), footer()];
    assert_eq!(end_row(&other, first), None);
    // A turn with no answer has no row to stand under.
    assert_eq!(end_row(&[user("fix the build")], TurnKey::of(&[user("fix the build"), said("x")], 1).unwrap()), None);
}

#[test]
fn the_first_paragraph_is_the_finding_and_not_the_title_nor_half_of_a_fenced_block() {
    assert_eq!(first_paragraph("One thing is wrong.\n\nAnother is too."), "One thing is wrong.");
    assert_eq!(first_paragraph("  \n\nIt drops a check.\nOn two lines.\n\nMore."), "It drops a check.\nOn two lines.");
    // A heading is the answer's title: the paragraph under it is the finding.
    assert_eq!(first_paragraph("## Review\n\nThe change drops a check.\n\nMore."), "The change drops a check.");
    // Every paragraph a heading: the first of them.
    assert_eq!(first_paragraph("# One\n\n## Two"), "# One");
    // A blank line inside a fence does not end the paragraph that holds it.
    let fenced = "Try this:\n```rust\nlet a = 1;\n\nlet b = 2;\n```\n\nThen that.";
    assert_eq!(first_paragraph(fenced), "Try this:\n```rust\nlet a = 1;\n\nlet b = 2;\n```");
    assert_eq!(first_paragraph(""), "");
    assert_eq!(first_paragraph("only one"), "only one");
}

fn key() -> TurnKey {
    TurnKey::of(&thread(), 2).unwrap()
}

#[test]
fn an_answer_longer_than_a_card_holds_is_cut_at_a_whole_letter_and_says_so() {
    let mut cards = Verdicts::default();
    let id = cards.begin(key(), "codex".into(), "Codex".into());
    // A family of emoji is one cluster: the cut never tears it, wherever the count falls.
    let long = format!("{}{}", "a".repeat(MOST_ANSWER_CHARS - 1), "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}tail");
    assert!(cards.say(id, &long));
    let kept = cards.get(id).and_then(Verdict::answer).unwrap();
    assert!(kept.ends_with(CUT_WORDS) && kept.chars().count() <= MOST_ANSWER_CHARS + CUT_WORDS.chars().count());
    assert!(!kept.contains('\u{1F468}') && !kept.contains('\u{200D}'), "the cluster was left out whole, not torn");
    // An answer that fits is kept as it was said.
    let fits = cards.begin(key(), "codex".into(), "Codex".into());
    cards.say(fits, "Fine.\n");
    assert_eq!(cards.get(fits).and_then(Verdict::answer), Some("Fine.\n"));
}

#[test]
fn a_thread_keeps_a_bounded_number_of_cards_and_the_oldest_that_has_ended_goes_first() {
    let mut cards = Verdicts::default();
    let reading = cards.begin(key(), "pi".into(), "pi".into());
    let mut ids = Vec::new();
    for _ in 0..MOST_CARDS + 5 {
        let id = cards.begin(key(), "codex".into(), "Codex".into());
        cards.say(id, "ok");
        ids.push(id);
    }
    assert_eq!(cards.all().len(), MOST_CARDS);
    assert!(cards.get(reading).is_some(), "a review that is still reading is never the one that goes");
    assert!(cards.get(ids[0]).is_none() && cards.get(ids[4]).is_none(), "the oldest that had ended went");
    assert!(cards.get(*ids.last().unwrap()).is_some());
}

#[test]
fn a_card_that_reads_is_not_kept_for_a_file_and_one_that_ended_is() {
    let mut cards = Verdicts::default();
    let reading = cards.begin(key(), "codex".into(), "Codex".into());
    let done = cards.begin(key(), "gemini".into(), "Gemini".into());
    let failed = cards.begin(key(), "pi".into(), "pi".into());
    cards.say(done, "ok");
    cards.fail(failed, "  it failed\n");
    let kept = cards.kept();
    assert_eq!(kept.iter().map(|card| card.agent.as_str()).collect::<Vec<_>>(), ["gemini", "pi"]);
    assert_eq!(kept[1].state, State::Failed("it failed".to_string()), "the reason is trimmed");
    assert!(matches!(cards.asked(key()), Asked::Reading(_)) && cards.get(reading).is_some());
    cards.dismiss(reading);
    assert!(!matches!(cards.asked(key()), Asked::Reading(_)));
}

#[test]
fn the_cards_of_a_file_are_read_once_before_the_ones_of_this_window_and_a_card_that_stands_is_not_put_twice() {
    let mut cards = Verdicts::default();
    let here = cards.begin(key(), "gemini".into(), "Gemini".into());
    cards.say(here, "from here");
    let filed = |agent: &str, words: &str| Verdict { id: 0, turn: key(), agent: agent.into(), who: agent.into(), state: State::Said(words.into()) };
    let from_file = vec![filed("codex", "from the file"), filed("gemini", "from here"), Verdict { state: State::Reading, ..filed("pi", "") }];
    assert!(cards.read_from("s1", from_file.clone()));
    let who: Vec<_> = cards.all().iter().map(|card| card.agent.as_str()).collect();
    assert_eq!(who, ["codex", "gemini"], "the file's card came first, the one that stands was not put twice, a reading one was never taken");
    assert!(cards.all().iter().all(|card| card.id != 0), "each has a number of this window");
    // Once for a session: a second reading adds nothing, and another session is read.
    assert!(!cards.read_from("s1", from_file.clone()) && cards.was_read("s1"));
    assert!(!cards.was_read("s2"));
    assert_eq!(cards.turns(), [key()]);
}
