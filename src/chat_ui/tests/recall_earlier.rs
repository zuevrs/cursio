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

/// Two chips as the window keeps them, in a folder of this test's own that is the person's alone, and the block of words that the agent was given for them, written down as sent.
#[cfg(unix)]
fn sent_chips() -> (std::path::PathBuf, Vec<String>, String) {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = crate::testkit::scratch::fresh("recall-cited");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut paths = Vec::new();
    for (name, text) in [("rc01", "Move the tables first."), ("rc02", "Step 3: drop the old views.")] {
        let path = dir.join(format!("citation-{name}.json"));
        let cited = crate::cited::Cited { whose: crate::cited::Whose::Reply, text: text.to_string(), comment: "why?".to_string() };
        std::fs::write(&path, cited.file_text(serde_json::json!({"v": 1, "session": "s1"}))).unwrap();
        paths.push(path.to_string_lossy().into_owned());
    }
    let block = crate::cited::block_of(&paths.iter().map(|path| crate::cited::read_file(path).expect("a chip")).collect::<Vec<_>>());
    crate::cited::sent::remember(&paths.iter().map(String::as_str).collect::<Vec<_>>(), &block, &dir);
    (dir, paths, block)
}

#[cfg(unix)]
#[test]
fn an_earlier_prompt_that_cited_passages_comes_back_as_its_words_and_its_chips_and_its_own_copy_is_not_listed_twice() {
    let (dir, paths, block) = sent_chips();
    // The record of the session says the words and the block of words that the agent was given; the words that were typed are the message, and the chips are its files.
    let (words, files) = crate::chat_ui::recall_earlier::brought_back(format!("look at these\n\n{block}"), &dir);
    assert_eq!((words.as_str(), &files), ("look at these", &paths));
    assert_eq!(crate::chat_ui::recall_earlier::brought_back("fix the build".into(), &dir), ("fix the build".to_string(), Vec::new()), "what was typed with no passages is as it was");
    let mut recall = Recall::default();
    recall.seed_older_with(&[("old".to_string(), Vec::new()), (words.clone(), files.clone())]);
    assert_eq!(kept(&recall), ["old", "look at these"]);
    assert_eq!(recall.older("", 0).as_deref(), Some("look at these"));
    assert_eq!(recall.files(), paths, "the arrow brings the chips with the words");
    // The Thread said it itself: its copy is the newer and the one that the record tells again is not put below it.
    let mut own = Recall::default();
    own.push("look at these", &paths);
    own.seed_older_with(&[(words, files)]);
    assert_eq!(kept(&own), ["look at these"], "it is one message");
}

#[test]
fn chips_with_no_words_are_one_message_by_their_files_and_none_at_all_is_none() {
    let mut recall = Recall::default();
    let one = vec!["citation-aa.json".to_string()];
    let two = vec!["citation-bb.json".to_string()];
    recall.seed_older_with(&[(String::new(), one.clone()), (String::new(), one.clone()), (String::new(), two.clone()), ("  ".to_string(), Vec::new())]);
    assert_eq!(recall.said.len(), 2, "the same chips are one message, others are another, and nothing is none");
    assert_eq!((recall.said[0].files.clone(), recall.said[1].files.clone()), (one, two));
}
