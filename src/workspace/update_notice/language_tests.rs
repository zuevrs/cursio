//! The list and the card of the update notice in the ONE language of a block (design62_blocks_cards_look, his A949e): the head has at most ONE filled action and the sign that puts the list away
//! (and, since his A1013d, the quiet line of when the look was made, which was a foot of its own), the rows are told apart by a hairline that is inset (none runs under the head or after the last row),
//! a row is its mark, its name and what it is behind (beside the name where both fit one line, under it where they do not: `one_line_tests.rs`), and the act of a row is a quiet word unless it is
//! the one thing the list is for. The windows are GPUI's test platform with the rows given by hand
//! (`update_rows_tests::open`): nothing is started and nothing is asked of a network. Each test opens ONE window, as the others of the notice do.

use crate::design::card as anatomy;
use crate::widgets::Kind;
use crate::workspace::popover_kit::click;
use crate::workspace::update_rows_tests::{Scene, boxes, drawn, look, open, record, three};
use gpui_kit::TestAppContext;
use std::collections::BTreeMap;

const NEWEST: &str = "0.1.0-alpha.2";

/// Where a name was last drawn, exactly (`probe::all` rounds to whole points, which is too coarse for a line of one point): its left and top edge, its width and its height.
pub(super) fn at(name: &str) -> [f32; 4] {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("`{name}` is not drawn"));
    [x, y, w, h]
}

/// A window `width` points wide with the list open: from a wide one by the mark (every card was drawn before), from a narrow one by `Review` on the card, as a person does.
pub(super) fn opened(cx: &mut TestAppContext, width: f32, name: &str, rows: crate::update_check::Record) -> Scene {
    let wide = width > 400.0;
    let scene = open(cx, width, name, rows, wide);
    click(cx, scene.1, "", if wide { "update-mark" } else { "update-card-review" });
    scene
}

/// The kind of each button of the notice that was drawn since `forget_buttons`, by its id.
fn update_buttons() -> BTreeMap<String, Kind> {
    crate::widgets::buttons_drawn().into_iter().filter(|(id, _)| id.starts_with("update-")).collect()
}

/// The buttons of the notice that are filled (`Kind::Primary`).
fn filled(kinds: &BTreeMap<String, Kind>) -> Vec<&str> {
    kinds.iter().filter(|(_, kind)| **kind == Kind::Primary).map(|(id, _)| id.as_str()).collect()
}

/// What the list drew in a window of `width` points for Cursio and three agents: the places of its names, exact where they are read with `at`.
pub(super) fn the_list(cx: &mut TestAppContext, width: f32, name: &str) -> (Scene, BTreeMap<String, [f32; 4]>) {
    let scene = opened(cx, width, name, record(NEWEST, three()));
    let all = boxes(cx, scene.1);
    (scene, all)
}

#[gpui_kit::test]
fn two_agents_to_update_make_update_all_the_one_filled_action_and_the_rows_keep_their_act_quiet(cx: &mut TestAppContext) {
    let scene = opened(cx, 1440.0, "filled_all", record(NEWEST, three()));
    crate::widgets::forget_buttons();
    let all = boxes(cx, scene.1);
    for name in ["update-list-all", "update-list-update-app", "update-list-update-claude", "update-list-update-codex"] {
        assert!(drawn(&all, name), "{name}: {:?}", all.keys().collect::<Vec<_>>());
    }
    let kinds = update_buttons();
    assert_eq!(filled(&kinds), ["update-list-all"], "ONE filled action in the list, and it is `Update all`: {kinds:?}");
    assert!(
        kinds.iter().filter(|(id, _)| id.starts_with("update-list-update")).all(|(_, kind)| *kind == Kind::Quiet),
        "the rows only say that they are behind, and their buttons are ghosts (Cursio's own too): {kinds:?}"
    );
}

