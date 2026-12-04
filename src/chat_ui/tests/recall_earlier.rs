//! What the arrow up of a new Thread brings back besides what the Thread sent itself: the words that were typed in the project's earlier sessions (`Recall::seed_older`). They stand at the
//! old end of the list, each once, and what this Thread said is always the newer. The window test of `window_tests/recall_earlier.rs` says that they are read and put there.

use super::*;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| text.to_string()).collect()
}

fn kept(recall: &Recall) -> Vec<&str> {
    recall.said.iter().map(|said| said.text.as_str()).collect()
}

/// What the arrow up brings, press after press, from an empty field.
fn walked(recall: &mut Recall, presses: usize) -> Vec<String> {
    let mut field = String::new();
    let mut brought = Vec::new();
    for _ in 0..presses {
        let Some(next) = recall.older(&field, field.len()) else { break };
        brought.push(next.clone());
        field = next;
    }
    brought
}

#[test]
fn the_arrow_up_of_a_thread_that_said_nothing_walks_the_earlier_words_newest_first() {
    let mut recall = Recall::default();
    recall.seed_older(&words(&["one", "two", "three"]));
    assert_eq!(kept(&recall), ["one", "two", "three"], "oldest first, as the list is");
    assert_eq!(walked(&mut recall, 4), ["three", "two", "one", "one"], "the newest comes first and at the oldest it stays");
    assert!(recall.files().is_empty(), "words typed before are words alone");
}

#[test]
fn what_the_thread_said_stays_the_newer_and_is_not_said_again_by_the_earlier_words() {
    let mut recall = Recall::default();
    recall.push("fix the build", &[]);
    recall.push("write the docs", &[]);
    recall.seed_older(&words(&["old one", "fix the build", "old two"]));
    assert_eq!(kept(&recall), ["old one", "old two", "fix the build", "write the docs"], "the words of this Thread are not put again below themselves");
    assert_eq!(walked(&mut recall, 4), ["write the docs", "fix the build", "old two", "old one"]);
}

#[test]
fn where_the_arrows_stand_is_the_same_message_after_the_earlier_words_came_as_before() {
    let mut recall = Recall::default();
    recall.push("first", &[]);
    recall.push("second", &[]);
    assert_eq!(recall.older("", 0).as_deref(), Some("second"));
    assert_eq!(recall.older("second", 6).as_deref(), Some("first"));
    // The words came while the field held "first": the arrow down goes to "second", the arrow up to the earlier words.
    recall.seed_older(&words(&["before"]));
    assert_eq!(recall.shown("first"), Some(1), "the field still holds the message that it held");
    assert_eq!(recall.older("first", 5).as_deref(), Some("before"));
    assert_eq!(recall.newer("before", 6).as_deref(), Some("first"));
    assert_eq!(recall.newer("first", 5).as_deref(), Some("second"));
}

#[test]
fn the_list_keeps_to_its_size_the_earlier_words_give_way_first_and_none_is_empty_or_twice() {
    let mut recall = Recall::default();
    for number in 0..MOST_RECALLED - 2 {
        recall.push(&format!("said {number}"), &[]);
    }
    let older: Vec<String> = (0..10).map(|number| format!("old {number}")).chain(["  ".to_string(), "old 3".to_string(), String::new()]).collect();
    recall.seed_older(&older);
    assert_eq!(recall.said.len(), MOST_RECALLED, "the list is as long as it may be");
    assert_eq!(kept(&recall)[..2], ["old 8", "old 9"], "of the earlier words the newest two have the room that is left");
    assert_eq!(kept(&recall)[2], "said 0", "and none of what the Thread said is pushed out");
    recall.seed_older(&older);
    assert_eq!(recall.said.len(), MOST_RECALLED, "the same words again are not put again, and there is no more room");
    let mut empty = Recall::default();
    empty.seed_older(&[]);
    empty.seed_older(&words(&["", "   "]));
    assert!(empty.said.is_empty() && empty.older("", 0).is_none(), "nothing to bring is nothing: the arrow up is the editor's");
}

#[test]
fn a_thread_that_has_only_the_earlier_words_has_said_nothing_itself_and_the_first_message_it_sends_is_the_newest() {
    let mut recall = Recall::default();
    assert!(!recall.said_here());
    recall.seed_older(&words(&["a", "b"]));
    assert!(!recall.said_here(), "what came from before does not make it a Thread that said something");
    recall.push("c", &[]);
    assert!(recall.said_here());
    assert_eq!(walked(&mut recall, 3), ["c", "b", "a"]);
    // The old end of the list is what leaves first when it is full, and the count follows it.
    let mut full = Recall::default();
    full.seed_older(&words(&["x"]));
    for number in 0..MOST_RECALLED {
        full.push(&format!("m{number}"), &[]);
    }
    assert!(full.said_here() && !kept(&full).contains(&"x"), "the earlier word left first");
}
