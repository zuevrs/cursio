//! How a popover is put away (`fix150`, b471; Tern 0.9.7 mended "menus and popovers close when you click, scroll or pinch outside them, or
//! click their button again"). The window draws its popovers in three ways, and each is tried with a press beside it, with a second press on
//! the button that opened it, and with a wheel beside it:
//!
//! - a menu that is a layer over the whole window which takes every press (`controls::popup_layer`, `widgets::menu_overlay`): the pane's
//!   menu is read here for all of them (the tab's, a file's, a Session's, a block's, a message's ...), since they are one function;
//! - the checks of a pull request, from the chip in the head of the Changes panel (`ship_popover`): a layer over the panel;
//! - the Branch view from the chip over the field of a Thread (`render_branch_popover`): a layer over the window, in
//!   `ship/branch_popover_press_tests.rs`, which has the folder of real git that the chip needs;
//! - the picker of branches, from the chip of the branch in the foot of the Changes panel (`ship_branch_menu`): it stands in the foot itself,
//!   under the chip, takes no layer, and listens for a press anywhere in the window but on it.
//!
//! A wheel is not a way to put one away: each popover stands on a control that does not scroll (the head of a pane, the panel's head, the
//! chip over the field), so a wheel never leaves one floating over something that moved, and a person who scrolls with one open finds it where
//! it was. The tests pin that as it is, so that closing on a wheel, if it is ever asked for, is a change that someone made.

use super::card::View;
use super::door_tests::{quiet_workspace, tab_of};
use super::float_window_tests::{Scene, open};
use super::popover_kit::{click, click_at, spots, window};
use super::*;
use crate::gitops::{Branch, Check, CheckState, Checks, File, Mergeable, Pr, PrState, Status};
use crate::testkit::scratch::Scratch;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Frames with time between them, so that what arrives (a menu mounts in a moment, a panel eases in) is where it comes to rest.
pub(in crate::workspace) fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
}

/// A wheel at this point of the window, as a trackpad makes it, and a frame after it.
pub(in crate::workspace) fn wheel_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-240.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The middle of a box that `spots` read, for a click or a wheel.
fn middle(at: [f32; 4]) -> (f32, f32) {
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

// ---- a menu that is a layer over the window ----------------------------------------------------------------------------------------------

fn menu_is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).pane_menu.is_some())
}

/// The menu of pane 1 in a tab of three panes, where the right button would bring it up: away from the dots of the head, which a menu that
/// opens under the pointer would cover (the second press on a button that stands under its own menu is a press on the menu).
fn with_the_menu_open(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[1, 2, 3], &[4]]);
    let (handle, view) = (scene.1, &scene.2);
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_head_menu(1, at, window, cx))).expect("the window is open");
    settled(cx, handle);
    assert!(menu_is_open(cx, view), "the menu of the pane is open");
    assert!(spots(cx, handle, "pane-move-").contains_key("pane-move-1"), "and the dots of the head are not under it");
    scene
}

#[gpui_kit::test]
fn a_press_beside_the_menu_of_a_pane_puts_it_away_and_the_press_goes_no_further(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_menu_open(cx);
    // The head of the third pane: a press on it, with nothing over it, gives that pane the keyboard.
    let heads = spots(cx, handle, "pane-head-");
    let head = *heads.get("pane-head-3").unwrap_or_else(|| panic!("the head of pane 3 is not drawn; what is: {:?}", heads.keys().collect::<Vec<_>>()));
    let (x, y) = middle(head);
    click_at(cx, handle, x, y);
    settled(cx, handle);
    assert!(!menu_is_open(cx, &view), "a press beside the menu puts it away");
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 1, "and it is the menu's alone: the pane under it did not take the keyboard");
}

#[gpui_kit::test]
fn a_press_on_the_dots_of_the_head_while_the_menu_stands_elsewhere_puts_it_away_and_the_dots_do_not_open_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_menu_open(cx);
    click(cx, handle, "pane-move-", "pane-move-1");
    settled(cx, handle);
    assert!(!menu_is_open(cx, &view), "the press on the dots puts the menu away, and does not put it away and open it again");
}