#[gpui_kit::test]
fn one_agent_alone_has_the_one_filled_button_in_its_row_and_no_update_all_over_a_single_row(cx: &mut TestAppContext) {
    let scene = opened(cx, 1440.0, "filled_lone", record("", vec![look("claude", "2.1.2", "2.1.9")]));
    crate::widgets::forget_buttons();
    let all = boxes(cx, scene.1);
    assert!(drawn(&all, "update-list-update-claude") && !drawn(&all, "update-list-all"), "{:?}", all.keys().collect::<Vec<_>>());
    let kinds = update_buttons();
    assert_eq!(filled(&kinds).len(), 1, "one button, and it is the filled one: {kinds:?}");
    assert!(kinds.iter().any(|(id, kind)| id.starts_with("update-list-update") && *kind == Kind::Primary), "{kinds:?}");
}

#[gpui_kit::test]
fn cursio_and_one_agent_have_two_quiet_buttons_and_no_filled_one_since_none_is_the_one(cx: &mut TestAppContext) {
    let scene = opened(cx, 1440.0, "filled_none", record(NEWEST, vec![look("claude", "2.1.2", "2.1.9")]));
    crate::widgets::forget_buttons();
    let all = boxes(cx, scene.1);
    assert!(drawn(&all, "update-list-update-app") && drawn(&all, "update-list-update-claude") && !drawn(&all, "update-list-all"), "{:?}", all.keys().collect::<Vec<_>>());
    let kinds = update_buttons();
    assert!(filled(&kinds).is_empty(), "no filled action where none is the one: {kinds:?}");
}

#[gpui_kit::test]
fn the_card_of_one_thing_has_update_as_its_one_filled_action_and_later_as_a_quiet_word(cx: &mut TestAppContext) {
    let scene = open(cx, 1440.0, "card_one", record("", vec![look("claude", "2.1.2", "2.1.9")]), false);
    crate::widgets::forget_buttons();
    let all = boxes(cx, scene.1);
    assert!(drawn(&all, "update-card-later") && drawn(&all, "update-card-update"), "{:?}", all.keys().collect::<Vec<_>>());
    let kinds = update_buttons();
    assert_eq!(filled(&kinds), ["update-card-update"], "{kinds:?}");
    assert_eq!(kinds.get("update-card-later"), Some(&Kind::Quiet), "{kinds:?}");
}

#[gpui_kit::test]
fn the_card_of_several_things_has_review_as_its_one_filled_action_and_later_as_a_quiet_word(cx: &mut TestAppContext) {
    let scene = open(cx, 1440.0, "card_several", record(NEWEST, three()), false);
    crate::widgets::forget_buttons();
    let all = boxes(cx, scene.1);
    assert!(drawn(&all, "update-card-later") && drawn(&all, "update-card-review"), "{:?}", all.keys().collect::<Vec<_>>());
    let kinds = update_buttons();
    assert_eq!(filled(&kinds), ["update-card-review"], "{kinds:?}");
    assert_eq!(kinds.get("update-card-later"), Some(&Kind::Quiet), "{kinds:?}");
}

