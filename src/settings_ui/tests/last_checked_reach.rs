//! The line `Last checked` of the About page and of the Updates card (`about_page.rs`): the time that it tells is read from the file of the check (`update.json`), which a person or another program
//! may have written, so a number of seconds that no clock reaches is no time at all and the line is not said, where a time that is plain is.

use super::*;

#[test]
fn a_last_check_that_no_clock_reaches_is_not_a_time_so_the_line_is_not_said_and_the_page_goes_on() {
    let now = std::time::SystemTime::now();
    let mut about = about_page::About::read(&Config::default());
    assert_eq!(about.last_checked(now), None, "no answer has come: there is nothing to say");
    let since = now.duration_since(std::time::UNIX_EPOCH).map_or(1_000, |gone| gone.as_secs());
    about.answered = since.saturating_sub(300).max(1);
    assert!(about.last_checked(now).is_some(), "an answer of five minutes ago is told");
    about.answered = u64::MAX;
    assert_eq!(about.last_checked(now), None, "a number of seconds that the clock of no computer reaches is not told, and does not stop the page");
}
