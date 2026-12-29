//! The line under the field of a Thread and the item in the menu of a pane's head, as the host does them (b2607): `ui.place.set { place, data }` from a plugin PROCESS for `composer.line` and
//! `pane.menu`, each taking the keys that its row of `places::TABLE` says and refusing the rest in plain words; the permission `places` asked first and answered the same whatever is sent;
//! the same hold of ten a second for each place on its own turn; the places that go when their plugin does. A stand-in plugin is the lines that a process writes to its output, fed to the engine
//! as its reader gives them; no program is started and no real plugin is run.

use super::luau_places_tests::{handled, luau_demo, place_call};
use super::pictures_tests::{answers, running_demo, running_demo_with, said};
use super::places::{Key, Needs, Place, TABLE};
use super::*;

/// The data that the effects tell the windows of, as (place, data): none for what was taken away.
fn placed(effects: &[EngineEffect]) -> Vec<(&str, Option<&PlaceChip>)> {
    effects.iter().filter_map(|effect| match effect { EngineEffect::PlaceSet { place, chip, .. } => Some((place.as_str(), chip.as_ref())), _ => None }).collect()
}

fn set(engine: &mut Engine, place: &str, data: Value, now: Instant) -> Vec<EngineEffect> {
    said(engine, "ui.place.set", json!({ "place": place, "data": data }), now)
}

/// The error that the plugin was answered with, as (code, message): none for an answer that is a result.
fn error_of(effects: &[EngineEffect]) -> Option<(String, String)> {
    answers(effects).iter().find_map(|line| match RpcFrame::parse_line(line) {
        Ok(RpcFrame::Response(response)) => response.error.map(|error| (error.code, error.message)),
        _ => None,
    })
}

/// The words of a refusal, which are the plugin author's to read; the code of a refusal of a shape is `bad_params`.
fn refusal(effects: &[EngineEffect]) -> String {
    let (code, why) = error_of(effects).expect("the plugin is answered with an error");
    assert_eq!(code, "bad_params", "{why}");
    why
}

fn chip_of(effects: &[EngineEffect]) -> PlaceChip {
    let told = placed(effects);
    assert_eq!(told.len(), 1, "one set is told: {effects:?}");
    told[0].1.expect("data, not its going").clone()
}

#[test]
fn a_line_is_told_at_once_with_its_words_icon_tone_tip_and_command() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("line-told", t0);
    let first = set(&mut engine, "composer.line", json!({ "text": "3 open", "icon": "check", "tone": "good", "command": "go", "tip": "Open the board" }), t0);
    assert_eq!(error_of(&first), None, "{first:?}");
    let told = placed(&first);
    assert_eq!(told[0].0, "composer.line");
    let chip = chip_of(&first);
    assert_eq!((chip.text.as_str(), chip.icon.as_str(), chip.command.as_deref(), chip.tip.as_str()), ("3 open", "check", Some("go"), "Open the board"));
    assert_eq!(chip.tone, Some(Tone::Good));
    assert!(chip.picture.is_none(), "a line has no picture");
    // Words alone are a line, and null takes it away, once.
    let words = set(&mut engine, "composer.line", json!({ "text": "quiet" }), t0 + Duration::from_secs(1));
    assert_eq!(chip_of(&words).text, "quiet");
    let away = set(&mut engine, "composer.line", Value::Null, t0 + Duration::from_secs(2));
    assert_eq!(placed(&away), [("composer.line", None)]);
    assert!(placed(&set(&mut engine, "composer.line", Value::Null, t0 + Duration::from_secs(3))).is_empty(), "and it goes once");
}

