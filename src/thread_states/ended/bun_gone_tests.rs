//! A Thread whose program is a script that Bun runs (omp) and whose Bun is not there says so (`says_no_bun`, `stopped_line`, `plan::bun_words`): where it said only `omp stopped (exit code 127)`, with
//! the cause behind `Details`. The lines are what the launchers of a Mac, GNU, dash, bash and zsh print for a program they were asked for and did not find (the ones that `says_no_node` is pinned with, with
//! `bun` in them); no program runs here. The real line that omp prints with no Bun on the PATH is owed (a run with a scratch PATH), and the table below is what to extend when it is seen.

use super::*;

fn said(line: &str) -> Vec<String> {
    vec![line.to_string()]
}

#[test]
fn the_words_of_a_launcher_that_found_no_bun_are_read_and_a_missing_file_or_another_program_is_not() {
    for line in [
        "env: bun: No such file or directory",
        "/usr/bin/env: \u{2018}bun\u{2019}: No such file or directory",
        "sh: 1: bun: not found",
        "bash: line 1: bun: command not found",
        "zsh: command not found: bun",
    ] {
        assert!(says_no_bun(&said(line)), "{line}");
        assert!(!says_no_node(&said(line)), "{line}: a missing Bun is no missing Node.js");
    }
    for line in [
        "Error: ENOENT: no such file or directory, open '/home/me/.bun/install/global/x/index.js'",
        "bun: unknown option: --foo",
        "error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: bun upgrade",
        "error: Cannot find module 'bunyan'",
        "env: node: No such file or directory",
        "bunx: not found",
    ] {
        assert!(!says_no_bun(&said(line)), "{line}");
    }
    assert!(says_no_node(&said("env: node: No such file or directory")), "the Node.js lines are read as they were");
}

#[test]
fn the_band_of_a_program_that_ended_for_lack_of_bun_says_that_bun_was_not_found_and_other_ends_keep_their_line() {
    let ended = Ended { code: Some(127), why: Why::Stopped };
    let env = said("env: bun: No such file or directory");
    let told = stopped_line("omp", &ended, &env);
    assert_eq!(told, crate::welcome::plan::bun_words("omp"), "one sentence, made in one place");
    assert!(told.contains("Bun") && told.contains("omp"), "it names the program that is missing and the agent: {told}");
    assert_ne!(told, ended_line("omp", Some(127), Why::Stopped), "and says more than the end that was said before");
    assert_eq!(stopped_line("", &ended, &env), crate::welcome::plan::bun_words("the agent"));
    // The same end with nothing printed, with another code, or that is another kind of end keeps its line.
    assert_eq!(stopped_line("omp", &ended, &[]), ended_line("omp", Some(127), Why::Stopped));
    let other = Ended { code: Some(1), why: Why::Stopped };
    assert_eq!(stopped_line("omp", &other, &env), ended_line("omp", Some(1), Why::Stopped));
    let not_there = Ended { code: Some(127), why: Why::NotInstalled };
    assert_eq!(stopped_line("omp", &not_there, &env), ended_line("omp", Some(127), Why::NotInstalled));
    // A Node.js that is missing is still said as it was, and a Bun that is too old is no missing one.
    let node = said("env: node: No such file or directory");
    assert_eq!(stopped_line("Claude Code", &ended, &node), crate::welcome::plan::node_words(&["Claude Code"]));
    let old = said("error: Bun runtime must be >= 1.4.4 (found v1.3.14). Please upgrade: bun upgrade");
    assert_eq!(stopped_line("omp", &ended, &old), ended_line("omp", Some(127), Why::Stopped));
}
