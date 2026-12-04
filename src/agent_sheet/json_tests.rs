//! The edit of a JSON file by its text (`json.rs`): each test gives a whole file and compares the whole file that comes back, so a byte of indent, a space round a colon, a key that moved
//! or a line end that changed shows as a difference. What it refuses (not JSON, a name twice, a value that is not one) is here too, and a seeded run over many documents of many layouts
//! checks that a valid document is never refused and that every edit changes one place alone. Nothing here touches a file.

use super::json::{Fault, elements, insert_element, json_string, line_of, remove_element, set, unset};
use serde_json::Value;

fn tree(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_value_that_is_there_is_replaced_in_the_place_it_stands_and_nothing_else_moves() {
    let text = "{\n    \"theme\" : \"dark\" ,\n    \"other\":   [1, 2],\n\t\"z\": null\n}\n";
    let (new, was) = set(text, &["theme"], "\"light\"").unwrap();
    assert_eq!(new, text.replacen("\"dark\"", "\"light\"", 1));
    assert_eq!(was.as_deref(), Some("\"dark\""));
    // A switch, a number and a null are values of one word too.
    let (new, was) = set("{\"a\":null,\"b\":1}", &["b"], "false").unwrap();
    assert_eq!((new.as_str(), was.as_deref()), ("{\"a\":null,\"b\":false}", Some("1")));
    let (new, _) = set("{\"a\":null}", &["a"], "true").unwrap();
    assert_eq!(new, "{\"a\":true}");
}

#[test]
fn a_value_that_is_not_there_goes_after_the_last_key_and_is_laid_out_as_the_document_is() {
    let two = "{\n  \"a\": 1,\n  \"b\": {\n    \"c\": 2\n  }\n}\n";
    assert_eq!(set(two, &["z"], "true").unwrap().0, "{\n  \"a\": 1,\n  \"b\": {\n    \"c\": 2\n  },\n  \"z\": true\n}\n");
    assert_eq!(set(two, &["b", "d"], "3").unwrap().0, "{\n  \"a\": 1,\n  \"b\": {\n    \"c\": 2,\n    \"d\": 3\n  }\n}\n");
    let four = "{\n    \"a\": 1\n}\n";
    assert_eq!(set(four, &["z"], "true").unwrap().0, "{\n    \"a\": 1,\n    \"z\": true\n}\n");
    let tabs = "{\n\t\"a\": 1\n}";
    assert_eq!(set(tabs, &["z"], "true").unwrap().0, "{\n\t\"a\": 1,\n\t\"z\": true\n}");
    assert_eq!(set("{\"a\":1}", &["b"], "2").unwrap().0, "{\"a\":1,\"b\":2}");
    assert_eq!(set("{ \"a\": 1 }", &["b"], "2").unwrap().0, "{ \"a\": 1, \"b\": 2 }");
    // The colon of the document is the colon of the key that is added.
    assert_eq!(set("{\n  \"a\" : 1\n}", &["b"], "2").unwrap().0, "{\n  \"a\" : 1,\n  \"b\" : 2\n}");
}

#[test]
fn the_objects_that_a_key_needs_are_made_and_a_file_with_nothing_in_it_is_given_its_first_key() {
    assert_eq!(set("{}\n", &["editor", "vimMode"], "true").unwrap().0, "{\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n");
    assert_eq!(set("{}", &["theme"], "\"dark\"").unwrap().0, "{\n  \"theme\": \"dark\"\n}");
    let text = "{\n  \"x\": 1,\n  \"display\": {\n    \"other\": true\n  }\n}\n";
    assert_eq!(set(text, &["display", "showThinkingBlocks"], "true").unwrap().0, "{\n  \"x\": 1,\n  \"display\": {\n    \"other\": true,\n    \"showThinkingBlocks\": true\n  }\n}\n");
    assert_eq!(set(text, &["editor", "vimMode"], "true").unwrap().0, "{\n  \"x\": 1,\n  \"display\": {\n    \"other\": true\n  },\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n");
    assert_eq!(set("{\"x\":1}", &["editor", "vimMode"], "true").unwrap().0, "{\"x\":1,\"editor\":{\"vimMode\":true}}");
    // An object with nothing in it takes the key too, and is laid out where it stands.
    assert_eq!(set("{\n  \"editor\": {}\n}\n", &["editor", "vimMode"], "false").unwrap().0, "{\n  \"editor\": {\n    \"vimMode\": false\n  }\n}\n");
}

#[test]
fn a_key_is_taken_out_with_its_comma_and_what_stands_round_it_stays() {
    let text = "{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}\n";
    assert_eq!(unset(text, &["b"]).unwrap().unwrap(), ("{\n  \"a\": 1,\n  \"c\": 3\n}\n".to_string(), "2".to_string()));
    assert_eq!(unset(text, &["c"]).unwrap().unwrap().0, "{\n  \"a\": 1,\n  \"b\": 2\n}\n");
    assert_eq!(unset(text, &["a"]).unwrap().unwrap().0, "{\n  \"b\": 2,\n  \"c\": 3\n}\n");
    assert_eq!(unset("{\n  \"a\": 1\n}\n", &["a"]).unwrap().unwrap().0, "{}\n");
    assert_eq!(unset("{\"a\":1,\"b\":{\"c\":true,\"d\":1}}", &["b", "c"]).unwrap().unwrap().0, "{\"a\":1,\"b\":{\"d\":1}}");
    // The object that the key made goes with it, the root stays.
    let nested = "{\n  \"x\": 1,\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n";
    assert_eq!(unset(nested, &["editor", "vimMode"]).unwrap().unwrap().0, "{\n  \"x\": 1\n}\n");
    assert_eq!(unset("{\"editor\":{\"vimMode\":true}}", &["editor", "vimMode"]).unwrap().unwrap().0, "{}");
    // A key that is not there is nothing to take out.
    assert_eq!(unset(text, &["zz"]).unwrap(), None);
    assert_eq!(unset(text, &["zz", "yy"]).unwrap(), None);
}

#[test]
fn a_rule_is_taken_out_of_a_list_by_what_it_says_and_the_list_closes_up() {
    let text = "{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\",\n      \"Read(src/**)\",\n      \"Shell(ls)\"\n    ],\n    \"deny\": []\n  }\n}\n";
    let path = ["permissions", "allow"];
    let (first, at) = remove_element(text, &path, "Shell(ls)").unwrap().unwrap();
    assert_eq!((first.as_str(), at), ("{\n  \"permissions\": {\n    \"allow\": [\n      \"Read(src/**)\",\n      \"Shell(ls)\"\n    ],\n    \"deny\": []\n  }\n}\n", 0));
    let (middle, at) = remove_element(text, &path, "Read(src/**)").unwrap().unwrap();
    assert_eq!((middle.as_str(), at), ("{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\",\n      \"Shell(ls)\"\n    ],\n    \"deny\": []\n  }\n}\n", 1));
    let only = "{\"permissions\":{\"allow\":[\"Shell(ls)\"]}}";
    assert_eq!(remove_element(only, &path, "Shell(ls)").unwrap().unwrap().0, "{\"permissions\":{\"allow\":[]}}");
    let inline = "{\"permissions\":{\"allow\":[\"a\", \"b\", \"c\"]}}";
    assert_eq!(remove_element(inline, &path, "c").unwrap().unwrap().0, "{\"permissions\":{\"allow\":[\"a\", \"b\"]}}");
    assert_eq!(remove_element(inline, &path, "a").unwrap().unwrap().0, "{\"permissions\":{\"allow\":[\"b\", \"c\"]}}");
    // No such rule, no such list, no such object: nothing to take out.
    assert_eq!(remove_element(text, &path, "Shell(rm)").unwrap(), None);
    assert_eq!(remove_element(text, &["permissions", "ask"], "Shell(ls)").unwrap(), None);
    assert_eq!(remove_element("{}", &path, "Shell(ls)").unwrap(), None);
}

#[test]
fn only_a_string_is_a_rule_and_a_number_or_an_object_never_reads_as_one() {
    let text = "{\"permissions\":{\"allow\":[1, \"1\", {\"a\":1}, [\"x\"], null, true]}}";
    let path = ["permissions", "allow"];
    let (new, at) = remove_element(text, &path, "1").unwrap().unwrap();
    assert_eq!((new.as_str(), at), ("{\"permissions\":{\"allow\":[1, {\"a\":1}, [\"x\"], null, true]}}", 1));
    for wanted in ["{\"a\":1}", "[\"x\"]", "null", "true", "x"] {
        assert_eq!(remove_element(text, &path, wanted).unwrap(), None, "{wanted}");
    }
}

#[test]
fn a_rule_with_a_quote_a_newline_or_an_escape_is_found_by_what_it_says_and_put_back_as_it_was() {
    let text = "{\"permissions\":{\"allow\":[\"Shell(echo \\\"hi\\\"\\nthere)\",\"A\\u0042\",\"tab\\there\"]}}";
    let path = ["permissions", "allow"];
    let (new, at) = remove_element(text, &path, "Shell(echo \"hi\"\nthere)").unwrap().unwrap();
    assert_eq!((new.as_str(), at), ("{\"permissions\":{\"allow\":[\"A\\u0042\",\"tab\\there\"]}}", 0));
    // The escape that the file spelled is not what is compared: what it reads as is.
    assert_eq!(remove_element(text, &path, "AB").unwrap().unwrap().1, 1);
    // Put back, the rule is written with the escapes JSON has for it, and it reads as it did.
    let back = insert_element(&new, &path, 0, &json_string("Shell(echo \"hi\"\nthere)")).unwrap();
    assert_eq!(back, "{\"permissions\":{\"allow\":[\"Shell(echo \\\"hi\\\"\\nthere)\",\"A\\u0042\",\"tab\\there\"]}}");
    assert_eq!(tree(&back), tree(text));
}

#[test]
fn a_rule_that_is_taken_out_and_put_back_where_it_stood_gives_the_file_back_byte_for_byte() {
    let pretty = "{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\",\n      \"Read(src/**)\",\n      \"Write(docs/**)\"\n    ],\n    \"deny\": [\n      \"Shell(rm)\"\n    ]\n  }\n}\n";
    let inline = "{\"permissions\": {\"allow\": [\"Shell(ls)\", \"Read(src/**)\", \"Write(docs/**)\"], \"deny\": [\"Shell(rm)\"]}}";
    for text in [pretty, inline] {
        for (list, rule) in [("allow", "Shell(ls)"), ("allow", "Read(src/**)"), ("allow", "Write(docs/**)"), ("deny", "Shell(rm)")] {
            let path = ["permissions", list];
            let (without, at) = remove_element(text, &path, rule).unwrap().unwrap();
            assert_ne!(without, text, "{rule}");
            let back = insert_element(&without, &path, at, &json_string(rule)).unwrap();
            assert_eq!(back, text, "{list} {rule}");
        }
    }
}

#[test]
fn a_rule_is_put_into_a_list_that_is_empty_or_not_there() {
    let path = ["permissions", "allow"];
    let element = json_string("Shell(ls)");
    assert_eq!(insert_element("{\"permissions\":{\"allow\":[]}}", &path, 0, &element).unwrap(), "{\"permissions\":{\"allow\":[\"Shell(ls)\"]}}");
    assert_eq!(insert_element("{\n  \"permissions\": {\n    \"allow\": []\n  }\n}\n", &path, 0, &element).unwrap(), "{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\"\n    ]\n  }\n}\n");
    // A list that is not there is made, and holds the one rule on the line of its name.
    assert_eq!(insert_element("{\n  \"permissions\": {\n    \"deny\": []\n  }\n}\n", &path, 0, &element).unwrap(), "{\n  \"permissions\": {\n    \"deny\": [],\n    \"allow\": [\"Shell(ls)\"]\n  }\n}\n");
    assert_eq!(insert_element("{}\n", &path, 5, &element).unwrap(), "{\n  \"permissions\": {\n    \"allow\": [\"Shell(ls)\"]\n  }\n}\n");
    // Past the end of the list is the end of it.
    assert_eq!(insert_element("{\"permissions\":{\"allow\":[\"a\"]}}", &path, 9, &element).unwrap(), "{\"permissions\":{\"allow\":[\"a\",\"Shell(ls)\"]}}");
}

#[test]
fn a_text_that_is_not_json_is_never_edited_and_says_where_it_stopped() {
    let bad = [
        "{\"a\":1,}",
        "{'a':1}",
        "{a:1}",
        "{\"a\":1} // comment",
        "// comment\n{\"a\":1}",
        "{\"a\": /* c */ 1}",
        "{\"a\":01}",
        "{\"a\":NaN}",
        "{\"a\":+1}",
        "{\"a\":1",
        "{\"a\":\"x\ny\"}",
        "{\"a\":\"\\x\"}",
        "{\"a\":\"\\ud800\"}",
        "{\"a\" 1}",
        "{\"a\":1 \"b\":2}",
        "\u{feff}{}",
        "{\"a\":1}{",
        "",
        "   ",
    ];
    for text in bad {
        assert!(matches!(set(text, &["a"], "1"), Err(Fault::Invalid(_))), "set {text:?}");
        assert!(matches!(unset(text, &["a"]), Err(Fault::Invalid(_))), "unset {text:?}");
        assert!(matches!(remove_element(text, &["a", "b"], "x"), Err(Fault::Invalid(_))), "remove {text:?}");
        assert!(matches!(elements(text, &["a", "b"]), Err(Fault::Invalid(_))), "elements {text:?}");
    }
    // A document of brackets that goes on for ever is a fault, and the stack is still there.
    let deep = "[".repeat(200_000);
    assert!(matches!(set(&deep, &["a"], "1"), Err(Fault::Invalid(_))));
    let deep = format!("{{\"a\":{}", "{\"a\":".repeat(100_000));
    assert!(matches!(unset(&deep, &["a"]), Err(Fault::Invalid(_))));
    // The line where it stopped: the second.
    assert_eq!(set("{\n  \"a\": 1,\n  'b': 2\n}", &["a"], "1"), Err(Fault::Invalid(14)));
    assert_eq!(line_of("{\n  \"a\": 1,\n  'b': 2\n}", 14), 3);
}

#[test]
fn a_name_that_stands_twice_on_the_way_is_a_fault_and_one_elsewhere_is_left_alone() {
    assert_eq!(set("{\"a\":1,\"a\":2}", &["a"], "3"), Err(Fault::Twice));
    assert_eq!(unset("{\"a\":1,\"a\":2}", &["a"]), Err(Fault::Twice));
    assert_eq!(set("{\"o\":{\"a\":1},\"o\":{\"b\":2}}", &["o", "c"], "3"), Err(Fault::Twice));
    assert_eq!(remove_element("{\"permissions\":{\"allow\":[\"x\"]},\"permissions\":{\"allow\":[]}}", &["permissions", "allow"], "x"), Err(Fault::Twice));
    assert_eq!(remove_element("{\"permissions\":{\"allow\":[\"x\"],\"allow\":[]}}", &["permissions", "allow"], "x"), Err(Fault::Twice));
    assert_eq!(elements("{\"permissions\":{\"allow\":[\"x\"],\"allow\":[]}}", &["permissions", "allow"]), Err(Fault::Twice));
    // Off the way, a name twice is the person's and stays as it is.
    let text = "{\"x\":1,\"x\":2,\"a\":1}";
    assert_eq!(set(text, &["a"], "2").unwrap().0, "{\"x\":1,\"x\":2,\"a\":2}");
    assert_eq!(unset(text, &["a"]).unwrap().unwrap().0, "{\"x\":1,\"x\":2}");
}

#[test]
fn a_list_an_object_or_a_value_where_one_value_goes_is_not_replaced_and_not_taken_out() {
    assert_eq!(set("{\"a\":[1]}", &["a"], "1"), Err(Fault::NotOneValue));
    assert_eq!(set("{\"a\":{\"b\":1}}", &["a"], "1"), Err(Fault::NotOneValue));
    assert_eq!(unset("{\"a\":{\"b\":1}}", &["a"]), Err(Fault::NotOneValue));
    assert_eq!(unset("{\"a\":[1]}", &["a"]), Err(Fault::NotOneValue));
    // A value where an object is needed on the way.
    assert_eq!(set("{\"a\":\"s\"}", &["a", "b"], "1"), Err(Fault::NotOneValue));
    assert_eq!(unset("{\"a\":1}", &["a", "b"]), Err(Fault::NotOneValue));
    assert_eq!(remove_element("{\"permissions\":{\"allow\":\"x\"}}", &["permissions", "allow"], "x"), Err(Fault::NotOneValue));
    assert_eq!(remove_element("{\"permissions\":[\"x\"]}", &["permissions", "allow"], "x"), Err(Fault::NotOneValue));
    assert_eq!(elements("{\"permissions\":{\"allow\":{}}}", &["permissions", "allow"]), Err(Fault::NotOneValue));
    // A document that is not an object is not a settings file.
    assert_eq!(set("[]", &["a"], "1"), Err(Fault::NotOneValue));
    assert_eq!(set("\"a\"", &["a"], "1"), Err(Fault::NotOneValue));
    // A value that is not JSON is not written.
    assert_eq!(set("{}", &["a"], "{oops"), Err(Fault::Reformats));
}

#[test]
fn the_rules_of_a_list_are_read_in_the_order_of_the_file_with_a_value_that_is_no_string_as_it_reads() {
    let text = "{\"permissions\":{\"allow\":[\"Shell(ls)\",7,{\"k\": [1, 2]},\"A\\u0042\"]}}";
    let got = elements(text, &["permissions", "allow"]).unwrap().unwrap();
    let words: Vec<(&str, bool)> = got.iter().map(|one| (one.text.as_str(), one.is_string)).collect();
    assert_eq!(words, [("Shell(ls)", true), ("7", false), ("{\"k\":[1,2]}", false), ("AB", true)]);
    assert_eq!(elements(text, &["permissions", "deny"]).unwrap(), None);
    assert_eq!(elements("{}", &["permissions", "deny"]).unwrap(), None);
    assert_eq!(elements("{\"permissions\":{\"allow\":[]}}", &["permissions", "allow"]).unwrap(), Some(Vec::new()));
}

#[test]
fn the_line_of_a_byte_is_found_even_where_the_byte_is_inside_a_letter() {
    assert_eq!(line_of("\u{e9}\n\nx", 1), 1);
    assert_eq!(line_of("\u{e9}\n\nx", 3), 2);
    assert_eq!(line_of("\u{e9}\n\nx", 4), 3);
    assert_eq!(line_of("one", 99), 1);
}

// ---- a run over many documents ----------------------------------------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }
}

