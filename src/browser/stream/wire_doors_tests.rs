//! A message that a page has made too long for the wire (its address, a summary of an element of it, the words it had selected, a list of tabs
//! with an address each) is told in a few words and is never put on the wire as it is: the other end calls a header over `MAX_HEADER` a broken
//! stream and hangs up on it, so that the page could end its own view whenever it chose to.

use super::*;

fn tab(n: usize, url: String) -> TabInfo {
    TabInfo { n, title: "A page".into(), url, current: n == 1 }
}

#[test]
fn a_header_over_the_most_goes_as_a_few_words_and_without_its_picture_and_the_stream_goes_on() {
    let too_long = [
        Header::Frame { tab: 1, seq: 1, w: 160, h: 100, vw: 640, vh: 400, url: "u".repeat(MAX_HEADER), title: "t".into(), loading: false },
        Header::Tabs { tabs: (1..=40).map(|n| tab(n, "u".repeat(4096))).collect() },
        Header::Copied { text: "c".repeat(MAX_HEADER) },
        Header::Inspected { summary: "s".repeat(MAX_HEADER), rect: None, name: String::new(), url: String::new() },
    ];
    for header in too_long {
        let mut wire = encode(&header, b"a picture of the page");
        wire.extend(encode(&Header::Cursor { shape: "pointer".into() }, &[]));
        let mut parser = Parser::default();
        let got = parser.feed(&wire).unwrap_or_else(|error| panic!("the other end hangs up on {}: {error}", wire.len()));
        assert_eq!(got.len(), 2, "what was said, and what came after it");
        assert!(matches!(&got[0].header, Header::Said { ok: false, .. }), "{:?}", got[0].header);
        assert!(got[0].body.is_empty(), "the picture of a message that was not sent is not sent");
        assert_eq!(got[1].header, Header::Cursor { shape: "pointer".into() });
    }
}

#[test]
fn a_header_that_fits_goes_as_it_is_with_its_picture() {
    let header = Header::Copied { text: "c".repeat(MAX_HEADER - 64) };
    let wire = encode(&header, b"a picture of the page");
    let got = Parser::default().feed(&wire).expect("one that fits is read");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].header, header);
    assert_eq!(got[0].body, b"a picture of the page");
}
