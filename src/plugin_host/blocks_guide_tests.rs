//! The page of the blocks that a plugin draws (`docs/plugin-blocks.md`) says what the code says: the word that lets a plugin draw them, the Cursio that reads the table, the languages that Cursio keeps, how
//! much a plugin is given and may draw, what a figure holds, and the check that its last section tells. A change of the code that the page does not follow is a red test that names the line to mend.

use super::*;
use crate::plugin_proto::{BLOCKS_SINCE, MAX_FENCES};
use crate::tsp::panel::FENCE_CODE;
use crate::tsp::plots::{CHART_SERIES, CHART_VALUES, DIAGRAM_EDGES, DIAGRAM_NODES, WORD_CHARS};

/// The text of a page of `docs/`.
fn page(name: &str) -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join("docs").join(name)).unwrap_or_else(|why| panic!("docs/{name}: {why}")).replace("\r\n", "\n")
}

/// Names as the pages write a list of them: each in backticks, commas between, and "and" before the last.
fn listed(names: &[&str]) -> String {
    let ticked: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match ticked.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

fn says(page: &str, sentence: &str) {
    assert!(page.contains(sentence), "docs/plugin-blocks.md does not say: {sentence}");
}

#[test]
fn the_page_says_the_word_the_cursio_and_the_languages_that_a_plugin_may_name() {
    let page = page("plugin-blocks.md");
    says(&page, &format!("capabilities = [\"{PERMISSION}\"]"));
    says(&page, &format!("cursio = \"{BLOCKS_SINCE}\""));
    says(&page, &format!("`engines.cursio` is `{BLOCKS_SINCE}` or newer"));
    says(&page, &format!("{} are drawn by Cursio itself, and no plugin takes them over", listed(&OWN)));
    says(&page, &format!("A plugin may name {MAX_BLOCKS} languages"));
    assert_eq!(MAX_BLOCKS, MAX_FENCES, "a plugin that is a program and one that is code name the same number of languages, and the page says one number");
    says(&page, &format!("at most {LANG_LONGEST} long"));
    says(&page, &format!("`{}` and the language", "block_"));
}

#[test]
fn the_page_says_what_a_plugin_is_given_and_how_long_it_has_to_answer() {
    let page = page("plugin-blocks.md");
    assert_eq!(SOURCE_MOST, FENCE_CODE, "a block is as long as a fence that a program is given may be");
    says(&page, &format!("(at most {} KiB)", SOURCE_MOST / 1024));
    says(&page, &format!("`status`, which is always `{STATUS_CLOSED}`"));
    says(&page, &format!("is longer than {} KiB", SOURCE_MOST / 1024));
    says(&page, "does not answer in 2.5 seconds");
    #[cfg(feature = "gui")]
    assert_eq!(crate::chat_ui::visual::fence::Via::Code.wait(), std::time::Duration::from_millis(2500), "the page says 2.5 seconds");
    let given = request_of("Metrics", "[1]").expect("a short source is given");
    let fields: Vec<&str> = given.as_object().expect("an object").keys().map(String::as_str).collect();
    assert_eq!(fields, ["lang", "source", "status"], "the request has these three fields and nothing else, and the page says so");
    says(&page, "The request has these three fields and nothing else");
}

#[test]
fn the_page_says_what_a_chart_and_a_diagram_hold() {
    let page = page("plugin-blocks.md");
    says(&page, &format!("At most {CHART_SERIES} series of {CHART_VALUES} values are drawn"));
    says(&page, &format!("At most {DIAGRAM_NODES} boxes and {DIAGRAM_EDGES} arrows are drawn"));
    says(&page, &format!("are cut to {WORD_CHARS} characters"));
    for prop in ["type", "values", "series", "labels", "unit", "nodes", "edges", "direction"] {
        assert!(page.contains(&format!("| `{prop}` |")), "docs/plugin-blocks.md has no row for the prop `{prop}`");
    }
}

#[test]
fn the_page_of_plugins_and_the_index_point_to_it_and_the_example_that_it_names_is_in_the_repository() {
    assert!(page("plugins.md").contains("(plugin-blocks.md)"), "docs/plugins.md points to the page of blocks");
    assert!(page("README.md").contains("(plugin-blocks.md)"), "the index of docs/ points to the page of blocks");
    let page = page("plugin-blocks.md");
    says(&page, "[`plugins/answer-blocks`](../plugins/answer-blocks)");
    let folder = crate::testkit::tree::root().join("plugins").join("answer-blocks");
    assert!(folder.join("plugin.toml").is_file() && folder.join("init.luau").is_file(), "the example that the page names is a plugin");
}

/// The check that the last section of the page tells is a check that passes, and what it prints is a chart.
#[cfg(feature = "luau")]
#[test]
fn the_check_that_the_page_tells_runs_and_draws_a_chart() {
    use crate::plugin_check::{Ask, check_folder};
    let page = page("plugin-blocks.md");
    let line = page.lines().find(|line| line.starts_with("cursio plugin check plugins/answer-blocks")).expect("the page tells the check");
    let function = line.split("--call ").nth(1).and_then(|rest| rest.split_whitespace().next()).expect("the check names a function");
    let with = line.split("--with '").nth(1).and_then(|rest| rest.split('\'').next()).expect("the check gives data");
    let with: serde_json::Value = serde_json::from_str(with).expect("the data of the check is JSON");
    assert_eq!(with["status"], STATUS_CLOSED);
    let folder = crate::testkit::tree::root().join("plugins").join("answer-blocks");
    let report = check_folder(&folder, Some(&Ask { function: function.to_string(), with }));
    assert!(report.ok, "{}", report.words());
    let gave = report.answer.expect("the function answered").gave;
    assert_eq!(gave["k"], "col", "{gave}");
    assert!(gave.to_string().contains("\"chart\""), "the numbers of the page are drawn as a chart: {gave}");
}
