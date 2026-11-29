//! A start by a profile asks for the power of its mode (build150 t2, research31d R10). A profile's line is `cursio acp --mode ID -- AGENT`, and the
//! mode is read in the card of the agent that follows (`power.mode_power`, the table that a Manager's own mode is read from), so that
//! `Server::check_power` holds a helper that starts in a wide mode to its Manager's power by the one rule and the one table, with no check of its own.
//! Pure, like `power_new_flags_tests.rs`: no pane, no process.

use super::power::*;

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";
const CODEX: &str = "npx -y @agentclientprotocol/codex-acp@2.12.1";

/// A Thread's line as the window and `agent start` write it, with the mode a profile puts in it (none: as it was).
fn line(mode: Option<&str>, agent: &str) -> String {
    match mode {
        Some(mode) => format!("\"$CURSIO_BIN\" acp --name 'Review' --mode {mode} -- {agent}"),
        None => format!("\"$CURSIO_BIN\" acp --name 'Review' -- {agent}"),
    }
}

#[test]
fn a_thread_started_in_a_mode_asks_for_what_the_card_says_that_mode_allows() {
    // (the agent, the mode id as it writes it, what the card says it allows): the rows of `power.mode_power`, one by one.
    let table = [
        (CLAUDE, "default", Level::Safe),
        (CLAUDE, "plan", Level::Safe),
        (CLAUDE, "dontAsk", Level::Safe),
        (CLAUDE, "acceptEdits", Level::Edits),
        (CLAUDE, "auto", Level::Edits),
        (CLAUDE, "bypassPermissions", Level::Full),
        (CODEX, "read-only", Level::Safe),
        (CODEX, "auto", Level::Edits),
        (CODEX, "full-access", Level::Full),
    ];
    for (agent, mode, wanted) in table {
        let said = line(Some(mode), agent);
        assert_eq!(asked_by(&said), wanted, "{said}");
        // What it may do is never below what it asked: a helper that asks for edits is given a Worktree of its own (`helper_worktree.rs`).
        assert!(!asked_by(&said).above(level_by(&said)), "{said}");
    }
    // Claude's card starts at Safe, so for it the two are the same.
    assert_eq!(level_by(&line(Some("bypassPermissions"), CLAUDE)), Level::Full);
    assert_eq!(level_by(&line(Some("plan"), CLAUDE)), Level::Safe);
}

#[test]
fn a_mode_that_the_card_does_not_name_asks_for_nothing_and_is_never_guessed_at() {
    let plain = asked_by(&line(None, CLAUDE));
    // Mended to the NEW fact (build224): a Thread that was told no mode begins in `auto` (the adapter 0.101.0), so its plain start asks for `Edits` and not `Safe`
    // (`PowerTable::bare`). A mode that no row names names no mode: the near spelling below is read as the plain start is, and no more as one at the floor.
    assert_eq!(plain, Level::Edits);
    // Codex's id in Claude's card, and the other way round: a mode is read in the card of the agent that has it.
    assert_eq!(asked_by(&line(Some("full-access"), CLAUDE)), plain);
    assert_eq!(asked_by(&line(Some("bypassPermissions"), CODEX)), asked_by(&line(None, CODEX)));
    // The id is compared whole and with its case: a near one is not it (and `cursio acp` asks the agent for the id word for word, so a near one is
    // not started in either: `acp/tests/profile_start.rs`).
    assert_eq!(asked_by(&line(Some("BYPASSPERMISSIONS"), CLAUDE)), plain);
    // A mode that the card names and says nothing of (omp's `default`) adds nothing either.
    assert_eq!(asked_by(&line(Some("default"), "omp --mode rpc")), asked_by(&line(None, "omp --mode rpc")));
}

#[test]
fn only_the_mode_that_cursio_is_told_counts_and_not_the_agents_own_word_after_the_dashes() {
    // After the `--` the words are the agent's: its own `--mode` is its own, as omp's `--mode rpc` is, and is read by its card as it always was.
    assert_eq!(asked_by(&format!("\"$CURSIO_BIN\" acp -- {CLAUDE} --mode bypassPermissions")), asked_by(&line(None, CLAUDE)));
    // Two of Cursio's own: the last one is the one that stands, as the option reads them.
    assert_eq!(asked_by(&format!("cursio acp --mode bypassPermissions --mode plan -- {CLAUDE}")), Level::Safe);
    assert_eq!(asked_by(&format!("cursio acp --mode plan --mode bypassPermissions -- {CLAUDE}")), Level::Full);
}

#[test]
fn the_mode_and_the_words_of_a_line_join_and_each_start_of_a_line_has_its_own_mode() {
    // The higher of the two: a mode that allows less does not take a flag's power away from the line (it is never lowered for the person).
    assert_eq!(asked_by(&format!("cursio acp --mode plan -- {CLAUDE} --dangerously-skip-permissions")), Level::Full);
    assert_eq!(asked_by(&format!("cursio acp --approve all --mode plan -- {CLAUDE}")), Level::Full);
    // Two starts in one line: the mode belongs to the start that says it.
    assert_eq!(asked_by(&format!("cursio acp --mode bypassPermissions -- {CLAUDE} && cursio acp -- {CLAUDE}")), Level::Full);
    // Mended to the NEW fact (build224): the first start of this line names no mode, so it begins in `auto` and asks for `Edits`; the second is the one at `plan`.
    assert_eq!(asked_by(&format!("cursio acp -- {CLAUDE} && cursio acp --mode plan -- {CLAUDE}")), Level::Edits);
    assert_eq!(asked_by(&format!("cursio acp --mode default -- {CLAUDE} && cursio acp --mode plan -- {CLAUDE}")), Level::Safe);
    assert_eq!(asked_by_all([line(Some("plan"), CLAUDE).as_str(), line(Some("acceptEdits"), CLAUDE).as_str()]), Level::Edits);
}