#[test]
fn a_line_takes_no_picture_and_needs_words_and_the_plugin_reads_why() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("line-refused", t0);
    set(&mut engine, "composer.line", json!({ "text": "here" }), t0);
    let mut why = |data: Value, at: u64| refusal(&set(&mut engine, "composer.line", data, t0 + Duration::from_secs(at)));
    let picture = why(json!({ "text": "x", "picture": { "src": "img/logo.png" } }), 1);
    assert!(picture.contains("`composer.line` takes") && picture.contains("no `picture`"), "it names the place and the key: {picture}");
    let icon_only = why(json!({ "icon": "check" }), 2);
    assert!(icon_only.contains("a line has `text`") && icon_only.contains("to take it away send `data` as null"), "{icon_only}");
    assert!(why(json!({}), 3).contains("a line has `text`"), "data that says nothing is no line");
    assert!(why(json!({ "tone": "good", "command": "go" }), 4).contains("a line has `text`"));
    assert!(why(json!({ "text": 5 }), 5).contains("`text` is text"), "the kinds of the keys are still read by the protocol");
    assert!(engine.slots["demo"].places["composer.line"].shown, "what was refused leaves the last good line, and a refusal is no word that took it away");
}

#[test]
fn an_item_of_the_menu_has_words_and_a_command_and_takes_nothing_else() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("item-shape", t0);
    let first = set(&mut engine, "pane.menu", json!({ "text": "Open the board", "command": "board" }), t0);
    assert_eq!(error_of(&first), None, "{first:?}");
    let chip = chip_of(&first);
    assert_eq!((chip.text.as_str(), chip.command.as_deref()), ("Open the board", Some("board")));
    let mut why = |data: Value, at: u64| refusal(&set(&mut engine, "pane.menu", data, t0 + Duration::from_secs(at)));
    for (at, data) in [(1, json!({ "text": "x" })), (2, json!({ "command": "board" })), (3, json!({ "text": "x", "command": "" })), (4, json!({}))] {
        let said = why(data.clone(), at);
        assert!(said.contains("an item has `text` and a `command`"), "{data}: {said}");
    }
    for (at, (key, value)) in [("tone", json!("good")), ("icon", json!("check")), ("tip", json!("a tip")), ("picture", json!({ "src": "img/logo.png" }))].into_iter().enumerate() {
        let mut data = json!({ "text": "x", "command": "board" });
        data[key] = value;
        let said = why(data, 10 + at as u64);
        assert!(said.contains("`pane.menu` takes `text` and `command`") && said.contains(&format!("no `{key}`")), "{key}: {said}");
    }
}

#[test]
fn the_chip_still_takes_all_six_keys_and_needs_one_of_words_icon_and_picture() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("chip-keys", t0);
    let all = set(&mut engine, "pane.chip", json!({ "text": "a", "icon": "check", "tone": "warn", "command": "go", "tip": "t", "picture": { "src": "img/logo.png" } }), t0);
    assert_eq!(error_of(&all), None, "{all:?}");
    assert!(chip_of(&all).picture.is_some());
    let why = refusal(&set(&mut engine, "pane.chip", json!({ "tone": "good", "command": "go", "tip": "t" }), t0 + Duration::from_secs(1)));
    assert!(why.contains("a chip has `text`, an `icon` or a `picture`") && why.contains("to take it away send `data` as null"), "{why}");
    for data in [json!({ "text": "x" }), json!({ "icon": "check" }), json!({ "picture": { "src": "img/logo.png" } })] {
        let at = t0 + Duration::from_secs(5);
        assert_eq!(error_of(&set(&mut engine, "pane.chip", data.clone(), at)), None, "{data}");
    }
}

