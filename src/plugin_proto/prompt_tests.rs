//! The question a plugin asks a person (b2918): `ui.input` and `ui.pick` are read into one `PromptSpec`, what is wrong with them is said in a sentence that names it, and what a window says back
//! is held to what was asked. Pure functions: no host, no window.

use super::*;
use crate::plugin_proto::HostCall;
use serde_json::json;

fn input(params: Value) -> Result<PromptSpec, String> {
    PromptSpec::read(false, &params)
}

fn pick(params: Value) -> Result<PromptSpec, String> {
    PromptSpec::read(true, &params)
}

fn asked(three: &[&str]) -> PromptSpec {
    pick(json!({ "title": "Which?", "items": three })).expect("a list")
}

#[test]
fn a_question_that_names_only_its_title_waits_five_minutes_and_has_no_other_fields() {
    let spec = input(json!({ "title": "Name the branch" })).unwrap();
    assert_eq!(spec.title, "Name the branch");
    assert_eq!(spec.timeout, TIMEOUT_DEFAULT);
    assert_eq!(TIMEOUT_DEFAULT, 300);
    assert!(spec.placeholder.is_empty() && spec.value.is_empty() && spec.confirm.is_empty());
    assert!(spec.pick.is_none(), "a line of text has no list");
}

#[test]
fn every_field_of_ui_input_is_read_and_a_missing_or_blank_title_is_refused_by_name() {
    let spec = input(json!({ "title": "Rename", "placeholder": "a new name", "value": "old name", "confirm": "Rename it", "timeout": 20 })).unwrap();
    assert_eq!((spec.placeholder.as_str(), spec.value.as_str(), spec.confirm.as_str(), spec.timeout), ("a new name", "old name", "Rename it", 20));
    for bad in [json!({}), json!({ "title": "" }), json!({ "title": "   " }), json!({ "title": 5 }), json!("title")] {
        let why = input(bad.clone()).unwrap_err();
        assert!(why.contains("title") || why.contains("object"), "{bad}: {why}");
    }
}

#[test]
fn a_timeout_above_an_hour_is_held_to_an_hour_and_one_that_is_not_a_number_of_seconds_is_refused() {
    assert_eq!(input(json!({ "title": "t", "timeout": 3600 })).unwrap().timeout, 3600);
    assert_eq!(input(json!({ "title": "t", "timeout": 99999 })).unwrap().timeout, TIMEOUT_MOST);
    assert_eq!(input(json!({ "title": "t", "timeout": 1.2 })).unwrap().timeout, 2, "a part of a second counts as the whole of it");
    for bad in [json!(0), json!(-4), json!(0.5), json!("soon"), json!(true)] {
        assert!(input(json!({ "title": "t", "timeout": bad.clone() })).unwrap_err().contains("timeout"), "{bad}");
    }
}

#[test]
fn the_words_of_a_question_are_one_plain_line_cut_between_whole_clusters() {
    let spec = input(json!({ "title": "Line one\nline\ttwo\u{7}", "placeholder": "x".repeat(500), "confirm": "e\u{301}".repeat(300) })).unwrap();
    assert_eq!(spec.title, "Line one line two", "a break and a tab are a space, a bell is nothing");
    assert_eq!(spec.placeholder.chars().count(), WORDS_MOST);
    assert!(spec.placeholder.ends_with('\u{2026}'));
    assert!(spec.confirm.chars().count() <= WORDS_MOST && spec.confirm.ends_with("\u{301}\u{2026}"), "the cut falls after a letter with its accent, never between them: {}", spec.confirm);
    // The text that is put in the line stays as written but for what cannot be on a line.
    let kept = input(json!({ "title": "t", "value": "a  b\nc" })).unwrap();
    assert_eq!(kept.value, "a  b c", "the doubled space is the plugin's, the break is a space");
}

#[test]
fn a_list_reads_each_row_by_its_id_with_a_title_that_is_the_id_when_none_is_given() {
    let spec = pick(json!({
        "title": "Which?",
        "items": [
            { "id": "a", "title": "Alpha", "subtitle": "first", "icon": "folder", "detail": "the one", "selected": true },
            { "id": "b" },
            "c"
        ],
        "multiple": true,
        "allow_other": true
    }))
    .unwrap();
    let list = spec.pick.expect("a list");
    assert!(list.multiple && list.allow_other);
    let rows: Vec<(&str, &str, bool)> = list.items.iter().map(|item| (item.id.as_str(), item.title.as_str(), item.selected)).collect();
    assert_eq!(rows, [("a", "Alpha", true), ("b", "b", false), ("c", "c", false)]);
    assert_eq!(list.items[0].quiet_line(), "first \u{b7} the one");
    assert_eq!(list.items[0].icon, "folder");
    assert_eq!(list.items[1].quiet_line(), "");
}

