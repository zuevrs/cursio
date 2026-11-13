//! The card of a tab is made of the anatomy of a card (`design::card`), and the window draws its numbers: the padding, the one room between
//! its parts with no line in it, the head, the rows of the list of programs, the facts, and the foot, last, at the bottom right. Its
//! corner, its ring and its shadow are the frame's own (`design::card::tests`), and `look_rules` keeps a border and a shadow of its own
//! from coming back.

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
    let rows = facts::card(&found, 160);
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
fn the_card_has_the_padding_and_the_one_room_between_its_parts_of_the_anatomy_and_no_line_in_it(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = drawn_card(cx, appearance, 4, false, 2);
        let card = exact("tab-card-4");
        assert!(near(card.2, WIDTH), "{appearance:?}: the card is as wide as it was, {} of {WIDTH}", card.2);

        // The head, a row of the kit of cards: the name over the line of how the tab stands, with the kit's room above and below the words, and the padding all round.
        // Mended for design39: the head was the anatomy's own (a name of 20 points and a line of 16 with a little room between them); it is the kit's row now (a name of 18, a line
        // of 15 right under it, 6 points of air above and under), at the head's left edge where the tab has no agent to show a mark of.
        let (head, state) = (exact("tab-card-head-4"), exact("tab-card-state-4"));
        assert!(near(head.0, card.0 + anatomy::PAD) && near(head.1, card.1 + anatomy::PAD), "{appearance:?}: the head is one padding in from the corner: {head:?} in {card:?}");
        assert!(near(state.0, head.0) && near(state.3, card_kit::NOTE_LINE), "{appearance:?}: the line of how the tab stands is one line of the quiet size at the head's left edge: {state:?}");
        assert!(near(state.1, head.1 + card_kit::PAD_Y + card_kit::TITLE_LINE), "{appearance:?}: the line is right under the name's line: {state:?} in {head:?}");
        assert!(near(head.3, card_kit::row_height(1.0, false)), "{appearance:?}: the head is the name's line and the line under it with the kit's room round them, and {} high", head.3);

        // The parts stand one gap apart and no line is between them (the hand-made line took five points more of every room).
        let programs = exact("tab-card-programs-4");
        assert!(near(programs.1, head.1 + head.3 + anatomy::GAP), "{appearance:?}: the programs begin {} under the head and a gap is {}", programs.1 - (head.1 + head.3), anatomy::GAP);
        let (first, second) = (exact("tab-card-program-4-0"), exact("tab-card-program-4-1"));
        assert!(near(first.3, anatomy::ROW) && near(second.3, anatomy::ROW), "{appearance:?}: a row of the list is {} high", first.3);
        assert!(near(second.1, first.1 + first.3 + anatomy::ROW_GAP), "{appearance:?}: the rows of a list are {} apart", second.1 - (first.1 + first.3));
        assert!(near(programs.3, 2.0 * anatomy::ROW + anatomy::ROW_GAP), "{appearance:?}: the list is its two rows and the room between them");

        let facts = exact("tab-card-facts-4");
        assert!(near(facts.1, programs.1 + programs.3 + anatomy::GAP), "{appearance:?}: the facts begin {} under the programs", facts.1 - (programs.1 + programs.3));
        let (above, below) = (exact("tab-card-fact-4-0"), exact("tab-card-fact-4-1"));
        assert!(near(below.1, above.1 + above.3 + anatomy::GAP), "{appearance:?}: a fact is {} under the one above it", below.1 - (above.1 + above.3));

        // With nothing to ask, the facts are the last part and the padding is what is under them.
        assert!(near(card.1 + card.3, facts.1 + facts.3 + anatomy::PAD), "{appearance:?}: the card ends one padding under its last part");
    }
}

#[gpui_kit::test]
fn the_foot_is_the_last_part_of_the_card_at_its_bottom_right_with_answer_last_and_the_buttons_are_no_longer_under_the_name(cx: &mut TestAppContext) {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = drawn_card(cx, appearance, 4, true, 1);
        let (card, head, programs, facts) = (exact("tab-card-4"), exact("tab-card-head-4"), exact("tab-card-programs-4"), exact("tab-card-facts-4"));
        let (foot, open, answer) = (exact("tab-card-foot-4"), exact("tab-card-open-4"), exact("tab-card-answer-4"));

        // Under the head are the programs, not the buttons: they stood there, with a line after them.
        assert!(near(programs.1, head.1 + head.3 + anatomy::GAP), "{appearance:?}: nothing is between the head and the programs but the room");

        // The foot is the one thing after the facts: one gap under them, and the padding under it.
        assert!(near(foot.1, facts.1 + facts.3 + anatomy::GAP), "{appearance:?}: the foot is {} under the facts", foot.1 - (facts.1 + facts.3));
        assert!(near(card.1 + card.3, foot.1 + foot.3 + anatomy::PAD), "{appearance:?}: the card ends one padding under its foot");

        // At the right, one padding from the edge: Open, one gap, Answer, the one that is wanted at the corner. The box a name stands for is
        // what is inside a button's own padding, so the button's side is that much more than the box's.
        assert!(near(foot.0 + foot.2, card.0 + card.2 - anatomy::PAD), "{appearance:?}: the foot ends one padding from the right edge: {foot:?} in {card:?}");
        let inside = foot.0 + foot.2 - (answer.0 + answer.2);
        assert!(inside > 0.0 && inside < anatomy::PAD * 2.0, "{appearance:?}: Answer is the last of the foot, at its right end, with the padding of a button: {foot:?} {answer:?}");
        assert!(answer.0 > open.0 + open.2, "{appearance:?}: Open is before Answer: {open:?} {answer:?}");
        assert!(
            near(answer.0 - (open.0 + open.2), 2.0 * inside + anatomy::GAP),
            "{appearance:?}: the two buttons are one gap apart, the padding of each between their words: {open:?} {answer:?}"
        );
        assert!(near(open.1 + open.3 / 2.0, answer.1 + answer.3 / 2.0), "{appearance:?}: the two share the middle of their row");
    }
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
