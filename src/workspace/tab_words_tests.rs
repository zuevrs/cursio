//! The words on a tab (`tab_words`, b3317), in a window: off until asked for; with the switch on, a tab whose agent works, asks or ended has a capsule after its title with the word of how it stands, where the
//! tab has room for it; a pinned tab has none, and a tab that says a line (b3318) has none while it does; the word follows the agent. The rules of room and of words as numbers are `tab_words.rs`.
//! The scene (`open`, `says`, `asks`, `pass`) is the one the tests of the line on a tab use (`tab_announce_tests.rs`).

use super::popover_kit::spots;
use super::tab_announce_tests::{asks, open, pass, says, Scene, FIRST};
use super::tab_words::{state_word, Capsule};
use super::*;
use crate::wire::AgentState;
use gpui_kit::TestAppContext;

/// What the capsule of the tab at `ix` says on a chip of the width `cell` whose title has `letters` letters, as the strip works it out from the panes.
fn capsule(cx: &mut TestAppContext, scene: &Scene, ix: usize, cell: Option<f32>, letters: usize) -> Option<Capsule> {
    cx.update(|cx| scene.view.read(cx).tab_capsule_now(ix, cell, letters, cx))
}

/// Which capsules are drawn: the names of their probes.
fn drawn(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    spots(cx, scene.handle, "tab-words-").into_keys().collect()
}

#[gpui_kit::test]
fn with_the_switch_off_no_tab_has_a_capsule(cx: &mut TestAppContext) {
    let scene = open(cx, false, 3);
    says(cx, &scene, FIRST + 1, AgentState::Done, AgentState::Working, None);
    asks(cx, &scene, FIRST + 2, "Which branch?");
    pass(cx, &scene, 6000);
    assert!(drawn(cx, &scene).is_empty(), "the switch is off: marks only");
    assert_eq!((capsule(cx, &scene, 1, None, 5), capsule(cx, &scene, 2, None, 5)), (None, None));
}

#[gpui_kit::test]
fn a_tab_whose_agent_works_has_the_word_and_a_tab_with_no_agent_has_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    says(cx, &scene, FIRST + 1, AgentState::Done, AgentState::Working, None);
    pass(cx, &scene, 100);
    assert_eq!(drawn(cx, &scene), ["tab-words-1"], "the tab at work has one, and the tabs of shells have none");
    let said = capsule(cx, &scene, 1, None, 5).expect("the tab at work says how it stands");
    assert_eq!(said, Capsule { status: mark::Status::Working, text: state_word(mark::Status::Working) });
    assert_eq!(capsule(cx, &scene, 0, None, 5), None, "a tab with nothing to say says nothing");
}

#[gpui_kit::test]
fn a_tab_that_asks_has_the_word_where_it_has_room_and_none_where_it_has_not(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    asks(cx, &scene, FIRST + 1, "Which branch?");
    pass(cx, &scene, 100);
    let word = Capsule { status: mark::Status::Needs, text: state_word(mark::Status::Needs) };
    assert_eq!(capsule(cx, &scene, 1, Some(200.0), 5), Some(word), "a tab of the most has room");
    assert_eq!(capsule(cx, &scene, 1, None, 5), Some(word), "so has one that hugs a short title");
    assert_eq!(capsule(cx, &scene, 1, None, 40), None, "one that hugs a long title would have it squeezed out: its mark says how it stands");
    assert_eq!(capsule(cx, &scene, 1, Some(90.0), 5), None, "and a narrow one has its mark and nothing else");
}

#[gpui_kit::test]
fn the_capsule_stands_after_the_title_before_the_x_and_a_pinned_tab_has_none(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    asks(cx, &scene, FIRST + 1, "Which branch?");
    pass(cx, &scene, 6000);
    let at = |cx: &mut TestAppContext, name: &str| spots(cx, scene.handle, name).get(name).copied();
    let title = at(cx, "tabs-title-name-1").expect("the title is drawn");
    let words = at(cx, "tab-words-1").expect("the capsule is drawn");
    assert!(title[0] < words[0], "the capsule is after the title: title at {}, capsule at {}", title[0], words[0]);
    if let Some(close) = at(cx, "tab-close-1") {
        assert!(words[0] < close[0], "and before the x: capsule at {}, the x at {}", words[0], close[0]);
    }
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            let id = ws.tabs[1].id;
            ws.set_pinned(id, true, cx);
        })
    });
    pass(cx, &scene, 100);
    assert!(drawn(cx, &scene).is_empty(), "a pinned tab is its mark and nothing else");
}

#[gpui_kit::test]
fn a_tab_that_says_a_line_has_no_capsule_while_it_does_and_the_word_is_back_with_the_title(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    asks(cx, &scene, FIRST + 1, "Which branch?");
    pass(cx, &scene, 100);
    assert!(drawn(cx, &scene).is_empty(), "the line stands in the place of the title, and says what the word would");
    pass(cx, &scene, 6000);
    assert_eq!(drawn(cx, &scene), ["tab-words-1"], "after five seconds the title is back and the word with it");
}

#[gpui_kit::test]
fn the_word_follows_the_agent(cx: &mut TestAppContext) {
    let scene = open(cx, true, 3);
    says(cx, &scene, FIRST + 2, AgentState::Done, AgentState::Working, None);
    pass(cx, &scene, 100);
    assert_eq!(capsule(cx, &scene, 2, None, 5).map(|said| said.status), Some(mark::Status::Working));
    asks(cx, &scene, FIRST + 2, "Run the tests?");
    pass(cx, &scene, 6000);
    let said = capsule(cx, &scene, 2, None, 5).expect("it asks now");
    assert_eq!((said.status, said.text), (mark::Status::Needs, state_word(mark::Status::Needs)));
    assert_eq!(drawn(cx, &scene), ["tab-words-2"], "one capsule for the tab, whatever it says");
}