#[gpui_kit::test]
fn a_wheel_beside_the_menu_of_a_pane_leaves_it_open_and_where_it_stands(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_menu_open(cx);
    let before = spots(cx, handle, "pane-menu-");
    assert!(!before.is_empty(), "the lines of the menu are drawn");
    let heads = spots(cx, handle, "pane-head-");
    let (x, y) = middle(heads["pane-head-3"]);
    wheel_at(cx, handle, x, y + 120.0);
    settled(cx, handle);
    assert!(menu_is_open(cx, &view), "a wheel does not put the menu away");
    assert_eq!(spots(cx, handle, "pane-menu-"), before, "and the menu did not move");
}

// ---- the checks of a pull request, over the Changes panel ---------------------------------------------------------------------------------

/// An open pull request #15 into `main` whose five checks passed.
fn pull_request() -> Pr {
    let items = (0..5).map(|ix| Check { name: format!("check {ix}"), state: CheckState::Passed, workflow: Some("ci".into()), url: None }).collect();
    Pr {
        number: 15,
        state: PrState::Open,
        url: "https://github.com/example/alpha/pull/15".into(),
        title: "Rename parse to read_rows".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "cursio/rename-api".into(),
        base: "main".into(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

/// One pane and the Changes panel open at the right, told of `pull_request` as what GitHub last said of the branch (the panel follows the folder
/// it follows and has no tree, so nothing here asks git or GitHub), with its chip in the head. The checks are shut.
fn panel_with_the_chip(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.ship.prs.last = Some(Ok(Some(pull_request())));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settled(cx, handle);
    let (has_pr, panels) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.files.card.ship.pr().is_some(), ws.describe_panels())
    });
    assert!(has_pr, "the panel was told of the pull request; {panels}");
    assert!(spots(cx, handle, "ship-").contains_key("ship-chip"), "the chip is in the head of the panel; {panels}");
    (guard, handle, view)
}

fn checks_are_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).files.card.ship.chip)
}

/// The chip is pressed, and the checks are open and drawn.
fn with_the_checks_open(cx: &mut TestAppContext) -> Scene {
    let scene = panel_with_the_chip(cx);
    let (handle, view) = (scene.1, &scene.2);
    click(cx, handle, "ship-", "ship-chip");
    settled(cx, handle);
    assert!(checks_are_open(cx, view), "a press on the chip opens the checks");
    assert!(spots(cx, handle, "ship-ci-").contains_key("ship-ci-check-0"), "and they are drawn");
    scene
}

#[gpui_kit::test]
fn a_press_in_the_panel_beside_the_checks_puts_them_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_checks_open(cx);
    let chip = spots(cx, handle, "ship-chip")["ship-chip"];
    // Under the card of the checks, in the body of the panel.
    click_at(cx, handle, chip[0], 600.0);
    settled(cx, handle);
    assert!(!checks_are_open(cx, &view), "a press in the panel beside the checks puts them away");
}

#[gpui_kit::test]
fn a_press_in_a_pane_beside_the_panel_puts_the_checks_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_checks_open(cx);
    // The pane's screen, to the left of the panel.
    click_at(cx, handle, 300.0, 400.0);
    settled(cx, handle);
    assert!(!checks_are_open(cx, &view), "a press beside the panel, in the pane, puts the checks away");
}

#[gpui_kit::test]
fn a_second_press_on_the_chip_puts_the_checks_away_and_they_stay_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_checks_open(cx);
    click(cx, handle, "ship-", "ship-chip");
    settled(cx, handle);
    assert!(!checks_are_open(cx, &view), "a second press on the chip puts the checks away, and does not put them away and open them again");
}

