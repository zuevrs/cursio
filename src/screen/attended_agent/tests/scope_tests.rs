//! The tree that an agent is given: what is left out of it, what it is cut to, and how an element of it is found again.

use super::super::request::{Scope, Selector};
use super::super::scoped::{self, Frame, Frames, MOST_FRAMES, NOTE};
use super::kit::{GENERATION, WINDOW, fixture_root};
use serde_json::{Value, json};

fn raw(root: Value) -> Value {
    json!({ "window": WINDOW, "generation": GENERATION, "frame": "frame-1", "root": root })
}

fn given(root: Value) -> (Frame, Value) {
    scoped::scope(&raw(root), Some(WINDOW), GENERATION, Scope::Window).expect("a tree of this window and this generation is given")
}

/// The element of a given tree that has the id.
fn element<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    fn look<'a>(at: &'a Value, id: &str) -> Option<&'a Value> {
        if at["id"] == id {
            return Some(at);
        }
        at["children"].as_array()?.iter().find_map(|child| look(child, id))
    }
    look(&tree["root"], id)
}

fn refusal(raw: &Value, window: Option<&str>, generation: &str, scope: Scope) -> &'static str {
    match scoped::scope(raw, window, generation, scope) {
        Err(refused) => refused.code,
        Ok(_) => panic!("the tree was given"),
    }
}

fn by(role: &str, name: &str) -> Selector {
    Selector { role: Some(role.into()), name: Some(name.into()), ..Selector::default() }
}

#[test]
fn the_tree_has_neither_a_place_nor_an_owner() {
    let (_, tree) = given(fixture_root());
    let text = tree.to_string();
    for word in ["bounds", "pid", "4242", "\"x\"", "\"w\":300"] {
        assert!(!text.contains(word), "{word} is in what the agent is given: {text}");
    }
    assert_eq!(tree["note"], NOTE);
    assert_eq!((tree["window"].as_str(), tree["generation"].as_str(), tree["scope"].as_str()), (Some(WINDOW), Some(GENERATION), Some("window")));
}

#[test]
fn a_secure_field_a_card_number_a_key_and_a_secure_role_are_protected_and_their_values_are_not_given() {
    let (frame, tree) = given(fixture_root());
    for id in ["f2", "f3", "f4", "f5"] {
        let one = element(&tree, id).expect("the field is in the tree");
        assert_eq!(one["protected"], true, "{id}: {one}");
        assert!(one.get("value").is_none(), "{id} gives its value: {one}");
    }
    let text = tree.to_string();
    for secret in ["hunter2", "4111", "PRIVATE KEY", "MIIB"] {
        assert!(!text.contains(secret), "{secret} is in what the agent is given");
    }
    assert_eq!(frame.protected(), ["f2", "f3", "f4", "f5"]);
    let plain = element(&tree, "f1").expect("the name field");
    assert_eq!((plain["value"].as_str(), plain["focused"].as_bool()), (Some("Ada"), Some(true)));
    assert!(plain.get("protected").is_none());
}

#[test]
fn a_label_that_says_secret_protects_what_is_typed_in_it_and_not_a_button_or_a_word_that_has_it_inside() {
    let root = json!({ "id": "r", "role": "window", "name": "W", "children": [
        { "id": "a", "role": "textfield", "name": "Password", "value": "x" },
        { "id": "b", "role": "textfield", "name": "API key", "value": "k" },
        { "id": "c", "role": "textfield", "name": "Recovery code" },
        { "id": "d", "role": "button", "name": "Forgot password" },
        { "id": "e", "role": "textfield", "name": "Spinner speed", "value": "3" },
        { "id": "f", "role": "text", "name": "Your token will last an hour" },
        { "id": "g", "role": "textfield", "name": "2FA code", "value": "" },
    ] });
    let (_, tree) = given(root);
    let protected = |id: &str| element(&tree, id).is_some_and(|one| one.get("protected").is_some());
    assert!(protected("a") && protected("b") && protected("c") && protected("g"));
    assert!(!protected("d"), "a button that is named for a password holds none");
    assert!(!protected("e"), "pin is a word of its own, and spinner is not it");
    assert!(!protected("f"), "a line of text that talks of a token is not a field that holds one");
}

#[test]
fn a_number_is_protected_as_a_card_only_when_it_is_one() {
    let field = |value: &str| json!({ "id": "n", "role": "textfield", "name": "Number", "value": value });
    let root = |value: &str| json!({ "id": "r", "role": "window", "name": "W", "children": [field(value)] });
    for fine in ["2026-12-18", "+7 495 123-45-67", "4111 1111 1111 1112", "12345"] {
        let (_, tree) = given(root(fine));
        assert!(element(&tree, "n").is_some_and(|one| one.get("protected").is_none() && one["value"] == fine), "{fine} is no card");
    }
    for card in ["4111 1111 1111 1111", "4111-1111-1111-1111", "5500000000000004", "378282246310005"] {
        let (_, tree) = given(root(card));
        assert!(element(&tree, "n").is_some_and(|one| one["protected"] == true), "{card} is a card");
    }
}

