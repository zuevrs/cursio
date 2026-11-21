//! The text of an element of a property list has its entities said (`&amp;`, `&#65;`). An `&` that no `;` closes within the longest entity is an `&` that
//! stays, and looking for its `;` went to the end of the text each time: a text of a few hundred thousand `&` (the file may be sixteen megabytes) was
//! as many passes over the rest of the text, and the import did not come back.

use super::*;
use std::time::{Duration, Instant};

#[test]
fn a_text_of_ampersands_that_nothing_closes_is_read_in_the_time_of_its_length() {
    let text = "&".repeat(500_000);
    let began = Instant::now();
    assert_eq!(unescape(&text), text);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(3)), "took {:?}", began.elapsed());
}

#[test]
fn an_entity_is_said_where_it_is_closed_within_eleven_bytes_and_stays_where_it_is_not() {
    assert_eq!(unescape("a &amp; b &lt;c&gt; &#65;&#x42; &quot;&apos;"), "a & b <c> AB \"'");
    assert_eq!(unescape("&&amp;"), "&&");
    assert_eq!(unescape("&;"), "&;");
    assert_eq!(unescape("&bogus; &"), "&bogus; &");
    // The `;` that closes the longest entity is the eleventh byte of it; one a byte further is too far.
    assert_eq!(unescape("&#x0000041;"), "A");
    assert_eq!(unescape("&#x00000041;"), "&#x00000041;");
}