#[test]
fn a_list_is_refused_when_it_is_missing_empty_without_other_too_long_or_has_a_row_without_an_id_or_two_with_one() {
    let refused = |params: Value| pick(params).unwrap_err();
    assert!(refused(json!({ "title": "t" })).contains("items"));
    assert!(refused(json!({ "title": "t", "items": "a" })).contains("items"));
    assert!(refused(json!({ "title": "t", "items": [] })).contains("allow_other"), "an empty list with no way to type is no question");
    assert!(pick(json!({ "title": "t", "items": [], "allow_other": true })).is_ok(), "an empty list that allows typing is a line");
    assert!(refused(json!({ "title": "t", "items": [{ "title": "no id" }] })).contains("item 1"));
    assert!(refused(json!({ "title": "t", "items": [{ "id": "" }] })).contains("item 1"));
    assert!(refused(json!({ "title": "t", "items": ["a", 5] })).contains("item 2"));
    assert!(refused(json!({ "title": "t", "items": ["a", { "id": "a" }] })).contains("two items have the id `a`"));
    assert!(refused(json!({ "title": "t", "items": [{ "id": "x".repeat(ID_MOST + 1) }] })).contains("longer than"));
    let many: Vec<Value> = (0..=ITEMS_MOST).map(|n| json!(format!("i{n}"))).collect();
    assert!(refused(json!({ "title": "t", "items": many })).contains("2000"));
    let most: Vec<Value> = (0..ITEMS_MOST).map(|n| json!(format!("i{n}"))).collect();
    assert_eq!(pick(json!({ "title": "t", "items": most })).unwrap().pick.unwrap().items.len(), ITEMS_MOST, "2000 rows are the most, and are allowed");
}

#[test]
fn the_requests_ui_input_and_ui_pick_are_host_calls_and_ui_prompt_is_not_a_method() {
    let called = |method: &str, params: Value| HostCall::from_rpc(method, &params);
    match called("ui.input", json!({ "title": "Name?" })).unwrap() {
        HostCall::UiPrompt { spec } => assert!(spec.pick.is_none() && spec.title == "Name?"),
        other => panic!("{other:?}"),
    }
    match called("ui.pick", json!({ "title": "Which?", "items": ["a"] })).unwrap() {
        HostCall::UiPrompt { spec } => assert_eq!(spec.pick.unwrap().items.len(), 1),
        other => panic!("{other:?}"),
    }
    // A pick with no list is the plugin's mistake, named as a wrong parameter.
    let (code, why) = called("ui.pick", json!({ "title": "Which?" })).unwrap_err();
    assert_eq!(code, crate::plugin_proto::ERR_BAD_PARAMS);
    assert!(why.contains("items"), "{why}");
    assert_eq!(called("ui.prompt", json!({ "title": "x" })).unwrap_err().0, crate::plugin_proto::ERR_UNKNOWN_METHOD);
}

#[test]
fn the_six_reasons_are_the_words_cancelled_timeout_no_client_unsupported_busy_and_failed() {
    let words: Vec<&str> = PromptReason::ALL.iter().map(|reason| reason.word()).collect();
    assert_eq!(words, ["cancelled", "timeout", "no_client", "unsupported", "busy", "failed"]);
    assert_eq!(crate::plugin_proto::ERR_TIMEOUT, "timeout", "the reason that a prompt ran out is the word that every other timeout of the protocol is");
    for reason in PromptReason::ALL {
        assert!(!reason.sentence().is_empty());
        // The wire says it as the document does, in lower case with an underscore.
        assert_eq!(serde_json::to_value(reason).unwrap(), json!(reason.word()));
    }
}

#[test]
fn a_typed_answer_comes_back_as_its_value_and_a_list_answer_is_not_one_for_a_line() {
    let line = input(json!({ "title": "Name?" })).unwrap();
    assert_eq!(line.answer(&PromptAnswer::Text { value: "main".into() }), Ok(json!({ "value": "main" })));
    assert_eq!(line.answer(&PromptAnswer::Text { value: "a\nb".into() }), Ok(json!({ "value": "a b" })), "what comes back is a line");
    assert_eq!(line.answer(&PromptAnswer::Cancelled), Err(PromptReason::Cancelled));
    assert_eq!(line.answer(&PromptAnswer::Picked { ids: vec!["a".into()], text: None }), Err(PromptReason::Failed), "a list answer to a line is not the window that was asked");
    let list = asked(&["a", "b"]);
    assert_eq!(list.answer(&PromptAnswer::Text { value: "a".into() }), Err(PromptReason::Failed));
}

