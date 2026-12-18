//! The card of a tab is made of the anatomy of a card (`design::card`), and the window draws its numbers: the padding, the one room between
//! its parts with no line in it, the head, the rows of the list of programs, the facts, and the foot, last, at the bottom right. Its
//! corner, its ring and its shadow are the frame's own (`design::card`).

use super::*;
use crate::theme::Appearance;
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

/// A card of a tab that has a line of how it stands, three facts and `programs` rows of programs, with the foot of Open and Answer when the
/// tab `asks` for the person, drawn twice in a window of the test platform.
fn drawn_card(cx: &mut TestAppContext, appearance: Appearance, tab: usize, asks: bool, programs: usize) -> crate::probe::WindowGuard {
    drawn_card_with(cx, appearance, tab, asks, programs, None, None)
}

/// The same, with the mark of the agent that speaks for the tab and how it stands, which the head wears.
fn drawn_card_with(
    cx: &mut TestAppContext,
    appearance: Appearance,
    tab: usize,
    asks: bool,
    programs: usize,
    head_mark: Option<Mark>,
    head_status: Option<mark::Status>,
) -> crate::probe::WindowGuard {
    let found = Facts {
        branch: Some(facts::Branch { name: "fix-login".to_string(), ..Default::default() }),
        ports: vec![3000],
        pr: None,
        last: Some(Last { text: "Hi!".to_string(), who: "omp".to_string(), at: Some(100) }),
        state: Some(("Needs you: Merge it now?".to_string(), facts::Tone::Waiting)),
    };
    let rows = crate::testkit::facts::card(&found, 160);
    let theme = Theme::new(appearance);
    let listed = |at: usize| Listed {
        row: facts::ProgramRow {
            pane: at as u32 + 1,
            mark: (widgets::Tint::from(0x6b8cae), widgets::Face::Initials("cl".to_string())),
            name: format!("agent {at}"),
            folder: Some("~/alpha".to_string()),
            word: Some("Working".to_string()),
            tone: facts::Tone::Calm,
            kid: false,
            said: None,
            held: None,
            how: None,
        },
        link: false,
    };
    let (guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "claude".into(),
        hint: None,
        rows,
        panes: Vec::new(),
        local: true,
        tab,
        theme,
        workspace: gpui_kit::WeakEntity::new_invalid(),
        asks,
        gone: false,
        _tick: None,
        programs: (0..programs).map(listed).collect(),
        more: 0,
        procs: Vec::new(),
        answer: None,
        entries: Vec::new(),
        head_mark,
        head_status,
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
fn a_card_that_asks_for_nothing_has_no_foot(cx: &mut TestAppContext) {
    let _guard = drawn_card(cx, Appearance::Dark, 4, false, 1);
    for name in ["tab-card-foot-4", "tab-card-open-4", "tab-card-answer-4"] {
        assert!(crate::probe::drawn_of(name).is_none(), "{name} is not drawn on a card of a tab that waits for nobody");
    }
}

#[gpui_kit::test]
fn the_head_wears_the_mark_of_the_agent_before_its_name_and_the_line_of_how_the_tab_stands_is_under_the_name_beside_the_mark(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let tile: Mark = (widgets::Tint::from(0x6b8cae), widgets::Face::Initials("cl".to_string()));
        let _guard = drawn_card_with(cx, appearance, 4, false, 0, Some(tile), Some(mark::Status::Needs));
        let (card, head, state) = (exact("tab-card-4"), exact("tab-card-head-4"), exact("tab-card-state-4"));
        let (picture, name) = (exact("tab-card-head-4-mark"), exact("tab-card-head-4-title"));
        assert!(near(picture.0, head.0) && near(picture.2, card_kit::TILE), "{appearance:?}: the mark is a tile of {} at the head's left edge: {picture:?} in {head:?}", card_kit::TILE);
        assert!(near(name.0, picture.0 + card_kit::TILE + card_kit::GAP), "{appearance:?}: the name stands one gap after the mark: {name:?} {picture:?}");
        assert!(near(picture.1, name.1), "{appearance:?}: the mark is level with the name's line, not with the middle of two lines: {picture:?} {name:?}");
        assert!(near(state.0, name.0), "{appearance:?}: the line of how the tab stands begins where the name does, under it: {state:?} {name:?}");
        assert!(state.1 >= name.1 + name.3 - 0.05, "{appearance:?}: and is under it, not beside it");
        assert!(head.3 >= crate::scale::row_height(crate::scale::Row::Listed), "{appearance:?}: a head with a mark is the page's own row at the least: {head:?}");
        // Everything below the head begins at the card's own left edge, where the mark does: the name and the line are the only words that stand in from it.
        assert!(near(head.0, card.0 + anatomy::PAD), "{appearance:?}: the head is one padding in from the card's edge");
        let fact = exact("tab-card-label-4-0");
        assert!(near(fact.0, picture.0), "{appearance:?}: a fact's label begins where the mark does: {fact:?} {picture:?}");
    }
}
