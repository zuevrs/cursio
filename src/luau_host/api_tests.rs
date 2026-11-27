//! The calls of `cursio` that a plugin of Luau code makes, against a door that writes down what it is given: each is the call that a program makes with the same words,
//! read as a program's is, and whatever the door says comes back as the plugin's own error with the code and the words it was given.

use std::time::Duration;

use serde_json::{Value as Json, json};

use super::api;
use super::document::finish;
use super::rig::{Recorder, start_on};
use crate::plugin_host::Budgets;
use crate::plugin_proto::HostCall;
use crate::tsp::MAX_DEPTH;
use crate::tsp::panel::{self, PANEL_NODES, PANEL_TEXT};
use super::Limits;

/// The call that a program would make with these words.
fn programs(method: &str, params: Json) -> HostCall {
    HostCall::from_rpc(method, &params).expect("a call that a program may make")
}

/// What `try(function)` of the scripts below answers: whether the call went through and the text of its error.
const TRY: &str = "local function try(f) local ok, err = pcall(f) return { ok = ok, err = tostring(err) } end";

#[test]
fn cursio_place_makes_the_call_that_a_program_makes_with_the_same_words() {
    let door = Recorder::new();
    let vm = start_on(
        "place",
        r#"function chip() return cursio.place{ place = "pane.chip", data = { text = "3 open", tone = "good", command = "open-board", tip = "Open the board" } } end"#,
        &door,
    );
    assert_eq!(vm.call("chip", Json::Null), Ok(json!({ "ok": true })), "what the door answers is what the call gives back");
    let same = programs("ui.place.set", json!({ "place": "pane.chip", "data": { "text": "3 open", "tone": "good", "command": "open-board", "tip": "Open the board" } }));
    assert_eq!(door.heard(), [same]);
}

#[test]
fn cursio_place_with_no_data_takes_the_chip_away() {
    let door = Recorder::new();
    let vm = start_on(
        "away",
        r#"function none() cursio.place{ place = "pane.chip" } cursio.place{ place = "pane.chip", data = cursio.null } end"#,
        &door,
    );
    vm.call("none", Json::Null).expect("answers");
    let away = programs("ui.place.set", json!({ "place": "pane.chip" }));
    assert!(matches!(away, HostCall::UiPlaceSet { data: None, .. }));
    assert_eq!(door.heard(), [away.clone(), away]);
}

#[test]
fn a_call_that_is_not_well_formed_is_refused_before_the_door_in_the_words_a_program_is_told() {
    let door = Recorder::new();
    let script = format!(
        "{TRY}
        function run()
            return {{
                try(function() cursio.place{{}} end),
                try(function() cursio.place{{ place = 5 }} end),
                try(function() cursio.place{{ place = 'pane.chip', data = 'text' }} end),
                try(function() cursio.place{{ place = 'pane.chip', data = {{ text = 5 }} }} end),
            }}
        end"
    );
    let vm = start_on("malformed", &script, &door);
    let answers = vm.call("run", Json::Null).expect("answers");
    // Mended to the new fact (b2607): data with the right kinds of value and the wrong keys (`{ tone = 'good' }` for a chip) is the door's to refuse, since what a place takes is its own row's
    // (`places::Place::fit`), so the fourth case is a key of the wrong kind, which is read before the door as it was.
    let wrong = [json!({}), json!({ "place": 5 }), json!({ "place": "pane.chip", "data": "text" }), json!({ "place": "pane.chip", "data": { "text": 5 } })];
    for (at, params) in wrong.iter().enumerate() {
        let (code, words) = HostCall::from_rpc("ui.place.set", params).expect_err("a program is refused too");
        let told = answers[at]["err"].as_str().expect("the error's text");
        assert_eq!(answers[at]["ok"], json!(false), "{params}");
        assert!(told.contains(&format!("place: {code}: {words}")), "{params}: {told}");
    }
    assert!(door.heard().is_empty(), "nothing that was not well formed reached the door");
}

#[test]
fn the_doors_refusal_is_the_error_of_the_call_with_its_own_code_and_words() {
    let door = Recorder::new();
    door.refuse_with("permission_denied", "this plugin did not declare `places`");
    let script = format!("{TRY} function chip() return try(function() cursio.place{{ place = 'pane.chip', data = {{ text = 'x' }} }} end) end");
    let vm = start_on("refused", &script, &door);
    let answer = vm.call("chip", Json::Null).expect("answers");
    assert_eq!(answer["ok"], json!(false));
    assert!(answer["err"].as_str().expect("text").contains("place: permission_denied: this plugin did not declare `places`"), "{answer}");
    assert_eq!(door.heard().len(), 1, "the door was asked, and said no");
}

