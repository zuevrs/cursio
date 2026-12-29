//! The chip next to the title of a pane's head, as the host does it (b2701): `ui.place.set { place, data }` from a plugin PROCESS, at most ten a second with the newest winning, a picture
//! that goes through the picture kind (b2696), what is wrong with a chip said in plain words, and a chip that goes when its plugin does. A stand-in plugin is the lines that a process writes
//! to its output, fed to the engine as its reader gives them (as the panel tests of the engine do); no program is started and no real plugin is run.

use super::pictures_tests::{answers, running_demo, said};
use super::*;
use crate::plugin_proto::picture;

/// The chips that the effects tell the windows of, as (place, chip): none for a chip that was taken away.
fn placed(effects: &[EngineEffect]) -> Vec<(&str, Option<&PlaceChip>)> {
    effects.iter().filter_map(|effect| match effect { EngineEffect::PlaceSet { place, chip, .. } => Some((place.as_str(), chip.as_ref())), _ => None }).collect()
}

fn set(engine: &mut Engine, data: Value, now: Instant) -> Vec<EngineEffect> {
    said(engine, "ui.place.set", json!({ "place": "pane.chip", "data": data }), now)
}

fn text_of_only(effects: &[EngineEffect]) -> String {
    let told = placed(effects);
    assert_eq!(told.len(), 1, "one chip is told: {effects:?}");
    told[0].1.expect("a chip, not its going").text.clone()
}

#[test]
fn a_chip_is_told_at_once_and_what_comes_within_a_tenth_of_a_second_waits_and_the_newest_wins() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-turns", t0);
    let first = set(&mut engine, json!({ "text": "one", "icon": "check", "tone": "good", "command": "go", "tip": "The first" }), t0);
    let told = placed(&first);
    assert_eq!(told.len(), 1, "the first chip of a place is told at once: {first:?}");
    let chip = told[0].1.expect("a chip");
    assert_eq!((told[0].0, chip.text.as_str(), chip.icon.as_str(), chip.command.as_deref(), chip.tip.as_str()), ("pane.chip", "one", "check", Some("go"), "The first"));
    assert_eq!(chip.tone, Some(Tone::Good));
    assert!(answers(&first).iter().any(|line| line.contains("\"result\"") && line.contains("true")), "the plugin is answered ok: {first:?}");
    let (a, b) = (set(&mut engine, json!({ "text": "two" }), t0 + Duration::from_millis(10)), set(&mut engine, json!({ "text": "three" }), t0 + Duration::from_millis(20)));
    assert!(placed(&a).is_empty() && placed(&b).is_empty(), "within a tenth of a second the windows are not told again");
    assert!(answers(&b).iter().any(|line| line.contains("\"result\"")), "a chip that waits for its turn is answered ok as well");
    assert!(placed(&engine.tick(t0 + Duration::from_millis(50))).is_empty());
    let due = engine.tick(t0 + Duration::from_millis(110));
    assert_eq!(text_of_only(&due), "three", "one chip for the turn, and the newest");
    assert!(placed(&engine.tick(t0 + Duration::from_millis(400))).is_empty(), "nothing is told again when nothing was said");
}

#[test]
fn a_flood_of_chips_is_ten_a_second_and_the_last_word_is_what_stays() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-flood", t0);
    let mut told = Vec::new();
    for step in 0..100u64 {
        let now = t0 + Duration::from_millis(step * 10);
        told.extend(placed(&set(&mut engine, json!({ "text": format!("n{step}") }), now)).into_iter().map(|(_, chip)| chip.cloned()));
        told.extend(placed(&engine.tick(now)).into_iter().map(|(_, chip)| chip.cloned()));
    }
    // A hundred sets in a second: the first at once, then one in each tenth of a second.
    assert!(told.len() <= 11, "{} chips were told in a second", told.len());
    assert!(told.len() >= 9, "and the newest one is not held back for ever: {}", told.len());
    let settled = engine.tick(t0 + Duration::from_millis(1200));
    told.extend(placed(&settled).into_iter().map(|(_, chip)| chip.cloned()));
    assert_eq!(told.last().and_then(|chip| chip.as_ref()).map(|chip| chip.text.as_str()), Some("n99"), "the last word wins");
}

#[test]
fn a_place_that_is_not_one_of_the_places_is_refused_and_names_the_places() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-unknown", t0);
    let refused = said(&mut engine, "ui.place.set", json!({ "place": "nowhere", "data": { "text": "x" } }), t0);
    assert!(placed(&refused).is_empty());
    assert!(answers(&refused).iter().any(|line| line.contains("\"error\"") && line.contains("nowhere") && line.contains("pane.chip")), "{refused:?}");
    assert!(engine.slots["demo"].places.is_empty(), "a place that is no place is not kept");
    let no_place = said(&mut engine, "ui.place.set", json!({ "data": { "text": "x" } }), t0);
    assert!(answers(&no_place).iter().any(|line| line.contains("\"error\"")), "a set with no place is refused: {no_place:?}");
}

