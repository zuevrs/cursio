//! The key that adds what is picked to the prompt, in the change and in the file that are looked at (`fix180_thread_quality` t5, b509). ⌘L is Quote's key in a
//! Thread (`quote-selection`, bound for the context that the Thread has while a bar is up); in the change that is looked at and in the file that is, it is the key
//! of the button `Add to prompt` that is there already. It is one row of the table with one context that both of them have, and it is shown on the Keyboard page
//! and not changed there, as Quote's is: a second key for the same act would be a second way to say it, and the chord is the same chord that Quote has in its own place.

use super::bindings::bindings;
use super::table::{Group, ROWS, row_of};
use crate::config::KeysConfig;

#[test]
fn command_l_is_the_key_of_add_to_prompt_in_the_change_and_the_file_that_are_looked_at() {
    let row = row_of("add-to-prompt").expect("the key of the button is a row of the table");
    assert_eq!(row.words, "Add to prompt", "the one name of the act (`card::ADD_TO_PROMPT`)");
    assert!(row.group == Group::App, "it is listed with Quote's key, under the app's own");
    assert!(!row.rebindable, "the key of a bar is shown and not changed, as Quote's is");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Peek", &["cmd-l"][..])], "one chord, in the one context that the change and the file have while they hold the keyboard");
}

#[gpui_kit::test]
fn the_chord_is_bound_for_that_context_and_for_quote_in_the_thread_and_for_nothing_else(cx: &mut gpui_kit::TestAppContext) {
    let mut places: Vec<(String, String)> = cx
        .update(|cx| bindings(&KeysConfig::default(), cx))
        .iter()
        .filter(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>() == ["cmd-l"])
        .map(|binding| (binding.action().name().to_string(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default()))
        .collect();
    places.sort();
    assert_eq!(
        places,
        [("cursio::AddToPrompt".to_string(), "Peek".to_string()), ("cursio::QuoteSelection".to_string(), "SelectionBar".to_string())],
        "the same chord twice, in two contexts that cannot both have the keyboard"
    );
    assert_eq!(ROWS.iter().filter(|row| row.default_chords().contains(&"cmd-l")).count(), 2, "two rows have the chord, each by its own words");
}
