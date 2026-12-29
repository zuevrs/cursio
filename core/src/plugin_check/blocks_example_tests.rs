//! The plugin that draws blocks of an answer, `plugins/answer-blocks`, loaded headless by the very function that `cursio plugin check` runs and asked for each of its blocks with the fixtures that sit in its
//! folder. What a function gives is read as the window reads the answer of a block (`luau_window::of_call`), so a document that a panel would refuse, or one that holds a picture, fails here as it would there.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::plugin_check::{Ask, Report, check_folder};
use crate::luau_window::{Answer, of_call};
use crate::testkit::plugin_folders::{manifest_of, shipped};
use crate::tsp::Native;
use crate::tsp::plots::{Chart, Diagram};

fn example() -> PathBuf {
    crate::testkit::tree::root().join("plugins").join("answer-blocks")
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(example().join("fixtures").join(name)).unwrap_or_else(|why| panic!("fixture {name}: {why}"))
}

/// What a check says when `function` is called as the window calls it for a block, and what the window would make of the answer.
fn asked(function: &str, lang: &str, source: &str) -> (Report, Answer) {
    let ask = Ask { function: function.to_string(), with: json!({ "lang": lang, "source": source, "status": "closed" }) };
    let report = check_folder(&example(), Some(&ask));
    let gave = report.answer.as_ref().map(|answer| answer.gave.clone()).unwrap_or(Value::Null);
    let answer = of_call(Ok(gave));
    (report, answer)
}

/// The block of `lang` that a fixture is the source of.
fn block(lang: &str, name: &str) -> (Report, Answer) {
    asked(&format!("block_{lang}"), lang, &fixture(name))
}

/// The nodes of a drawn block: for each, its kind and its properties, parents before children.
fn nodes(native: &Native) -> Vec<(String, Map<String, Value>)> {
    let Native::Snapshot { surfaces, .. } = native else { return Vec::new() };
    surfaces
        .iter()
        .flat_map(|opened| &opened.ops)
        .filter_map(|op| {
            let parts = op.as_array().filter(|parts| parts.first().and_then(Value::as_str) == Some("add"))?;
            let node = parts.get(4)?;
            Some((node.get("k")?.as_str()?.to_string(), node.get("p").and_then(Value::as_object).cloned().unwrap_or_default()))
        })
        .collect()
}

fn kinds(native: &Native) -> Vec<String> {
    nodes(native).into_iter().map(|(kind, _)| kind).collect()
}

fn drawn(answer: Answer) -> Native {
    match answer {
        Answer::Drawn(native) => native,
        other => panic!("the block is drawn: {other:?}"),
    }
}

fn count(kinds: &[String], kind: &str) -> usize {
    kinds.iter().filter(|one| one.as_str() == kind).count()
}

#[test]
fn the_example_is_whole_asks_for_the_blocks_word_and_nothing_else_and_is_never_carried_by_the_app() {
    let report = check_folder(&example(), None);
    assert!(report.ok, "{}", report.words());
    assert_eq!((report.kind, report.id.as_str()), ("luau", "answer-blocks"));
    assert_eq!(report.files.len(), 5, "the entry and the four modules that it requires: {:?}", report.files);
    assert!(report.places.is_empty() && report.panels.is_empty(), "a plugin that draws blocks puts no chip and no panel anywhere");
    let manifest = manifest_of(&example());
    assert_eq!(manifest.capabilities, vec![crate::plugin_host::blocks::PERMISSION.to_string()], "it asks for the one word that lets it draw blocks, and for no other");
    let langs: Vec<&str> = manifest.blocks.iter().map(|spec| spec.lang.as_str()).collect();
    assert_eq!(langs, ["metrics", "tests", "flow"]);
    assert!(!shipped().iter().any(|name| name == "answer-blocks"), "an example is for reading and copying: the app does not carry it, so nothing turns it on");
}

#[test]
fn json_metrics_are_drawn_as_a_chart_in_each_of_the_three_shapes_that_the_example_reads() {
    let (series_report, series) = block("metrics", "metrics-series.json");
    assert!(series_report.ok, "{}", series_report.words());
    let series = drawn(series);
    let kinds = kinds(&series);
    assert_eq!((count(&kinds, "chart"), count(&kinds, "text")), (1, 1), "a title and a chart: {kinds:?}");
    let (_, props) = nodes(&series).into_iter().find(|(kind, _)| kind == "chart").expect("a chart");
    let chart = Chart::of(&props).expect("a chart that has numbers");
    assert_eq!(chart.series.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["p50", "p95"]);
    assert_eq!(chart.labels, ["Mon", "Tue", "Wed", "Thu", "Fri"]);
    assert_eq!(chart.unit, "ms");
    assert_eq!(chart.series[1].values[2], None, "the null of the source is a gap in the second series and not a zero");
    assert_eq!(chart.series[0].values[0], Some(12.0));

    let bars = drawn(block("metrics", "metrics-bars.json").1);
    let (_, props) = nodes(&bars).into_iter().find(|(kind, _)| kind == "chart").expect("a chart");
    let chart = Chart::of(&props).expect("bars");
    assert_eq!(chart.labels, ["cpu", "memory", "disk"], "a bar for each number, in the order of the source");
    assert_eq!(chart.series[0].values, [Some(42.0), Some(63.0), Some(12.0)]);

    let list = drawn(block("metrics", "metrics-list.json").1);
    let (_, props) = nodes(&list).into_iter().find(|(kind, _)| kind == "chart").expect("a chart");
    assert_eq!(Chart::of(&props).expect("one series").series[0].values.len(), 5);
}

