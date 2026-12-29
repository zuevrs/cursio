//! A Return ends a line as a new line does, for the shell that is given the line and for the cap that reads it. The starts that the command line judges alone (`--machine`, whose server is
//! sent no parent, and `worktree new --agent`) are read by `check_helper_power`, which took a Return for a blank: a comment that a `#` began ran on over it, and the agent that stood after it was no
//! part of what the start asked for (`server_power_cr_tests.rs` is the server's side of it).

use super::*;

#[test]
fn a_start_is_refused_whichever_line_end_the_agent_stands_after() {
    // The number is one that no server has, so the Manager cannot be seen: an agent that cannot be read, which is Safe.
    for before in ["echo hi # a comment", "cursio acp --name x", "cd work"] {
        for end in ["\n", "\r", "\r\n"] {
            let line = format!("{before}{end}claude --dangerously-skip-permissions\r");
            let said = check_helper_power(Some(4_000_000_000), &[line.as_str()]);
            assert!(said.as_ref().is_err_and(|said| said.starts_with("refused:")), "a start of {line:?} was let through: {said:?}");
        }
    }
}

#[test]
fn a_start_that_asks_for_nothing_more_is_let_through_with_any_line_end() {
    for end in ["\n", "\r", "\r\n"] {
        let line = format!("echo hi # a comment{end}cargo test\r");
        assert_eq!(check_helper_power(Some(4_000_000_000), &[line.as_str()]), Ok(()), "{line:?}");
    }
}
