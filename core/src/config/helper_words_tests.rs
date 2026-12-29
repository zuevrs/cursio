//! The words of the config that Cursio writes for a person, and of the comments over the settings that limit what an agent may start, say helpers and the cap on
//! agents each (b338, fix98 p3), never "child panes" or an "orchestration cap". The comment over `[orchestration]` in the template was mended by b282
//! (`1ddc4482`, `cap_words_tests.rs` pins it as the template's text); what is read here is the FILE that a person gets, all of it, and the doc comment over
//! `enabled`, which still said "child panes or subagents" and is what whoever writes the next line of the template reads first. The keys `max_children` and
//! `[orchestration]` are the machinery and stay.

use super::*;

#[test]
fn a_config_file_that_is_made_afresh_says_helpers_and_not_children_or_orchestration_caps_in_all_of_it() {
    let dir = std::env::temp_dir().join(format!("cursio-config-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("cursio").join("config.toml");
    assert!(ensure_config_file_at(&path).unwrap(), "the file was not made");
    let written = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let lower = written.to_lowercase().replace("max_children", "");
    for old in ["child", "orchestration cap", "orchestration limit"] {
        assert!(!lower.contains(old), "the file that a person gets says `{old}`");
    }
    // What it says instead is read back from the file, not from the constant: workers, at work, and the second ceiling. Mended to the new fact (the word for an agent that a Manager starts is `workers`).
    let at = written.find("# [orchestration]").expect("the file has the table");
    let over: Vec<&str> = written[..at].lines().rev().take_while(|line| line.starts_with('#')).collect();
    let over = over.into_iter().rev().collect::<Vec<_>>().join("\n");
    assert!(over.contains("workers") && over.contains("at work") && over.contains("four times") && over.contains("64"), "{over}");
}

#[test]
fn the_doc_comments_of_the_config_say_helpers_where_they_said_child_panes() {
    // The source of this file, read as text: every comment of it, `//`, `///` and `//!`. The words of the test files are not read here, so this file
    // may name the old ones.
    let source = crate::testkit::tree::read("core/src/config.rs");
    for (at, line) in source.lines().enumerate().filter(|(_, line)| line.trim_start().starts_with("//")) {
        let lower = line.to_lowercase();
        for old in ["child pane", "orchestration cap", "orchestration limit"] {
            assert!(!lower.contains(old), "config.rs:{} still says `{old}`: {line}", at + 1);
        }
    }
    assert!(source.contains("/// Whether an agent in a pane may start helpers: other agents, in panes of their own."), "the doc over `enabled`");
}
