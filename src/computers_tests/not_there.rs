//! c2: a far shell that cannot run Cursio (its `command` is wrong, or Cursio was never put there) ended a command with 126 or 127 and,
//! once its error output was printed (c1), a line of its own that said nothing of Cursio. It is now told in the sentence that Settings
//! knows, with the Computer's name and the two ways to mend it, and the exit is the shell's own. A far command that ends with 126 for
//! a reason of its own is left as it said it.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::remote::NOT_THERE;

/// What `cursio doctor --machine devbox` writes and how it ends, with a far shell that ended with `code` and printed `said`.
#[cfg(unix)]
fn told(stand: &Stand, name: &str, code: i32, said: &str, machine: MachineConfig) -> (Option<i32>, String) {
    // What the far shell said is a file that is read out as it is (a line, none, or a line without an end; with quotes in it).
    let words = stand.file(&format!("{name}.said"), said);
    let ssh = stand.ssh(name, &format!("cat '{words}' >&2; exit {code}"));
    run_on(&ssh, machine, "doctor", &[])
}

#[cfg(unix)]
#[test]
fn a_far_shell_that_did_not_find_cursio_is_told_with_the_computer_and_the_way_to_mend() {
    let stand = Stand::new("not-there-found");
    let (ended, err) = told(&stand, "ssh-found", 127, "sh: 1: exec: cursio: not found\n", computer(None));
    assert_eq!(ended, Some(127), "the exit is the shell's own");
    assert_eq!(
        err,
        format!(
            "cursio: devbox: {NOT_THERE}\n\
             me@devbox.example.com ended with exit 127 and said: sh: 1: exec: cursio: not found\n\
             Put it there with `cursio machine update devbox`, or give its place as the `command` of the Computer in Settings, Computers.\n"
        )
    );
}

#[cfg(unix)]
#[test]
fn a_far_shell_that_found_no_such_file_is_told_the_same_and_the_command_is_named_when_there_is_one() {
    let stand = Stand::new("not-there-file");
    let (ended, err) = told(&stand, "ssh-file", 127, "bash: /opt/cursio/bin/cursio: No such file or directory\n", computer(Some("/opt/cursio/bin/cursio")));
    assert_eq!(ended, Some(127));
    assert!(err.starts_with(&format!("cursio: devbox: {NOT_THERE}\n")), "{err}");
    assert!(err.contains("said: bash: /opt/cursio/bin/cursio: No such file or directory\n"), "{err}");
    assert!(
        err.ends_with(
            "Its `command` is `/opt/cursio/bin/cursio`: correct it in Settings, Computers, or take it out and put Cursio there with `cursio machine update devbox`.\n"
        ),
        "{err}"
    );
}

#[cfg(unix)]
#[test]
fn a_far_shell_that_could_not_execute_it_is_told_the_same_whatever_its_code() {
    let stand = Stand::new("not-there-exec");
    let shapes = [(126, "sh: 1: exec: /x/cursio: cannot execute: required file not found\n"), (126, "bash: /x/cursio: cannot execute binary file: Exec format error\n")];
    for (at, (code, said)) in shapes.into_iter().enumerate() {
        let (ended, err) = told(&stand, &format!("ssh-exec-{at}"), code, said, computer(None));
        assert_eq!(ended, Some(code), "{said}");
        assert!(err.contains(NOT_THERE), "{said}: {err}");
        assert!(err.contains(&format!("ended with exit {code} and said: {}", said.trim())), "{said}: {err}");
        assert!(err.contains("`cursio machine update devbox`"), "{err}");
    }
}

#[cfg(unix)]
#[test]
fn a_far_shell_that_ends_with_126_or_127_and_says_nothing_at_all_is_told_that_it_said_nothing() {
    let stand = Stand::new("not-there-silent");
    for code in [126, 127] {
        let (ended, err) = told(&stand, &format!("ssh-silent-{code}"), code, "", computer(None));
        assert_eq!(ended, Some(code));
        assert!(err.starts_with(&format!("cursio: devbox: {NOT_THERE}\nme@devbox.example.com ended with exit {code} and said nothing\n")), "{err}");
        assert!(err.contains("`cursio machine update devbox`") && err.contains("`command`"), "both ways to mend are there: {err}");
    }
    // What ssh says of a key that it added to its list is no word of the shell's: a shell that said only that said nothing.
    let (_, err) = told(&stand, "ssh-silent-noise", 127, "Warning: Permanently added 'devbox' (ED25519) to the list of known hosts.\n", computer(None));
    assert!(err.contains("ended with exit 127 and said nothing\n"), "{err}");
}

#[cfg(unix)]
#[test]
fn a_far_command_that_ends_with_126_for_its_own_reason_is_not_told_as_a_missing_cursio() {
    let stand = Stand::new("not-there-own");
    let (ended, err) = told(&stand, "ssh-own", 126, "permission denied for X\n", computer(None));
    assert_eq!(ended, Some(126));
    assert_eq!(err, "permission denied for X\n", "as it came, with nothing said of where Cursio is");
    // A word of "not found" under another exit is the far Cursio's own complaint: its exits are 1, 2, 5 and 124.
    let (ended, err) = told(&stand, "ssh-own-1", 1, "cursio: no project found at /srv/x\n", computer(None));
    assert_eq!(ended, Some(1));
    assert_eq!(err, "cursio: no project found at /srv/x\n");
}