#[test]
fn what_a_place_takes_is_decided_by_its_row_for_every_place_a_call_fills() {
    for place in Place::by_call() {
        let needed: Vec<Key> = match place.take.needs {
            Needs::All(keys) => keys.to_vec(),
            Needs::OneOf(keys) => keys[..1].to_vec(),
        };
        let spec_with = |keys: &[Key]| {
            let mut spec = PlaceSpec::default();
            for key in keys {
                match key {
                    Key::Text => spec.text = "words".into(),
                    Key::Icon => spec.icon = "check".into(),
                    Key::Tone => spec.tone = Some(Tone::Good),
                    Key::Command => spec.command = Some("go".into()),
                    Key::Tip => spec.tip = "tip".into(),
                    Key::Picture => spec.picture = Some(serde_json::Map::new()),
                }
            }
            spec
        };
        assert_eq!(place.fit(&spec_with(&needed)), Ok(()), "{}: what it needs is enough", place.id);
        assert!(place.fit(&spec_with(&[])).is_err(), "{}: nothing is no data", place.id);
        if let Needs::All(keys) = place.take.needs {
            for left_out in keys {
                let rest: Vec<Key> = keys.iter().copied().filter(|key| key != left_out).collect();
                assert!(place.fit(&spec_with(&rest)).is_err(), "{}: without `{}` it does not fit", place.id, left_out.name());
            }
        }
        for key in Key::ALL {
            let mut keys = needed.clone();
            keys.push(key);
            let outcome = place.fit(&spec_with(&keys));
            assert_eq!(outcome.is_ok(), place.take.keys.contains(&key), "{}: `{}` is taken exactly when the row lists it: {outcome:?}", place.id, key.name());
            if let Err(why) = outcome {
                assert!(why.contains(place.id) && why.contains(key.name()), "the refusal names the place and the key: {why}");
            }
        }
    }
}

#[test]
fn the_shape_of_a_place_says_the_keys_that_its_row_takes_and_which_of_them_it_needs() {
    for place in Place::by_call() {
        let words: Vec<&str> = place.shape.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '?')).filter(|word| !word.is_empty()).collect();
        for key in Key::ALL {
            let written = words.iter().find(|word| word.trim_end_matches('?') == key.name());
            assert_eq!(written.is_some(), place.take.keys.contains(&key), "{}: `{}` is in the shape exactly when the row takes it", place.id, key.name());
            if let Some(word) = written {
                let required = matches!(place.take.needs, Needs::All(keys) if keys.contains(&key));
                assert_eq!(!word.ends_with('?'), required, "{}: `{}` has no question mark exactly when the row needs it", place.id, key.name());
            }
        }
        assert!(place.take.lacks.starts_with('a'), "{}: what is lacking is said as a sentence about the thing: {}", place.id, place.take.lacks);
        for key in match place.take.needs {
            Needs::All(keys) | Needs::OneOf(keys) => keys,
        } {
            assert!(place.take.lacks.contains(&format!("`{}`", key.name())), "{}: the sentence names `{}`: {}", place.id, key.name(), place.take.lacks);
            assert!(place.take.keys.contains(key), "{}: what a place needs it takes", place.id);
        }
    }
    for place in TABLE.iter().filter(|place| place.fill != places::Fill::Call) {
        assert!(place.take.keys.is_empty(), "{}: a place that no call fills takes no key of `data`", place.id);
    }
}

#[test]
fn a_plugin_that_did_not_declare_places_is_refused_the_line_and_the_item_in_the_same_words() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo_with("line-none", t0, "");
    let mut words = Vec::new();
    for (turn, place) in Place::by_call().enumerate() {
        let at = t0 + Duration::from_secs(turn as u64);
        for data in [json!({ "text": "x", "command": "go" }), Value::Null, json!({}), json!({ "text": "x", "picture": {} })] {
            let refused = set(&mut engine, place.id, data.clone(), at);
            let (code, why) = error_of(&refused).expect("an error");
            assert_eq!(code, "permission_denied", "{} {data}: {why}", place.id);
            assert!(!refused.iter().any(|effect| matches!(effect, EngineEffect::PlaceSet { .. })), "nothing is told");
            words.push(why.replace(place.id, "PLACE"));
        }
    }
    assert!(words.windows(2).all(|pair| pair[0] == pair[1]), "the answer is one, whatever the place or the data: {words:?}");
    assert!(engine.slots["demo"].places.is_empty(), "nothing is kept, not even a turn");
}

