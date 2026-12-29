//! The card of `Ask on the side` as the person put it is kept in the layout (`build279_side_card_moves_and_resizes`, his A818): one record `side_card`
//! with how far the card was carried and the width and height that were taken by its edges. None writes no key (a layout from before it is the same
//! file), a record that cannot be read costs the card its place and nothing else, and a save and a load give the same record back.

use super::*;
use restore_state_tests::HISTORY;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-side-card-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `text` as the layout file of a folder of its own, loaded the way the window loads it.
fn load(name: &str, text: &str) -> State {
    let path = folder(name).join("state.json");
    std::fs::write(&path, text).unwrap();
    State::load_from(&path)
}

#[test]
fn a_layout_from_before_the_card_reads_with_the_card_where_it_comes() {
    let old = include_str!("fixtures/state_85c60ca7.json");
    assert!(!old.contains("side_card"), "the fixture is a layout of before the card");
    assert_eq!(load("old-85c60ca7", old).side_card, None);
    for (commit, text) in HISTORY {
        assert!(!text.contains("\"side_card\""), "{commit} is a layout of before the card");
        let state = load(&format!("old-{commit}"), text);
        assert_eq!(state.side_card, None, "{commit}");
    }
}

#[test]
fn the_record_is_written_as_its_numbers_and_a_layout_with_none_writes_no_key() {
    let made = State { side_card: Some(SideCardState { dx: -120.0, dy: 36.0, width: Some(520.0), height: Some(420.0) }), ..State::default() };
    let text = serde_json::to_string(&made).unwrap();
    assert!(text.contains(r#""side_card":{"dx":-120.0,"dy":36.0,"width":520.0,"height":420.0}"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().side_card, made.side_card);
    // A card that was only carried has no width and no height to say: it keeps its own, so neither key is written.
    let carried = State { side_card: Some(SideCardState { dx: -40.0, dy: 8.0, ..SideCardState::default() }), ..State::default() };
    let text = serde_json::to_string(&carried).unwrap();
    assert!(text.contains(r#""side_card":{"dx":-40.0,"dy":8.0}"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().side_card, carried.side_card);
    // None is not written: a layout of a person who never took the card is the same file as before.
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("side_card"));
    assert_eq!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().side_card, None);
}

#[test]
fn a_number_the_record_does_not_say_is_read_as_the_card_untouched_in_that_way() {
    let state = load("one-number", r#"{"server_id":7,"active":0,"tabs":[],"side_card":{"width":500.0}}"#);
    assert_eq!(state.side_card, Some(SideCardState { dx: 0.0, dy: 0.0, width: Some(500.0), height: None }));
    let state = load("empty", r#"{"server_id":7,"active":0,"tabs":[],"side_card":{}}"#);
    assert_eq!(state.side_card, Some(SideCardState::default()), "an empty record is read; the window takes it as the place the card comes at");
}

#[test]
fn a_record_survives_a_save_and_a_load() {
    let path = folder("round-trip").join("state.json");
    let card = SideCardState { dx: -64.5, dy: 12.25, width: Some(388.0), height: None };
    State { side_card: Some(card), ..State::default() }.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).side_card, Some(card));
    // Put back to where the card comes at, it is no key at all.
    State { side_card: None, ..State::load_from(&path) }.save_to(&path).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains("side_card"));
    assert_eq!(State::load_from(&path).side_card, None);
}

#[test]
fn a_record_that_cannot_be_read_costs_the_card_and_nothing_else() {
    // A newer build, or a hand, wrote words where numbers are: the key is left out and the rest of the layout stays.
    for (name, bad) in [
        ("a word", r#""big""#),
        ("a number", "7"),
        ("words for numbers", r#"{"dx":"left","dy":"down"}"#),
        ("a null width that is not a number", r#"{"dx":-3.0,"dy":2.0,"width":"wide"}"#),
    ] {
        let text = format!(r#"{{"server_id":7,"active":0,"tabs":[],"font_size":15.0,"side_card":{bad}}}"#);
        let state = load(&format!("bad-{}", name.replace(' ', "-")), &text);
        assert_eq!(state.side_card, None, "{name}");
        assert_eq!(state.font_size, Some(15.0), "{name}: the rest of the layout is kept");
    }
}
