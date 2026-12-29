//! `--unspoken`, which the line that brings a Thread back carries when the Thread's own record says that nobody spoke in the session: it belongs to `--resume` and takes no word.

use crate::acp::{parse_args, walk_options};

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_word_goes_with_a_session_that_is_gone_back_to_and_takes_no_word_of_its_own() {
    let said = parse_args(&words("--resume old --unspoken -- omp"), false, false, 80).expect("a line");
    assert_eq!((said.resume.as_deref(), said.unspoken), (Some("old"), true));
    let plain = parse_args(&words("--resume old -- omp"), false, false, 80).expect("a line");
    assert!(!plain.unspoken, "a session that was spoken in is the usual one");
    let line = words("--resume old --unspoken -- omp");
    let walked = walk_options(&line);
    assert_eq!((walked.own.as_slice(), walked.agent_at, walked.dashed), (&[("--resume", Some("old")), ("--unspoken", None)][..], 4, true));
}

#[test]
fn the_word_with_no_session_to_go_back_to_is_refused_and_says_why() {
    for line in ["--unspoken -- omp", "--unspoken --fork old -- omp", "--unspoken --prompt hi -- omp"] {
        let error = parse_args(&words(line), false, false, 80).expect_err(line);
        assert!(error.starts_with("--unspoken says that nothing was ever said"), "{line}: {error}");
    }
}
