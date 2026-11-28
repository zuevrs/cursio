//! `cursio open` in the usage of `cursio --help` against the flags that the command takes: `--help` of the verb (`control/open.rs`, `OPEN_USAGE`) lists `--focus` for `cursio open` and for
//! `cursio ADDRESS`, and the usage of `cursio --help` said only `--machine` until the flag was listed there too, so that a person (or an agent that reads `cursio --help`) could not find it.

use crate::usage_of;

#[test]
fn the_usage_of_cursio_open_lists_the_flags_that_the_verb_takes_and_says_what_focus_depends_on() {
    let entry = usage_of("open").expect("`cursio --help` has an entry for `open`");
    let synopsis = entry.lines().next().expect("the entry has a first line");
    assert!(synopsis.trim_start().starts_with("cursio open "), "{synopsis}");
    for flag in ["[PATH]", "[--machine NAME]", "[--focus]"] {
        assert!(synopsis.contains(flag), "the line of `cursio open` does not list {flag}: {synopsis}");
    }
    // The link form takes the flag too, and the person's own switch is what the window asks before it comes to the front.
    assert!(entry.contains("cursio ADDRESS [--focus]"), "{entry}");
    assert!(entry.contains("agents_may_focus"), "{entry}");
}
