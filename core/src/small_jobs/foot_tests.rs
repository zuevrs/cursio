//! What an agent last said of its levels (`small_jobs::foot`): the word is kept beside the list of its models, a list that is made again leaves it, a word with no list is no list, and an
//! agent that was heard with no levels is not one that was never heard.

use super::foot::{self, kept_on_disk as foot_on_disk, levels_in};
use super::*;
use crate::chat::{Choose, Setting};

fn choose(value: &str) -> Choose {
    Choose { value: value.into(), name: value.to_uppercase(), note: String::new(), group: String::new() }
}

fn effort(current: &str) -> Setting {
    Setting {
        id: "effort".into(),
        name: "Effort".into(),
        category: "thought_level".into(),
        current: current.into(),
        choices: ["low", "medium", "high"].into_iter().map(choose).collect(),
        note: String::new(),
    }
}

fn listing(values: &[&str]) -> Vec<(String, String)> {
    values.iter().map(|value| (value.to_string(), value.to_uppercase())).collect()
}

#[test]
fn the_levels_are_found_by_the_category_or_the_id_as_the_footer_finds_them() {
    let model = Setting { id: "model".into(), name: "Model".into(), category: "model".into(), current: "a".into(), choices: vec![choose("a")], note: String::new() };
    assert_eq!(levels_in(std::slice::from_ref(&model)), None, "a session with no levels says none");
    assert_eq!(levels_in(&[model.clone(), effort("high")]), Some(effort("high")));
    let by_id = Setting { category: String::new(), id: "thought_level".into(), ..effort("low") };
    assert_eq!(levels_in(&[model, by_id.clone()]), Some(by_id), "an agent that gives no category says it by the id");
}

#[test]
fn an_agent_that_was_never_heard_has_no_word_and_one_heard_with_no_levels_says_so() {
    let _none = keep_in(&crate::testkit::scratch::dir("small-jobs-foot-words"));
    assert_eq!(foot::levels_of("small-jobs-foot-never"), None, "nothing was said: the tab says that the levels appear when a Thread opens");
    foot::heard("small-jobs-foot-none", None);
    assert_eq!(foot::levels_of("small-jobs-foot-none"), Some(None), "it was heard and has none: the tab says that the agent offered none");
    foot::heard("small-jobs-foot-some", Some(effort("high")));
    assert_eq!(foot::levels_of("small-jobs-foot-some"), Some(Some(effort("high"))));
    foot::heard("small-jobs-foot-some", Some(effort("low")));
    assert_eq!(foot::levels_of("small-jobs-foot-some"), Some(Some(effort("low"))), "the latest word wins");
    foot::heard("small-jobs-foot-some", None);
    assert_eq!(foot::levels_of("small-jobs-foot-some"), Some(None), "an agent that no longer has them says so");
}

/// The word is kept on disk with the list of the models, and a list that is made again, by a read or a Thread, leaves the levels as they were.
#[test]
fn the_levels_are_kept_in_the_file_of_the_lists_and_a_list_made_again_leaves_them() {
    let dir = crate::testkit::scratch::dir("small-jobs-foot-disk");
    let _disk = keep_in(&dir);
    seen("small-jobs-foot-disk", listing(&["a", "b"]));
    foot::heard("small-jobs-foot-disk", Some(effort("medium")));
    let (at, levels) = foot_on_disk("small-jobs-foot-disk").expect("the levels are on disk");
    assert_eq!(levels, Some(effort("medium")));
    assert!(at + 10 >= now_secs() && at <= now_secs(), "with the time they were said: {at}");
    assert_eq!(kept_on_disk("small-jobs-foot-disk").map(|(models, _)| models), Some(listing(&["a", "b"])), "beside the models, in the same record");
    // A read that found other models, and a Thread that said them: the list changes, the levels stay.
    read("small-jobs-foot-disk", listing(&["a", "b", "c"]));
    seen("small-jobs-foot-disk", listing(&["c"]));
    assert_eq!(foot_on_disk("small-jobs-foot-disk").map(|(_, levels)| levels), Some(Some(effort("medium"))));
    assert_eq!(kept_on_disk("small-jobs-foot-disk").map(|(models, _)| models), Some(listing(&["c"])));
    // The run after: nothing in memory, and the file says it.
    *held(&DISK) = None;
    foot::forget("small-jobs-foot-disk");
    assert_eq!(foot::levels_of("small-jobs-foot-disk"), Some(Some(effort("medium"))), "read back from the file");
    // An older file, from before this was kept, has the list and no word: the agent was never heard.
    keep_for_test("small-jobs-foot-old", &listing(&["x"]), 1_700_000_000);
    assert_eq!(foot::levels_of("small-jobs-foot-old"), None);
}

#[test]
fn the_same_word_is_not_written_again_and_a_changed_one_is() {
    let dir = crate::testkit::scratch::dir("small-jobs-foot-once");
    let _disk = keep_in(&dir);
    foot::kept_for_test("small-jobs-foot-once", Some(effort("low")), 1_700_000_000);
    foot::forget("small-jobs-foot-once");
    foot::heard("small-jobs-foot-once", Some(effort("low")));
    assert_eq!(foot_on_disk("small-jobs-foot-once").map(|(at, _)| at), Some(1_700_000_000), "what the file has already is not written again, so it keeps its time");
    foot::heard("small-jobs-foot-once", Some(effort("high")));
    assert!(foot_on_disk("small-jobs-foot-once").is_some_and(|(at, levels)| at > 1_700_000_000 + 1_000 && levels == Some(effort("high"))));
}

/// A word of an agent whose models were never told is no list: it says nothing that the tab's list or the clock of a read would take for one.
#[test]
fn a_word_with_no_list_is_no_list() {
    let dir = crate::testkit::scratch::dir("small-jobs-foot-nolist");
    let _disk = keep_in(&dir);
    foot::heard("small-jobs-foot-nolist", Some(effort("high")));
    assert!(listed("small-jobs-foot-nolist").is_empty());
    assert_eq!(age_of("small-jobs-foot-nolist", SystemTime::now()), None, "so no read takes it for a list that is fresh");
    assert_eq!(kept_ago("small-jobs-foot-nolist", SystemTime::now()), None);
    assert_eq!(foot::levels_of("small-jobs-foot-nolist"), Some(Some(effort("high"))));
}
