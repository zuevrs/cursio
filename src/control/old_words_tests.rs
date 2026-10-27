//! What `cursio` says of what an agent started, in the usage, the skill an agent is given and the notes under the exit codes: "helpers" and "the cap on
//! agents each", never the older "child panes" and "orchestration caps" (b318, fix95 p3). The window calls an agent that another started a helper,
//! and the setting that limits how many one may have at work is Agents each. The commands, the flags, the exit codes and the JSON keys are as they
//! were (`cursio whoami --json` still has `child_panes`): only the words around them changed.

use super::*;

/// A text as it reads when its lines are joined, so that a phrase that wraps at the end of a line is found.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_usage_the_skill_and_the_notes_say_helpers_and_the_cap_on_agents_each() {
    for (what, text) in [("usage", USAGE), ("skill", SKILL_MARKDOWN), ("notes", NOTES)] {
        let lower = flat(text).to_lowercase();
        assert!(!lower.contains("child pane"), "the {what} still says child panes");
        assert!(!lower.contains("orchestration cap"), "the {what} still says orchestration caps");
    }
    assert!(flat(USAGE).contains("end a pane (with --subtree: and its helpers)"), "{}", flat(USAGE));
    let skill = flat(SKILL_MARKDOWN);
    for fact in [
        "Respect a refusal by the cap on agents each (exit code `5`, `refused:`)** and report it to the user instead of retrying around it.",
        "its name, task, parent pane, helpers, subagent depth, and what is left of the cap on agents each.",
        "`5` = `refused` (the cap on agents each, idempotence conflict,",
    ] {
        assert!(skill.contains(fact), "the skill does not say {fact:?}");
    }
    assert!(flat(NOTES).contains("5 refused (by the cap on agents each, by an idempotence mismatch,"), "{}", flat(NOTES));
}