#[test]
fn cursio_panel_gives_the_door_a_finished_document_that_the_host_takes() {
    let door = Recorder::new();
    let vm = start_on(
        "panel",
        r#"function show() return cursio.panel{ panel = "board", title = "Board", doc = ui.col{ ui.text("Build"), ui.button{ id = "go", label = "Run" } } } end"#,
        &door,
    );
    assert_eq!(vm.call("show", Json::Null), Ok(json!({ "ok": true })));
    let heard = door.heard();
    let [HostCall::UiPanelSet { id, title, content }] = heard.as_slice() else { panic!("{heard:?}") };
    assert_eq!((id.as_str(), title.as_deref()), ("board", Some("Board")));
    assert_eq!(content["c"][0]["id"], "main.1");
    assert_eq!(content["c"][1]["id"], "go");
    assert!(panel::news(content).is_ok(), "the host takes the document as it was given");
}

#[test]
fn cursio_panel_with_no_doc_takes_the_panels_document_away() {
    let door = Recorder::new();
    let vm = start_on("close", r#"function close() cursio.panel{ panel = "board" } end"#, &door);
    vm.call("close", Json::Null).expect("answers");
    assert_eq!(door.heard(), [programs("ui.panel.close", json!({ "panel": "board" }))]);
}

#[test]
fn a_node_used_in_two_places_is_two_nodes_with_two_ids() {
    let door = Recorder::new();
    let vm = start_on("twice", r#"function show() local rule = ui.rule() cursio.panel{ panel = "p", doc = ui.col{ rule, ui.text("a"), rule } } end"#, &door);
    vm.call("show", Json::Null).expect("answers");
    let heard = door.heard();
    let [HostCall::UiPanelSet { content, .. }] = heard.as_slice() else { panic!("{heard:?}") };
    assert_eq!((content["c"][0]["id"].as_str(), content["c"][2]["id"].as_str()), (Some("main.1"), Some("main.3")));
}

#[test]
fn a_document_that_is_not_one_is_the_plugins_error_at_the_call_and_the_door_hears_nothing() {
    let door = Recorder::new();
    let script = format!(
        "{TRY}
        function run()
            return {{
                try(function() cursio.panel('board') end),
                try(function() cursio.panel{{}} end),
                try(function() cursio.panel{{ panel = 'board', doc = 'text' }} end),
                try(function() cursio.panel{{ panel = 'board', doc = {{ k = 'col', c = {{ 5 }} }} }} end),
                try(function() cursio.panel{{ panel = 'board', doc = ui.col{{ ui.button{{ id = 'go' }}, ui.button{{ id = 'go' }} }} }} end),
                try(function() cursio.panel{{ doc = ui.col() }} end),
            }}
        end"
    );
    let vm = start_on("notdoc", &script, &door);
    let answers = vm.call("run", Json::Null).expect("answers");
    let expected = [
        "panel: bad_params: cursio.panel takes a table",
        "panel: bad_params: cursio.panel takes a table",
        "panel: bad_params: a document is a node made with ui.*",
        "panel: bad_params: child 1 is not a node",
        "panel: bad_params: two nodes have the id `go`: child 1 and child 2",
        "panel: bad_params: ",
    ];
    for (at, expected) in expected.iter().enumerate() {
        assert_eq!(answers[at]["ok"], json!(false), "{at}");
        assert!(answers[at]["err"].as_str().expect("text").contains(expected), "{at}: {}", answers[at]);
    }
    assert!(door.heard().is_empty());
}

#[test]
fn a_document_over_the_budget_is_the_plugins_error_at_the_call_and_the_door_hears_nothing() {
    let door = Recorder::new();
    let script = format!(
        "{TRY}
        local function rows(n) local out = {{}} for i = 1, n do out[i] = ui.text('x') end return ui.col(out) end
        function show(n) return try(function() cursio.panel{{ panel = 'board', doc = rows(n) }} end) end"
    );
    let vm = start_on("budget", &script, &door);
    // The surface, the root and the rows are the budget (`PANEL_NODES`), as the host's own test of a document says.
    let most = PANEL_NODES - 2;
    let fits = vm.call("show", json!(most)).expect("answers");
    assert_eq!(fits["ok"], json!(true), "{fits}");
    assert_eq!(door.heard().len(), 1);
    let over = vm.call("show", json!(most + 1)).expect("answers");
    assert_eq!(over["ok"], json!(false));
    let told = over["err"].as_str().expect("text");
    assert!(told.contains("panel: cap_reached: ") && told.contains(&PANEL_NODES.to_string()), "{told}");
    assert_eq!(door.heard().len(), 1, "nothing of the refused document reached the door");
}

#[test]
fn a_tree_as_deep_as_the_protocol_reads_crosses_and_one_level_deeper_is_refused() {
    let door = Recorder::new();
    let script = format!(
        "{TRY}
        local function nest(levels) local node = ui.text('leaf') for _ = 2, levels do node = ui.col{{ node }} end return node end
        function show(levels) return try(function() cursio.panel{{ panel = 'board', doc = nest(levels) }} end) end"
    );
    let vm = start_on("depth", &script, &door);
    let at = vm.call("show", json!(MAX_DEPTH)).expect("answers");
    assert_eq!(at["ok"], json!(true), "{at}");
    let past = vm.call("show", json!(MAX_DEPTH + 1)).expect("answers");
    assert_eq!(past["ok"], json!(false));
    assert!(past["err"].as_str().expect("text").contains(&format!("panel: bad_params: deeper than {MAX_DEPTH} levels")), "{past}");
}

#[test]
fn a_document_at_the_text_budget_crosses_and_one_byte_more_is_refused() {
    let door = Recorder::new();
    let script = format!("{TRY} function show(bytes) return try(function() cursio.panel{{ panel = 'board', doc = ui.md{{ text = string.rep('x', bytes) }} }} end) end");
    let vm = start_on("text", &script, &door);
    let at = vm.call("show", json!(PANEL_TEXT)).expect("answers");
    assert_eq!(at["ok"], json!(true), "{at}");
    let past = vm.call("show", json!(PANEL_TEXT + 1)).expect("answers");
    assert_eq!(past["ok"], json!(false));
    let told = past["err"].as_str().expect("text");
    assert!(told.contains("panel: cap_reached: ") && told.contains("KiB"), "{told}");
    assert_eq!(door.heard().len(), 1);
}

#[test]
fn a_function_of_the_plugin_may_answer_with_a_whole_document() {
    let door = Recorder::new();
    let vm = start_on("answer", r#"function render(n) local out = {} for i = 1, n do out[i] = ui.item{ id = "r" .. i, label = "row" } end return ui.list(out) end"#, &door);
    let document = vm.call("render", json!(PANEL_NODES - 2)).expect("a document of the budget's size crosses");
    let done = finish(document).expect("and the host takes it");
    assert_eq!(done["c"][0]["id"], "r1");
    assert!(panel::news(&done).is_ok());
}

#[test]
fn the_table_cursio_has_the_calls_of_the_api_and_each_call_goes_to_the_door() {
    let door = Recorder::new();
    let vm = start_on(
        "names",
        r#"function names() local out = {} for key in pairs(cursio) do out[#out + 1] = key end table.sort(out) return out end
           function all()
               cursio.place{ place = "pane.chip", data = { text = "x" } }
               cursio.panel{ panel = "p", doc = ui.col() }
               cursio.panel{ panel = "p" }
           end"#,
        &door,
    );
    assert_eq!(vm.call("names", Json::Null), Ok(json!(["null", "panel", "place"])));
    vm.call("all", Json::Null).expect("answers");
    assert_eq!(door.heard().len(), 3, "each call reached the door, and nothing else did");
}

#[test]
fn a_vm_is_held_to_the_budgets_of_a_program_and_has_room_for_a_document() {
    let budgets = Budgets::default();
    let limits = api::limits(&budgets);
    assert_eq!(limits.call, budgets.call_timeout);
    assert_eq!(limits.memory as u64, budgets.max_rss_bytes);
    // The host's own defaults for a VM say the same, so the two sets cannot drift apart unseen.
    assert_eq!((limits.call, limits.memory), (Limits::default().call, Limits::default().memory));
    let longer = Budgets { call_timeout: Duration::from_secs(9), max_rss_bytes: 32 << 20, ..Budgets::default() };
    let limits = api::limits(&longer);
    assert_eq!((limits.call, limits.memory), (Duration::from_secs(9), 32 << 20));
    assert!(limits.data.values >= 10 * PANEL_NODES && limits.data.bytes > PANEL_TEXT, "{:?}", limits.data);
}
