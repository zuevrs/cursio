//! A page that a person names with `@https://...` is outside text, as big as two megabytes (`MOST_PAGE_BYTES`), and its words are read away from the keys. Each `&` was answered by a look for
//! its `;` to the end of the text, and an entity is no longer than ten bytes: a page of `&` run together took the square of its size, tens of seconds at the most that is fetched.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// More than this of one thread's CPU time for a page of four hundred kilobytes is a fault; read in linear time it takes a few milliseconds.
const MOST: Duration = Duration::from_millis(300);

#[test]
fn a_page_of_ampersands_that_name_no_entity_is_read_in_linear_time_and_said_as_it_is() {
    for (what, unit) in [("a bare `&`", "&"), ("`&` and a letter", "&a"), ("the start of a number", "&#x"), ("a name that has no end", "&amp ")] {
        let body = unit.repeat(400_000 / unit.len());
        let html = format!("<html><body><p>{body}</p></body></html>");
        let begun = thread_cpu_time();
        let page = context::page_text(&html);
        let cpu = thread_cpu_time().saturating_sub(begun);
        assert!(cpu < MOST, "{what}: {cpu:?} for {} bytes", html.len());
        assert_eq!(page.text.replace(' ', ""), body.replace(' ', ""), "{what}: a text that names no entity is said as it is");
    }
}

#[test]
fn an_entity_is_told_when_its_semicolon_is_within_ten_bytes_of_its_ampersand_and_not_further() {
    let said = |html: &str| context::page_text(html).text;
    assert_eq!(said("<p>a &amp; b &lt;c&gt; &#x27;d&#39; &#x1F600;</p>"), "a & b <c> 'd' \u{1F600}");
    assert_eq!(said("<p>&#x001F600;</p>"), "\u{1F600}", "the `;` is the eleventh byte");
    assert_eq!(said("<p>&#x0001F600;</p>"), "&#x0001F600;", "the twelfth is too far, and the words stay as they were");
    assert_eq!(said("<p>&&amp;&amp</p>"), "&&&amp", "an `&` that is not the start of an entity is a letter, the one after it still is");
}