#[test]
fn a_list_answer_is_held_to_the_rows_that_were_offered_one_answer_when_one_was_asked_and_typed_words_only_when_allowed() {
    let one = asked(&["a", "b", "c"]);
    let said = |ids: &[&str], text: Option<&str>| PromptAnswer::Picked { ids: ids.iter().map(|id| id.to_string()).collect(), text: text.map(str::to_string) };
    assert_eq!(one.answer(&said(&["b"], None)), Ok(json!({ "ids": ["b"] })));
    assert_eq!(one.answer(&said(&["b", "c"], None)), Ok(json!({ "ids": ["b"] })), "one answer was asked, the first is taken");
    assert_eq!(one.answer(&said(&["zzz", "c"], None)), Ok(json!({ "ids": ["c"] })), "an id that was never offered is not passed on");
    assert_eq!(one.answer(&said(&["b"], Some("mine"))), Ok(json!({ "ids": ["b"] })), "words of the person's own were not allowed");

    let many = pick(json!({ "title": "t", "items": ["a", "b", "c"], "multiple": true, "allow_other": true })).unwrap();
    assert_eq!(many.answer(&said(&["c", "a", "c"], None)), Ok(json!({ "ids": ["c", "a"] })), "each id once, in the order they were given");
    assert_eq!(many.answer(&said(&[], None)), Ok(json!({ "ids": [] })), "nothing ticked is an answer");
    assert_eq!(many.answer(&said(&["a"], Some("  "))), Ok(json!({ "ids": ["a"] })), "typed blanks are no words");
    assert_eq!(many.answer(&said(&["a"], Some("other one"))), Ok(json!({ "ids": ["a"], "text": "other one" })));
    assert_eq!(many.answer(&PromptAnswer::Cancelled), Err(PromptReason::Cancelled));
}

#[test]
fn a_question_and_an_answer_are_the_same_after_they_cross_the_wire() {
    let spec = pick(json!({ "title": "t", "items": [{ "id": "a", "title": "A", "selected": true }, "b"], "multiple": true, "timeout": 12 })).unwrap();
    let back: PromptSpec = serde_json::from_str(&serde_json::to_string(&spec).unwrap()).unwrap();
    assert_eq!(back, spec);
    let line = input(json!({ "title": "t", "placeholder": "p", "value": "v", "confirm": "c" })).unwrap();
    let back: PromptSpec = serde_json::from_str(&serde_json::to_string(&line).unwrap()).unwrap();
    assert_eq!(back, line);
    for answer in [PromptAnswer::Text { value: "x".into() }, PromptAnswer::Picked { ids: vec!["a".into()], text: Some("t".into()) }, PromptAnswer::Cancelled] {
        let back: PromptAnswer = serde_json::from_str(&serde_json::to_string(&answer).unwrap()).unwrap();
        assert_eq!(back, answer);
    }
}

#[test]
fn a_plugin_cannot_mark_a_row_quiet_or_quick_and_the_marks_are_on_the_wire_only_when_set() {
    // `read` is the plugin's way in: what it lists is rows to take, whatever else it writes in them.
    let spec = pick(json!({ "title": "t", "items": [{ "id": "a", "quiet": true, "quick": true }] })).unwrap();
    let item = &spec.pick.expect("a list").items[0];
    assert!(!item.quiet && !item.quick, "only the program's own card marks a row");
    // A window of an older build is sent what it always was, and reads a row that has neither word as an ordinary row.
    let wire = serde_json::to_string(item).unwrap();
    assert!(!wire.contains("quiet") && !wire.contains("quick"), "{wire}");
    let old: PromptItem = serde_json::from_str(r#"{"id":"a","title":"A"}"#).unwrap();
    assert!(!old.quiet && !old.quick);
    let card = PromptItem { id: "f".into(), quiet: true, quick: true, ..PromptItem::default() };
    let back: PromptItem = serde_json::from_str(&serde_json::to_string(&card).unwrap()).unwrap();
    assert_eq!(back, card);
}
