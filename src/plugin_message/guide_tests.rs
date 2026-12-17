//! The guide page says the contract of a plugin that draws messages as the code holds it: the kinds of node, the words that each property takes, the limits of a tree and of what a plugin is
//! told, and the times and counts that hold a plugin. A change of the code that the page does not follow is a red test that names the line to mend.

use super::book::{DOWN_FOR, FAULT_WINDOW, FAULTS, KEPT, MOST_ASKED, MOST_QUEUED, WAIT};
use super::subject::{MAX_BLOCK_TEXT, MAX_FILES, MAX_MESSAGE, MAX_TEXT};
use super::tree::{Align, Edge, Fill, Glyph, Ink, Justify, KINDS, MAX_BLOCKS, MAX_DEPTH, MAX_NODES, MAX_WORDS, MAX_WORDS_TOTAL, MOST_LINES, Round, Space, Style, TextAlign, Tone, Weight, Width};
use super::{API, SWITCH};

/// The section of the guide page that is about messages.
fn section() -> String {
    let page = std::fs::read_to_string(crate::testkit::tree::root().join("docs/plugins.md")).expect("the guide page of the Luau API").replace("\r\n", "\n");
    page.split("## Draw the messages of a Thread").nth(1).expect("the guide has a section for the messages of a Thread").split("\n## ").next().unwrap_or_default().to_string()
}

/// Names as the page writes a list of them: each in backticks, commas between, and "and" before the last.
fn listed(names: &[&str]) -> String {
    let ticked: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match ticked.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

#[test]
fn the_page_lists_every_kind_of_node_and_the_words_that_each_property_takes() {
    let section = section();
    let kinds = format!("The kinds are {}.", listed(&KINDS));
    assert!(section.contains(&kinds), "docs/plugins.md does not say: {kinds}");
    let rows: [(&str, &[&str]); 13] = [
        ("`gap`, `pad`, `pad_x`, `pad_y` and `size` take one of", Space::WORDS),
        ("`align` of a box takes one of", Align::WORDS),
        ("`justify` takes one of", Justify::WORDS),
        ("`width` takes one of", Width::WORDS),
        ("`tone` takes one of", Tone::WORDS),
        ("`fill` takes one of", Fill::WORDS),
        ("`edge` takes one of", Edge::WORDS),
        ("`round` takes one of", Round::WORDS),
        ("`ink` takes one of", Ink::WORDS),
        ("`style` takes one of", Style::WORDS),
        ("`weight` takes one of", Weight::WORDS),
        ("`align` of a text takes one of", TextAlign::WORDS),
        ("`name` of an icon takes one of", Glyph::WORDS),
    ];
    for (lead, words) in rows {
        let line = format!("- {lead} {}.", listed(words));
        assert!(section.contains(&line), "docs/plugins.md has no line: {line}");
    }
}

#[test]
fn the_page_says_the_limits_of_a_tree_and_of_what_a_plugin_is_told() {
    let section = section();
    let tree = format!(
        "A tree may have {MAX_NODES} nodes, {MAX_DEPTH} levels, {} KiB of words in a node and {} KiB in all, and may place {MAX_BLOCKS} blocks.",
        MAX_WORDS / 1024,
        MAX_WORDS_TOTAL / 1024
    );
    assert!(section.contains(&tree), "docs/plugins.md does not say: {tree}");
    let lines = format!("`lines` (a whole number from 1 to {MOST_LINES}, ");
    assert!(section.contains(&lines), "docs/plugins.md does not say: {lines}");
    let told = format!(
        "The subject holds {} KiB of the words of a message, {} KiB of each block, {MAX_BLOCKS} blocks and {MAX_FILES} file names at most. A message of more than {} KiB",
        MAX_TEXT / 1024,
        MAX_BLOCK_TEXT / 1024,
        MAX_MESSAGE / 1024
    );
    assert!(section.contains(&told), "docs/plugins.md does not say: {told}");
}

#[test]
fn the_page_says_the_time_and_the_counts_that_hold_a_plugin() {
    let section = section();
    // The page says "within a minute" and "minutes" in whole numbers, so the code keeps to them.
    assert_eq!(FAULT_WINDOW.as_secs(), 60, "the page says a minute");
    assert_eq!(DOWN_FOR.as_secs() % 60, 0, "the page says whole minutes");
    let asking = format!("A plugin has {} ms to answer for a message. {MOST_ASKED} asks are out at once, {MOST_QUEUED} wait, and the last {KEPT} trees are kept.", WAIT.as_millis());
    assert!(section.contains(&asking), "docs/plugins.md does not say: {asking}");
    let held = format!("A plugin that is late or fails {FAULTS} times within a minute is set aside for {} minutes", DOWN_FOR.as_secs() / 60);
    assert!(section.contains(&held), "docs/plugins.md does not say: {held}");
}

#[test]
fn the_page_says_how_a_plugin_is_chosen_and_registered() {
    let section = section();
    for needle in [
        format!("`{SWITCH} = true` under `[plugin.ID]`"),
        format!("`{}`", crate::plugin_host::messages::SWITCH_TITLE),
        format!("capabilities = [\"{}\"]", crate::plugin_host::messages::PERMISSION),
        format!("api = {API}"),
        format!("function {}(subject)", super::FUNCTION),
        format!("cursio plugin check DIR --call {} --with JSON", super::FUNCTION),
        "`plugins/thread-layouts`".to_string(),
    ] {
        assert!(section.contains(&needle), "docs/plugins.md does not say: {needle}");
    }
}
