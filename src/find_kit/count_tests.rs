//! How many places a text says the words in (`Matcher::count_places`) is how many `Matcher::places` finds, whichever way the words are read and whatever the text is.

use super::*;

/// Texts that are plain, have lines, letters that are written two ways, a letter that ends a word, a line that holds the words twice and one that holds them inside another word.
const TEXTS: [&str; 12] = [
    "",
    "foo",
    "foo bar foo\nno\nfoo",
    "Foo FOO foo\nbar",
    "foofoo foo_bar foo.bar (foo)",
    "caf\u{e9} cafe\u{301} cafe\nCAFE\u{301}",
    "\u{3a3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2} \u{3c3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c3}",
    "one\n\n\ntwo foo\r\nthree foo foo",
    "\tfoo\t\n  foo  ",
    "a b a b a\nb a b",
    "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{41f}\u{420}\u{418}\u{412}\u{415}\u{422}",
    "aaaa aaa aa a",
];

const QUERIES: [&str; 10] = ["foo", "oo", "FOO", "caf\u{e9}", "cafe\u{301}", "a", "aa", "a b", "\u{43f}\u{440}\u{438}", "\u{3c3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2}"];

#[test]
fn the_places_that_are_counted_are_the_places_that_are_found() {
    let mut said = 0;
    for case in [false, true] {
        for word in [false, true] {
            for regex in [false, true] {
                let options = Options { case, word, regex };
                for query in QUERIES.iter().copied().chain(["f.o", "o+", "^foo", "a\nb"]) {
                    let matcher = Matcher::new(query, options);
                    for text in TEXTS {
                        let found = matcher.places(text).len();
                        assert_eq!(matcher.count_places(text), found, "{query:?} in {text:?} under {options:?}");
                        said += found;
                    }
                }
            }
        }
    }
    assert!(said > 100, "the texts said the words in few places: {said}");
}

#[test]
fn words_that_are_not_asked_have_no_place_to_count() {
    assert_eq!(Matcher::new("", Options::default()).count_places("foo"), 0);
    assert_eq!(Matcher::new("(", Options { case: false, word: false, regex: true }).count_places("foo ("), 0);
}

#[test]
fn counting_the_places_of_a_plain_text_asks_nothing_of_the_allocator() {
    use crate::testkit::alloc::asked_in;
    let text = "A module is read where it says module twice.\nAnother module here, and none there.\nmodule";
    for options in [Options::default(), Options { case: true, word: false, regex: false }, Options { case: false, word: true, regex: false }] {
        let matcher = Matcher::new("module", options);
        let (counted, asked) = asked_in(|| matcher.count_places(text));
        assert_eq!(counted, matcher.places(text).len());
        assert!(counted >= 3, "{counted}");
        assert_eq!(asked.requests, 0, "under {options:?}: {asked:?}");
    }
}