const BLANKS: [&str; 8] = ["", "", "", " ", "\n", "\n  ", "\n    ", "\t"];
const LEAVES: [&str; 12] = ["1", "-0.5e3", "true", "false", "null", "\"x\"", "\"a b\"", "\"q\\\"uote\"", "\"nl\\nx\"", "\"\\u0041\"", "\"\u{e9}\"", "12345678901234567890"];
const NAMES: [&str; 5] = ["a", "b", "c", "d", "e"];

fn blank(rng: &mut Rng) -> &'static str {
    BLANKS[rng.below(BLANKS.len())]
}

fn make_value(rng: &mut Rng, depth: usize, out: &mut String) {
    match if depth >= 3 { 0 } else { rng.below(3) } {
        0 => out.push_str(LEAVES[rng.below(LEAVES.len())]),
        1 => make_object(rng, depth, out),
        _ => {
            out.push('[');
            let count = rng.below(4);
            for at in 0..count {
                if at > 0 {
                    out.push(',');
                }
                out.push_str(blank(rng));
                // A list of words half of the time: what a list of rules is.
                if depth == 2 || rng.below(2) == 0 {
                    out.push_str(&format!("\"rule {at}\""));
                } else {
                    make_value(rng, depth + 1, out);
                }
                out.push_str(blank(rng));
            }
            out.push(']');
        }
    }
}