#[test]
fn each_place_has_its_own_turn_a_tenth_of_a_second_apart_and_the_newest_of_a_place_wins() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("line-turns", t0);
    let line = |engine: &mut Engine, text: &str, ms: u64| set(engine, "composer.line", json!({ "text": text }), t0 + Duration::from_millis(ms));
    let item = |engine: &mut Engine, text: &str, ms: u64| set(engine, "pane.menu", json!({ "text": text, "command": "go" }), t0 + Duration::from_millis(ms));
    assert_eq!(chip_of(&line(&mut engine, "one", 0)).text, "one", "the first of a place is told at once");
    assert!(placed(&line(&mut engine, "two", 20)).is_empty() && placed(&line(&mut engine, "three", 30)).is_empty(), "within a tenth of a second the line waits");
    assert_eq!(chip_of(&item(&mut engine, "a", 60)).text, "a", "the item's turn is not the line's: its first is told at once, 60 ms after the line's");
    assert!(placed(&item(&mut engine, "b", 70)).is_empty(), "and the item that comes within its own tenth waits");
    let due = placed_owned(&engine.tick(t0 + Duration::from_millis(105)));
    assert_eq!(due, [("composer.line".to_string(), Some("three".to_string()))], "the newest line, once, while the item still waits for its own turn");
    let rest = placed_owned(&engine.tick(t0 + Duration::from_millis(165)));
    assert_eq!(rest, [("pane.menu".to_string(), Some("b".to_string()))], "the item's turn comes a tenth of a second after its own first");
}

/// What the effects tell, as owned (place, words): none for what was taken away.
fn placed_owned(effects: &[EngineEffect]) -> Vec<(String, Option<String>)> {
    placed(effects).into_iter().map(|(place, chip)| (place.to_string(), chip.map(|chip| chip.text.clone()))).collect()
}

#[test]
fn the_line_and_the_item_go_when_their_plugin_goes() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("line-gone", t0);
    set(&mut engine, "composer.line", json!({ "text": "here" }), t0);
    set(&mut engine, "pane.menu", json!({ "text": "Open", "command": "go" }), t0);
    set(&mut engine, "pane.chip", json!({ "text": "chip" }), t0);
    let mut gone = placed_owned(&engine.fail_plugin("demo", 1, "boom", true, t0 + Duration::from_secs(5)));
    gone.sort();
    assert_eq!(
        gone,
        [("composer.line".to_string(), None), ("pane.chip".to_string(), None), ("pane.menu".to_string(), None)],
        "a plugin that failed shows nothing in any place"
    );
}

#[test]
fn luau_code_fills_the_line_and_the_item_through_the_same_door_and_is_refused_as_a_program_is() {
    let t0 = Instant::now();
    let (mut declared, _one) = luau_demo("luau-line-declared", t0, "capabilities = [\"places\"]\n");
    let (line, effects) = handled(&mut declared, &place_call("composer.line", json!({ "text": "from code", "tone": "warn" })), t0);
    assert_eq!(line, None, "{effects:?}");
    assert_eq!(chip_of(&effects).text, "from code");
    let (item, effects) = handled(&mut declared, &place_call("pane.menu", json!({ "text": "Open", "command": "go" })), t0);
    assert_eq!(item, None, "{effects:?}");
    assert_eq!(placed(&effects)[0].0, "pane.menu");
    let (bad, effects) = handled(&mut declared, &place_call("composer.line", json!({ "text": "x", "picture": { "src": "a.png" } })), t0 + Duration::from_secs(1));
    let (code, why) = bad.expect("the code is told why");
    assert_eq!(code, "bad_params", "{why}");
    assert!(why.contains("`composer.line` takes") && !effects.iter().any(|effect| matches!(effect, EngineEffect::PlaceSet { .. })), "{why}");

    let (mut none, _two) = luau_demo("luau-line-none", t0, "");
    for place in ["composer.line", "pane.menu"] {
        let (refused, effects) = handled(&mut none, &place_call(place, json!({ "text": "x", "command": "go" })), t0);
        assert_eq!(refused.map(|(code, _)| code).as_deref(), Some("permission_denied"), "{place}");
        assert!(effects.iter().all(|effect| !matches!(effect, EngineEffect::PlaceSet { .. })));
    }
}
