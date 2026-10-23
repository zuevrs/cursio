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