fn make_object(rng: &mut Rng, depth: usize, out: &mut String) {
    out.push('{');
    let count = rng.below(5);
    let start = rng.below(NAMES.len());
    for at in 0..count {
        if at > 0 {
            out.push(',');
        }
        out.push_str(blank(rng));
        out.push_str(&format!("\"{}\"", NAMES[(start + at) % NAMES.len()]));
        out.push_str(blank(rng));
        out.push(':');
        out.push_str(blank(rng));
        make_value(rng, depth + 1, out);
        out.push_str(blank(rng));
    }
    out.push_str(blank(rng));
    out.push('}');
}

/// Where the values of a document are: the paths of its objects (the root is the empty one), of its scalars and of its lists, going down through objects only.
struct Places {
    objects: Vec<Vec<String>>,
    scalars: Vec<Vec<String>>,
    lists: Vec<(Vec<String>, Vec<Value>)>,
}

fn places(value: &Value, here: &mut Vec<String>, found: &mut Places) {
    match value {
        Value::Object(map) => {
            found.objects.push(here.clone());
            for (name, inner) in map {
                here.push(name.clone());
                places(inner, here, found);
                here.pop();
            }
        }
        Value::Array(items) => found.lists.push((here.clone(), items.clone())),
        _ => found.scalars.push(here.clone()),
    }
}

