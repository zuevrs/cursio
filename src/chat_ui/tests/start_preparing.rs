//! The words of the start line while an agent's adapter is put on this computer for the first time (fix105, `w2` and `w8`): the install is named,
//! and the seconds are told only when the wait lasts, so that a picture of the line does not depend on how fast a script ran.

use crate::chat_ui::cards::starting_words_for;

#[test]
fn the_first_install_says_so_and_counts_only_when_it_takes_a_while() {
    assert_eq!(starting_words_for("Claude Code", None), "Starting Claude Code\u{2026}");
    assert_eq!(starting_words_for("Claude Code", Some(0)), "Getting Claude Code ready (first time only)\u{2026}");
    assert_eq!(starting_words_for("Claude Code", Some(2)), "Getting Claude Code ready (first time only)\u{2026}");
    assert_eq!(starting_words_for("Claude Code", Some(3)), "Getting Claude Code ready (first time only)\u{2026} 3s");
    assert_eq!(starting_words_for("", Some(12)), "Getting the agent ready (first time only)\u{2026} 12s");
    // Mended to the new fact (b5911): from the first minute the line says that it is still going and keeps its seconds, so a wait of a quarter of an hour is not a count that stands on `1m`
    // for sixty seconds; the word pin of this line at 75 s is gone, and what is pinned is the time that its end tells (`adapters::install_time`, which `adapters_still_tests` holds).
    let long = starting_words_for("pi", Some(75));
    assert!(long.ends_with(&crate::elapsed::took_secs(75)) && long.contains("pi"), "a minute and a quarter is told with its seconds: {long}");
    assert_eq!(starting_words_for("", None), "Starting the agent\u{2026}");
}
