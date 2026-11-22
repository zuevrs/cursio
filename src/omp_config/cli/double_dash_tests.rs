//! What stands after `--` on the line of `cursio omp-config` is not an option (`Line`), and `--help` is one: a value that reads `--help` is a value, and the
//! usage is asked for by the words before the `--` only, as it is for every other verb (`asks_for_help`).

use super::*;

fn line(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_help_after_the_double_dash_is_a_word_of_the_line_and_asks_for_nothing() {
    // An empty `--profile=` is a line that is refused before anything is run (`execute`), so what the answer is says how the line was read.
    let (code, out, err) = answer(&line(&["--profile=", "set", "ui.name", "--", "--help"]));
    assert_eq!(code, 2, "the line was read, and the usage was not printed: {out:?}");
    assert!(err.contains("--profile needs a directory"), "{err}");
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn a_help_before_the_double_dash_still_asks_for_the_usage() {
    for words in [&["--help"][..], &["help"], &["-h"], &["set", "ui.name", "--help"], &["--profile=", "--help"], &["--json", "get", "ui.name", "--help", "--", "x"]] {
        let (code, out, err) = answer(&line(words));
        assert_eq!((code, out.as_str(), err.as_str()), (0, USAGE, ""), "{words:?}");
    }
}
