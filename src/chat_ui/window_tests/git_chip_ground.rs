//! The line over the field that says where the git work stands (`Not committed` and its button) was a chip that stood half over the card's top edge, and a chip kept an
//! opaque fill there (`foot_chips`): on the see-through `theme.chip` the card's border ran through its words (b2017). The proof was the pixels of the border's row: what is
//! painted last over it, inside the line, is a fill that nothing shows through.
//!
//! Mended to the new fact (build326, his A948e of 2026-11-17): the line is a chip in the strip that stands ON the card's top edge, so none of it is across the edge and the
//! border cannot run through its words, whatever it is filled with. The proof is the box, which ends where the card begins, and the pixels of the border's row at the line:
//! the border is drawn there whole, and nothing opaque is painted over it.

use super::composer_and_bar::frames_of;
use super::*;
use crate::chat_ui::git_bar::GitBar;
use crate::chat_ui::{GitStep, GitView};
use std::rc::Rc;

/// A turn that is over, in a folder where nobody has committed what it changed.
fn turn_that_changed_files() -> Vec<Event> {
    vec![
        Event::User { text: "fix the parser".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The parser is fixed.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

#[gpui_kit::test]
fn the_card_border_does_not_run_through_the_words_of_the_git_line_over_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn_that_changed_files());
    view.update(cx, |view, _| {
        view.set_git_source(Rc::new(|_: &gpui_kit::App, _: &[String]| GitView { known: true, bar: Some(GitBar { step: GitStep::Commit, words: "Uncommitted".into(), busy: false, target: None }) }))
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let boxes = frames_of(window, cx);
        let line = *boxes.get("chat-git-bar").unwrap_or_else(|| panic!("the line is over the field: {:?}", names_with(&boxes, "chat-")));
        let card = *boxes.get("chat-field").expect("the card of the field is drawn");
        assert!(line.1 + line.3 <= card.1 + 0.5, "the line stands wholly over the card's top edge, in the strip: line {line:?}, card {card:?}");

        // The row of pixels that the card's border is drawn in, a few points into the words of the line (not on its button).
        let scale = window.scale_factor();
        let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
        let (x, y) = (line.0 + 3.0, card.1 + 0.4);
        let mut quads = window.painted_quads();
        // Quads of one layer share an order, and the scene keeps them as they were painted: the stable sort is the way that they are laid.
        quads.sort_by_key(|quad| quad.order);
        // A quad shows where its box and its mask meet: the card's outline is drawn as four strips that keep the whole box and are each masked to their own side.
        let over_the_point: Vec<_> = quads
            .iter()
            .filter(|quad| {
                let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
                let (right, bottom) = (left + points(quad.bounds.size.width), top + points(quad.bounds.size.height));
                let mask = quad.content_mask.bounds;
                let (mask_left, mask_top) = (points(mask.origin.x), points(mask.origin.y));
                let (mask_right, mask_bottom) = (mask_left + points(mask.size.width), mask_top + points(mask.size.height));
                x >= left.max(mask_left) && x < right.min(mask_right) && y >= top.max(mask_top) && y < bottom.min(mask_bottom)
            })
            .collect();
        let border = over_the_point
            .iter()
            .position(|quad| points(quad.border_widths.top) >= 0.5)
            .unwrap_or_else(|| panic!("the card's border is drawn in this row ({x}, {y}): {} quads cover it", over_the_point.len()));
        let after: Vec<f32> = over_the_point[border + 1..].iter().map(|quad| quad.background.as_solid().map_or(0.0, |fill| fill.a)).collect();
        assert!(
            after.iter().all(|alpha| *alpha < 0.999),
            "after the card's border (the {border}th painted here) something opaque is painted over it at the line, which should stand over the edge and not across it: {after:?}"
        );
    })
    .unwrap();
}