#[gpui_kit::test]
fn a_wheel_in_the_panel_beside_the_checks_leaves_them_open_and_where_they_stand(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_the_checks_open(cx);
    let before = spots(cx, handle, "ship-ci-");
    let chip = spots(cx, handle, "ship-chip")["ship-chip"];
    wheel_at(cx, handle, chip[0], 600.0);
    settled(cx, handle);
    assert!(checks_are_open(cx, &view), "a wheel does not put the checks away");
    assert_eq!(spots(cx, handle, "ship-ci-"), before, "and they did not move");
}

// ---- the picker of branches, in the body of the Changes panel -----------------------------------------------------------------------------

/// One pane and the Changes panel open at the right over `root`, a folder that the panel has read: the branch `main` and a file staged, so that
/// the line of facts has the chip of the branch. `root` is no repository, so the picker's question to git is answered with an error and the
/// picker says so; it is open all the same, which is what is looked at.
fn panel_with_the_branch_chip(cx: &mut TestAppContext, root: &Path) -> Scene {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(crate::files::Tree::far(root.clone()));
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.ship.read = Some(ship::Read {
            root: root.clone(),
            status: Status {
                branch: Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 },
                files: vec![File {
                    path: "a.txt".to_string(),
                    from: None,
                    index: Some(crate::gitops::Kind::Modified),
                    worktree: None,
                    conflict: None,
                    untracked: false,
                }],
                more: 0,
            },
            branch_changes: None,
            // A read is believed for six seconds of the wall clock (`ship_follow`) and then git is asked again; this folder is no repository, so the
            // answer puts the empty state in place of the whole body of the panel, the chip and the picker with it. A test under load takes longer
            // than that between its window and its last press, so the read is dated ahead and is fresh for as long as the test runs.
            at: std::time::Instant::now() + Duration::from_secs(3600),
            of: Vec::new(),
            settled: Vec::new(),
        });
        ws.files.card.ship.reading = None;
        ws.files.card.ship.author = Some((root, Ok("Test <test@example.invalid>".to_string())));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settled(cx, handle);
    let panels = cx.update(|cx| view.read(cx).describe_panels());
    assert!(spots(cx, handle, "ship-branch").contains_key("ship-branch"), "the chip of the branch is in the body of the panel; {panels}");
    (guard, handle, view)
}

fn picker_is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).files.card.ship.branch_menu.is_some())
}

/// The chip of the branch is pressed, and the picker is open and drawn.
fn with_the_picker_open(cx: &mut TestAppContext, root: &Path) -> Scene {
    let scene = panel_with_the_branch_chip(cx, root);
    let (handle, view) = (scene.1, &scene.2);
    click(cx, handle, "ship-branch", "ship-branch");
    settled(cx, handle);
    assert!(picker_is_open(cx, view), "a press on the chip opens the picker");
    assert!(spots(cx, handle, "ship-branch-").contains_key("ship-branch-menu"), "and it is drawn");
    scene
}