#[test]
fn a_test_run_is_drawn_as_a_table_with_a_badge_for_each_result_and_a_summary() {
    let (report, answer) = block("tests", "tests-run.txt");
    assert!(report.ok, "{}", report.words());
    let drawn = drawn(answer);
    let kinds = kinds(&drawn);
    assert_eq!(count(&kinds, "table"), 1, "{kinds:?}");
    assert_eq!(count(&kinds, "row"), 4 + 1, "a row for each of the four tests and the row of the summary: {kinds:?}");
    assert_eq!(count(&kinds, "badge"), 4 + 3, "a badge for each result and the three of the summary: {kinds:?}");
    assert_eq!(count(&kinds, "image"), 0);
    let (_, table) = nodes(&drawn).into_iter().find(|(kind, _)| kind == "table").expect("the table");
    let columns = table.get("cols").and_then(Value::as_array).expect("its columns");
    assert_eq!(columns.len(), 4, "the note of one test gives the table its fourth column: {columns:?}");
    let summary: Vec<String> = nodes(&drawn).into_iter().filter(|(kind, _)| kind == "badge").take(3).filter_map(|(_, props)| props.get("text").and_then(Value::as_str).map(str::to_string)).collect();
    assert_eq!(summary, ["2 passed", "1 failed", "1 skipped"]);
}

#[test]
fn a_flow_is_drawn_as_a_diagram_with_a_box_for_each_name_and_an_arrow_for_each_link() {
    let (report, answer) = block("flow", "flow-basic.txt");
    assert!(report.ok, "{}", report.words());
    let drawn = drawn(answer);
    let (_, props) = nodes(&drawn).into_iter().find(|(kind, _)| kind == "diagram").expect("a diagram");
    let diagram = Diagram::of(&props).expect("a diagram that has boxes");
    assert_eq!(diagram.boxes.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Agent", "Plugin", "Thread", "Log"]);
    assert_eq!(diagram.links.len(), 3);
    assert_eq!(diagram.links.iter().map(|link| link.label.as_str()).collect::<Vec<_>>(), ["asks", "", "on a fault"]);
    assert!(diagram.across, "`direction: right` of the source");
    assert!(!diagram.cut);
}

#[test]
fn a_source_that_is_not_its_to_draw_is_declined_and_the_block_stays_as_it_was_written() {
    for (lang, name) in [("metrics", "metrics-cut.json"), ("tests", "tests-prose.txt"), ("flow", "flow-prose.txt")] {
        let (report, answer) = block(lang, name);
        assert!(report.ok, "{name} is no fault of the plugin: {}", report.words());
        assert_eq!(answer, Answer::Declined, "{name}");
    }
    for source in ["", "   \n  ", "[]", "{}", "null", "3", "\"words\"", "{\"cpu\":\"high\"}", "[{\"series\":1}]"] {
        let answer = asked("block_metrics", "metrics", source).1;
        assert_eq!(answer, Answer::Declined, "metrics: {source:?}");
    }
}

#[test]
fn hostile_and_huge_sources_end_in_time_and_in_a_drawing_or_in_none() {
    const SOURCE_MOST: usize = crate::plugin_host::blocks::SOURCE_MOST;
    let deep = "[".repeat(SOURCE_MOST);
    let long_text = format!("{{\"title\":\"{}", "x".repeat(SOURCE_MOST - 20));
    let numbers = format!("[{}0]", "1,".repeat(SOURCE_MOST / 4));
    let keys = format!("{{{}\"z\":1}}", (0..2000).map(|at| format!("\"k{at}\":{at},")).collect::<String>());
    for (what, source) in [("a list nested as deep as a source may be", &deep), ("a text that is never closed", &long_text)] {
        let began = std::time::Instant::now();
        let (report, answer) = asked("block_metrics", "metrics", source);
        assert!(report.ok, "{what}: {}", report.words());
        assert_eq!(answer, Answer::Declined, "{what}");
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "{what} was read in {:?}", began.elapsed());
    }
    for (what, source) in [("sixteen thousand numbers", &numbers), ("two thousand keys", &keys)] {
        let (report, answer) = asked("block_metrics", "metrics", source);
        assert!(report.ok, "{what}: {}", report.words());
        let drawn = drawn(answer);
        let (_, props) = nodes(&drawn).into_iter().find(|(kind, _)| kind == "chart").expect("a chart");
        let chart = Chart::of(&props).expect("a chart");
        assert!(chart.cut, "{what}: the figure says that the rest is left out");
        assert_eq!(chart.places(), crate::tsp::plots::CHART_VALUES, "{what}: only the values that fit are drawn");
    }
    let rows = "pass | a test | 1 ms\n".repeat(1500);
    let (report, answer) = asked("block_tests", "tests", &rows);
    assert!(report.ok, "{}", report.words());
    let tests = kinds(&drawn(answer));
    assert_eq!(count(&tests, "row"), 500 + 1, "the rows that the example keeps and the row of the summary");
    let links = "a -> b\n".repeat(SOURCE_MOST / 16);
    let (report, answer) = asked("block_flow", "flow", &links);
    assert!(report.ok, "{}", report.words());
    let drawn = drawn(answer);
    let (_, props) = nodes(&drawn).into_iter().find(|(kind, _)| kind == "diagram").expect("a diagram");
    assert_eq!(Diagram::of(&props).expect("a diagram").boxes.len(), 2, "a name that comes again is one box");
}
