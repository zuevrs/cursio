//! The log of a build is kept to its bound (`MAX_BUILD_LOG_BYTES`) and is cut between two letters: the cut of a string at a byte that is inside a letter is a panic, and
//! the build is over by then, with no `build.json` and the host's own thread gone (the host builds a plugin that is turned on or is watched from the thread that
//! supervises every plugin).

use super::*;
use crate::testkit::scratch::Scratch;

/// A stand-in build that prints what two files hold, the first on its standard error and the second on its standard output: `cmd /c type` on Windows, which
/// prints a file as it is, and `cat` elsewhere.
fn prints(on_error: &str, on_output: &str) -> Vec<String> {
    if cfg!(windows) {
        vec!["cmd".into(), "/d".into(), "/c".into(), format!("type {on_error} 1>&2 & type {on_output}")]
    } else {
        vec!["sh".into(), "-c".into(), format!("cat {on_error} >&2; cat {on_output}")]
    }
}

#[test]
fn a_log_that_is_over_its_bound_is_cut_before_the_letter_that_the_bound_falls_in() {
    let scratch = Scratch::new("plugin-build-log-cut");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    // The standard error is one line of one byte less than the bound, and the standard output starts with a letter of two bytes: the byte at the bound is the second
    // of the letter, and a cut there tears it.
    fs::write(plugin_dir.join("err.txt"), format!("{}\n", "a".repeat(MAX_BUILD_LOG_BYTES - 2))).unwrap();
    fs::write(plugin_dir.join("out.txt"), format!("{}\n", "\u{e9}".repeat(1000))).unwrap();
    let words = prints("err.txt", "out.txt");
    let built = build_plugin_dir("demo", &plugin_dir, &scratch.path().join("data"), Some(&words), None, &Budgets::default()).expect("the build runs");
    assert!(built.status.ok && !built.timed_out, "the build itself went well: {}", built.stdout_summary);
    let log = fs::read(&built.log_path).unwrap();
    assert_eq!(log.len(), MAX_BUILD_LOG_BYTES - 1, "the log is cut before the letter that the bound falls in, so that it holds no more than the bound");
    assert!(String::from_utf8(log).is_ok(), "the log is text that ends at a whole letter");
    assert!(build_status_path(&scratch.path().join("data"), "demo").is_file(), "what the build came to is written");
}
