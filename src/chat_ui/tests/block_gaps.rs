//! The room between two blocks of an answer is the pair's (`code_blocks::gap_between`): the one rule that an answer drawn whole, an answer cut into a row for each block and
//! the body of a fold all read, so that what a person sees does not depend on how long the answer is. What the window draws of it, read from the boxes, is
//! `window_tests/block_pairs.rs`.

use super::*;
use code_blocks::{SharedBlock, SharedBullet, gap_between};

/// One block of each kind that an answer has.
fn kinds() -> Vec<(&'static str, SharedBlock)> {
    let bullets: std::sync::Arc<[SharedBullet]> = std::sync::Arc::from(vec![SharedBullet { depth: 0, marker: "-".into(), text: "one".into() }]);
    vec![
        ("prose", SharedBlock::Prose("words".into())),
        ("heading", SharedBlock::Heading(2, "A heading".into())),
        ("code", SharedBlock::Code { lang: "rust".into(), code: "fn main() {}".into() }),
        ("quote", SharedBlock::Quote("said".into())),
        ("list", SharedBlock::List(bullets)),
        ("call", SharedBlock::Call("run(x)".into())),
        ("rule", SharedBlock::Rule),
        ("fold", SharedBlock::Fold { summary: "more".into(), open: false, body: std::sync::Arc::from(Vec::new()) }),
    ]
}

#[test]
fn the_room_between_two_blocks_is_the_pairs_whatever_the_kinds_are() {
    for (above_name, above) in kinds() {
        for (below_name, below) in kinds() {
            let want = match (above_name, below_name) {
                ("heading", _) => HEADING_AFTER,
                (_, "heading") => HEADING_BEFORE,
                ("prose", "list") => LIST_BEFORE,
                // MENDED to the new fact (the zone of the rows, S12-09): what follows a list is `LIST_AFTER` from it, whatever it is that is not a heading (it was a block gap).
                ("list", _) => LIST_AFTER,
                _ => BLOCK_GAP,
            };
            assert_eq!(gap_between(&above, &below), want, "{below_name} under {above_name}");
        }
    }
}

#[test]
fn a_heading_under_a_heading_is_a_subtitle_and_stands_a_step_under_it() {
    let (title, subtitle) = (SharedBlock::Heading(2, "Title".into()), SharedBlock::Heading(3, "Subtitle".into()));
    assert_eq!(gap_between(&title, &subtitle), HEADING_AFTER, "the second heading is the first block of the first one's section");
    assert!(gap_between(&SharedBlock::Rule, &subtitle) > gap_between(&title, &subtitle), "a heading after a rule stands further off than one under a heading");
}

#[test]
fn a_list_stands_a_step_under_a_paragraph_and_a_block_gap_under_any_other_block_that_is_not_a_heading() {
    let kinds = kinds();
    let get = |name: &str| kinds.iter().find(|(kind, _)| *kind == name).map(|(_, block)| block).expect("a block of the kind");
    assert_eq!(gap_between(get("prose"), get("list")), LIST_BEFORE);
    for above in ["quote", "code", "rule", "call", "fold"] {
        assert_eq!(gap_between(get(above), get("list")), BLOCK_GAP, "a list under a {above} stands a block gap from it");
    }
    // MENDED to the new fact (the zone of the rows, S12-09): a list under a list is under a list, and takes the room that a list leaves under it.
    assert_eq!(gap_between(get("list"), get("list")), LIST_AFTER, "a list under a list stands the room that a list leaves");
    assert_eq!(gap_between(get("heading"), get("list")), HEADING_AFTER, "a list under a heading is the first block of its section");
    // MENDED to the new fact (the zone of the rows, S12-09): the paragraph after a list was a block gap from it; Cursor leaves 18 under a list (`LIST_AFTER`), two over the block gap.
    assert_eq!(gap_between(get("list"), get("prose")), LIST_AFTER, "the paragraph after a list is `LIST_AFTER` from it: the step of 8 is for what brings a list in");
}