#[test]
fn a_secret_in_the_name_of_an_element_is_not_given_and_the_element_is_protected() {
    let cut_key = format!("{} -----BEGIN PRIVATE KEY----- MIIB", "x".repeat(300));
    let root = json!({ "id": "r", "role": "window", "name": "W", "children": [
        { "id": "a", "role": "text", "name": "Sign in failed: Bearer abcdef0123456789abcdef0123456789" },
        { "id": "b", "role": "link", "name": "4111 1111 1111 1111" },
        { "id": "c", "role": "text", "name": cut_key },
        { "id": "d", "role": "text", "name": "Saved" },
    ] });
    let (frame, tree) = given(root);
    let text = tree.to_string();
    for secret in ["abcdef0123", "4111", "BEGIN", "MIIB"] {
        assert!(!text.contains(secret), "{secret} is in what the agent is given: {text}");
    }
    assert_eq!(frame.protected(), ["a", "b", "c"], "a picture of the frame has to hide them");
    for id in ["a", "b", "c"] {
        let one = element(&tree, id).expect("the element is in the tree");
        assert!(one.get("name").is_none() && one["protected"] == true, "{id}: {one}");
    }
    assert!(frame.nodes.iter().filter(|node| node.protected).all(|node| node.name.is_empty()), "nothing of it is kept to select it by or to make a recipe of");
    assert_eq!(element(&tree, "d").and_then(|one| one["name"].as_str()), Some("Saved"));
}

#[test]
fn an_element_that_is_off_says_so_and_words_are_cleaned() {
    let root = json!({ "id": "r", "role": "window", "name": "W", "children": [
        { "id": "a", "role": "button", "name": "Delete", "enabled": false },
        { "id": "b", "role": "text", "name": "Line one\n\u{202e}reversed\u{200b} and   spaced" },
        { "id": "c", "role": "", "name": "" },
    ] });
    let (_, tree) = given(root);
    assert_eq!(element(&tree, "a").map(|one| one["enabled"].clone()), Some(json!(false)));
    assert_eq!(element(&tree, "b").and_then(|one| one["name"].as_str()), Some("Line one reversed and spaced"));
    let blank = element(&tree, "c").expect("an element with no role or name is still an element");
    assert_eq!(blank["role"], "element");
    assert!(blank.get("name").is_none());
}

#[test]
fn a_tree_of_another_window_another_generation_or_no_frame_is_refused() {
    let good = raw(fixture_root());
    assert_eq!(refusal(&good, Some("window-9"), GENERATION, Scope::Window), "other_window");
    assert_eq!(refusal(&good, None, GENERATION, Scope::Window), "other_window");
    assert_eq!(refusal(&good, Some(WINDOW), "gen-9", Scope::Window), "stale");
    assert_eq!(refusal(&json!({ "window": WINDOW, "generation": GENERATION, "root": fixture_root() }), Some(WINDOW), GENERATION, Scope::Window), "bad_tree");
    assert_eq!(refusal(&json!({ "window": WINDOW, "generation": GENERATION, "frame": "f bad", "root": fixture_root() }), Some(WINDOW), GENERATION, Scope::Window), "bad_tree");
    assert_eq!(refusal(&json!({ "window": WINDOW, "generation": GENERATION, "frame": "f" }), Some(WINDOW), GENERATION, Scope::Window), "bad_tree");
    assert_eq!(refusal(&json!([]), Some(WINDOW), GENERATION, Scope::Window), "bad_tree");
    let other_window = json!({ "window": "elsewhere", "generation": GENERATION, "frame": "f", "root": fixture_root() });
    assert!(scoped::scope(&other_window, None, GENERATION, Scope::Display).is_ok(), "the display is not one window");
}

#[test]
fn the_tree_is_cut_to_the_depth_and_the_size_of_the_screen_tree() {
    let mut deep = json!({ "id": "d12", "role": "group", "name": "bottom" });
    for level in (1..12).rev() {
        deep = json!({ "id": format!("d{level}"), "role": "group", "name": format!("level {level}"), "children": [deep] });
    }
    let (frame, tree) = given(deep);
    assert_eq!(tree["truncated"], true);
    assert_eq!(frame.nodes.len(), 8, "eight levels are given");
    assert!(element(&tree, "d8").is_some_and(|one| one["omitted"] == 1));
    assert!(element(&tree, "d9").is_none());

    let wide: Vec<Value> = (0..500).map(|n| json!({ "id": format!("c{n}"), "role": "button", "name": format!("b{n}") })).collect();
    let (frame, tree) = given(json!({ "id": "r", "role": "window", "name": "W", "children": wide }));
    assert_eq!(frame.nodes.len(), 400);
    assert_eq!(tree["truncated"], true);
    assert!(element(&tree, "r").is_some_and(|one| one["omitted"] == 101));
}