fn as_path(path: &[String]) -> Vec<&str> {
    path.iter().map(String::as_str).collect()
}

/// How many bytes two texts share at their start, and at their end where that does not take the same byte twice.
fn shared(old: &str, new: &str) -> (usize, usize) {
    let (old, new) = (old.as_bytes(), new.as_bytes());
    let start = old.iter().zip(new).take_while(|(one, other)| one == other).count();
    let end = old.iter().rev().zip(new.iter().rev()).take_while(|(one, other)| one == other).count().min(old.len().min(new.len()) - start);
    (start, end)
}

/// Whether `new` is `old` with something put in at one place, where what stood there may be blanks and nothing else (the blanks inside an object or a list that had nothing in it).
fn only_put_in(old: &str, new: &str) -> bool {
    let (start, end) = shared(old, new);
    start + end <= old.len() && old.as_bytes()[start..old.len() - end].iter().all(|byte| b" \t\r\n".contains(byte))
}

#[test]
fn a_valid_document_is_never_refused_and_each_edit_changes_one_place_alone() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut edits = 0;
    for round in 0..1500 {
        let mut text = String::new();
        text.push_str(blank(&mut rng));
        make_object(&mut rng, 0, &mut text);
        text.push_str(blank(&mut rng));
        let root = tree(&text);
        let mut found = Places { objects: Vec::new(), scalars: Vec::new(), lists: Vec::new() };
        places(&root, &mut Vec::new(), &mut found);

        // A value that is there is replaced in its place: what stands outside it is the same bytes.
        if !found.scalars.is_empty() {
            let path = &found.scalars[rng.below(found.scalars.len())];
            let value = LEAVES[rng.below(LEAVES.len())];
            let (new, was) = set(&text, &as_path(path), value).unwrap_or_else(|fault| panic!("round {round}: {fault:?} setting {path:?} in {text:?}"));
            let old = was.expect("a value that is there is told");
            let (start, end) = shared(&text, &new);
            assert!(start + end >= text.len() - old.len(), "round {round}: {text:?} became {new:?}");
            let mut expected = root.clone();
            *as_mut(&mut expected, path) = tree(value);
            assert_eq!(tree(&new), expected, "round {round}: {text:?}");
            edits += 1;

            // A key that is there is taken out: one stretch of the text is gone and nothing else.
            let (new, was) = unset(&text, &as_path(path)).unwrap_or_else(|fault| panic!("round {round}: {fault:?} unsetting {path:?} in {text:?}")).unwrap();
            assert!(new.len() < text.len(), "round {round}");
            let (start, end) = shared(&text, &new);
            assert!(start + end >= new.len(), "round {round}: {text:?} became {new:?}");
            assert_eq!(tree(&was), *as_ref(&root, path));
            edits += 1;
        }
        // A key that is not there is added, and so is one under a name that is not there.
        let holder = &found.objects[rng.below(found.objects.len())];
        for tail in [&["zz"][..], &["zz", "yy"][..]] {
            let mut path: Vec<&str> = as_path(holder);
            path.extend_from_slice(tail);
            let (new, was) = set(&text, &path, "true").unwrap_or_else(|fault| panic!("round {round}: {fault:?} adding {path:?} in {text:?}"));
            assert_eq!(was, None);
            assert!(only_put_in(&text, &new), "round {round}: {text:?} became {new:?}");
            let mut expected = root.clone();
            let mut node = &mut expected;
            for name in &path {
                node = node.as_object_mut().unwrap().entry(name.to_string()).or_insert(Value::Null);
                if node.is_null() {
                    *node = Value::Object(serde_json::Map::new());
                }
            }
            *node = Value::Bool(true);
            assert_eq!(tree(&new), expected, "round {round}: {text:?}");
            edits += 1;
        }
        // A rule is taken out of a list of words by what it says, and put back where it stood.
        for (path, items) in &found.lists {
            let Some(at) = items.iter().position(|item| item.is_string()) else { continue };
            let wanted = items[at].as_str().unwrap();
            let first = items.iter().position(|item| item.as_str() == Some(wanted)).unwrap();
            let (new, index) = remove_element(&text, &as_path(path), wanted).unwrap_or_else(|fault| panic!("round {round}: {fault:?} removing from {path:?} in {text:?}")).unwrap();
            assert_eq!(index, first, "round {round}");
            let (start, end) = shared(&text, &new);
            assert!(start + end >= new.len(), "round {round}: {text:?} became {new:?}");
            let back = insert_element(&new, &as_path(path), index, &json_string(wanted)).unwrap_or_else(|fault| panic!("round {round}: {fault:?} putting back into {path:?} in {new:?}"));
            assert_eq!(tree(&back), root, "round {round}: {text:?}");
            edits += 1;
        }
        // A rule is added to any list, first or last.
        if let Some((path, items)) = found.lists.first() {
            for at in [0, items.len()] {
                let new = insert_element(&text, &as_path(path), at, "\"added\"").unwrap_or_else(|fault| panic!("round {round}: {fault:?} adding to {path:?} in {text:?}"));
                assert!(only_put_in(&text, &new), "round {round}: {text:?} became {new:?}");
                edits += 1;
            }
        }
    }
    assert!(edits > 3000, "{edits}");
}

fn as_ref<'a>(root: &'a Value, path: &[String]) -> &'a Value {
    path.iter().fold(root, |node, name| &node[name.as_str()])
}

fn as_mut<'a>(root: &'a mut Value, path: &[String]) -> &'a mut Value {
    path.iter().fold(root, |node, name| &mut node[name.as_str()])
}
