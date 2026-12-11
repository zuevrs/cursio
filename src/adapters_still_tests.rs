//! What the line of a first install does once the wait has gone on for a minute (b5911). npm tries for a quarter of an hour before it gives up on a network that does not answer, so a
//! line that said the same words and a count that stood on `1m` for sixty seconds looked like a Thread that had stopped. From `STILL_FROM` the head of the line changes once and stays, and
//! the seconds go on beside the minutes. The tests tell the head from the rest by the ellipsis and pin no word of it.

use super::*;

/// What comes before the ellipsis of a line: the head, with the agent's name in it.
fn head(line: &str) -> &str {
    line.split('\u{2026}').next().unwrap_or(line)
}

#[test]
fn the_head_of_the_line_changes_once_at_the_first_minute_and_keeps_the_name() {
    let line = |secs: u32| preparing_line_sized("Codex", secs, None);
    let early = [COUNT_FROM, 10, 30, STILL_FROM - 1];
    let late = [STILL_FROM, STILL_FROM + 1, 125, 599, 600, 900];
    for &secs in &early {
        assert_eq!(head(&line(secs)), head(&line(early[0])), "{secs} s: the head before the minute is one head");
    }
    for &secs in &late {
        assert_eq!(head(&line(secs)), head(&line(late[0])), "{secs} s: the head from the minute on is one head");
    }
    assert_ne!(head(&line(early[0])), head(&line(late[0])), "the minute changes it");
    assert!(head(&line(early[0])).contains("Codex") && head(&line(late[0])).contains("Codex"), "both heads name the agent");
    // Before the count of seconds begins there is nothing to say of a long wait, and the first words are those of the first seconds.
    assert_eq!(head(&line(0)), head(&line(early[0])));
}

#[test]
fn the_seconds_go_on_after_the_first_minute_and_the_size_stays_at_the_end() {
    let line = |secs: u32, bytes: Option<u64>| preparing_line_sized("Codex", secs, bytes);
    // A count that moves every second of a long wait, where `elapsed::span` would hold `1m` for sixty of them.
    assert_ne!(line(61, None), line(62, None), "a second later the line is another line");
    assert_ne!(line(75, None), line(76, None));
    // Up to the first minute the time is the one of the coarse ladder, from it the minutes with their seconds, and both are what `install_time` says.
    assert_eq!(install_time(41), crate::elapsed::span(41));
    assert_eq!(install_time(STILL_FROM - 1), crate::elapsed::span(STILL_FROM - 1));
    assert_eq!(install_time(75), crate::elapsed::took_secs(75));
    assert_eq!(install_time(STILL_FROM), crate::elapsed::took_secs(STILL_FROM));
    for secs in [COUNT_FROM, 41, STILL_FROM, 75, 300] {
        let plain = line(secs, None);
        assert!(plain.ends_with(&install_time(secs)), "{secs} s: the time is the end of a line with no size: {plain}");
        let sized = line(secs, Some(220 << 20));
        assert!(sized.contains(&install_time(secs)) && sized.ends_with(&crate::transfer::megabytes(220 << 20)), "{secs} s: the size follows the time: {sized}");
        assert_eq!(head(&sized), head(&plain), "{secs} s: a size does not change the head");
    }
}
