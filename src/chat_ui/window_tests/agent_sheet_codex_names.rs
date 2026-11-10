//! The names that Codex's page gives its controls and its lines of words (`agent-sheet-codex-*`), in one list: a script presses and reads them by these
//! names, so a change of one is a decision and is found here before it is found in a script. The files are a throwaway home's and no Codex runs.

use super::agent_sheet::{names, open, resize, said, thread_of};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;

fn codex_names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut found: Vec<String> = names(cx, handle).into_iter().filter(|name| name.starts_with("agent-sheet-codex-")).collect();
    found.sort();
    found.dedup();
    found
}

fn list(rest: &[&str]) -> Vec<String> {
    let mut list: Vec<String> = rest.iter().map(|name| format!("agent-sheet-codex-{name}")).collect();
    list.sort();
    list
}

#[gpui_kit::test]
fn the_names_that_codexs_page_draws_are_these_and_a_row_has_undo_only_after_a_change(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-names");
    home.write(".codex/config.toml", "approval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\nmodel_reasoning_effort = \"high\"\n\n[sandbox_workspace_write]\nnetwork_access = true\n");
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &home);
    let items = vec![setting("mode", "Mode", "mode", "acceptEdits", "Accept Edits"), setting("reasoning_effort", "Reasoning", "thought_level", "high", "High")];
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx))).unwrap();
    resize(cx, handle, 990.0, 1100.0);
    open(cx, handle, &view);
    let at_rest = list(&[
        // A track for each key that has words: the track itself, `Default` and the card's words, and what the Thread uses where a chip stands against the key.
        "approval",
        "approval-default",
        "approval-on-request",
        "approval-never",
        "approval-thread",
        "sandbox",
        "sandbox-default",
        "sandbox-read-only",
        "sandbox-workspace-write",
        "sandbox-danger-full-access",
        "sandbox-thread",
        "effort",
        "effort-default",
        "effort-minimal",
        "effort-low",
        "effort-medium",
        "effort-high",
        "effort-xhigh",
        "effort-thread",
        // The switch.
        "network",
        // The button of the line that names the keys with no control.
        "file",
    ]);
    assert_eq!(codex_names(cx, handle), at_rest);

    // A change gives its row an Undo, and only its row.
    click(cx, handle, "agent-sheet-codex-network");
    let mut changed = at_rest.clone();
    changed.push("agent-sheet-codex-network-undo".to_string());
    changed.sort();
    assert_eq!(codex_names(cx, handle), changed);
    assert!(said(cx, handle, &view).contains("network=Off"), "{}", said(cx, handle, &view));
    // Undo is taken when it is pressed: one step back.
    click(cx, handle, "agent-sheet-codex-network-undo");
    assert_eq!(codex_names(cx, handle), at_rest);
}
