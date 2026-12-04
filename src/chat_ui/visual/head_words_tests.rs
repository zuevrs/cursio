//! The head of the card of a diagram says what kind of diagram it is in the language of the window, as it says how many boxes and lines it has: both come out of
//! one sentence, so a window in Russian that counts in Russian says the kind in Russian too.

use super::*;
use crate::i18n::Lang;

/// A diagram of each kind that the head names, with the English key of the kind (`mermaid::kind_of` asks for the same words).
const DIAGRAMS: [(&str, &str); 3] = [
    ("flowchart", "graph TD\n  A[Start] --> B{Is it done?}\n  B -->|Yes| C[Ship it]\n"),
    ("state diagram", "stateDiagram-v2\n  [*] --> Still\n  Still --> Moving: push\n  Moving --> Still: stop\n"),
    ("sequence diagram", "sequenceDiagram\n  participant A as Alice\n  actor B as Bob\n  A->>+B: Hello Bob\n  B-->>-A: Hi Alice\n"),
];

/// What the head of the card says after the kind word, for this source: the preview is what the card asks for, and `about` is what its head shows.
fn head_of(source: &str) -> String {
    let hex = |text: &str| text.to_string();
    let colors = mermaid::Colors {
        text: hex("#e6e6e6"),
        dim: hex("#999999"),
        line: hex("#aaaaaa"),
        fill: hex("#223344"),
        stroke: hex("#5588cc"),
        ground: hex("#101010"),
        frame: hex("#1a2433"),
    };
    make(Visual::Mermaid, source, Some(&colors)).about()
}

#[test]
fn the_head_of_a_diagram_says_its_kind_in_the_language_of_the_window() {
    for (kind, source) in DIAGRAMS {
        let head = head_of(source);
        assert!(head.starts_with(kind), "in English the head begins with the kind: {head:?}");
    }
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (kind, source) in DIAGRAMS {
        assert_ne!(tr!(kind), kind, "{kind:?} has a row of Russian: a text that is equal to its key was not asked for");
        let head = head_of(source);
        assert!(head.starts_with(tr!(kind)), "the head begins with the kind said in Russian, not with its English key: {head:?}");
    }
}