#[test]
fn a_chip_with_nothing_to_show_or_a_word_of_the_wrong_kind_is_refused_in_plain_words() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-bad", t0);
    let mut why = |data: Value, at: u64| answers(&set(&mut engine, data, t0 + Duration::from_secs(at))).join("\n");
    assert!(why(json!({}), 0).contains("a chip has `text`, an `icon` or a `picture`"));
    assert!(why(json!({ "text": "x", "tone": "purple" }), 1).contains("tone"));
    assert!(why(json!({ "text": "x", "picture": "a.png" }), 2).contains("picture"));
    assert!(why(json!({ "text": 5 }), 3).contains("text"));
    assert!(why(json!(5), 4).contains("`data`"));
    assert!(why(json!([1]), 5).contains("`data`"));
    assert!(engine.slots["demo"].places.get("pane.chip").is_none_or(|flow| !flow.shown), "nothing of it was told to a window");
}

#[test]
fn a_chip_is_taken_away_by_null_data_and_a_plugin_that_stops_takes_its_chip_with_it() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-away", t0);
    assert!(placed(&said(&mut engine, "ui.place.set", json!({ "place": "pane.chip", "data": null }), t0)).is_empty(), "what was never put there is not taken away");
    set(&mut engine, json!({ "text": "here" }), t0 + Duration::from_secs(1));
    let away = said(&mut engine, "ui.place.set", json!({ "place": "pane.chip" }), t0 + Duration::from_secs(2));
    assert_eq!(placed(&away), [("pane.chip", None)], "no `data` is null: the chip goes");
    assert!(placed(&said(&mut engine, "ui.place.set", json!({ "place": "pane.chip", "data": null }), t0 + Duration::from_secs(3))).is_empty(), "and goes once");
    // A plugin that fails, is turned off or is gone shows no chip.
    let gone = |effects: &[EngineEffect]| placed(effects) == [("pane.chip", None)];
    set(&mut engine, json!({ "text": "again" }), t0 + Duration::from_secs(4));
    assert!(gone(&engine.fail_plugin("demo", 1, "boom", true, t0 + Duration::from_secs(5))), "a plugin that failed shows nothing");
    let (mut engine, _scratch2) = running_demo("place-gone", t0);
    set(&mut engine, json!({ "text": "here" }), t0);
    let taken = engine.sync(Vec::new(), &HashSet::from(["demo".to_string()]), &ApprovalStore::default(), &BTreeMap::new(), t0 + Duration::from_secs(1));
    assert!(gone(&taken), "a plugin that was taken away shows nothing: {taken:?}");
}

#[test]
fn a_chip_with_a_picture_from_the_folder_is_told_with_the_kept_file_and_a_bad_picture_leaves_the_last_chip_with_a_toast_at_most_every_five_seconds() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-picture", t0);
    let first = set(&mut engine, json!({ "text": "logo", "picture": { "src": "img/logo.png" } }), t0);
    let told = placed(&first);
    let picture = told[0].1.and_then(|chip| chip.picture.as_ref()).expect("the chip has a picture");
    assert!(picture::is_kept(&picture.file) && (picture.width, picture.height) == (5, 3), "{picture:?}");
    assert_eq!(std::fs::read(&picture.file).unwrap(), super::pictures_tests::png(5, 3));
    // An address is no picture: the plugin is told why, the last chip stands, and the toast comes once in five seconds.
    let bad = set(&mut engine, json!({ "text": "logo", "picture": { "src": "https://example.com/a.png" } }), t0 + Duration::from_secs(1));
    assert!(placed(&bad).is_empty(), "a chip with such a picture is not told");
    assert!(answers(&bad).iter().any(|line| line.contains("\"error\"") && line.contains("address")), "{bad:?}");
    assert!(bad.iter().any(|effect| matches!(effect, EngineEffect::BroadcastToast { level, sub: Some(sub), .. } if level == "bad" && sub.contains("address"))), "{bad:?}");
    assert!(engine.slots["demo"].places["pane.chip"].shown, "the last good chip is left");
    let again = set(&mut engine, json!({ "text": "logo", "picture": { "src": "https://example.com/b.png" } }), t0 + Duration::from_secs(2));
    assert!(!again.iter().any(|effect| matches!(effect, EngineEffect::BroadcastToast { .. })), "a second toast within five seconds is not shown");
    // Two pictures at once are not a chip's: the picture is one object.
    let two = set(&mut engine, json!({ "text": "x", "picture": { "src": "img/logo.png", "data": "AAAA" } }), t0 + Duration::from_secs(7));
    assert!(answers(&two).iter().any(|line| line.contains("one of the two")), "{two:?}");
}

#[test]
fn the_words_of_a_chip_are_cut_and_plain_before_a_window_is_told_them() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("place-words", t0);
    let long = "w".repeat(1000);
    let told = set(&mut engine, json!({ "text": format!("first line {long}\nsecond line"), "tip": long }), t0);
    let chip = placed(&told)[0].1.expect("a chip").clone();
    assert!(chip.text.chars().count() <= MAX_PLACE_WORDS, "{}", chip.text.chars().count());
    assert!(!chip.text.contains('\n') && !chip.text.contains("second"), "{:?}", chip.text);
    assert!(chip.tip.chars().count() <= MAX_PLACE_TIP);
}
