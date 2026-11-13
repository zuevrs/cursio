//! The editor that a door to the editor started last (`State::last_editor`, `editor.rs`): the layout file keeps its word and never the config,
//! none writes no key, a layout from before has none, and a save keeps what another window of this Mac wrote unless this one opened an editor.

use super::*;
use serde_json::json;

#[test]
fn the_last_editor_is_kept_in_the_layout_file_by_its_word_and_none_writes_no_key() {
    let state = State { last_editor: Some("zed".into()), ..State::default() };
    let text = serde_json::to_string(&state).unwrap();
    assert!(text.contains(r#""last_editor":"zed""#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().last_editor.as_deref(), Some("zed"));
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("last_editor"), "none: no key");
    // A layout from before the key has none.
    assert_eq!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().last_editor, None);
}

#[test]
fn a_save_keeps_the_editor_that_another_window_wrote_unless_this_one_opened_an_editor() {
    let word = |word: &str| json!({ "last_editor": word });
    // This window opened none (known = ours): what the file has stands.
    let merged = merged_layout(&word("cursor"), &word("cursor"), &word("zed")).unwrap();
    assert_eq!(merged["last_editor"], json!("zed"));
    // This one opened one: its word is written.
    let merged = merged_layout(&word("cursor"), &word("vscode"), &word("cursor")).unwrap();
    assert_eq!(merged["last_editor"], json!("vscode"));
}

#[test]
fn the_key_editor_keeps_auto_as_a_word_and_the_sample_says_what_auto_is() {
    assert_eq!(Config::parse("").unwrap().editor, None);
    assert_eq!(Config::parse("editor = \"auto\"\n").unwrap().editor.as_deref(), Some("auto"), "the file's word is kept as it is read");
    assert!(TEMPLATE.lines().any(|line| line == "# editor = \"zed\""), "the sample line is still the one that names an editor");
    assert!(TEMPLATE.lines().any(|line| line.contains("Left out, or \"auto\"")), "and the sample says that auto is the key left out");
}
