//! The clause that the line under `Starting` adds when the Mac is busy (`busy_clause`): a start that has said nothing for what its card calls a typical wait is most often a start
//! on a machine that has more to do than it can, and the one-minute load says so for nothing. `is_busy` and `busy_words` are plain functions of a number and a count of cores;
//! the load of the machine that runs the test is never read (`load_in_test` says what it is, and says nothing by default).

use super::*;

const ASKED: &str = "It has not answered yet.";
const DOOR: &str = "Its Terminal may show why.";

/// The command that a pane keeps for a Thread of `who` run by `program`, as `Product::chat` writes it.
fn pane(who: &str, program: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- {program}")
}

#[test]
fn a_mac_is_busy_above_one_and_a_half_times_its_cores_and_not_at_them() {
    // 10 cores: 15 is exactly one and a half times, which is not above it.
    assert!(!is_busy(15.0, 10));
    assert!(is_busy(15.1, 10));
    assert!(is_busy(16.0, 10));
    assert!(!is_busy(4.7, 10), "an ordinary load");
    assert!(!is_busy(0.0, 10));
    assert!(is_busy(3.1, 2));
    assert!(!is_busy(3.0, 2));
}

#[test]
fn a_load_that_is_no_number_and_a_machine_with_no_cores_say_nothing() {
    assert!(!is_busy(f64::NAN, 10));
    assert!(!is_busy(f64::INFINITY, 10));
    assert!(!is_busy(f64::NEG_INFINITY, 10));
    assert!(!is_busy(100.0, 0), "no cores is a count that was not read, not a machine that cannot cope");
    assert!(!is_busy(-3.0, 10));
}

#[test]
fn the_words_say_the_load_as_a_whole_number() {
    assert_eq!(busy_words(16.0), "The Mac is busy (load 16)");
    assert_eq!(busy_words(16.4), "The Mac is busy (load 16)");
    assert_eq!(busy_words(16.5), "The Mac is busy (load 17)");
    assert_eq!(busy_words(103.2), "The Mac is busy (load 103)");
}

#[test]
fn a_busy_mac_gets_one_clause_before_the_door_and_after_the_download() {
    let _load = load_in_test(16.4, 10);
    assert_eq!(silent_words("Claude Code", None, true), format!("{ASKED} The Mac is busy (load 16). {DOOR}"));
    // The download is what the launcher may still be doing; the Mac is what it may be waiting for: the line names them in that order, then the way to the Terminal.
    let npx = pane("Claude Code", "npx -y @agentclientprotocol/claude-agent-acp");
    assert_eq!(silent_words("Claude Code", Some(&npx), true), format!("{ASKED} npx may still be downloading it. The Mac is busy (load 16). {DOOR}"));
    // An agent that has no Terminal of its own to name has the clause and no door.
    assert_eq!(silent_words("A program of its own", None, true), format!("{ASKED} The Mac is busy (load 16)."));
}

#[test]
fn a_mac_that_is_not_busy_leaves_the_line_as_it_was() {
    for (load, cores) in [(15.0, 10), (4.7, 10), (0.0, 8), (3.0, 2)] {
        let _load = load_in_test(load, cores);
        assert_eq!(silent_words("Claude Code", None, true), format!("{ASKED} {DOOR}"), "load {load} on {cores} cores");
    }
    // And one that does not say what it is at all (`load_now` is none): no clause, the same as the default of every other test of the line.
    assert_eq!(silent_words("Claude Code", None, true), format!("{ASKED} {DOOR}"));
}

#[test]
fn an_agent_that_runs_on_another_computer_does_not_get_this_mac_load() {
    let _load = load_in_test(40.0, 10);
    // The load that is read is this Mac's: it says nothing of the computer that the agent is on, and the door to its Terminal is there wherever the program is.
    assert_eq!(silent_words("Claude Code", None, false), format!("{ASKED} {DOOR}"));
}

#[test]
fn the_words_of_a_card_that_knows_why_stay_the_card_s_alone() {
    let _load = load_in_test(40.0, 10);
    // OpenCode's card says why it is silent whatever the machine does; a version that is known not to work says what to do about it. Neither is followed by a clause that is
    // true of any agent.
    let opencode = pane("OpenCode", "opencode acp");
    let words = silent_words("OpenCode", Some(&opencode), true);
    assert!(!words.contains("busy"), "{words}");
    assert_eq!(silent_words_for("pi", None, true, Some("Replace it.")), "Replace it.");
}