#[test]
fn an_id_that_comes_twice_is_given_once_and_an_element_with_no_id_is_not_given() {
    let root = json!({ "id": "r", "role": "window", "name": "W", "children": [
        { "id": "a", "role": "button", "name": "First" },
        { "id": "a", "role": "button", "name": "Second" },
        { "role": "button", "name": "No id" },
        { "id": "has space", "role": "button", "name": "Bad id" },
    ] });
    let (frame, tree) = given(root);
    let ids: Vec<&str> = frame.nodes.iter().map(|node| node.id.as_str()).collect();
    assert_eq!(ids, ["r", "a"]);
    assert!(element(&tree, "r").is_some_and(|one| one["omitted"] == 3));
    assert_eq!(element(&tree, "a").and_then(|one| one["name"].as_str()), Some("First"));
}

#[test]
fn an_element_is_found_by_id_by_role_and_name_or_by_index_and_never_guessed() {
    let (frame, _) = given(fixture_root());
    let found = |selector: &Selector| frame.find(selector).map(|node| node.id.clone()).map_err(|refused| refused.code);
    assert_eq!(found(&Selector { id: Some("b1".into()), ..Selector::default() }), Ok("b1".to_string()));
    assert_eq!(found(&Selector { id: Some("b1".into()), name: Some("Cancel".into()), ..Selector::default() }), Err("no_match"));
    assert_eq!(found(&Selector { id: Some("nope".into()), ..Selector::default() }), Err("no_match"));
    assert_eq!(found(&by("button", "Save")), Ok("b1".to_string()));
    assert_eq!(found(&by("BUTTON", "  save ")), Ok("b1".to_string()), "the case and the space around a word do not tell elements apart");
    assert_eq!(found(&by("button", "Cancel")), Err("ambiguous"));
    assert_eq!(found(&Selector { index: Some(1), ..by("button", "Cancel") }), Ok("b5".to_string()));
    assert_eq!(found(&Selector { index: Some(0), ..by("button", "Cancel") }), Ok("b3".to_string()));
    assert_eq!(found(&Selector { index: Some(2), ..by("button", "Cancel") }), Err("no_match"));
    assert_eq!(found(&by("button", "Nobody")), Err("no_match"));
    assert_eq!(found(&Selector { name: Some("Pay".into()), ..Selector::default() }), Ok("b4".to_string()), "a name alone names an element when only one has it");
    let cancel = frame.nodes.iter().find(|node| node.id == "b5").expect("the second Cancel");
    assert_eq!(frame.alike_index(cancel), Some(1));
    let save = frame.nodes.iter().find(|node| node.id == "b1").expect("Save");
    assert_eq!(frame.alike_index(save), None, "an element that has no like needs no index");
}

#[test]
fn a_frame_is_good_in_its_window_and_its_generation_only() {
    let mut frames = Frames::default();
    let (frame, _) = given(fixture_root());
    frames.remember(frame);
    assert!(frames.of("frame-1", Some(WINDOW), Some(GENERATION)).is_ok());
    let code = |result: Result<&Frame, super::super::request::Refused>| result.map(|_| ()).map_err(|refused| refused.code);
    assert_eq!(code(frames.of("frame-1", Some("window-2"), Some(GENERATION))), Err("stale"));
    assert_eq!(code(frames.of("frame-1", Some(WINDOW), Some("gen-2"))), Err("stale"));
    assert_eq!(code(frames.of("frame-1", None, Some(GENERATION))), Err("stale"));
    assert_eq!(code(frames.of("frame-2", Some(WINDOW), Some(GENERATION))), Err("look_first"));
    assert_eq!(frames.len(), 1);
    frames.forget();
    assert_eq!(code(frames.of("frame-1", Some(WINDOW), Some(GENERATION))), Err("look_first"));

    let on_display = json!({ "window": "other", "generation": GENERATION, "frame": "shown", "root": fixture_root() });
    let (display, _) = scoped::scope(&on_display, None, GENERATION, Scope::Display).expect("a display tree");
    frames.remember(display);
    assert!(frames.of("shown", Some("any-window"), Some(GENERATION)).is_ok(), "a frame of the display is not of one window");
    assert_eq!(code(frames.of("shown", Some("any-window"), Some("gen-2"))), Err("stale"));
}

#[test]
fn only_so_many_frames_are_kept_and_the_oldest_goes_first() {
    let mut frames = Frames::default();
    for n in 0..MOST_FRAMES + 2 {
        let tree = json!({ "window": WINDOW, "generation": GENERATION, "frame": format!("f{n}"), "root": fixture_root() });
        let (frame, _) = scoped::scope(&tree, Some(WINDOW), GENERATION, Scope::Window).expect("a tree");
        frames.remember(frame);
    }
    assert_eq!(frames.len(), MOST_FRAMES);
    assert!(frames.of("f0", Some(WINDOW), Some(GENERATION)).is_err() && frames.of("f1", Some(WINDOW), Some(GENERATION)).is_err());
    assert!(frames.of("f2", Some(WINDOW), Some(GENERATION)).is_ok() && frames.of(&format!("f{}", MOST_FRAMES + 1), Some(WINDOW), Some(GENERATION)).is_ok());
}
