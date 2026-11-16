//! The words of the foot line are one size (the owner's A948d, his shot of the row under the field: the block with `Supervised` did not fit the row with the folder and the branch).
//! A chip of the bar is a Button of the kit, which draws its words at `text_xs` over any size given to it; the chain of the folder and the branch is a plain box, and it drew them a
//! point smaller. The boxes cannot say a size (a Button and a plain box have lines of their own height), but one word does: the branch is given the very word that the access chip says,
//! and the two stand in boxes of the same width only when the two are drawn at the same size. No agent runs: the Thread is told by hand.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread};
use super::*;

#[gpui_kit::test]
fn the_word_of_the_access_chip_and_the_same_word_in_the_chain_are_drawn_at_one_size(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    view.update(cx, |view, _| {
        view.set_where_source(std::rc::Rc::new(|_: &gpui_kit::App| Some(crate::chat_ui::branch_chip::WhereNow { branch: Some("Supervised".into()), worktree: false })))
    });
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 1100.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width} points: {:?}", names_with(&boxes, "chat-")));
            let (access, branch) = (at("chat-access-words"), at("chat-where-branch"));
            assert!(
                (access.2 - branch.2).abs() <= 1.0,
                "the word `Supervised` is {} wide on the access chip and {} wide in the chain at {width} points: one is drawn a size smaller than the other",
                access.2,
                branch.2
            );
        }
    })
    .unwrap();
}
