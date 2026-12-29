//! The first permission that Cursio keeps (b2702): a plugin that did not declare `places` in `capabilities` may fill no place of the window, and is told so with `permission_denied` and the
//! words that say what to write; the table of the places (`places::TABLE`) is the one list that the host checks against, so that a place that is taken has its row, and a row is a place
//! that is taken. A stand-in plugin is the lines that a process writes to its output, fed to the engine as its reader gives them; no program is started and no real plugin is run.

use super::pictures_tests::{answers, running_demo, running_demo_with, said};
use super::places::{Fill, Place, TABLE};
use super::*;

/// The error that the plugin was answered with, as (code, message): none for an answer that is a result.
fn error_of(effects: &[EngineEffect]) -> Option<(String, String)> {
    answers(effects).iter().find_map(|line| match RpcFrame::parse_line(line) {
        Ok(RpcFrame::Response(response)) => response.error.map(|error| (error.code, error.message)),
        _ => None,
    })
}

fn set(engine: &mut Engine, place: &str, data: Value, now: Instant) -> Vec<EngineEffect> {
    said(engine, "ui.place.set", json!({ "place": place, "data": data }), now)
}

/// Whether any window is told anything of a place.
fn told(effects: &[EngineEffect]) -> bool {
    effects.iter().any(|effect| matches!(effect, EngineEffect::PlaceSet { .. }))
}

#[test]
fn a_plugin_that_did_not_declare_places_is_refused_permission_denied_and_nothing_is_told_or_kept() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo_with("guard-none", t0, "");
    let refused = set(&mut engine, "pane.chip", json!({ "text": "x" }), t0);
    let (code, why) = error_of(&refused).expect("the plugin is answered with an error");
    assert_eq!(code, "permission_denied", "{why}");
    assert!(why.contains("did not declare `places`") && why.contains("capabilities = [\"places\"]") && why.contains("`pane.chip`"), "the words say what to write: {why}");
    assert!(!told(&refused), "no window is told anything: {refused:?}");
    assert!(engine.slots["demo"].places.is_empty(), "nothing of it is kept, not even the turn of the place");

    // Taking a chip away is a set too, and the answer is the same whatever the plugin names: it learns nothing of the places from it.
    for (place, data) in [("pane.chip", Value::Null), ("thread.background", json!({ "text": "x" })), ("nowhere", json!({ "text": "x" })), ("", Value::Null)] {
        let answer = set(&mut engine, place, data, t0 + Duration::from_secs(1));
        assert_eq!(error_of(&answer).map(|(code, _)| code).as_deref(), Some("permission_denied"), "{place:?}: {answer:?}");
        assert!(!told(&answer));
    }
    assert!(engine.slots["demo"].places.is_empty());
}

#[test]
fn declaring_other_words_does_not_let_a_plugin_fill_a_place_and_declaring_places_does() {
    let t0 = Instant::now();
    let (mut other, _one) = running_demo_with("guard-other", t0, "capabilities = [\"panes.read\", \"ui.panel\"]\n");
    let refused = set(&mut other, "pane.chip", json!({ "text": "x" }), t0);
    assert_eq!(error_of(&refused).map(|(code, _)| code).as_deref(), Some("permission_denied"), "a declared word that Cursio only shows is no leave: {refused:?}");

    let (mut declared, _two) = running_demo_with("guard-declared", t0, "capabilities = [\"panes.read\", \"places\"]\n");
    let given = set(&mut declared, "pane.chip", json!({ "text": "x" }), t0);
    assert_eq!(error_of(&given), None, "{given:?}");
    assert!(told(&given), "the chip is told to the windows: {given:?}");
}

#[test]
fn the_refusal_is_said_in_the_log_of_the_plugin_once_however_often_it_asks() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo_with("guard-log", t0, "");
    let logged = |effects: &[EngineEffect]| effects.iter().filter(|effect| matches!(effect, EngineEffect::Log { line, .. } if line.contains("did not declare `places`"))).count();
    let first = set(&mut engine, "pane.chip", json!({ "text": "x" }), t0);
    assert_eq!(logged(&first), 1, "the author finds the reason in the log of the plugin: {first:?}");
    let again = set(&mut engine, "pane.chip", json!({ "text": "y" }), t0 + Duration::from_millis(10));
    assert_eq!(logged(&again), 0, "and it is not said again at each ask: {again:?}");
    assert_eq!(error_of(&again).map(|(code, _)| code).as_deref(), Some("permission_denied"), "the answer is the same each time");
}

#[test]
fn a_place_that_a_manifest_fills_is_not_set_with_a_call_and_the_answer_says_where_it_is_filled() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("guard-manifest-place", t0);
    let refused = set(&mut engine, "thread.background", json!({ "text": "x" }), t0);
    let (code, why) = error_of(&refused).expect("an error");
    assert_eq!(code, "bad_params", "{why}");
    assert!(why.contains("`thread.background`") && why.contains("[[backgrounds]]") && why.contains("pane.chip"), "it says where the place is filled and what a call may set: {why}");
    assert!(engine.slots["demo"].places.is_empty());
}

// ---- the table is the one list ------------------------------------------------------------------------

