//! The facts of a tab's hover card (`Last`, `Branch`, `Ports`) are each a label over its value, from the one left edge of the card. The owner's
//! "why is the text crooked" (2026-10-21, `fix18_row_look`) was the one `Last` row of a card: its value stood at 88 points from the edge that
//! the name, the line of how the tab stands and the marks of the programs begin at (a place that nothing above it was at), and its small
//! label was of another size than its value in one line, so on another baseline.

use super::*;
use crate::theme::Appearance;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

fn said(text: &str) -> Option<Last> {
    Some(Last { text: text.to_string(), who: "omp".to_string(), at: Some(100) })
}

/// The last drawn box `(x, y, width, height)` of a name, exact (`probe::all` gives whole points).
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

/// A card of a tab with a line of how it stands and three facts, drawn twice, in a window of the test platform.
fn drawn_card(cx: &mut TestAppContext, appearance: Appearance, tab: usize) -> crate::probe::WindowGuard {
    let found = Facts {
        branch: Some(facts::Branch { name: "fix-login".to_string(), ..Default::default() }),
        ports: vec![3000],
        pr: None,
        last: said("Hi!"),
        state: Some(("Done \u{b7} explored 1 file, edited 3 files".to_string(), facts::Tone::Calm)),
    };
    let rows = crate::testkit::facts::card(&found, 160);
    let theme = Theme::new(appearance);
    let (guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "omp".into(),
        hint: None,
        rows,
        panes: Vec::new(),
        local: true,
        tab,
        theme,
        workspace: gpui_kit::WeakEntity::new_invalid(),
        asks: false,
        gone: false,
        _tick: None,
        programs: Vec::new(),
        more: 0,
        procs: Vec::new(),
        answer: None,
        entries: Vec::new(),
        head_mark: None,
        head_status: None,
        author: None,
        details: false,
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .unwrap();
    guard
}

#[gpui_kit::test]
fn each_fact_is_its_label_over_its_value_from_the_left_edge_of_the_card_and_the_value_has_the_whole_width(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = drawn_card(cx, appearance, 4);
        let state = exact("tab-card-state-4");
        let card = exact("tab-card-4");
        assert!(state.0 > card.0 + 8.0, "the line of how the tab stands is inside the card's padding: the edge that the facts are to start at");
        for at in 0..3 {
            let (label, value, fact) = (exact(&format!("tab-card-label-4-{at}")), exact(&format!("tab-card-value-4-{at}")), exact(&format!("tab-card-fact-4-{at}")));
            assert!((label.0 - state.0).abs() < 0.05, "{appearance:?}: the label of fact {at} is at x {}, the line of how the tab stands at x {}: two left edges", label.0, state.0);
            assert!((value.0 - state.0).abs() < 0.05, "{appearance:?}: the value of fact {at} is at x {}, the line of how the tab stands at x {}: a place of its own", value.0, state.0);
            assert!(value.1 >= label.1 + label.3 - 0.05, "{appearance:?}: the value of fact {at} is under its label, not beside it");
            assert!(value.1 - (label.1 + label.3) < 3.0, "{appearance:?}: and close under it");
            assert!((value.2 - state.2).abs() < 0.05, "{appearance:?}: the value of fact {at} has the width of the card's text, {} of {}", value.2, state.2);
            assert!(fact.3 >= label.3 + value.3 - 0.05 && (fact.0 - label.0).abs() < 0.05, "{appearance:?}: the fact is its two boxes, one over the other");
        }
        // The room between two facts is more than the room between a label and its value, so that each pair reads as one.
        let (above, below) = (exact("tab-card-value-4-0"), exact("tab-card-label-4-1"));
        let between = below.1 - (above.1 + above.3);
        let inside = exact("tab-card-value-4-0").1 - (exact("tab-card-label-4-0").1 + exact("tab-card-label-4-0").3);
        assert!(between >= inside + 4.0, "{appearance:?}: {between} points between two facts and {inside} inside one");
    }
}
