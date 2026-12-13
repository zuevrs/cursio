//! c1: what the far Cursio says on its standard error is printed here, as it came, and its exit code is kept. Before `fix129`
//! `on_machine` dropped it, so 90 of the 114 shapes of failure that the owner's sweep tried through `--machine` printed nothing at all.
//! What ssh itself says when it cannot do its part (it ends with 255) is `remote::explain`'s words, and is not the far Cursio's.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::remote::{MOST_EXEC_ERR, MOST_EXEC_OUT};

#[cfg(unix)]
#[test]
fn a_line_the_far_cursio_prints_on_its_error_output_is_printed_here_and_its_exit_code_is_kept() {
    let stand = Stand::new("stderr-line");
    for code in [1, 2, 5] {
        let ssh = stand.ssh(&format!("ssh-{code}"), &format!("echo 'cursio: no project at /srv/x' >&2; exit {code}"));
        let (ended, err) = run_on(&ssh, computer(None), "project", &["root", "--pane", "p1"]);
        assert_eq!(ended, Some(code), "the far exit {code} is the exit here");
        assert_eq!(err, "cursio: no project at /srv/x\n", "exit {code}");
    }
}

#[cfg(unix)]
#[test]
fn what_the_far_cursio_prints_on_both_outputs_stays_on_its_own_one() {
    let stand = Stand::new("stderr-both");
    // The first line goes to the standard output of this process, as a person's terminal gets it; only the second is ours to read.
    let ssh = stand.ssh("ssh-both", "echo '(a stand-in far Cursio prints this on its output)'; echo 'cursio: and this on its error output' >&2; exit 2");
    let (ended, err) = run_on(&ssh, computer(None), "doctor", &[]);
    assert_eq!(ended, Some(2));
    assert_eq!(err, "cursio: and this on its error output\n", "the far output is not mixed into the error output");
}

#[cfg(unix)]
#[test]
fn a_far_cursio_that_prints_its_error_in_several_lines_has_every_line_printed_in_its_order() {
    let stand = Stand::new("stderr-lines");
    let ssh = stand.ssh("ssh-lines", "printf 'cursio: first\\n  second, indented\\n\\nlast, no newline' >&2; exit 1");
    let (ended, err) = run_on(&ssh, computer(None), "worktree", &["list"]);
    assert_eq!(ended, Some(1));
    assert_eq!(err, "cursio: first\n  second, indented\n\nlast, no newline", "as it came");
}

#[cfg(unix)]
#[test]
fn an_error_output_past_its_limit_is_told_in_words_and_never_cut_without_a_word() {
    let stand = Stand::new("stderr-flood");
    let ssh = stand.ssh("ssh-flood", "head -c 3145728 /dev/zero | tr '\\0' x >&2; exit 1");
    let (ended, err) = run_on(&ssh, computer(None), "doctor", &[]);
    assert_eq!(ended, Some(1));
    assert_eq!(
        err,
        format!("cursio: devbox: me@devbox.example.com said more than {MOST_EXEC_ERR} bytes on its error output, which no complaint is: it was ended\n"),
        "the words name the error output and its limit"
    );
}

#[cfg(unix)]
#[test]
fn an_output_past_its_limit_names_the_output_and_its_own_limit() {
    let stand = Stand::new("stderr-flood-out");
    let ssh = stand.ssh("ssh-flood-out", "head -c 5242880 /dev/zero | tr '\\0' x; exit 0");
    let error = crate::remote::exec_with(&ssh, &computer(None), &["ps".to_string()], false).unwrap_err();
    assert_eq!(error.to_string(), format!("me@devbox.example.com said more than {MOST_EXEC_OUT} bytes, which no answer is: it was ended"));
}

#[cfg(unix)]
#[test]
fn an_end_that_was_ssh_own_is_told_in_its_words_with_what_to_do_and_the_exit_is_1() {
    let stand = Stand::new("stderr-ssh-own");
    let ssh = stand.ssh("ssh-own", "echo 'me@devbox.example.com: Permission denied (publickey).' >&2; exit 255");
    let (ended, err) = run_on(&ssh, computer(None), "doctor", &[]);
    assert_eq!(ended, Some(1), "ssh's 255 is not the far command's exit");
    assert!(err.starts_with("cursio: devbox: me@devbox.example.com: Permission denied (publickey)."), "{err}");
    assert!(err.contains("ssh-copy-id"), "what to do comes with it: {err}");
    assert_eq!(err.matches("Permission denied").count(), 1, "ssh's words once, inside the explanation and not printed again: {err}");
}

#[cfg(unix)]
#[test]
fn an_end_with_255_and_no_words_at_all_says_that_the_computer_closed_the_connection() {
    let stand = Stand::new("stderr-255-silent");
    let ssh = stand.ssh("ssh-silent", "exit 255");
    let (ended, err) = run_on(&ssh, computer(None), "doctor", &[]);
    assert_eq!(ended, Some(1));
    // Mended to the new fact: that line was all of it, and a way back now follows it, as it does for an ssh that says the connection was closed.
    let (cause, way_back) = err.split_once("\n\n").unwrap_or((err.as_str(), ""));
    assert_eq!(cause, "cursio: devbox: me@devbox.example.com closed the connection without saying why");
    assert!(!way_back.trim().is_empty(), "{err}");
}

#[cfg(unix)]
#[test]
fn a_far_cursio_that_ends_well_prints_what_it_said_on_its_error_output_too() {
    // A warning is not a failure: what a command prints there as it goes is what a person here sees as it ends.
    let stand = Stand::new("stderr-warning");
    let ssh = stand.ssh("ssh-warning", "echo 'cursio: a note, not a failure' >&2; exit 0");
    let (ended, err) = run_on(&ssh, computer(None), "doctor", &[]);
    assert_eq!(ended, Some(0));
    assert_eq!(err, "cursio: a note, not a failure\n");
}

#[cfg(unix)]
#[test]
fn a_computer_nobody_named_and_a_flag_without_its_name_are_told_by_this_program_and_end_with_2() {
    let stand = Stand::new("stderr-named");
    let ssh = stand.ssh("ssh-never", "echo 'must not run' >&2; exit 9");
    let mut err = Vec::new();
    let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    let ended = crate::on_machine_with(&ssh, &config_of(computer(None)), "doctor", &words(&["--machine", "elsewhere"]), &mut err);
    assert_eq!(ended, Some(2));
    assert_eq!(String::from_utf8_lossy(&err), "cursio: no machine is called elsewhere (devbox)\n");
    let mut err = Vec::new();
    let ended = crate::on_machine_with(&ssh, &config_of(computer(None)), "doctor", &words(&["--machine"]), &mut err);
    assert_eq!(ended, Some(2));
    assert_eq!(String::from_utf8_lossy(&err), "cursio: --machine wants the name of a machine\n");
    // No Computer named: the command is for this one, and nothing is read or run.
    let mut err = Vec::new();
    assert_eq!(crate::on_machine_with(&ssh, &|| panic!("the config is read only when a Computer is named"), "doctor", &words(&["--json"]), &mut err), None);
    assert!(err.is_empty());
}