// Mended to the new fact (b2607): the table has two rows more, the line under the field and the item of a pane's menu, added at the end.
#[test]
fn the_table_has_the_background_the_chip_the_line_and_the_menu_item_in_that_order_each_asking_a_word_that_cursio_keeps() {
    let ids: Vec<&str> = TABLE.iter().map(|place| place.id).collect();
    assert_eq!(ids, ["thread.background", "pane.chip", "composer.line", "pane.menu"], "a place that comes later is added at the end");
    for place in &TABLE {
        assert!(!place.what.is_empty() && !place.shape.is_empty() && !place.rule.is_empty(), "{}: a place says what it is, its shape and its rule", place.id);
        let limits = (place.limits)();
        assert!(!limits.is_empty(), "{}: a place has limits", place.id);
        assert!(limits.iter().all(|limit| !limit.what.is_empty()), "{}: a limit says what it holds", place.id);
        assert!(needs::is_enforced(place.permission), "{}: the permission that a place asks is a word that Cursio keeps, or the check would be a word again", place.id);
        assert_eq!(place.id, place.id.to_lowercase(), "an id is in lower case");
        assert_eq!(TABLE.iter().filter(|other| other.id == place.id).count(), 1, "{} stands twice", place.id);
    }
    assert_eq!(Place::by_id("pane.chip").map(|place| place.fill), Some(Fill::Call));
    assert_eq!(Place::by_id("thread.background").map(|place| place.fill), Some(Fill::Manifest("[[backgrounds]]")));
    assert!(Place::by_id("nowhere").is_none());
}

#[test]
fn every_limit_of_every_place_says_how_much_with_the_number_in_it_and_the_page_reads_its_rows_from_them() {
    for place in &TABLE {
        for limit in (place.limits)() {
            let said = limit.amount.said();
            assert!(said.chars().any(|c| c.is_ascii_digit()), "{}: `{}` says no number: {said:?}", place.id, limit.what);
        }
    }
    // Each kind of amount, in the words of a row of the page's table (`luau_host/guide_tests.rs`): the unit is said where the row does not carry it.
    use super::places::Amount;
    for (amount, said) in [
        (Amount::Count(64), "64"),
        (Amount::PerSecond(10), "10 a second"),
        (Amount::Letters(120), "120 letters"),
        (Amount::Bytes(256), "256 bytes"),
        (Amount::MiB(2), "2 MiB"),
        (Amount::Mpx(4), "4 megapixels"),
        (Amount::Steps(8.0), "0 to 8"),
        (Amount::Points(40.5), "40.5 points"),
    ] {
        assert_eq!(amount.said(), said);
    }
}

#[test]
fn the_places_that_a_call_takes_are_exactly_the_rows_that_say_they_are_filled_by_a_call() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("guard-rows", t0);
    // Mended to the new fact (b2607): each place takes its own keys, and `{ text, command }` is what every place that a call fills takes.
    for (turn, place) in TABLE.iter().enumerate() {
        let answer = set(&mut engine, place.id, json!({ "text": "x", "command": "go" }), t0 + Duration::from_secs(turn as u64 + 1));
        let taken = error_of(&answer).is_none();
        assert_eq!(taken, place.fill == Fill::Call, "{}: taken by a call exactly when its row says so: {answer:?}", place.id);
    }
    let unknown = set(&mut engine, "elsewhere.chip", json!({ "text": "x" }), t0 + Duration::from_secs(9));
    assert_eq!(error_of(&unknown).map(|(code, _)| code).as_deref(), Some("bad_params"), "a place with no row is no place: {unknown:?}");
}

#[test]
fn every_id_of_a_place_that_the_protocol_names_has_its_row_and_no_row_stands_for_an_id_it_does_not_name() {
    // The ids are the constants `PLACE_...` of the protocol: a place that is added there and not to the table is the one thing this table cannot see by itself.
    let source = crate::testkit::sources::rust_files().get("core/src/plugin_proto.rs").expect("the protocol's source");
    let named: Vec<String> = source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("pub const PLACE_"))
        .filter(|rest| rest.contains(": &str = \""))
        .filter_map(|rest| rest.split('"').nth(1).map(str::to_string))
        .collect();
    let mut ids: Vec<String> = TABLE.iter().map(|place| place.id.to_string()).collect();
    ids.sort();
    let mut named_sorted = named.clone();
    named_sorted.sort();
    assert_eq!(named_sorted, ids, "the places that `plugin_proto` names and the rows of `places::TABLE` are the same list");
    assert_eq!(named.len(), 4, "the background, the chip, the line under the field and the item of a pane's menu");
}

// ---- what the card and the terminal say ---------------------------------------------------------------

fn parsed(extra: &str) -> PluginManifest {
    parse_manifest(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n{extra}"), "demo").expect("a manifest")
}

#[test]
fn the_turn_on_says_the_places_from_the_table_and_declares_only_the_words_that_are_not_kept() {
    let both = parsed("capabilities = [\"panes.read\", \"places\", \"ui.panel\"]\n");
    assert_eq!(needs::declares_line(&both).as_deref(), Some("Declares: panes.read, ui.panel"), "the word that Cursio keeps is not said as one that it does not");
    // The words of the line are the table's own, one for each row in its order (b2607: the literal sentence that stood here is deleted, a pin of a word of the window that two more rows changed).
    let said = TABLE.iter().map(|place| place.what).collect::<Vec<_>>().join(", ");
    assert_eq!(needs::places_line(&both), Some(format!("Places: {said}")), "the places are the rows of the table, in its order");
    let only = parsed("capabilities = [\"places\"]\n");
    assert_eq!(needs::declares_line(&only), None, "a plugin that declares only the places has nothing that is not kept");
    assert!(needs::places_line(&only).is_some());
    let none = parsed("");
    assert_eq!((needs::declares_line(&none), needs::places_line(&none)), (None, None), "a plugin that declares nothing is told as it always was");
    assert_eq!(needs::places_line(&parsed("capabilities = [\"panes.read\"]\n")), None, "other words give no place");
    assert_eq!(needs::ENFORCED, "declared, enforced");
    assert!(needs::declares_places(&["panes.read".to_string(), "places".to_string()]) && !needs::declares_places(&["panes.read".to_string()]));
}