/// Who has the keyboard, for the message of a test that fails.
fn picker_facts(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> String {
    cx.update_window(handle, |_, window, cx| {
        let ship = &view.read(cx).files.card.ship;
        let message = ship.message.as_ref().map(|message| gpui_kit::Focusable::focus_handle(message, cx).is_focused(window));
        let picker = ship.branch_menu.as_ref().map(|menu| (menu.held, menu.query.read(cx).focus.is_focused(window)));
        format!("the box for the message has the keyboard: {message:?}; the picker (kept it once, its field has it now): {picker:?}")
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_press_in_the_list_of_the_panel_beside_the_picker_puts_it_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-press-list");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    let chip = spots(cx, handle, "ship-branch")["ship-branch"];
    // Under the one file that is listed and over the foot, where the list is empty.
    click_at(cx, handle, chip[0], 500.0);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a press in the list beside the picker puts it away; {}", picker_facts(cx, handle, &view));
}

#[gpui_kit::test]
fn a_press_in_the_foot_of_the_panel_beside_the_picker_puts_it_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-press-foot");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    let chip = spots(cx, handle, "ship-branch")["ship-branch"];
    // On the words that say what is staged, to the left of the chip of the branch: nothing there takes a press.
    click_at(cx, handle, chip[0] - 40.0, chip[1] + chip[3] / 2.0);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a press in the foot beside the picker puts it away; {}", picker_facts(cx, handle, &view));
}

#[gpui_kit::test]
fn a_press_in_the_box_for_the_message_beside_the_picker_puts_it_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-press-message");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    let (x, y) = middle(spots(cx, handle, "ship-message")["ship-message"]);
    click_at(cx, handle, x, y);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a press in the box for the message puts the picker away; {}", picker_facts(cx, handle, &view));
}

#[gpui_kit::test]
fn a_press_in_the_head_of_the_panel_beside_the_picker_puts_it_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-press-head");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    let changes = spots(cx, handle, "card-changes")["card-changes"];
    // Mended to the new fact (his A899e, rule 8): the head has no cross of its own where the bar's buttons lie over it, so the bare place is between the word that is the panel's and the first of
    // those buttons that is drawn (the ones that stand over the head's right end).
    let all = spots(cx, handle, "");
    let first = ["update-mark", "projects-chip", "palette", "bar-board", "files", "bar-more"]
        .iter()
        .filter_map(|name| all.get(*name))
        .map(|spot| spot[0])
        .filter(|left| *left > changes[0] + changes[2])
        .fold(f32::MAX, f32::min);
    assert!(first < f32::MAX, "a button of the bar stands over the head's right end: {:?}", all.keys().collect::<Vec<_>>());
    // Between the word that is the panel's and that button: nothing there takes a press.
    click_at(cx, handle, (changes[0] + changes[2] + first) / 2.0, changes[1] + changes[3] / 2.0);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a press in the head of the panel puts the picker away; {}", picker_facts(cx, handle, &view));
}

#[gpui_kit::test]
fn a_press_in_a_pane_beside_the_panel_puts_the_picker_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-press-pane");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    // The pane's screen, to the left of the panel.
    click_at(cx, handle, 300.0, 400.0);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a press beside the panel, in the pane, puts the picker away");
}

#[gpui_kit::test]
fn a_second_press_on_the_chip_of_the_branch_puts_the_picker_away_and_it_stays_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-second-press");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    click(cx, handle, "ship-branch", "ship-branch");
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a second press on the chip puts the picker away, and does not put it away and open it again");
}

/// A click with a frame drawn between the press and the release, as a hand makes it: what the press changed is drawn when the button comes up,
/// and the click is heard by what that frame drew.
fn click_with_a_frame(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
        window.render_frame(cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_second_press_on_the_chip_with_a_frame_between_its_press_and_its_release_puts_the_picker_away_and_it_stays_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-second-press-frame");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    let (x, y) = middle(spots(cx, handle, "ship-branch")["ship-branch"]);
    click_with_a_frame(cx, handle, x, y);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "the frame between the press and the release does not let the click open the picker again; {}", picker_facts(cx, handle, &view));
}

#[gpui_kit::test]
fn the_chip_opens_the_picker_again_after_a_press_elsewhere_put_it_away(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-opens-again");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    click_at(cx, handle, 300.0, 400.0);
    settled(cx, handle);
    assert!(!picker_is_open(cx, &view), "a press in the pane puts the picker away");
    click(cx, handle, "ship-branch", "ship-branch");
    settled(cx, handle);
    assert!(picker_is_open(cx, &view), "and a press on the chip after it opens it: what was kept of the press in the pane is not the chip's click");
}

#[gpui_kit::test]
fn a_wheel_in_the_panel_beside_the_picker_leaves_it_open(cx: &mut TestAppContext) {
    let root = Scratch::new("picker-wheel");
    let (_guard, handle, view) = with_the_picker_open(cx, root.create());
    let chip = spots(cx, handle, "ship-branch")["ship-branch"];
    wheel_at(cx, handle, chip[0], 800.0);
    settled(cx, handle);
    assert!(picker_is_open(cx, &view), "a wheel does not put the picker away");
}