/// The head is its title over the quiet line, and the rows are told apart by inset hairlines, in a window `width` points wide.
fn head_and_rules(cx: &mut TestAppContext, width: f32, name: &str) {
    let keys = ["app", "claude", "codex", "gemini"];
    let (_scene, all) = the_list(cx, width, name);
    let list = at("update-list");

    // The head is its title over the one quiet line that says when the look was made (his A1013d, `pack_cards_text_walls_1119`: that line was the foot of the list and is the head's own now):
    // `Update all` and the sign that puts the list away stand on one level in it, `Update all` first, and the head is as high as those two lines with the room above and below them.
    // MENDED to the new fact: the head was one line high, as a button with its room (40), and the list had a foot of its own.
    let (head, update_all, close) = (at("update-list-head"), at("update-list-all"), at("update-list-close"));
    let two_lines = 2.0 * crate::controls::card_kit::PAD_Y + crate::controls::card_kit::TITLE_LINE + crate::controls::card_kit::NOTE_LINE;
    assert!((head[3] - two_lines).abs() < 0.5, "{width}: the head is its title and the quiet line, {two_lines} points: {head:?}");
    assert!(update_all[0] + update_all[2] <= close[0] + 0.5, "{width}: `Update all` before the sign: {update_all:?} {close:?}");
    for part in [update_all, close] {
        assert!(part[1] >= head[1] - 0.5 && part[1] + part[3] <= head[1] + head[3] + 0.5, "{width}: {part:?} stands in the head {head:?}");
        assert!(((part[1] + part[3] / 2.0) - (head[1] + head[3] / 2.0)).abs() < 0.5, "{width}: {part:?} stands in the middle of the head's height");
    }

    // A hairline between each two rows and none after the last: three for four rows, each a point high, each inset by the card's room at both sides, each between its two rows.
    for pair in keys.windows(2) {
        let rule = at(&format!("update-list-rule-{}", pair[0]));
        let (above, below) = (at(&format!("update-list-row-{}", pair[0])), at(&format!("update-list-row-{}", pair[1])));
        assert!((rule[3] - 1.0).abs() < 0.01, "{width}: a rule is a point high: {rule:?}");
        assert!(rule[0] >= list[0] + anatomy::PAD - 0.5, "{width}: the rule is inset at its left: {rule:?} in {list:?}");
        assert!(rule[0] + rule[2] <= list[0] + list[2] - anatomy::PAD + 0.5, "{width}: the rule is inset at its right: {rule:?} in {list:?}");
        assert!(rule[1] >= above[1] + above[3] - 0.5 && rule[1] + rule[3] <= below[1] + 0.5, "{width}: the rule stands between {above:?} and {below:?}: {rule:?}");
    }
    assert!(!drawn(&all, "update-list-rule-gemini"), "{width}: nothing follows the last row: {:?}", all.keys().collect::<Vec<_>>());

    // The list is its head, its rows and its three rules, and nothing else (MENDED: and its foot, which is gone into the head): a line from edge to edge under the head or after the last row would be a point more.
    let rows: f32 = keys.iter().map(|key| at(&format!("update-list-row-{key}"))[3]).sum();
    assert!((list[3] - (head[3] + rows + 3.0)).abs() < 0.5, "{width}: the list is {} high, its parts make {}", list[3], head[3] + rows + 3.0);
}

#[gpui_kit::test]
fn at_1440_the_head_is_one_line_and_no_rule_runs_to_an_edge(cx: &mut TestAppContext) {
    head_and_rules(cx, 1440.0, "rules_wide");
}

#[gpui_kit::test]
fn at_384_the_head_is_one_line_and_no_rule_runs_to_an_edge(cx: &mut TestAppContext) {
    head_and_rules(cx, 384.0, "rules_narrow");
}

/// The words of a row (its name and its versions, wherever they stand) keep clear of its button, and the button is the act of a row, in a window `width` points wide. MENDED to the new fact
/// (his A1013d, `pack_cards_text_walls_1119`): this said that the versions stand UNDER the name in every row and that the foot is one line; the versions stand beside the name where both fit one
/// line (`update_notice/one_line_tests.rs`), and the foot is the head's own quiet line, so what is left of it here is what holds in both layouts.
fn the_words_of_a_row_keep_clear_of_its_button(cx: &mut TestAppContext, width: f32, name: &str) {
    let (_scene, _all) = the_list(cx, width, name);
    for key in ["app", "claude", "codex"] {
        let (title, note) = (at(&format!("update-list-{key}-title")), at(&format!("update-list-{key}-note")));
        let (row, press) = (at(&format!("update-list-row-{key}")), at(&format!("update-list-update-{key}")));
        assert!(title[0] + title[2] <= press[0] + 0.5 && note[0] + note[2] <= press[0] + 0.5, "{width} {key}: neither stands over the button: {press:?}");
        assert!((press[3] - crate::controls::card_kit::ROW_BUTTON).abs() < 0.5, "{width} {key}: the act of a row is a button of 24 points: {press:?}");
        assert!(press[1] >= row[1] && press[1] + press[3] <= row[1] + row[3] + 0.5, "{width} {key}: {press:?} stands in its row {row:?}");
    }
}

#[gpui_kit::test]
fn at_1440_the_words_of_a_row_keep_clear_of_its_button(cx: &mut TestAppContext) {
    the_words_of_a_row_keep_clear_of_its_button(cx, 1440.0, "clear_wide");
}

#[gpui_kit::test]
fn at_384_the_words_of_a_row_keep_clear_of_its_button(cx: &mut TestAppContext) {
    the_words_of_a_row_keep_clear_of_its_button(cx, 384.0, "clear_narrow");
}
