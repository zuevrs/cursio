//! The fold `The rules, one by one` of the group `Allowed` on the page of one agent (`agent_page/allowed.rs`), and the row `Sandbox` beside it: what the person's own settings file says, read and
//! never written. The fold is shut when the page opens; pressed, it lists each rule with what it answers, in the words that are safe to show (`agent_sheet::permissions`), so a secret that a command
//! rule carries is not on the page. The home is a throwaway one: no test reads the home of whoever runs it.

use super::agent_list::scrolled_to;
use super::agent_page::{pick_open, the_page_at};
use super::welcome_settings::narrow;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use serde_json::json;

const SECRET: &str = "FAKE-SECRET-VALUE-0003";

fn page_of(cx: &mut TestAppContext, home: &TestHome, key: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Drawn) {
    let (guard, handle, view) = the_page_at(cx, home.home(), &[], Config::default());
    narrow(cx, handle, 1000.0, 900.0);
    let boxes = pick_open(cx, handle, &view, key);
    (guard, handle, view, boxes)
}

/// The lines that the page says of what is allowed, as a script reads them.
fn said_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, what: &str) -> Vec<String> {
    said(cx, view).lines().filter(|line| line.trim_start().starts_with(what)).map(|line| line.trim().to_string()).collect()
}

#[gpui_kit::test]
fn the_rules_of_a_file_are_behind_a_fold_that_is_shut_and_listed_one_by_one_when_it_is_pressed_with_no_secret_in_them(cx: &mut TestAppContext) {
    let home = TestHome::new("rules-fold");
    home.json(
        ".claude/settings.json",
        &json!({
            "permissions": { "allow": ["Bash(ls:*)", format!("Bash(curl -H {SECRET}:*)")], "deny": ["Read(./.env)"] },
            "sandbox": { "enabled": false },
        }),
    );
    let before = home.snapshot();
    let (_guard, handle, view, boxes) = page_of(cx, &home, "claude");
    assert!(boxes.has("settings-advanced-agent-rules") && boxes.has("agent-page-allowed-own") && boxes.has("agent-page-allowed-sandbox"));
    assert!(!boxes.has("agent-page-rule-0"), "the fold is shut when the page opens: no rule is on it");
    assert!(!said(cx, &view).contains("Bash(ls") && !said(cx, &view).contains("Read(./.env)"), "a rule's words are behind the fold");
    assert_eq!(said_of(cx, &view, "allowed sandbox"), ["allowed sandbox: Off"], "the sandbox is said where the file sets it");

    scrolled_to(cx, handle, &view, "settings-advanced-agent-rules");
    click(cx, handle, "settings-advanced-agent-rules");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-rule-0") && boxes.has("agent-page-rule-1") && boxes.has("agent-page-rule-2") && !boxes.has("agent-page-rule-3"), "{:?}", boxes.0.keys().filter(|name| name.contains("rule")).collect::<Vec<_>>());
    assert_eq!(
        said_of(cx, &view, "allowed rule"),
        ["allowed rule: allow | Bash(ls:*)", "allowed rule: allow | Bash(curl \u{2026})", "allowed rule: deny | Read(./.env)"],
        "each rule with what it answers, and the words of a command that may be a secret left out"
    );
    assert!(boxes.has("agent-page-rules-left-out") && !boxes.has("agent-page-rules-more"), "a note says what the mark stands for, and there is nothing past the most");
    assert!(!said(cx, &view).contains("FAKE-SECRET"), "the secret in a rule stays in the file");
    assert!(boxes.0.keys().all(|name| !name.contains("FAKE-SECRET")));

    // Pressed again, it shuts; open again and another agent picked, the page of the first begins with the fold shut.
    scrolled_to(cx, handle, &view, "settings-advanced-agent-rules");
    click(cx, handle, "settings-advanced-agent-rules");
    assert!(!drawn(cx, handle).has("agent-page-rule-0"));
    scrolled_to(cx, handle, &view, "settings-advanced-agent-rules");
    click(cx, handle, "settings-advanced-agent-rules");
    assert!(drawn(cx, handle).has("agent-page-rule-0"));
    pick_open(cx, handle, &view, "codex");
    let boxes = pick_open(cx, handle, &view, "claude");
    assert!(boxes.has("settings-advanced-agent-rules") && !boxes.has("agent-page-rule-0"), "the page of an agent begins with the fold shut, though it was open when another agent was picked");
    assert_eq!(home.snapshot(), before, "nothing of the agent's files was written, made or taken away");
}

#[gpui_kit::test]
fn the_rules_past_the_most_are_counted_and_a_file_that_does_not_set_the_sandbox_has_no_row_for_it(cx: &mut TestAppContext) {
    let home = TestHome::new("rules-past");
    let allow: Vec<String> = (0..45).map(|n| format!("Bash(tool{} run:*)", n % 3)).collect();
    home.json(".claude/settings.json", &json!({ "permissions": { "allow": allow } }));
    let (_guard, handle, view, boxes) = page_of(cx, &home, "claude");
    assert!(boxes.has("settings-advanced-agent-rules") && !boxes.has("agent-page-allowed-sandbox"), "a file that does not set the sandbox has no row for it: it may be set for a project elsewhere");
    scrolled_to(cx, handle, &view, "settings-advanced-agent-rules");
    click(cx, handle, "settings-advanced-agent-rules");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-rule-39") && !boxes.has("agent-page-rule-40"), "the first forty are listed");
    assert!(boxes.has("agent-page-rules-more") && !boxes.has("agent-page-rules-left-out"), "the five past them are counted, and every rule here is told whole");
    assert_eq!(said_of(cx, &view, "allowed rule").len(), 40);
}

#[gpui_kit::test]
fn a_file_with_no_rule_draws_no_fold_and_nor_does_an_agent_whose_card_has_no_place_for_its_rules(cx: &mut TestAppContext) {
    let home = TestHome::new("rules-none");
    home.json(".claude/settings.json", &json!({ "model": "opus", "permissions": { "allow": [] } }));
    let (_guard, handle, view, boxes) = page_of(cx, &home, "claude");
    assert!(!boxes.has("settings-advanced-agent-rules") && !boxes.has("agent-page-allowed-sandbox"), "no rule, no fold: {:?}", boxes.0.keys().filter(|name| name.contains("allowed") || name.contains("rule")).collect::<Vec<_>>());
    assert!(said_of(cx, &view, "allowed rule").is_empty() && said_of(cx, &view, "allowed sandbox").is_empty());
    // An agent whose card has no place for its rules has no fold either.
    let boxes = pick_open(cx, handle, &view, "codex");
    assert!(!boxes.has("settings-advanced-agent-rules"), "Codex's own screen lists its rules: {:?}", boxes.0.keys().filter(|name| name.contains("rule")).collect::<Vec<_>>());
}
