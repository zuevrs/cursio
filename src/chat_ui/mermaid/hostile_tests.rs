//! Text that is not ASCII, put through what breaks the label of a diagram (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_label_of_a_diagram_is_broken_into_a_few_lines_whatever_it_is_written_in() {
    hostile::each_cut(30, |text, width| {
        for label in [text.to_string(), text.repeat(20), format!("{text}\n{text}\n{text}\n{text}\n{text}\n{text}\n{text}\n{text}\n{text}")] {
            let out = wrap(&label, width);
            assert!(out.lines().count() <= MOST_LINES, "{} lines", out.lines().count());
        }
    });
}

#[test]
fn a_diagram_with_words_in_any_script_is_drawn_or_refused_and_never_a_panic() {
    let hex = |text: &str| text.to_string();
    let colours = Colors { text: hex("#e6e6e6"), dim: hex("#999999"), line: hex("#aaaaaa"), fill: hex("#223344"), stroke: hex("#5588cc"), ground: hex("#101010"), frame: hex("#1a2433") };
    for base in [
        "flowchart LR\n  A[Start] --> B{Choice}\n  B -->|yes| C[Done]\n",
        "sequenceDiagram\n  participant A as Alice\n  A->>B: Hello\n  Note over A,B: a note\n",
        "stateDiagram-v2\n  [*] --> Still\n  Still --> Moving: push\n",
        "pie title Pets\n  \"Dogs\" : 386\n",
    ] {
        hostile::each_splice(base, |source| {
            let _ = kind_of(source);
            let _ = draw(source, &colours);
        });
    }
}

/// What XML says a letter of a document may be (the production `Char`). The renderer reads a picture as XML and gives up on the whole of it at one letter that is not.
fn is_xml_char(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

#[test]
fn a_letter_that_xml_does_not_have_is_left_out_of_a_picture_and_the_rest_of_it_is_drawn() {
    let hex = |text: &str| text.to_string();
    let colours = Colors { text: hex("#e6e6e6"), dim: hex("#999999"), line: hex("#aaaaaa"), fill: hex("#223344"), stroke: hex("#5588cc"), ground: hex("#101010"), frame: hex("#1a2433") };
    for (source, words) in [
        ("flowchart LR\n  A[x\u{ffff}y] -->|a\u{fffe}b| B[\u{fffe}]\n  subgraph G [t\u{ffff}]\n    C[(d\u{ffff})]\n  end\n", ["xy", "ab"]),
        ("stateDiagram-v2\n  [*] --> S\u{ffff}\n  S\u{ffff} --> T : a\u{fffe}b\n  note right of T : n\u{ffff}\n", ["ab", "S"]),
        ("sequenceDiagram\n  participant A as Al\u{ffff}ice\n  A->>B: hi\u{ffff}\n  Note over A,B: n\u{fffe}\n  loop e\u{ffff}\n    B-->>A: ok\n  end\n", ["Alice", "hi"]),
    ] {
        let drawing = draw(source, &colours).expect("a drawing");
        let bad = drawing.svg.chars().find(|ch| !is_xml_char(*ch));
        assert!(bad.is_none(), "{bad:?} is in the picture of\n{source}");
        for word in words {
            assert!(drawing.svg.contains(&format!(">{word}<")), "the words {word:?} were not drawn from\n{source}");
        }
    }
}
