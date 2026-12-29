//! The words of a refusal that the MODE of the Manager decided (build76 w3, backlog b198): the sentence it always was, with the Manager named by the mode
//! it is in now instead of "has less", in the words of the agent's own menu. A refusal that the start words decided keeps its old words to the letter
//! (`power_tests.rs`, `server_power_tests.rs` and `control/helper_power_tests.rs` pin them). The reading itself is `power_now_tests.rs`.

use super::power::*;
use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// A refusal that the start words decided.
fn old(asked: &str, name: &str) -> String {
    format!("refused: a worker does not get more power than its Manager: it asked {asked} and {name} has less; ask the user to start it")
}

/// A refusal that the mode of the Manager decided.
fn by_mode(asked: &str, name: &str, mode: &str) -> String {
    format!("refused: a worker does not get more power than its Manager: it asked {asked} and {name} is in {mode} mode, which has less; ask the user to start it")
}

#[test]
fn a_refusal_that_the_mode_decided_says_the_mode_in_the_words_of_the_agents_own_menu() {
    let wide = words("claude --dangerously-skip-permissions");
    for (asked, said) in [(Level::Full, "for full access"), (Level::Edits, "to change files without asking")] {
        assert_eq!(verdict_in(asked, "lead", Some(&wide), Some("plan")), Err(by_mode(said, "lead", "plan")));
    }
    // The agent's own name for it, and not the id that a program writes: `accept edits`, not `acceptEdits`.
    let plain = words("claude");
    assert_eq!(verdict_in(Level::Full, "pane 7", Some(&plain), Some("acceptEdits")), Err(by_mode("for full access", "pane 7", "accept edits")));
    assert_eq!(verdict_in(Level::Full, "lead", Some(&plain), Some("dontAsk")), Err(by_mode("for full access", "lead", "don't ask")));
    // fix130, g1: `auto` is a row, worded as the agent's own menu words it (`Auto`), and is never read as the bypass.
    assert_eq!(verdict_in(Level::Full, "lead", Some(&plain), Some("auto")), Err(by_mode("for full access", "lead", "auto")));
    assert_eq!(verdict_in(Level::Full, "lead", Some(&plain), Some("default")), Err(by_mode("for full access", "lead", "default")));
    let codex = words("codex");
    assert_eq!(verdict_in(Level::Full, "lead", Some(&codex), Some("workspace-write")), Err(by_mode("for full access", "lead", "workspace access")));
    assert_eq!(verdict_in(Level::Full, "lead", Some(&codex), Some("agent")), Err(by_mode("for full access", "lead", "auto review")));
    assert_eq!(verdict_in(Level::Full, "lead", Some(&codex), Some("read-only")), Err(by_mode("for full access", "lead", "read only")));
}

#[test]
fn a_refusal_that_the_words_decided_keeps_its_old_words_to_the_letter() {
    // No mode heard, a mode that no row names, and a mode that says nothing of power: the words decided, and the sentence is the one it always was.
    let cases: [(&str, Option<&str>); 6] = [
        ("claude", None),
        // `manual`, and not `auto`, which has a row since fix130 (g1): Claude Code's word for `default`, and no id of the adapter.
        ("claude", Some("manual")),
        ("claude", Some("")),
        ("cursor-agent", Some("agent")),
        ("opencode", Some("build")),
        ("omp", Some("default")),
    ];
    for (line, mode) in cases {
        assert_eq!(verdict_in(Level::Full, "lead", Some(&words(line)), mode), Err(old("for full access", "lead")), "{line} {mode:?}");
    }
    // A Manager that cannot be read counts Safe and has no mode to name, whatever mode it is said to be in.
    assert_eq!(verdict_in(Level::Full, "lead", None, Some("plan")), Err(old("for full access", "lead")));
    assert_eq!(verdict_in(Level::Full, "lead", Some(&words("zsh")), Some("plan")), Err(old("for full access", "lead")));
    // And the old function, which has no mode to give, says the old words.
    assert_eq!(verdict(Level::Full, "lead", Some(&words("claude"))), Err(old("for full access", "lead")));
}

#[test]
fn every_mode_that_can_decide_a_refusal_is_named_in_plain_words_and_never_by_its_id() {
    let mut named = 0;
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let manager = words(card.binaries.first().expect("an agent has a program"));
        for row in card.power.mode_power {
            // A row that says `Safe` or `Edits` refuses a helper that asks for more than it; one at `Full` or `Unknown` refuses nothing.
            let asked = match row.level {
                Level::Safe => Level::Edits,
                Level::Edits => Level::Full,
                Level::Full | Level::Unknown => continue,
            };
            let said = verdict_in(asked, "lead", Some(&manager), Some(row.id)).expect_err("a helper that asks for more than the mode has is refused");
            assert_eq!(said, by_mode(asked.asked_words(), "lead", row.name), "{}: {row:?}", card.key);
            assert!(said.is_ascii() && !said.contains("os error"), "{said}");
            if row.id != row.name {
                assert!(!said.contains(row.id), "{}: the refusal names the id that a program writes: {said}", card.key);
            }
            named += 1;
        }
    }
    assert!(named >= 14, "the table has at least fourteen rows that can refuse: {named}");
}
