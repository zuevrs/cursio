//! What a file viewer's function can answer with, and how the window's half takes it (`viewing`, `Order::View`): the example plugin `csv-table` runs in the VM that a plugin check uses, on made-up files
//! with quoted fields and text in other languages, and its document goes through the same function that the half puts every answer through. A plugin that is gone, a function that is not there and a document
//! that holds a picture are answered as what they are, and never as a document.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::half::{Half, Order, Said};
use super::viewing::drawn;
use super::world_tests::World;
use crate::plugin_check::{Ask, check_folder};
use crate::plugin_proto::PluginStatus;
use crate::tsp::Native;

/// The document that `csv-table` gives for a file with this `text` and this `ending`, with what was typed in the filter (`typed`), and what the check said was wrong (nothing).
fn gave(ending: &str, text: &str, typed: Option<&str>, cut: bool) -> Value {
    let state = typed.map_or_else(|| json!({}), |words| json!({ "filter": words }));
    let with = json!({ "viewer": "table", "file": { "name": format!("data.{ending}"), "ending": ending, "size": text.len(), "cut": cut, "text": text }, "state": state });
    let ask = Ask { function: "view_table".into(), with };
    let report = check_folder(&crate::testkit::tree::root().join("plugins/csv-table"), Some(&ask));
    assert!(report.problems.is_empty(), "the example does not load: {:?}", report.problems);
    report.answer.expect("the function answered").gave
}

/// The node of a document that has this id, wherever it is in the tree.
fn node<'a>(tree: &'a Value, id: &str) -> &'a Value {
    fn find<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
        if tree.get("id").and_then(Value::as_str) == Some(id) {
            return Some(tree);
        }
        tree.get("c").and_then(Value::as_array)?.iter().find_map(|child| find(child, id))
    }
    find(tree, id).unwrap_or_else(|| panic!("no node {id} in {tree}"))
}

/// The rows of the table of a document, each as a list of its cells.
fn rows_of(tree: &Value) -> Vec<Vec<String>> {
    node(tree, "rows")["p"]["rows"].as_array().expect("rows").iter().map(|row| row.as_array().expect("a row").iter().map(|cell| cell.as_str().expect("a cell").to_string()).collect()).collect()
}

fn words_of(tree: &Value) -> String {
    node(tree, "count")["p"]["text"].as_str().expect("the count says").to_string()
}

const PEOPLE: &str = "name,city,note\n\"Doe, Jane\",Paris,\"said \"\"hi\"\"\"\n\u{417}\u{43e}\u{44f},\u{41c}\u{43e}\u{441}\u{43a}\u{432}\u{430},\"two\nlines\"\n\u{1f600},\u{6771}\u{4eac},\n";

#[test]
fn the_example_reads_quoted_fields_and_the_words_of_any_language_into_a_table() {
    let tree = gave("csv", PEOPLE, None, false);
    assert_eq!(node(&tree, "rows")["p"]["cols"], json!(["name", "city", "note"]), "the first line is the head");
    assert_eq!(
        rows_of(&tree),
        [
            ["Doe, Jane", "Paris", "said \"hi\""],
            ["\u{417}\u{43e}\u{44f}", "\u{41c}\u{43e}\u{441}\u{43a}\u{432}\u{430}", "two\nlines"],
            ["\u{1f600}", "\u{6771}\u{4eac}", ""],
        ],
        "a comma and a doubled quote inside quotes, a line break inside quotes, Cyrillic, an emoji and CJK come through whole"
    );
    assert_eq!(words_of(&tree), "3 rows");
    assert_eq!(node(&tree, "filter")["k"], "input");
    assert!(node(&tree, "filter")["p"].get("text").is_none(), "the field is given no text of its own, so that what is typed stays where it is");
}

