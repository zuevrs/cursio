//! What crosses between a VM and the program: the documents that come out of Luau values, what is refused and where, and the way back.

use mlua::{Lua, LuaOptions, StdLib, Value};
use serde_json::{Value as Json, json};

use super::convert::{DataCaps, Refused, from_json, to_json};
use crate::testkit::hostile;

fn vm() -> Lua {
    Lua::new_with(StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::COROUTINE, LuaOptions::new()).expect("a VM")
}

fn why(refused: Refused) -> String {
    match refused {
        Refused::Data(why) => why,
        Refused::Engine(error) => format!("engine: {error}"),
    }
}

/// What the chunk returns, as the document that crosses, or the text of the refusal.
fn crossing_with(source: &str, caps: &DataCaps) -> Result<Json, String> {
    let lua = vm();
    let value: Value = lua.load(source).eval().expect("the chunk runs");
    to_json(&value, caps).map_err(why)
}

fn crossing(source: &str) -> Result<Json, String> {
    crossing_with(source, &DataCaps::default())
}

fn refusal(source: &str) -> String {
    crossing(source).expect_err("the value is refused")
}

#[test]
fn nested_tables_come_out_as_one_document_with_its_keys_in_order() {
    let document = crossing(r#"return { rows = { { id = 1, hot = true }, { id = 2, hot = false } }, name = "a", ratio = 0.5 }"#).expect("crosses");
    assert_eq!(document, json!({ "name": "a", "ratio": 0.5, "rows": [{ "hot": true, "id": 1 }, { "hot": false, "id": 2 }] }));
    let keys: Vec<&String> = document.as_object().expect("an object").keys().collect();
    assert_eq!(keys, ["name", "ratio", "rows"], "byte order, so that one table always makes one document");
}

#[test]
fn a_number_that_a_double_holds_exactly_is_an_integer() {
    assert_eq!(crossing("return { 3, 4.0, 2^53, -7, 0.1, 1.5e300 }").expect("crosses"), json!([3, 4, 9007199254740992i64, -7, 0.1, 1.5e300]));
    assert_eq!(crossing("return 2^60").expect("crosses"), json!(1152921504606846976.0));
}

#[test]
fn a_key_in_the_place_of_a_refusal_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(40, "tail", |what, line, kept| {
        let why = refusal(&format!("return {{ [\"{line}\"] = print }}"));
        assert!(why.starts_with(&format!("value.{kept}: a function cannot be sent")), "{what}: {why}");
    });
}

#[test]
fn nothing_is_nothing_and_an_empty_table_is_an_empty_list() {
    assert_eq!(crossing("return nil").expect("crosses"), Json::Null);
    assert_eq!(crossing("return {}").expect("crosses"), json!([]));
    assert_eq!(crossing("return { {}, { a = {} } }").expect("crosses"), json!([[], { "a": [] }]));
}

