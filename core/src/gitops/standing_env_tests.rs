//! What every call of git is told, whatever the shell that started this program has in its environment: the variables that change how git writes a patch are taken away (an external
//! diff program writes a patch that nothing here can parse), and the switches that keep git, and every program that git starts, from asking a person are set.

use super::tests::Place;
use super::*;

#[cfg(unix)]
#[test]
fn a_shell_that_has_its_own_diff_program_and_context_does_not_change_what_a_call_reads() {
    let Some(place) = Place::new("standing-diff-env") else { return };
    place.env_is("GIT_EXTERNAL_DIFF", "/bin/echo");
    place.env_is("GIT_DIFF_OPTS", "--unified=0");
    let dir = std::env::temp_dir();
    let ran = run(Path::new("/bin/sh"), &dir, &["-c", "printf '[%s][%s]' \"$GIT_EXTERNAL_DIFF\" \"$GIT_DIFF_OPTS\""], &[], None, Duration::from_secs(30)).unwrap();
    assert_eq!(ran.out(), "[][]", "a program of the call is not told of them");
    // A call that names one itself is meant: it goes through, as the variables of another repository do.
    let named = [("GIT_DIFF_OPTS", "--unified=7")];
    let ran = run(Path::new("/bin/sh"), &dir, &["-c", "printf '%s' \"$GIT_DIFF_OPTS\""], &named, None, Duration::from_secs(30)).unwrap();
    assert_eq!(ran.out(), "--unified=7");
}

#[cfg(unix)]
#[test]
fn a_call_is_told_what_keeps_every_program_it_starts_from_asking_a_person() {
    let dir = std::env::temp_dir();
    let names: Vec<String> = NO_ASKING.iter().map(|(key, _)| format!("${key}")).collect();
    let script = format!("printf '%s' \"{}\"", names.join("|"));
    let ran = run(Path::new("/bin/sh"), &dir, &["-c", &script], &[], None, Duration::from_secs(30)).unwrap();
    let values: Vec<&str> = NO_ASKING.iter().map(|(_, value)| *value).collect();
    assert_eq!(ran.out(), values.join("|"));
    assert!(NO_ASKING.iter().any(|(key, value)| (*key, *value) == ("GCM_INTERACTIVE", "never")), "the credential manager of a computer opens a window that GIT_TERMINAL_PROMPT does not stop");
}

#[test]
fn the_install_of_a_plugin_has_the_same_switches_and_none_of_the_variables_that_every_call_forgets() {
    let env = crate::plugin_install::git_environment(Some(std::ffi::OsString::from(if cfg!(windows) { "C:\\Windows" } else { "/usr/bin:/bin" })));
    for (key, value) in NO_ASKING {
        assert_eq!(env.get(key).map(String::as_str), Some(value), "{key}");
    }
    assert_eq!((env.get("GIT_ASKPASS").map(String::as_str), env.get("LC_ALL").map(String::as_str)), (Some("echo"), Some("C")));
    for variable in REPOSITORY_VARIABLES {
        assert!(!env.contains_key(variable), "{variable} is not handed on to the git of an install");
    }
}
