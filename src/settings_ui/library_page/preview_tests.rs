//! What the card of a change that is looked at says before Apply (P3-8 of the third audit): what will happen to the person's agent in
//! one sentence, with the report of the dry run (the exact paths) behind a Details press, and not the report alone.

use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn fine(lines: &[&str]) -> Vec<(String, bool)> {
    lines.iter().map(|line| (line.to_string(), false)).collect()
}

const LINK: [&str; 3] = [
    "dry run: nothing is written",
    "Claude Code: would link ~/.claude/skills/review -> /private/tmp/cursio/library/skills/review",
    "files it would write, make or take away (1)",
];

#[test]
fn a_change_of_one_thing_for_one_agent_is_said_as_a_sentence_in_the_words_of_the_window() {
    // MENDED to the new words: a link is said as a link, and a taking back says what is taken from whom, with no `Nothing else changes` after either.
    let give = args(&["install", "skill", "review", "--agent", "claude"]);
    assert_eq!(
        preview_sentence(&give, &fine(&LINK), true).as_deref(),
        Some("Claude Code will be given the skill review as a link.")
    );
    // The kinds that are not made as a link say no more than is known: who gets what.
    assert_eq!(
        preview_sentence(&args(&["install", "server", "docs", "--agent", "codex"]), &fine(&["Codex: would add the server docs"]), true).as_deref(),
        Some("Codex will be given the MCP server docs. Nothing else changes.")
    );
    assert_eq!(
        preview_sentence(&args(&["install", "prompt", "triage", "--agent", "claude"]), &fine(&["Claude Code: would write a file"]), true).as_deref(),
        Some("Claude Code will be given the prompt triage. Nothing else changes.")
    );
    assert_eq!(
        preview_sentence(&args(&["uninstall", "skill", "review", "--agent", "claude"]), &fine(&["Claude Code: would take away the link ~/.claude/skills/review"]), true).as_deref(),
        Some("The skill review will be taken back from Claude Code.")
    );
    assert_eq!(preview_sentence(&give, &fine(&["dry run: nothing is written", "nothing would be written"]), false).as_deref(), Some("Nothing would change."));
}

#[test]
fn a_change_with_a_refusal_in_it_and_the_taking_in_of_everything_keep_their_lines() {
    let give = args(&["install", "skill", "review", "--agent", "claude"]);
    let refused = vec![("Claude Code: ~/.claude/skills/review is a folder of its own, and is left alone".to_string(), true)];
    assert_eq!(preview_sentence(&give, &refused, false), None, "a sentence that says all is well is not said over a refusal");
    assert_eq!(preview_sentence(&args(&["import"]), &fine(&LINK), true), None, "the taking in of what the agents have has no one sentence");
    assert_eq!(preview_sentence(&args(&["install", "skill", "review", "--agent", "nobody"]), &fine(&LINK), true), None);
}

#[gpui_kit::test]
fn the_card_says_the_sentence_and_the_paths_are_behind_details(cx: &mut TestAppContext) {
    let home = std::env::temp_dir().join(format!("cursio-library-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a home to read");
    set_test_library_home(Some(home.clone()));
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let give = args(&["install", "skill", "review", "--agent", "claude"]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let lines = fine(&LINK);
            let sentence = preview_sentence(&give, &lines, true);
            view.library.details = false;
            view.library.preview = Some(Preview { title: "Give the skill review to Claude Code".to_string(), args: give.clone(), lines, changes: true, sentence });
            cx.notify();
        })
    })
    .expect("the window is open");
    let shut = drawn(cx, handle);
    assert!(shut.has("library-preview-sentence") && shut.has("library-details") && shut.has("library-apply"), "the sentence, Details and Apply are drawn");
    let seen = said(cx, &view);
    assert!(
        seen.contains("library preview says: Claude Code will be given the skill review as a link. (details behind a press)"),
        "{seen}"
    );

    // The report of the dry run is under Details, and not in view before: it takes room, and Apply moves down by it.
    let apply_shut = shut.at("library-apply").y;
    click(cx, handle, "library-details");
    let open = drawn(cx, handle);
    assert!(open.at("library-apply").y > apply_shut + 30.0, "the three lines of the report make the card taller: {apply_shut} -> {}", open.at("library-apply").y);
    assert!(said(cx, &view).contains("(details shown)"));
    click(cx, handle, "library-details");
    let again = drawn(cx, handle).at("library-apply").y;
    assert!(same_height(again, apply_shut), "Details shuts it again: {apply_shut} -> {again}");

    set_test_library_home(None);
    let _ = std::fs::remove_dir_all(&home);
}

/// The card is back where it was, to a point (the page's own scroll rounds to the pixel).
fn same_height(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.5
}
