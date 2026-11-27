//! The permission `places` at the one door that a call of a plugin comes through (b2708): the slot of a plugin of kind `luau` is refused a place that its manifest did not declare, with `permission_denied`
//! and the words that a program is told, and is let fill one that it declared. The calls that Luau code makes through the host's own bindings (b2706) do not exist yet, so the call is made as the host is
//! handed one (`handle_local_call`, which a program's line reaches too after it is read): no program is started and no Luau code is run.

use super::pictures_tests::{answers, running_demo_with, said};
use super::*;
use crate::plugin_proto::LUAU_SINCE;
use crate::testkit::scratch::Scratch;

/// An engine with one plugin of kind `luau`, `demo`, turned on and approved, whose manifest has the lines `top` after `engines`.
pub(super) fn luau_demo(name: &str, t0: Instant, top: &str) -> (Engine, Scratch) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let (data, plugin) = (root.join("data"), root.join("plugin"));
    std::fs::create_dir_all(&plugin).expect("the plugin's folder");
    std::fs::create_dir_all(&data).expect("the engine's folder");
    let manifest = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n{top}");
    std::fs::write(plugin.join("plugin.toml"), manifest).expect("a manifest");
    std::fs::write(plugin.join("init.luau"), "return 1").expect("the entry");
    let found = discover_one("demo", &plugin);
    assert!(found.manifest.as_ref().is_ok_and(PluginManifest::is_luau), "{:?}", found.manifest);
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", found.manifest_sha256.as_deref().unwrap(), "cli", 1);
    approvals.look_at_files("demo", found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
    let mut engine = Engine::new(Budgets::default(), data, None, false);
    engine.sync(vec![found], &HashSet::from(["demo".to_string()]), &approvals, &BTreeMap::new(), t0);
    assert!(engine.slots.contains_key("demo"));
    (engine, scratch)
}

/// The call that a plugin makes to fill a place, read as the wire reads it.
pub(super) fn place_call(place: &str, data: Value) -> HostCall {
    HostCall::from_rpc("ui.place.set", &json!({ "place": place, "data": data })).expect("a call that reads")
}

/// The error of an answer line as (code, message): none for an answer that is a result.
fn error_of(line: &str) -> Option<(String, String)> {
    match RpcFrame::parse_line(line) {
        Ok(RpcFrame::Response(response)) => response.error.map(|error| (error.code, error.message)),
        _ => None,
    }
}

/// One call of the plugin `demo` to the door: what it is answered with and what the host does about it.
pub(super) fn handled(engine: &mut Engine, call: &HostCall, now: Instant) -> (Option<(String, String)>, Vec<EngineEffect>) {
    let mut effects = Vec::new();
    let answer = engine.handle_local_call("demo", 0, Some(json!(5)), call, now, &mut effects).expect("the host answers a call of a place itself");
    (answer.as_deref().and_then(error_of), effects)
}

/// Whether any window is told anything of a place.
fn told(effects: &[EngineEffect]) -> bool {
    effects.iter().any(|effect| matches!(effect, EngineEffect::PlaceSet { .. }))
}

#[test]
fn a_luau_plugin_that_did_not_declare_places_is_refused_permission_denied_in_the_words_a_program_is() {
    let t0 = Instant::now();
    let (mut code, _one) = luau_demo("luau-places-none", t0, "");
    let (refused, effects) = handled(&mut code, &place_call("pane.chip", json!({ "text": "x" })), t0);
    let (error_code, why) = refused.expect("the plugin is answered with an error");
    assert_eq!(error_code, "permission_denied", "{why}");
    assert!(why.contains("did not declare `places`") && why.contains("capabilities = [\"places\"]"), "the words say what to write: {why}");
    assert!(!told(&effects), "no window is told anything: {effects:?}");
    assert!(code.slots["demo"].places.is_empty(), "nothing of it is kept");

    // The refusal is the table's, whatever the plugin is made of: the same words that a program that did not declare `places` is told.
    let (mut program, _two) = running_demo_with("luau-places-program", t0, "");
    let wire = said(&mut program, "ui.place.set", json!({ "place": "pane.chip", "data": { "text": "x" } }), t0);
    let line = answers(&wire).into_iter().next().expect("the program is answered");
    assert_eq!(error_of(&line), Some((error_code, why)), "one refusal, in one set of words");

    // Taking a chip away is a set too, and the answer is the same whatever place is named: the code learns nothing of the places from it.
    for (place, data) in [("pane.chip", Value::Null), ("thread.background", json!({ "text": "x" })), ("nowhere", json!({ "text": "x" })), ("", Value::Null)] {
        let (answer, effects) = handled(&mut code, &place_call(place, data), t0 + Duration::from_secs(1));
        assert_eq!(answer.map(|(error_code, _)| error_code).as_deref(), Some("permission_denied"), "{place:?}");
        assert!(!told(&effects));
    }
}

#[test]
fn declaring_other_words_does_not_let_luau_code_fill_a_place_and_declaring_places_does() {
    let t0 = Instant::now();
    let (mut other, _one) = luau_demo("luau-places-other", t0, "capabilities = [\"panes.read\", \"ui.panel\"]\n");
    let (refused, effects) = handled(&mut other, &place_call("pane.chip", json!({ "text": "x" })), t0);
    assert_eq!(refused.map(|(code, _)| code).as_deref(), Some("permission_denied"), "a declared word that Cursio only shows is no leave");
    assert!(!told(&effects));

    let (mut declared, _two) = luau_demo("luau-places-declared", t0, "capabilities = [\"panes.read\", \"places\"]\n");
    let (given, effects) = handled(&mut declared, &place_call("pane.chip", json!({ "text": "x" })), t0);
    assert_eq!(given, None, "{effects:?}");
    assert!(told(&effects), "the chip is told to the windows: {effects:?}");
}

#[test]
fn the_refusal_of_luau_code_is_said_in_its_log_once_however_often_it_asks() {
    let t0 = Instant::now();
    let (mut code, _scratch) = luau_demo("luau-places-log", t0, "");
    let logged = |effects: &[EngineEffect]| effects.iter().filter(|effect| matches!(effect, EngineEffect::Log { line, .. } if line.contains("did not declare `places`"))).count();
    let (_, first) = handled(&mut code, &place_call("pane.chip", json!({ "text": "x" })), t0);
    assert_eq!(logged(&first), 1, "the author finds the reason in the log of the plugin: {first:?}");
    let (again, second) = handled(&mut code, &place_call("pane.chip", json!({ "text": "y" })), t0 + Duration::from_millis(10));
    assert_eq!(logged(&second), 0, "and it is not said again at each ask: {second:?}");
    assert_eq!(again.map(|(code, _)| code).as_deref(), Some("permission_denied"), "the answer is the same each time");
}
