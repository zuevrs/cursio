//! The Branch view as a popover from the chip over the field of a Thread, put away the three ways that a popover is (`fix150`, b471; the
//! other popovers are in `popover_dismiss_tests.rs`). At 480 points the panel at the right has no room, so the chain opens the view as a popover
//! over the window: a press beside it puts it away, a second press on the chip puts it away and it stays away, and a wheel leaves it where it
//! stands. It has the scene of `branch_window_tests.rs` (real git in a folder of the test's own, a stand-in for `gh`), which it reads as a child.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::workspace::popover_dismiss_tests::{settled, wheel_at};
#[cfg(unix)]
use crate::workspace::popover_kit::click_at;

#[cfg(unix)]
fn popover_is_open(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some())
}

/// A Thread in a folder with a pull request, in a window of 480 points (a pane of 438: the chain stands from 420), and its chain pressed: the popover stands over it. The stand-in for
/// `gh` and the folder are given back, since they are taken away when they are dropped.
#[cfg(unix)]
fn with_the_popover_open(cx: &mut TestAppContext, name: &str) -> (StandIn, PathBuf, Scene) {
    let (gh, repo) = (StandIn::new(name), project(name, false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", "")]));
    let scene = scene(cx, (480.0, 700.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    show(cx, &scene, "chat-above-", "chat-above-branch");
    press_chip(cx, &scene);
    frame(cx, &scene);
    assert!(popover_is_open(cx, &scene), "the chip opens the Branch view as a popover at this width");
    (gh, repo, scene)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_in_the_thread_beside_the_popover_puts_it_away(cx: &mut TestAppContext) {
    let (_gh, repo, scene) = with_the_popover_open(cx, "press-away");
    // The card hangs under the chip in the head of the pane, so the Thread's room beside it is the room under it: a press there, in the middle of the card's width.
    let card = spots(cx, scene.handle, "branch-")["branch-card"];
    click_at(cx, scene.handle, card[0] + card[2] / 2.0, card[1] + card[3] + 60.0);
    frame(cx, &scene);
    assert!(!popover_is_open(cx, &scene), "a press beside the popover puts it away");
    let _ = fs::remove_dir_all(&repo);
}

/// The chip stands in the head of the pane, high in the window, and the card that it opens is in the window with all of it. A card that stood over the chip was drawn out of the top of the window: its
/// controls were out of reach, and a press at the top of the pane landed on the part of it that was left.
#[cfg(unix)]
#[gpui_kit::test]
fn the_popover_from_the_chip_in_the_head_stands_inside_the_window(cx: &mut TestAppContext) {
    let (_gh, repo, scene) = with_the_popover_open(cx, "press-inside");
    let card = spots(cx, scene.handle, "branch-")["branch-card"];
    assert!(card[0] >= 0.0 && card[1] >= 0.0 && card[0] + card[2] <= 480.0 && card[1] + card[3] <= 700.0, "the whole card is in the window of 480 by 700: {card:?}");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_second_press_on_the_chip_puts_the_popover_away_and_it_stays_away(cx: &mut TestAppContext) {
    let (_gh, repo, scene) = with_the_popover_open(cx, "press-chip");
    press_chip(cx, &scene);
    frame(cx, &scene);
    assert!(!popover_is_open(cx, &scene), "a second press on the chip puts the popover away, and does not put it away and open it again");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_wheel_over_the_thread_leaves_the_popover_open_and_where_it_stands(cx: &mut TestAppContext) {
    let (_gh, repo, scene) = with_the_popover_open(cx, "press-wheel");
    let before = spots(cx, scene.handle, "branch-");
    assert!(before.contains_key("branch-view"), "the popover is drawn: {:?}", before.keys().collect::<Vec<_>>());
    wheel_at(cx, scene.handle, 180.0, 200.0);
    settled(cx, scene.handle);
    assert!(popover_is_open(cx, &scene), "a wheel does not put the popover away");
    assert_eq!(spots(cx, scene.handle, "branch-"), before, "and it did not move");
    let _ = fs::remove_dir_all(&repo);
}
