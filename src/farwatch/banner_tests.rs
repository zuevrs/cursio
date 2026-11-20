//! What a login says before the answer of `cursio ps --json`: the answer is the list that can be read, wherever in what was said it begins. A line of a banner or of a shell's
//! rc that begins with a bracket (`[INFO] ...`, `[nvm] ...`) opens no list, and must not make the whole computer unreadable.

use super::*;

const ANSWER: &str = "[\n  {\"pane\": 4, \"name\": \"api\", \"program\": \"claude\", \"folder\": \"/home/me/api\", \"exited\": null, \"state\": \"waiting\", \"message\": \"Run it?\"}\n]\n";

#[test]
fn a_line_of_the_login_that_begins_with_a_bracket_is_not_the_answer() {
    for banner in [
        "[INFO] loaded the profile\n",
        "Welcome to devbox\n[sudo] the cache is cold\nLast login: never\n",
        "[nvm] using node 20\n[conda] base\n",
        "[1/3]\n[2/3]\n[3/3]\n",
        "  [ok]\n",
        "[1]\n",
    ] {
        let said = format!("{banner}{ANSWER}Bye\n");
        let rows = parse(&said).unwrap_or_else(|why| panic!("{banner:?} before the answer: {why}"));
        assert_eq!(rows.len(), 1, "{banner:?}");
        assert_eq!((rows[0].pane, rows[0].state), (4, Some(AgentState::Waiting)), "{banner:?}");
    }
}

#[test]
fn an_answer_that_cannot_be_read_is_still_told_by_its_own_words() {
    // Where no list can be read, what is said of it is what the first one says, as it always was.
    assert!(parse("[INFO] no panes today\nBye\n").unwrap_err().contains("cannot be read"));
    assert!(parse("[{\"program\": \"zsh\"}]\n[also junk\n").unwrap_err().contains("no number"));
    assert_eq!(parse("Welcome\nBye\n").unwrap_err(), "it did not say what panes it has");
    assert_eq!(parse("").unwrap_err(), "it did not say what panes it has");
}