#[test]
fn what_is_not_data_is_refused_with_the_place_it_was_found_at() {
    assert!(refusal("return { rows = { { id = 1 }, { id = print } } }").starts_with("value.rows[2].id: a function cannot be sent"));
    assert!(refusal("return { 1, 2, nil, 4 }").starts_with("value: a list with a hole: item 3 is missing"));
    assert!(refusal("return { 1, 2, x = 3 }").contains("both list items and named entries"));
    assert!(refusal("return { [true] = 1 }").contains("a key that is a boolean"));
    assert!(refusal("return { [{}] = 1 }").contains("a key that is a table"));
    assert!(refusal("return { a = { b = coroutine.create(print) } }").starts_with("value.a.b: a thread cannot be sent"));
    assert!(refusal("return 0 / 0").contains("not finite"));
    assert!(refusal("return { 1 / 0 }").starts_with("value[1]: a number that is not finite"));
    assert!(refusal("return -1 / 0").contains("not finite"));
    assert!(refusal(r#"return { name = "\255\254" }"#).starts_with("value.name: text that is not UTF-8"));
}

#[test]
fn a_table_that_holds_itself_is_stopped_by_the_depth() {
    let why = refusal("local t = {} t.me = t return t");
    assert!(why.contains("nested deeper than 32"), "{why}");
    assert!(why.starts_with("value.me.me.me"), "{why}");
}

#[test]
fn the_caps_hold_for_depth_values_and_bytes() {
    let few = DataCaps { values: 10, ..DataCaps::default() };
    assert!(crossing_with("local t = {} for i = 1, 20 do t[i] = i end return t", &few).expect_err("too many").contains("more than 10 values"));
    assert!(crossing_with("return { 1, 2, 3 }", &few).is_ok());
    let thin = DataCaps { depth: 2, ..DataCaps::default() };
    assert!(crossing_with("return { { { 1 } } }", &thin).expect_err("too deep").contains("nested deeper than 2"));
    assert!(crossing_with("return { { 1 } }", &thin).is_ok());
    let short = DataCaps { bytes: 10, ..DataCaps::default() };
    assert!(crossing_with(r#"return { name = "twenty bytes of text!" }"#, &short).expect_err("too long").contains("more than 10 bytes of text"));
    assert!(crossing_with(r#"return { name = "ten bytes" }"#, &short).is_err(), "the key counts too: 4 + 9 bytes");
    assert!(crossing_with(r#"return { n = "ten" }"#, &short).is_ok());
}

#[test]
fn a_table_is_read_raw_and_no_code_of_the_plugin_runs() {
    let lua = vm();
    let value: Value = lua
        .load("return setmetatable({ real = 1 }, { __index = function() error('read') end, __pairs = function() error('walked') end, __len = function() error('measured') end })")
        .eval()
        .expect("the chunk runs");
    assert_eq!(to_json(&value, &DataCaps::default()).map_err(why), Ok(json!({ "real": 1 })));
}

#[test]
fn a_document_goes_into_a_vm_and_comes_back_the_same() {
    let lua = vm();
    let document = json!({ "title": "héllo \u{1F600}", "rows": [1, 2.5, true, "x", [], { "deep": [{ "a": "b" }] }], "n": 9007199254740992i64, "1": "text key" });
    let value = from_json(&lua, &document, &DataCaps::default()).map_err(why).expect("goes in");
    assert_eq!(to_json(&value, &DataCaps::default()).map_err(why), Ok(document));
}

#[test]
fn null_is_nil_alone_cursio_null_in_a_list_and_no_entry_in_an_object() {
    let lua = vm();
    assert!(matches!(from_json(&lua, &Json::Null, &DataCaps::default()).map_err(why), Ok(Value::Nil)));
    let value = from_json(&lua, &json!({ "a": null, "b": 1, "c": [1, null, 3] }), &DataCaps::default()).map_err(why).expect("goes in");
    lua.globals().set("v", value.clone()).expect("a global");
    assert!(lua.load("return v.a == nil and v.b == 1 and #v.c == 3").eval::<bool>().expect("runs"));
    assert_eq!(to_json(&value, &DataCaps::default()).map_err(why), Ok(json!({ "b": 1, "c": [1, null, 3] })));
}

#[test]
fn a_number_that_is_text_in_a_key_stays_text() {
    let lua = vm();
    let value = from_json(&lua, &json!({ "1": "a" }), &DataCaps::default()).map_err(why).expect("goes in");
    lua.globals().set("v", value).expect("a global");
    assert!(lua.load(r#"return v["1"] == "a" and v[1] == nil"#).eval::<bool>().expect("runs"));
}

#[test]
fn what_goes_into_the_vm_is_held_to_the_caps_too() {
    let lua = vm();
    let few = DataCaps { values: 5, ..DataCaps::default() };
    let refused = from_json(&lua, &json!([1, 2, 3, 4, 5, 6]), &few).map_err(why).expect_err("too many");
    assert!(refused.contains("more than 5 values"), "{refused}");
    let mut deep = json!(1);
    for _ in 0..40 {
        deep = json!([deep]);
    }
    let refused = from_json(&lua, &deep, &DataCaps::default()).map_err(why).expect_err("too deep");
    assert!(refused.contains("nested deeper than 32"), "{refused}");
}
