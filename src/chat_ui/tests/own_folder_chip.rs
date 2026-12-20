//! The folder that Cursio made for one assistant alone (`assistants::store::is_home`), as the chip over the field and the chain say it: what it is (`Its own folder`), in the words that the card of the
//! assistant's decisions uses, and not the name that the folder has on the disk. That name is the one the assistant had when the folder was made and the folder is never moved when the assistant is
//! renamed (its agent keeps its conversations by the place), so a chip that said it would say a name that the assistant may not have. The folder keeps its name on the disk, so the first line of the
//! tip is still the whole path. Every other folder is said as it always was.

use crate::assistants::id::AssistantId;
use crate::assistants::store::Store;
use crate::chat_ui::branch_chip::{ChainFacts, chain};
use crate::chat_ui::newroom::folder_of;

fn here(path: &str) -> ChainFacts<'_> {
    ChainFacts { path, computer: None, this_mac: "", now: None, pull_request: None, unworked: false }
}

/// The folder of its own of the assistant that was called `name` when the folder was made, as the store of a test's own makes its place and as a Thread's path is said to the chip (a whole path).
fn made_for(name: &str) -> String {
    let file = crate::testkit::scratch::fresh("own-folder-chip").join("assistants.json");
    let id = AssistantId::parse(&format!("asst-{}", "7".repeat(32))).expect("the shape of an id");
    Store::at(file).home_of(&id, name).to_string_lossy().into_owned()
}

#[test]
fn the_chip_calls_the_folder_of_an_assistants_own_what_it_is_and_never_the_name_it_was_made_with() {
    let words = tr!("Its own folder");
    let (mira, robin) = (made_for("Mira"), made_for("Robin"));
    assert_eq!(folder_of(&mira), words, "{mira}");
    assert_eq!(folder_of(&robin), words, "whatever the assistant was called when it was made, so that one that was renamed is called what it is as one that was not");
    assert!(!folder_of(&mira).contains("Mira"), "the name on the disk is no word of the chip");
    assert_eq!(folder_of(&format!("{mira}/")), words, "a path that ends in a separator is the same folder");
    // The home folder written `~`, as the Thread's path is said to the chip.
    assert_eq!(folder_of("~/.cursio/assistant-homes/asst-0123456789abcdef0123456789abcdef/Mira"), words);
}

#[test]
fn the_chain_says_the_words_for_it_and_its_tip_still_says_the_whole_path_and_reads_no_date_out_of_it() {
    let words = tr!("Its own folder");
    let mira = made_for("Mira");
    let made = chain(&here(&mira)).expect("a folder has a chain");
    assert_eq!(made.folder, words, "the chip says what the folder is");
    assert_eq!(made.path, mira, "the tip begins with the whole path: the folder has its name on the disk");
    assert!(crate::thread_scratch::made_words_of_shown(&mira).is_none(), "no date is read out of a name that was never made of one");
}

#[test]
fn every_other_folder_is_said_as_it_was_even_one_with_the_same_leaf_or_below_the_folder_of_its_own() {
    let mira = made_for("Mira");
    assert_eq!(folder_of("~/projects/alpha"), "alpha");
    assert_eq!(folder_of("~/projects/Mira"), "Mira", "the same leaf elsewhere is a person's own folder");
    assert_eq!(folder_of(&format!("{mira}/src")), "src", "a folder inside it says its own name, as one inside a Thread's folder does");
    assert_eq!(folder_of("~/.cursio/assistant-homes/Mira"), "Mira", "no folder of an id between: it is not one that Cursio made for an assistant");
    assert_eq!(folder_of("~/.cursio/assistant-homes"), "assistant-homes");
    assert_eq!(folder_of("~"), "~");
    assert_eq!(chain(&here("~/projects/alpha")).expect("a chain").folder, "alpha");
}
