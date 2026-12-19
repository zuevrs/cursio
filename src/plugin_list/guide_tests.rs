//! The guide page of the list and the sections (`docs/plugin_lists.md`) says what the code says: the limits of the document and of the picture, the words of the states and of the tones, the
//! names of the functions, the words a manifest declares and the times that the window waits. A number that the page gives and the code changed would send an author to a limit that is not there.

use super::{document, provider, snapshot};
use crate::plugin_host::{board_sections, sidebar_list};

fn page() -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join("docs/plugin_lists.md")).expect("the guide page of the lists and sections").replace("\r\n", "\n")
}

fn says(page: &str, sentence: &str) {
    assert!(page.contains(sentence), "docs/plugin_lists.md does not say: {sentence}");
}

#[test]
fn the_limits_of_the_document_are_the_ones_the_page_gives() {
    let sentence = format!(
        "The limits: {} lines, {} levels of groups and stacks, {} letters in a group's title, {} in a Thread's, {} in a note, {} in a badge and {} in words.",
        document::MOST_NODES,
        document::MOST_DEPTH,
        document::GROUP_LETTERS,
        document::TITLE_LETTERS,
        document::NOTE_LETTERS,
        document::BADGE_LETTERS,
        document::TEXT_LETTERS
    );
    says(&page(), &sentence);
}

#[test]
fn the_picture_and_the_words_it_uses_are_the_ones_the_page_gives() {
    let page = page();
    says(&page, &format!("for being over {}", snapshot::MOST_THREADS));
    let states = [snapshot::State::Waiting, snapshot::State::Working, snapshot::State::Failed, snapshot::State::Done, snapshot::State::Idle].map(|state| format!("`{}`", state.word()));
    says(&page, &format!("`state` is one of {}, {}, {}, {} and {}.", states[0], states[1], states[2], states[3], states[4]));
    let tones: Vec<String> = document::TONES.split(", ").map(|tone| format!("`{tone}`")).collect();
    says(&page, &format!("`tone` is one of {}, {}, {}, {}, {} and {}.", tones[0], tones[1], tones[2], tones[3], tones[4], tones[5]));
}

#[test]
fn the_words_a_manifest_declares_and_the_functions_that_answer_are_the_ones_the_page_gives() {
    let page = page();
    says(&page, &format!("declares the word `{}`", sidebar_list::PERMISSION));
    says(&page, &format!("has its own word, `{}`", board_sections::PERMISSION));
    says(&page, &format!("the list `waiting-first` is answered by `{}`", sidebar_list::function_of("waiting-first")));
    says(&page, &format!("Its function is `board_<id>`: `{}`", board_sections::function_of("waiting")));
    says(&page, &format!("A plugin may register up to {} lists", sidebar_list::MOST));
    says(&page, &format!("(this page is `{}`)", sidebar_list::API));
    assert_eq!(sidebar_list::API, board_sections::API, "the page speaks of one contract number for both");
    says(&page, &format!("The table is read from `{}`", sidebar_list::SINCE));
    assert_eq!(sidebar_list::SINCE, board_sections::SINCE, "the page names one Cursio for both");
}

#[test]
fn the_times_the_window_waits_are_the_ones_the_page_gives() {
    let page = page();
    says(&page, &format!("it does not answer in {} seconds", provider::PATIENCE.as_secs()));
    assert_eq!(provider::GAP.as_millis(), 250, "the page says a quarter of a second");
    says(&page, "at least a quarter of a second apart");
}

#[test]
fn the_choice_is_written_in_the_keys_that_the_page_shows() {
    let page = page();
    says(&page, &format!("{} = \"waiting-first\"", sidebar_list::CHOICE_KEY));
    says(&page, &format!("{} = [\"waiting\"]", board_sections::CHOICE_KEY));
}

#[test]
fn the_room_for_add_ons_and_the_key_that_fills_it_are_the_ones_the_page_gives() {
    let page = page();
    says(&page, &format!("`slots` holds `{}`, `{}` or both", sidebar_list::SLOT_ICON, sidebar_list::SLOT_MENU));
    says(&page, &format!("slots = [\"{}\", \"{}\"]", sidebar_list::SLOT_ICON, sidebar_list::SLOT_MENU));
    says(&page, &format!("{} = true", sidebar_list::ADD_ON_KEY));
    says(&page, &format!("A row wears at most {} icons and a menu has at most {} added lines", sidebar_list::MOST_ICONS, sidebar_list::MOST_MENU_LINES));
}
