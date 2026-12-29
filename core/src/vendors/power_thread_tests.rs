//! What a Thread may do NOW as the window that holds it reads it (`level_now_by`, build137 t3, a Thread that goes on by itself at a limit's
//! reset): the line its pane was started with, which is a line of the shell, and the mode it says it is in. It is the reading of a Manager
//! (`power_now_tests.rs`) for a line and not for the words of a process: the mode of a card's row takes the place of the start words, Cursio's own
//! `--approve all` is `Full` whatever the mode says, and a line that names no agent of a card is `Unknown`, which no caller may take for low.

use super::power::*;

/// A Thread's line as the pane has it: `cursio acp`, its own words, and the agent behind the `--`.
fn thread(approve: Option<&str>, agent: &str) -> String {
    let approve = approve.map(|value| format!(" --approve {value}")).unwrap_or_default();
    format!("\"$CURSIO_BIN\" acp --name \"Claude Code\"{approve} -- {agent}")
}

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

#[test]
fn a_thread_that_was_started_plainly_is_what_its_card_says_and_its_mode_is_what_it_may_do_now() {
    let line = thread(None, CLAUDE);
    // Mended to the NEW fact (build224): a Thread that was told no mode begins in `auto` (the adapter 0.101.0), so the words it was started with say `Edits`
    // (`PowerTable::bare`) and no more `Safe`; a mode that is heard is what it may do now, as it was.
    assert_eq!(level_now_by(&line, None), Level::Edits, "no mode heard: the words it was started with");
    assert_eq!(level_now_by(&line, Some("default")), Level::Safe);
    assert_eq!(level_now_by(&line, Some("plan")), Level::Safe);
    assert_eq!(level_now_by(&line, Some("acceptEdits")), Level::Edits, "the person moved it to a mode that changes files without asking");
    assert_eq!(level_now_by(&line, Some("bypassPermissions")), Level::Full, "and to the one that asks nothing");
    assert_eq!(level_now_by(&line, Some("a-mode-no-card-names")), Level::Edits, "a mode that no row names is not guessed: the words decide");
}

#[test]
fn the_mode_takes_the_place_of_the_words_and_never_the_higher_of_the_two_but_cursios_own_approve_all_stands() {
    let wide = thread(None, "claude --dangerously-skip-permissions");
    assert_eq!(level_now_by(&wide, None), Level::Full, "started wide");
    assert_eq!(level_now_by(&wide, Some("plan")), Level::Safe, "put in the mode that only reads: it may only read now");
    // Cursio answers every ask of the agent for such a Thread, so no mode of the agent's own lowers it.
    let all = thread(Some("all"), CLAUDE);
    assert_eq!(level_now_by(&all, None), Level::Full);
    assert_eq!(level_now_by(&all, Some("plan")), Level::Full);
    let ask = thread(Some("ask"), CLAUDE);
    // (Mended to the NEW fact, build224: the agent's own start is `auto` now, which is `Edits`; an approval that asks adds nothing to it.)
    assert_eq!(level_now_by(&ask, None), Level::Edits, "an approval that asks is no more than the agent's own start");
}

#[test]
fn a_line_that_names_no_agent_of_a_card_is_unknown_and_so_is_nothing() {
    for line in ["", "   ", "/bin/zsh -l", "\"$CURSIO_BIN\" acp --name \"X\" -- some-agent-nobody-wrote-a-card-for", "ls -la | wc -l"] {
        assert_eq!(level_now_by(line, None), Level::Unknown, "{line:?}");
        assert_eq!(level_now_by(line, Some("plan")), Level::Unknown, "a mode says nothing of an agent that is not known: {line:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_thread_started_in_a_shell_line_is_read_as_the_thread_it_is() {
    let wrapped = format!("sh -c '{}'", thread(None, CLAUDE).replace('\'', ""));
    assert_eq!(level_now_by(&wrapped, Some("acceptEdits")), Level::Edits);
    let after_a_folder = format!("cd /work && {}", thread(None, CLAUDE));
    // (Mended to the NEW fact, build224: a Thread that was told no mode is `Edits` by its words.)
    assert_eq!(level_now_by(&after_a_folder, None), Level::Edits);
    // The highest of what the commands of a line read as: a line that starts two agents is as wide as the wider.
    let two = format!("{}; {}", thread(None, CLAUDE), thread(Some("all"), CLAUDE));
    assert_eq!(level_now_by(&two, None), Level::Full);
}

#[test]
fn it_is_the_reading_of_a_manager_for_the_words_of_the_same_line() {
    // A line that is one command reads the same as the words of that command do for a Manager: the window and the server never disagree.
    for (line, mode) in [
        ("claude --dangerously-skip-permissions", Some("plan")),
        ("claude --dangerously-skip-permissions", None),
        ("claude", Some("acceptEdits")),
        ("codex --full-auto", Some("read-only")),
        ("codex", None),
    ] {
        let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        let manager = reading_of(&words, mode).map(|reading| reading.level).unwrap();
        assert_eq!(level_now_by(line, mode), manager, "{line} in {mode:?}");
    }
}
