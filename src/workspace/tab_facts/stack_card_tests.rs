//! The card of a stack says who is in it, how each of them stands and what was said last under the name of whoever said it, and keeps what is secondary (where each works, what it
//! runs on, the facts under the list) behind its dots, which show it and hide it again with nothing above them moving (A1591).

use super::*;
use crate::theme::Appearance;
use crate::workspace::popover_kit::{click, window};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

const TAB: usize = 6;

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn is_drawn(name: &str) -> bool {
    crate::probe::drawn_of(name).is_some()
}

/// A member of the stack as the window would make its row: an agent that stands as `word` says, with the folder it works in.
fn member(pane: u32, name: &str, word: Option<&str>, folder: Option<&str>) -> PaneEntry {
    PaneEntry {
        row: facts::ProgramRow {
            pane,
            mark: (widgets::Tint::from(0x6b8cae), widgets::Face::Initials(name.chars().take(2).collect())),
            name: name.to_string(),
            folder: folder.map(str::to_string),
            word: word.map(str::to_string),
            tone: facts::Tone::Calm,
            kid: false,
            said: None,
            held: None,
            how: None,
        },
        status: None,
        memory: None,
        link: false,
    }
}

fn frame(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .unwrap();
}

/// The card of the stack with these members, these facts under them and this author of the latest words, drawn as it stands before anything is pressed.
fn drawn(cx: &mut TestAppContext, entries: Vec<PaneEntry>, found: &Facts, author: Option<(PaneId, String)>) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle) {
    let theme = Theme::new(Appearance::Dark);
    let rows = crate::testkit::facts::card(found, 160);
    let (guard, handle, _card) = window(cx, move |_, _| FactsCard {
        label: "stack".into(),
        hint: None,
        rows,
        panes: Vec::new(),
        local: true,
        tab: TAB,
        theme,
        workspace: gpui_kit::WeakEntity::new_invalid(),
        asks: false,
        gone: false,
        _tick: None,
        programs: Vec::new(),
        more: 0,
        procs: Vec::new(),
        answer: None,
        entries,
        head_mark: None,
        head_status: None,
        author,
        details: false,
    });
    frame(cx, handle);
    (guard, handle)
}

fn three() -> Vec<PaneEntry> {
    vec![member(1, "pi", Some("Idle"), Some("~/alpha")), member(2, "dsh", Some("Done"), Some("~/alpha")), member(3, "Terminal", None, Some("~/alpha"))]
}

fn with_ports() -> Facts {
    Facts { ports: vec![53867, 54183], branch: Some(facts::Branch { name: "main".to_string(), dirty: 3, is_default: true, ..Default::default() }), ..Facts::default() }
}

#[gpui_kit::test]
fn the_card_of_a_stack_lists_each_member_with_its_mark_and_its_state_and_says_the_latest_words_under_whoever_said_them(cx: &mut TestAppContext) {
    let (_guard, _handle) = drawn(cx, three(), &with_ports(), Some((2, "Cuckoo!".to_string())));
    for at in 0..3 {
        let (row, mark) = (exact(&format!("tab-card-row-{TAB}-{at}")), exact(&format!("tab-card-row-mark-{TAB}-{at}")));
        assert!(mark.0 >= row.0 - 0.05 && mark.0 + mark.2 <= row.0 + row.2 + 0.05 && mark.1 >= row.1 - 0.05 && mark.1 + mark.3 <= row.1 + row.3 + 0.05, "member {at} wears its mark inside its row");
    }
    for at in [0, 1] {
        assert!(is_drawn(&format!("tab-card-row-word-{TAB}-{at}")), "member {at} says how it stands");
    }
    assert!(!is_drawn(&format!("tab-card-row-word-{TAB}-2")), "a shell at its prompt stands at nothing and says none");
    // The words stand in the row of the member that said them, under its name, and in no other.
    let (row, said) = (exact(&format!("tab-card-row-{TAB}-1")), exact(&format!("tab-card-said-{TAB}-1")));
    assert!(said.1 >= row.1 - 0.05 && said.1 + said.3 <= row.1 + row.3 + 0.05, "the latest words are inside the row of whoever said them: {said:?} in {row:?}");
    assert!(said.1 > row.1 + 8.0, "and under its name, not on the line of it: {said:?} in {row:?}");
    assert!(!is_drawn(&format!("tab-card-said-{TAB}-0")) && !is_drawn(&format!("tab-card-said-{TAB}-2")), "nobody else has words under its name");
}

