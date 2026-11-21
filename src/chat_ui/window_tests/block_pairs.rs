//! The room between two blocks of an answer is the pair's (`code_blocks::gap_between`), read from the boxes that the window draws: the block under a
//! heading stands `HEADING_AFTER` under it, a heading stands `HEADING_BEFORE` under what is over it, a list stands `LIST_BEFORE` under the paragraph over it, what follows a
//! list stands `LIST_AFTER` under it, and every other pair stands a `BLOCK_GAP` apart.
//! The same numbers, pair by pair, for an answer that is one row of the list and for one that is cut into a row for each block, at every width: the
//! library has no gap of its own for a heading, so Cursio sets the room itself, and a long answer is the same answer as a short one.

use super::thread_dump::{Dump, WIDTHS, dump, open};
use super::thread_scenes::{HEADINGS, Scene, scenes};
use super::*;

/// The kind of a block from its name: `chat-heading-4000` is a `heading`.
fn kind_of(name: &str) -> &str {
    name.strip_prefix("chat-").and_then(|rest| rest.split('-').next()).unwrap_or(name)
}

/// What stands between each block of the answer of item 1 and the one under it: the two kinds and the room between their boxes.
pub(super) fn pairs(drawn: &Dump) -> Vec<(String, String, f32)> {
    drawn.blocks_of(1).windows(2).map(|pair| (kind_of(&pair[0].name).to_string(), kind_of(&pair[1].name).to_string(), pair[1].top - pair[0].bottom)).collect()
}

pub(super) fn said_in(name: &'static str, text: &str) -> Scene {
    let said = vec![super::thought_line::message("what does it do?"), Event::Started, Event::Said { text: text.into(), fresh: true }, Event::Done { how: chat::How::Fine, words: "done".into(), secs: 3 }];
    Scene::new(name, said)
}

pub(super) fn pair(above: &str, below: &str, pt: f32) -> (String, String, f32) {
    (above.to_string(), below.to_string(), pt)
}

/// The pairs of `HEADINGS`, which is one row of the list: a heading under a heading, the paragraph under it, the list under the paragraph, the heading after
/// the list, a list straight under a heading, a heading after a list, the paragraph under that one.
fn pairs_of_the_short_answer() -> Vec<(String, String, f32)> {
    vec![
        pair("heading", "heading", HEADING_AFTER),
        pair("heading", "prose", HEADING_AFTER),
        pair("prose", "list", LIST_BEFORE),
        pair("list", "heading", HEADING_BEFORE),
        pair("heading", "list", HEADING_AFTER),
        pair("list", "heading", HEADING_BEFORE),
        pair("heading", "prose", HEADING_AFTER),
    ]
}

/// The same blocks in an answer that is cut into rows: each paragraph is a row of its own, so the two paragraphs that the library keeps in ONE block of a short
/// answer (a `paragraph_gap` apart) are a pair of rows here, with the same room.
fn pairs_of_the_cut_answer() -> Vec<(String, String, f32)> {
    let mut cut = pairs_of_the_short_answer();
    cut.insert(2, pair("prose", "prose", BLOCK_GAP));
    cut
}

pub(super) fn same(read: &[(String, String, f32)], want: &[(String, String, f32)], what: &str) {
    let kinds = |list: &[(String, String, f32)]| list.iter().map(|(above, below, _)| format!("{above} > {below}")).collect::<Vec<_>>();
    assert_eq!(kinds(read), kinds(want), "{what}: the blocks are the ones that the text has");
    for ((above, below, pt), (_, _, want)) in read.iter().zip(want) {
        assert!((pt - want).abs() < 0.01, "{what}: {below} stands {pt} under {above}, and the pair's room is {want}: {read:?}");
    }
}

#[gpui_kit::test]
fn each_pair_of_blocks_of_a_short_answer_has_the_room_of_its_pair_at_every_width(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = scenes().into_iter().find(|scene| scene.name == "headings").expect("the state is in the list");
    let (_guard, handle, _terminal, view) = open(cx, &scene);
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        same(&pairs(&drawn), &pairs_of_the_short_answer(), &format!("the short answer at {width}"));
    }
}

/// The same blocks three times over are an answer of more than 12 blocks, which the list cuts into a row for each block: each pair has the room that it has in the
/// short answer (the two paragraphs of one block there are two rows here, `pairs_of_the_cut_answer`), and the pairs where one copy ends and the next begins (a
/// paragraph, then a heading) have the heading's room over it.
#[gpui_kit::test]
fn the_same_pairs_of_blocks_of_an_answer_cut_into_rows_have_the_same_room(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let text = [HEADINGS; 3].join("\n\n");
    let (_guard, handle, _terminal, view) = open(cx, &said_in("headings_cut", &text));
    let mut want = pairs_of_the_cut_answer();
    want.push(pair("prose", "heading", HEADING_BEFORE));
    want.extend(pairs_of_the_cut_answer());
    want.push(pair("prose", "heading", HEADING_BEFORE));
    want.extend(pairs_of_the_cut_answer());
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        assert!(drawn.blocks_of(1).len() > code_blocks::SPLIT_BLOCKS, "{width}: the answer is long enough to be cut into rows");
        same(&pairs(&drawn), &want, &format!("the cut answer at {width}"));
    }
}

/// The answer of forty blocks that the lints draw (a heading, a paragraph, a list and a rule, ten times) has, in each part: the paragraph under its heading,
/// the list under the paragraph, the rule under the list, and the next heading over the rule.
#[gpui_kit::test]
fn a_heading_paragraph_list_and_rule_in_a_long_answer_have_the_rooms_of_their_pairs(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = scenes().into_iter().find(|scene| scene.name == "long_answer_40_blocks").expect("the state is in the list");
    let (_guard, handle, _terminal, view) = open(cx, &scene);
    let drawn = dump(cx, handle, &view, 700.0);
    let read = pairs(&drawn);
    assert_eq!(read.len(), 39, "forty blocks have 39 pairs");
    // MENDED to the new fact (the zone of the rows, S12-09): the rule under the list is `LIST_AFTER` from it, and not a block gap.
    let part = [pair("heading", "prose", HEADING_AFTER), pair("prose", "list", LIST_BEFORE), pair("list", "rule", LIST_AFTER), pair("rule", "heading", HEADING_BEFORE)];
    let want: Vec<_> = part.iter().cycle().take(39).cloned().collect();
    same(&read, &want, "the long answer at 700");
}