#[test]
fn the_filter_finds_rows_by_any_cell_without_minding_capitals_in_latin_greek_or_cyrillic_and_never_as_a_pattern() {
    let first = |typed: &str| rows_of(&gave("csv", PEOPLE, Some(typed), false)).into_iter().map(|row| row[0].clone()).collect::<Vec<_>>();
    assert_eq!(first("DOE"), ["Doe, Jane"], "capitals of the filter do not matter in ASCII");
    assert_eq!(first("\u{43c}\u{43e}\u{441}\u{43a}\u{432}\u{430}"), ["\u{417}\u{43e}\u{44f}"], "a small Cyrillic word finds the capital one");
    assert_eq!(first("\u{41c}\u{41e}\u{421}\u{41a}"), ["\u{417}\u{43e}\u{44f}"], "and the other way");
    assert_eq!(first("\u{6771}"), ["\u{1f600}"], "a letter with no case is found as it is");
    assert_eq!(first("two\nlines"), ["\u{417}\u{43e}\u{44f}"], "a cell with a line break is found by it");
    assert_eq!(first("  paris  "), ["Doe, Jane"], "the blanks round the words are not part of them");
    assert_eq!(first("nothing like this"), Vec::<String>::new());
    for typed in ["%", "(", "[a-", ".*", "%d+", "^doe$"] {
        let tree = gave("csv", PEOPLE, Some(typed), false);
        assert!(rows_of(&tree).is_empty(), "{typed:?} is words, not a pattern, and is in no cell");
    }
    let tree = gave("csv", PEOPLE, Some("paris"), false);
    assert_eq!(words_of(&tree), "1 of 3 rows match");
}

#[test]
fn a_tab_separated_file_and_a_file_with_blank_lines_and_ragged_rows_are_read_as_a_table() {
    let tsv = gave("tsv", "a\tb\n1\t2\n\n3\t\"x\ty\"\n", None, false);
    assert_eq!(node(&tsv, "rows")["p"]["cols"], json!(["a", "b"]));
    assert_eq!(rows_of(&tsv), [["1", "2"], ["3", "x\ty"]], "no row for the blank line, and a tab inside quotes is no cell break");

    let ragged = gave("csv", "a,b,c\r\n1,2\r\n3,4,5,6\r\n", None, false);
    assert_eq!(node(&ragged, "rows")["p"]["cols"], json!(["a", "b", "c", ""]), "the table is as wide as its widest row");
    assert_eq!(rows_of(&ragged), [["1", "2", "", ""], ["3", "4", "5", "6"]], "a short row is filled up with nothing, and CRLF ends a row");
    assert_eq!(rows_of(&gave("csv", "", None, false)), Vec::<Vec<String>>::new(), "an empty file is a table with no rows");
}

#[test]
fn a_big_table_shows_its_first_rows_and_says_so_and_the_head_of_a_big_file_loses_its_half_row() {
    let many: String = (0..300).map(|at| format!("{at},row {at}\n")).collect();
    let tree = gave("csv", &format!("id,name\n{many}"), None, false);
    assert_eq!(rows_of(&tree).len(), 200, "the document holds 200 rows");
    assert_eq!(words_of(&tree), "300 rows, the first 200 shown");
    let found = gave("csv", &format!("id,name\n{many}"), Some("row 29"), false);
    assert_eq!(rows_of(&found).len(), 11, "the filter looks at all of them, not at the 200: row 29 and row 290 to 299");

    let wide: String = (0..30).map(|at| format!("c{at}")).collect::<Vec<_>>().join(",");
    let columns = gave("csv", &format!("{wide}\n{wide}\n"), None, false);
    assert_eq!(rows_of(&columns)[0].len(), 24, "no more columns than the table holds");
    assert!(words_of(&columns).contains("the first 24 of 30 columns"), "{}", words_of(&columns));

    let head = gave("csv", "a,b\n1,2\n3,4\n5", None, true);
    assert_eq!(rows_of(&head), [["1", "2"], ["3", "4"]], "the row that the cut fell in is left out");
    assert!(words_of(&head).contains("the start of a bigger file"), "{}", words_of(&head));
}