#[gpui_kit::test]
fn the_card_of_a_stack_keeps_where_each_works_and_the_facts_behind_its_dots(cx: &mut TestAppContext) {
    let (_guard, _handle) = drawn(cx, three(), &with_ports(), Some((2, "Cuckoo!".to_string())));
    for at in 0..3 {
        assert!(!is_drawn(&format!("tab-card-row-place-{TAB}-{at}")), "member {at} says nothing of its folder before the dots are pressed");
    }
    assert!(!is_drawn(&format!("tab-card-fact-{TAB}-0")), "and the ports and the changes are not said");
    assert!(is_drawn(&format!("tab-card-more-{TAB}")), "the dots are there, since there is something behind them");
}

#[gpui_kit::test]
fn the_dots_show_the_details_and_hide_them_again_and_nothing_above_them_moves(cx: &mut TestAppContext) {
    let (_guard, handle) = drawn(cx, three(), &with_ports(), Some((2, "Cuckoo!".to_string())));
    let at_rest: Vec<(f32, f32, f32)> = (0..3).map(|at| exact(&format!("tab-card-row-{TAB}-{at}"))).map(|(x, y, w, _)| (x, y, w)).collect();
    let card = exact(&format!("tab-card-{TAB}"));
    let dots = exact(&format!("tab-card-more-{TAB}"));
    click(cx, handle, "tab-card-", &format!("tab-card-more-{TAB}"));
    frame(cx, handle);
    assert!(is_drawn(&format!("tab-card-row-place-{TAB}-0")), "the press shows where each works");
    assert!(is_drawn(&format!("tab-card-fact-{TAB}-0")), "and the facts under the list");
    for (at, before) in at_rest.iter().enumerate() {
        let (x, y, w, _) = exact(&format!("tab-card-row-{TAB}-{at}"));
        assert!((x - before.0).abs() < 0.05 && (y - before.1).abs() < 0.05 && (w - before.2).abs() < 0.05, "member {at} stays where it stood: {:?} then {:?}", before, (x, y, w));
    }
    let pressed = exact(&format!("tab-card-more-{TAB}"));
    assert!((pressed.0 - dots.0).abs() < 0.05 && (pressed.1 - dots.1).abs() < 0.05, "the dots stay under the pointer that pressed them: {dots:?} then {pressed:?}");
    let facts = exact(&format!("tab-card-facts-{TAB}"));
    assert!(facts.1 >= pressed.1 + pressed.3 - 0.05, "the facts open under the dots: {facts:?} under {pressed:?}");
    let card_open = exact(&format!("tab-card-{TAB}"));
    assert!((card_open.0 - card.0).abs() < 0.05 && (card_open.1 - card.1).abs() < 0.05 && (card_open.2 - card.2).abs() < 0.05, "the card keeps its corner and its width");
    click(cx, handle, "tab-card-", &format!("tab-card-more-{TAB}"));
    frame(cx, handle);
    assert!(!is_drawn(&format!("tab-card-row-place-{TAB}-0")) && !is_drawn(&format!("tab-card-fact-{TAB}-0")), "pressed again, the details go");
}

#[gpui_kit::test]
fn no_dots_stand_where_nothing_is_behind_them(cx: &mut TestAppContext) {
    let bare = vec![member(1, "pi", Some("Idle"), None), member(2, "dsh", Some("Done"), None)];
    let (_guard, _handle) = drawn(cx, bare, &Facts::default(), None);
    assert!(is_drawn(&format!("tab-card-row-{TAB}-1")), "the members are listed");
    assert!(!is_drawn(&format!("tab-card-more-{TAB}")), "no dots: nothing is made up to put behind them");
}

#[gpui_kit::test]
fn a_failing_check_is_said_whether_the_dots_are_pressed_or_not(cx: &mut TestAppContext) {
    let failing = Facts { pr: Some(facts::PrFact { number: 7, state: facts::PrState::Open, checks: facts::Checks::Failing }), ..Facts::default() };
    let (_guard, _handle) = drawn(cx, three(), &failing, None);
    assert!(is_drawn(&format!("tab-card-fact-{TAB}-0")), "what failed is read at rest");
}
