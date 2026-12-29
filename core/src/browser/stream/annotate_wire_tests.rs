//! The Annotate button on the wire: the commands that the window sends and the headers that the browser answers with go through the
//! encoding as they were made, a hover that found nothing is written without an outline, and what a page made long (an element that a
//! hostile page wrote ten megabytes of) is told in a few words, never put on the wire as it is.

use super::*;
use crate::browser_protocol::annotate::{Annotation, Outline, Rect};

fn rect() -> Rect {
    Rect { x: 24.0, y: 24.0, width: 240.0, height: 180.0 }
}

fn outline() -> Outline {
    Outline { label: "article#plan-team.plan-card".into(), rect: rect(), radius: 12.0, node: 41 }
}

fn annotation() -> Annotation {
    Annotation {
        n: 0,
        element: "article#plan-team.plan-card".into(),
        selector: "#plan-team".into(),
        ancestors: vec!["body".into(), "main".into()],
        role: "article".into(),
        name: "Team".into(),
        text: "Team $24 / seat / month".into(),
        html: "<article id=\"plan-team\">\n  <h3>Team</h3>\n</article>".into(),
        rect: rect(),
        viewport: (520, 808),
        styles: vec![("display".into(), "grid".into())],
        url: "http://127.0.0.1:8000/".into(),
        title: "Plans".into(),
    }
}

#[test]
fn the_headers_of_the_annotate_button_go_through_the_wire_as_they_were_made() {
    let headers = [
        Header::Annotated { annotation: Box::new(annotation()), outline: outline() },
        Header::AnnotateMiss { text: "nothing is there".into() },
        Header::AnnotateHover { outline: Some(outline()) },
        Header::AnnotateHover { outline: None },
        Header::AnnotateBoxes { rects: vec![Some(rect()), None, Some(Rect::default())] },
    ];
    for header in headers {
        let wire = encode(&header, &[]);
        let got = Parser::default().feed(&wire).expect("what was written is read");
        assert_eq!(got.len(), 1, "{header:?}");
        assert_eq!(got[0].header, header);
    }
}

#[test]
fn a_hover_that_found_nothing_is_written_without_an_outline_and_read_back_so() {
    let written = serde_json::to_string(&Header::AnnotateHover { outline: None }).unwrap();
    assert_eq!(written, r#"{"kind":"annotate_hover"}"#);
    assert_eq!(serde_json::from_str::<Header>(&written).unwrap(), Header::AnnotateHover { outline: None });
}

#[test]
fn the_commands_of_the_annotate_button_are_read_back_whole_and_the_person_gives_them() {
    let commands = [Cmd::AnnotateAt { x: 10.5, y: 20.0 }, Cmd::AnnotateHover { x: 3.0, y: 4.0 }, Cmd::AnnotateBoxes { nodes: vec![7, 9, 11] }];
    for command in commands {
        let line = serde_json::to_string(&command).unwrap();
        let back: Cmd = serde_json::from_str(&line).expect("what the window wrote is read");
        assert_eq!(format!("{back:?}"), format!("{command:?}"));
    }
    assert!(Cmd::AnnotateAt { x: 1.0, y: 1.0 }.is_person_input(), "pointing renews the person's lease, as an inspect does");
    assert!(Cmd::AnnotateHover { x: 1.0, y: 1.0 }.is_person_input());
    assert!(!Cmd::AnnotateBoxes { nodes: Vec::new() }.is_person_input(), "the window asking where the boxes went is not the person acting");
}

#[test]
fn an_element_that_a_page_made_too_long_is_told_in_a_few_words_and_the_stream_goes_on() {
    // What `Annotation::bounded` keeps cannot be this long; a header that was made without it (a mistake of ours) must still not reach the wire.
    let mut huge = annotation();
    huge.html = "h".repeat(MAX_HEADER);
    let mut wire = encode(&Header::Annotated { annotation: Box::new(huge), outline: outline() }, &[]);
    wire.extend(encode(&Header::Cursor { shape: "pointer".into() }, &[]));
    let got = Parser::default().feed(&wire).expect("the other end does not hang up");
    assert_eq!(got.len(), 2);
    assert!(matches!(&got[0].header, Header::Said { ok: false, .. }), "{:?}", got[0].header);
    assert_eq!(got[1].header, Header::Cursor { shape: "pointer".into() });
}

#[test]
fn an_annotation_that_was_bounded_always_fits_in_one_header_with_room_to_spare() {
    // The worst the limits allow: every field full of four-byte letters, and a quote that JSON writes as two bytes in the excerpt.
    let letter = "\u{1F600}";
    let full = Annotation {
        n: 24,
        element: letter.repeat(200),
        selector: letter.repeat(400),
        ancestors: (0..64).map(|_| letter.repeat(200)).collect(),
        role: letter.repeat(80),
        name: letter.repeat(200),
        text: letter.repeat(400),
        html: "\"".repeat(5_000),
        rect: rect(),
        viewport: (520, 808),
        styles: (0..64).map(|_| (letter.repeat(80), letter.repeat(400))).collect(),
        url: letter.repeat(2_000),
        title: letter.repeat(400),
    }
    .bounded();
    let wire = encode(&Header::Annotated { annotation: Box::new(full), outline: outline() }, &[]);
    let got = Parser::default().feed(&wire).expect("read");
    assert!(matches!(&got[0].header, Header::Annotated { .. }), "a bounded annotation is told as it is, never as `{TOO_LONG}`");
    assert!(wire.len() < MAX_HEADER, "{} bytes", wire.len());
}
