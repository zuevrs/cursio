//! The folder of a Thread that has no project, as the chip over the field and the tip of the chip say it (`thread_scratch::display_name`): two words where the name of the folder is shown, and when the folder
//! was made in the tip. The folder keeps its name on the disk, so the first line of the tip is still the whole path. A folder that is no folder of a Thread is said as it always was.

use crate::chat_ui::branch_chip::{ChainFacts, chain};
use crate::chat_ui::newroom::folder_of;
use crate::thread_scratch;

fn here(path: &str) -> ChainFacts<'_> {
    ChainFacts { path, computer: None, this_mac: "", now: None, pull_request: None, unworked: false }
}

/// A folder of a Thread under the scratch root of this process, as the Thread's path is said to the chip (a whole path).
fn made_path(name: &str) -> (std::path::PathBuf, String) {
    let dir = thread_scratch::root().join(name);
    let said = dir.to_string_lossy().into_owned();
    (dir, said)
}

#[test]
fn the_name_of_a_folder_of_a_thread_is_its_two_words_and_every_other_folder_is_its_last_word() {
    let (dir, said) = made_path("2026-11-26-1922-38f27d");
    let words = thread_scratch::display_name(&dir).expect("a folder of a Thread has two words");
    assert_eq!(folder_of(&said), words, "the start page, the row under the field and the chain all say a folder by this one function");
    assert_eq!(folder_of(&format!("{said}/")), words, "a path that ends in a separator is the same folder");
    // What is not a folder of a Thread keeps the last word of its path, whatever that looks like.
    assert_eq!(folder_of("~/projects/alpha"), "alpha");
    assert_eq!(folder_of("~/projects/2026-11-26-1922-38f27d"), "2026-11-26-1922-38f27d", "the same name outside the root is a person's own folder");
    assert_eq!(folder_of(&format!("{said}/src")), "src", "a folder inside the Thread's own says its own name");
    let (_, own) = made_path("my-notes");
    assert_eq!(folder_of(&own), "my-notes", "so does a folder that a person made under the same root");
}

#[test]
fn the_chain_says_two_words_for_the_folder_of_a_thread_and_its_tip_says_the_path_and_when_it_was_made() {
    let (dir, said) = made_path("2026-11-26-1922-38f27d");
    let words = thread_scratch::display_name(&dir).expect("two words");
    let made = chain(&here(&said)).expect("a folder has a chain");
    assert_eq!(made.folder, words, "the chip says the two words, and no date or id");
    assert!(!made.words().contains("2026") && !made.words().contains("38f27d"), "{}", made.words());
    assert_eq!(made.path, said, "the tip still begins with the whole path: the folder has its name on the disk");
    assert!(made.more.starts_with("On this Mac"), "the computer comes first: {}", made.more);
    // The date is the one in the folder's own name, and it carries the year only when it is not this year's.
    assert!(made.more.contains("26 November") && made.more.contains("19:22"), "the tip says when the folder was made: {}", made.more);
}

#[test]
fn the_tip_names_a_mac_that_nobody_named_in_a_sentence_and_one_that_has_a_name_by_its_name() {
    let tip = |this_mac: &str| chain(&ChainFacts { this_mac, ..here("~/projects/alpha") }).expect("a chain").more;
    assert_eq!((tip("").as_str(), tip(crate::this_computer::in_a_list()).as_str()), ("On this Mac", "On this Mac"), "the word of a list is no name to put after On");
    assert_eq!(tip("Studio"), "On Studio");
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    assert_eq!(tip(crate::this_computer::in_a_list()), "На этом Mac");
    assert_eq!(tip("Studio"), "На Studio");
}

#[test]
fn the_chain_of_any_other_folder_is_as_it_was_and_its_tip_says_no_date() {
    for path in ["~/projects/alpha", "/Users/me/work/app", "~"] {
        let plain = chain(&here(path)).expect("a chain");
        assert_eq!(plain.folder, folder_of(path), "{path}");
        assert_eq!(plain.more, "On this Mac", "{path}: no date in the tip of a folder that nobody made for a Thread");
    }
    let (_, own) = made_path("my-notes");
    assert_eq!(chain(&here(&own)).expect("a chain").folder, "my-notes");
}
