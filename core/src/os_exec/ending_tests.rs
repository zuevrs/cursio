//! The kinds of file that Windows runs when it opens them, told by the ending of the name: the text after the last dot, which is all of the
//! name for a file that is called nothing but its ending (`.cmd`).

use super::runs_when_opened_on_windows;
use std::path::Path;

#[test]
fn a_file_that_is_called_only_by_its_ending_is_the_kind_that_the_ending_says() {
    for name in [".cmd", ".bat", ".exe", ".lnk", ".ps1", ".url", ".CMD", ".Exe", ".cmd.", ".bat "] {
        assert!(runs_when_opened_on_windows(Path::new(name)), "{name}: Windows runs it as it runs `a{name}`");
        let below = Path::new("work").join(name);
        assert!(runs_when_opened_on_windows(&below), "{below:?}");
    }
}

#[test]
fn a_name_with_no_such_ending_is_no_kind_that_runs_whatever_its_other_words_are() {
    for name in [".gitignore", ".env", ".txt", ".md", ".exe.txt", ".cmd.d", ".git", "exe", "cmd", ".", ".."] {
        assert!(!runs_when_opened_on_windows(Path::new(name)), "{name}");
    }
}
