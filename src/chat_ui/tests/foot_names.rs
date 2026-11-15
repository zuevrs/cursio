//! The names that the pieces of the row over the field carry (b708, `pack_hidden_reds` t2). A piece that the row did not draw in a frame (folded behind a
//! shut `+N`, or no row at all) is not there to be pressed, so it has no name: `Acts::forget_unplaced`. `branch_view_gui.sh` was red from r163 because
//! `ctl chat-above-branch` pressed the box of a frame in which the chip of the branch had stood 124 points wide beside the line `Not pushed yet · Push`,
//! and the row of the next frame had folded it behind a `+1` of 37 points: the click fell on the empty place beside the `+1` and no popover opened. That chip is the chain
//! in the bar's foot now (`design50a_composer_row_where_access_context`, `branch_chip`): it keeps the name, the row has nothing to fold of it, and the bar forgets the name in
//! the frames in which it does not draw the chain (`slots::ChatView::bar`).

use super::*;
use crate::chat_ui::cursor::Acts;
use crate::probe;

/// Every name in `names` stands where a piece of the row (or the chain of the bar's foot) stood in the frame before.
#[cfg(feature = "offscreen")]
fn stood_in_an_earlier_frame(names: &[&str]) {
    let at = gpui_kit::Bounds::new(gpui_kit::point(px(195.0), px(757.0)), gpui_kit::size(px(124.0), px(24.0)));
    for name in names {
        probe::note(name, at);
    }
}

#[cfg(feature = "offscreen")]
fn known(name: &str) -> bool {
    probe::drawn_of(name).is_some()
}

#[cfg(feature = "offscreen")]
const EVERY_NAME: [&str; 9] = [
    "chat-above-branch",
    "chat-above-commit",
    "chat-above-localhost",
    "chat-git-bar",
    "chat-git-commit",
    "chat-git-push",
    "chat-git-pr",
    "chat-foot-chip-more",
    "chat-foot-chip-changes",
];

#[cfg(feature = "offscreen")]
#[test]
fn a_row_that_took_every_piece_forgets_nothing() {
    stood_in_an_earlier_frame(&EVERY_NAME);
    Acts::default().forget_unplaced();
    assert!(EVERY_NAME.iter().all(|name| known(name)), "a row that drew each piece it was given leaves the names where the pieces were drawn");
}

#[cfg(feature = "offscreen")]
#[test]
fn the_chain_of_the_bars_foot_is_no_piece_of_the_row_and_keeps_its_name_whatever_the_row_folds() {
    stood_in_an_earlier_frame(&EVERY_NAME);
    let acts = Acts { changes: Some(("Commit".to_string(), div().into_any_element())), ports: Some(("127.0.0.1:3000 Open".to_string(), div().into_any_element())) };
    acts.forget_unplaced();
    assert!(known("chat-above-branch"), "the row does not know the chain: a name that the bar gave it is the bar's to forget");
}

#[cfg(feature = "offscreen")]
#[test]
fn the_line_of_git_that_the_row_folded_loses_the_bar_and_the_button_of_each_step_and_the_commit_pill() {
    stood_in_an_earlier_frame(&EVERY_NAME);
    let acts = Acts { changes: Some(("Not pushed yet Push".to_string(), div().into_any_element())), ..Acts::default() };
    acts.forget_unplaced();
    for gone in ["chat-git-bar", "chat-git-commit", "chat-git-push", "chat-git-pr", "chat-above-commit"] {
        assert!(!known(gone), "{gone} is inside the piece that was not drawn");
    }
    for kept in ["chat-above-branch", "chat-above-localhost", "chat-foot-chip-more", "chat-foot-chip-changes"] {
        assert!(known(kept), "{kept} is not inside it");
    }
}

#[cfg(feature = "offscreen")]
#[test]
fn the_server_chip_that_the_row_folded_has_no_name() {
    stood_in_an_earlier_frame(&EVERY_NAME);
    let acts = Acts { ports: Some(("127.0.0.1:3000 Open".to_string(), div().into_any_element())), ..Acts::default() };
    acts.forget_unplaced();
    assert!(!known("chat-above-localhost"));
    assert!(known("chat-above-branch") && known("chat-git-bar"));
}

#[cfg(not(feature = "offscreen"))]
#[test]
fn names_are_known_to_offscreen_builds_only() {
    // The probe has no registry in a build without `offscreen`: the call is there, and says nothing.
    Acts::default().forget_unplaced();
    let _ = probe::drawn_of("chat-above-branch");
}
