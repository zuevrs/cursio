//! The rules of folding what a tool printed as JSON, with no window (b1695): what is read, the lines of a tree shut and open, the previews, and the bounds that no result can pass.

use super::*;
use serde_json::json;

fn labels(tree: &[Line]) -> Vec<String> {
    tree.iter().map(|line| line.label.clone().unwrap_or_else(|| "-".to_string())).collect()
}

fn depths(tree: &[Line]) -> Vec<usize> {
    tree.iter().map(|line| line.depth).collect()
}

#[test]
fn one_object_or_one_list_that_is_long_enough_is_read_and_nothing_else_is() {
    let object = r#"{"id": 7, "name": "a name that is long enough", "tags": ["a", "b"]}"#;
    assert!(matches!(parse(object), Some(Value::Object(_))));
    assert!(matches!(parse(&format!("  \n{object}\n")), Some(Value::Object(_))), "the white space round it is no matter");
    assert!(matches!(parse(r#"[{"id": 1, "name": "one"}, {"id": 2, "name": "two"}, {"id": 3}]"#), Some(Value::Array(_))));
    assert_eq!(parse(r#"{"ok": true}"#), None, "under the least that a fold is worth: the line says it as well");
    assert_eq!(parse(&format!("\"{}\"", "a string that is a scalar ".repeat(3))), None, "a scalar is no tree");
    assert_eq!(parse(&format!("{object} and then words")), None, "words after it: it is not ONE value");
    assert_eq!(parse(&format!("{{\"a\": 1, \"b\": {}", "2".repeat(60))), None, "not closed: not JSON");
    assert_eq!(parse(&format!("{{{}}}", " ".repeat(60))), None, "an empty object holds nothing to fold");
    assert_eq!(parse(&format!("[{}1]", "1,".repeat(MOST_BYTES / 2))), None, "valid, and more than the most that is read");
}

#[test]
fn a_tree_at_rest_is_the_root_over_its_entries_each_shut_to_one_line() {
    let value = json!({"id": 7, "owner": {"name": "ann", "teams": ["a", "b", "c"]}, "tags": ["x", "y"], "note": null});
    let alone = lines(&value, &|_| false);
    assert_eq!(labels(&alone), ["-"], "the root is shut: one line");
    assert!(alone[0].opens && !alone[0].open && alone[0].count == Some(4) && alone[0].kind == Kind::Object);
    let tree = lines(&value, &|path| path == "$");
    assert_eq!(labels(&tree), ["-", "id", "owner", "tags", "note"], "the keys stand in the order that they were written");
    assert_eq!(depths(&tree), [0, 1, 1, 1, 1]);
    let owner = &tree[2];
    assert_eq!((owner.kind, owner.count, owner.opens, owner.open), (Kind::Object, Some(2), true, false));
    assert_eq!(owner.said, r#"{ name: "ann", teams: […] }"#);
    assert_eq!(tree[1].said, "7");
    assert_eq!((tree[1].opens, tree[1].count), (false, None), "a number opens to nothing");
    assert_eq!(tree[4].said, "null");
}

#[test]
fn a_press_opens_the_entry_that_it_is_on_and_the_others_stay_as_they_were() {
    let value = json!({"id": 7, "owner": {"name": "ann", "teams": ["a", "b", "c"]}, "tags": ["x", "y"]});
    let tree = lines(&value, &|path| path == "$" || path == "$/1");
    assert_eq!(labels(&tree), ["-", "id", "owner", "name", "teams", "tags"]);
    assert_eq!(depths(&tree), [0, 1, 1, 2, 2, 1]);
    let paths: Vec<&str> = tree.iter().map(|line| line.path.as_str()).collect();
    assert_eq!(paths, ["$", "$/0", "$/1", "$/1/0", "$/1/1", "$/2"], "the path is the places on the way, so that two keys that read alike are two lines");
    assert!(tree[2].open && !tree[4].open && !tree[5].open, "only the one that was pressed is open");
    let deeper = lines(&value, &|path| ["$", "$/1", "$/1/1"].contains(&path));
    assert_eq!(labels(&deeper), ["-", "id", "owner", "name", "teams", "0", "1", "2", "tags"], "a list's entries are named by their places");
}

#[test]
fn a_list_of_objects_says_each_object_as_its_first_entries() {
    let value = json!([{"id": 1, "name": "one"}, {"id": 2, "name": "two"}, {"id": 3, "name": "three"}]);
    let tree = lines(&value, &|path| path == "$");
    assert_eq!(tree[1].said, r#"{ id: 1, name: "one" }"#);
    assert_eq!(tree[3].label.as_deref(), Some("2"));
    assert_eq!(tree[0].said, "[ {…}, {…}, {…} ]", "the shut root says its entries in brackets");
}

#[test]
fn a_preview_is_cut_where_it_has_no_more_room_and_says_so() {
    let wide = json!({"alpha": "one two three four", "beta": "five six seven eight", "gamma": "nine ten eleven twelve", "delta": 4});
    let said = preview(&wide);
    assert_eq!(said, r#"{ alpha: "one two three four", beta: "five six seven eight", … }"#);
    assert!(said.chars().count() <= PREVIEW + 4, "{said}");
    let long = json!({"only": "x".repeat(300)});
    assert_eq!(preview(&long), format!("{{ only: \"{}\u{2026}\" }}", "x".repeat(BRIEF)), "one long entry is cut inside itself");
    assert_eq!(preview(&json!({})), "{}");
    assert_eq!(preview(&json!([])), "[]");
    assert_eq!(preview(&json!("a\nb\"c")), r#""a\nb\"c""#, "a string is said as JSON writes it, on one line");
    let text = preview(&json!("w".repeat(500)));
    assert_eq!(text, format!("\"{}\u{2026}\"", "w".repeat(TEXT)));
}

#[test]
fn a_cut_never_splits_a_letter_that_is_made_of_several() {
    // A flag is two characters and a letter with its accent is two: the cut is at the end of a whole one, a character earlier than the count when the count falls inside.
    let flags = format!("a{}", "\u{1f1e9}\u{1f1ea}".repeat(60));
    let said = preview(&json!(flags));
    let kept = said.trim_start_matches('"').trim_end_matches('"').trim_end_matches('\u{2026}');
    assert!(kept.ends_with('\u{1f1ea}') && kept.chars().count() == TEXT - 1, "whole flags only: {said}");
    let accents = format!("a{}", "e\u{301}".repeat(80));
    let said = preview(&json!(accents));
    let kept = said.trim_start_matches('"').trim_end_matches('"').trim_end_matches('\u{2026}');
    assert!(kept.ends_with('\u{301}') && kept.chars().count() == TEXT - 1, "no accent left behind: {said}");
}

#[test]
fn a_container_opens_to_at_most_so_many_entries_and_says_how_many_it_left_out() {
    let list: Vec<Value> = (0..MOST_ENTRIES + 15).map(|n| json!(n)).collect();
    let tree = lines(&Value::Array(list), &|path| path == "$");
    assert_eq!(tree.len(), 1 + MOST_ENTRIES + 1, "the root, its entries, and the line that counts the rest");
    let last = tree.last().unwrap();
    assert_eq!((last.rest, last.opens, last.kind), (Some(15), false, Kind::Null));
    assert_eq!(tree[0].count, Some(MOST_ENTRIES + 15), "the root says how many it holds in all");
}

#[test]
fn no_tree_makes_more_lines_than_the_most_and_none_goes_deeper_than_the_most() {
    // Every entry is an object of many entries and every one is open: the tree would be far more than the most lines.
    let leaf: serde_json::Map<String, Value> = (0..MOST_ENTRIES).map(|n| (format!("k{n}"), json!(n))).collect();
    let list: Vec<Value> = (0..MOST_ENTRIES).map(|_| Value::Object(leaf.clone())).collect();
    let tree = lines(&Value::Array(list), &|_| true);
    assert_eq!(tree.len(), MOST_LINES);

    let mut nested = json!({"end": 1});
    for _ in 0..MOST_DEPTH + 8 {
        nested = json!({ "in": nested });
    }
    let tree = lines(&nested, &|_| true);
    let deepest = tree.iter().max_by_key(|line| line.depth).unwrap();
    assert_eq!(deepest.depth, MOST_DEPTH, "the tree goes the most down and no further");
    assert!(!deepest.opens && !deepest.open, "the container at the bottom is a line that does not open, though it holds an entry");
    assert_eq!(tree.len(), MOST_DEPTH + 1);
}

#[test]
fn what_a_tool_wrote_in_a_certain_order_is_shown_in_that_order() {
    let value: Value = serde_json::from_str(r#"{"zeta": 1, "alpha": 2, "mid": {"b": 1, "a": 2}}"#).unwrap();
    let tree = lines(&value, &|path| path == "$" || path == "$/2");
    assert_eq!(labels(&tree), ["-", "zeta", "alpha", "mid", "b", "a"]);
}

#[test]
fn a_result_on_one_line_is_set_out_over_lines_and_nothing_in_it_is_touched() {
    let said = spread(r#"{"a":1,"b":[1,2],"c":{},"d": [ ], "e" : { "f" : null } }"#).unwrap();
    assert_eq!(said, "{\n  \"a\": 1,\n  \"b\": [\n    1,\n    2\n  ],\n  \"c\": {},\n  \"d\": [],\n  \"e\": {\n    \"f\": null\n  }\n}");
    let kept = r#"{"n":1.50e3,"big":123456789012345678901234567890,"neg":-0.0,"t":true,"s":"x, y: {z} \"q\" \u00e9 \\ end"}"#;
    let said = spread(kept).unwrap();
    for token in ["1.50e3", "123456789012345678901234567890", "-0.0", "true", r#""x, y: {z} \"q\" \u00e9 \\ end""#] {
        assert!(said.contains(token), "{token} is as it was written: {said}");
    }
    assert_eq!(serde_json::from_str::<Value>(&said).unwrap(), serde_json::from_str::<Value>(kept).unwrap(), "the same JSON");
    assert_eq!(parse(&said).map(|value| value.to_string()), parse(kept).map(|value| value.to_string()));
}

#[test]
fn only_one_object_or_list_on_one_line_that_fits_a_card_is_set_out() {
    let lines = r#"{
  "already": "lines", "so": "left"
}"#;
    assert_eq!(spread(lines), None, "a result that is lines already is left as it is");
    assert_eq!(spread("not json at all, only some words that are long enough to try"), None);
    assert_eq!(spread(r#"{"ok": true}"#), None, "too short to be worth it");
    assert_eq!(spread(&format!("[{}1]", "1,".repeat(MOST_SPREAD_LINES))), None, "more lines than a card holds whole");
    let wide = format!(r#"{{"a": {}, "b": 2}}"#, "1".repeat(MOST_SPREAD_LINE + 10));
    assert_eq!(spread(&wide), None, "a line that a card would cut is no line that is held whole");
}

#[test]
fn a_string_that_is_long_is_cut_as_the_line_of_a_card_cuts_it_and_what_follows_is_kept() {
    let long = "a".repeat(300);
    let said = spread(&format!(r#"{{"body":"{long}","after":7,"list":[1,2,3]}}"#)).unwrap();
    assert!(said.contains(&format!("\"body\": \"{}\u{2026}\",", "a".repeat(MOST_STRING))), "{said}");
    assert!(said.contains("\"after\": 7"), "{said}");
    assert!(serde_json::from_str::<Value>(&said).is_ok());
    let exact = "b".repeat(MOST_STRING);
    let said = spread(&format!(r#"{{"body":"{exact}","after":7,"more":[1,2,3]}}"#)).unwrap();
    assert!(said.contains(&format!("\"body\": \"{exact}\",")), "a string of exactly the most is whole: {said}");
}

#[test]
fn a_cut_of_a_string_falls_between_letters_and_between_escapes_never_inside_one() {
    // 95 letters and the pair of escapes that is one emoji: the pair is one unit, and the cut falls after it.
    let pair = format!(r#"{{"s":"{}\ud83d\ude00{}","t":1,"u":[1,2]}}"#, "a".repeat(MOST_STRING - 1), "z".repeat(50));
    let said = spread(&pair).unwrap();
    assert!(said.contains("\\ud83d\\ude00\u{2026}"), "{said}");
    // 96 letters, then the pair: the cut falls before it.
    let before = format!(r#"{{"s":"{}\ud83d\ude00{}","t":1,"u":[1,2]}}"#, "a".repeat(MOST_STRING), "z".repeat(50));
    let said = spread(&before).unwrap();
    assert!(said.contains(&format!("{}\u{2026}\"", "a".repeat(MOST_STRING))) && !said.contains(r"\ud83d"), "{said}");
    // An escape is one unit and two characters: 40 of them and 100 letters are cut after 56 letters, and 200 of them would make a line that a card cannot hold, so that result is left as it was.
    let some = format!(r#"{{"s":"{}{}","t":1,"u":[1,2]}}"#, r"\n".repeat(40), "x".repeat(100));
    let said = spread(&some).unwrap();
    assert!(said.contains(&format!("{}{}\u{2026}\"", r"\n".repeat(40), "x".repeat(MOST_STRING - 40))), "{said}");
    let breaks = format!(r#"{{"s":"{}","t":1,"u":[1,2]}}"#, r"\n".repeat(200));
    assert_eq!(spread(&breaks), None);
    // Flags are two characters each: the cut falls between whole flags.
    let flags = format!(r#"{{"s":"a{}","t":1,"u":[1,2]}}"#, "\u{1f1e9}\u{1f1ea}".repeat(80));
    let said = spread(&flags).unwrap();
    assert!(said.contains("\u{1f1ea}\u{2026}\""), "whole flags only: {said}");
    assert!(serde_json::from_str::<Value>(&said).is_ok());
}