#[test]
fn what_the_example_answers_is_a_document_that_the_window_takes() {
    let news = drawn(gave("csv", PEOPLE, Some("doe"), false)).expect("the document is taken");
    assert!(crate::tsp::panel::is_open(&news), "it opens a surface");
}

#[test]
fn a_document_with_a_picture_or_no_document_at_all_is_refused_with_words() {
    let picture = json!({ "k": "col", "c": [{ "k": "text", "p": { "text": "a" } }, { "k": "image", "p": { "src": "x.png" } }] });
    assert!(drawn(picture).is_err(), "a viewer is given no folder to draw a picture from");
    for nothing in [Value::Null, json!("just words"), json!(7), json!([1, 2]), json!({ "k": 5 })] {
        assert!(drawn(nothing.clone()).is_err(), "{nothing} is no document");
    }
    assert!(drawn(json!({ "k": "text", "p": { "text": "fine" } })).is_ok(), "a single node is a document");
}

/// A half whose words arrive on a channel.
fn half() -> (Half, mpsc::Receiver<Said>) {
    let (words, heard) = mpsc::channel();
    (Half::start(move |said| drop(words.send(said))), heard)
}

/// What the half says of asking `ticket`.
fn viewed(heard: &mpsc::Receiver<Said>, ticket: u64) -> Result<Native, String> {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(Said::Viewed { ticket: got, drawn, .. }) if got == ticket => return drawn,
            Ok(_) => {}
            Err(_) => panic!("the half did not answer asking {ticket} in time"),
        }
    }
}

fn running(heard: &mpsc::Receiver<Said>) {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(Said::Standing(standing)) if standing.values().all(|status| *status == PluginStatus::Running) && !standing.is_empty() => return,
            Ok(_) => {}
            Err(_) => panic!("the plugin did not start in time"),
        }
    }
}

#[test]
fn the_half_calls_a_viewer_with_what_it_is_given_and_answers_the_ticket_it_was_asked_under() {
    let world = World::new("window-half-viewer");
    world.plugin("sheet", "function view_table(input)\n  return ui.col{ ui.text{ id = 'what', text = input.file.name .. ':' .. #input.file.text .. ':' .. (input.state.filter or '') } }\nend");
    world.approve("sheet");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["sheet"])));
    running(&heard);

    let argument = json!({ "viewer": "table", "file": { "name": "a.csv", "text": "abc" }, "state": { "filter": "x" } });
    half.send(Order::View { plugin: "sheet".into(), function: "view_table".into(), ticket: 7, argument });
    let news = viewed(&heard, 7).expect("a document");
    assert!(crate::tsp::panel::is_open(&news));
    assert!(format!("{news:?}").contains("a.csv:3:x"), "the code was given the name, the text and what was typed: {news:?}");
}

#[test]
fn a_viewer_whose_plugin_was_turned_off_or_whose_function_is_not_there_answers_with_the_reason_and_not_a_document() {
    let world = World::new("window-half-viewer-gone");
    world.plugin("sheet", "function view_table(input)\n  return ui.text{ text = 'here' }\nend\nfunction view_broken(input)\n  error('no table today')\nend");
    world.approve("sheet");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["sheet"])));
    running(&heard);

    half.send(Order::View { plugin: "sheet".into(), function: "view_missing".into(), ticket: 1, argument: json!({}) });
    let missing = viewed(&heard, 1).expect_err("there is no such function");
    assert!(missing.starts_with("unknown_method: "), "{missing}");
    half.send(Order::View { plugin: "sheet".into(), function: "view_broken".into(), ticket: 2, argument: json!({}) });
    assert!(viewed(&heard, 2).is_err(), "a function that raises gives no document");

    half.send(Order::Sync(world.wanted(&[])));
    half.send(Order::View { plugin: "sheet".into(), function: "view_table".into(), ticket: 3, argument: json!({}) });
    let gone = viewed(&heard, 3).expect_err("the plugin is not there");
    assert!(gone.starts_with("refused: ") && gone.contains("is not running"), "a plugin that was turned off while the menu stood open is told to nobody: {gone}");
}
