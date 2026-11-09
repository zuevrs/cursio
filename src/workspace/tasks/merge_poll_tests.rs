//! The Changes panel's own look at the pull request of its folder (`ship_poll`), when a merge ends while a look of it is already out (b143).
//! The look that was out was sent before the merge and says `open`; when it comes back it uses up the nudge that the end of the merge gave
//! (`Watcher::record`), and the chip and the line `ship pr:` keep the word `open` until the quiet look, two minutes later. A look that is
//! out is given up instead, and the look that follows is a new one. The stand-in `gh` and the windows are the sheet's own
//! (`merge_sheet_tests`); the scheduler of GPUI's test platform is stepped by hand (`executor().tick()`) for the one thing that has to be
//! caught half way: asked of `gh`, and not yet delivered to the window.

#[cfg(unix)]
use super::merge_sheet_tests::{pr_of, Opened, StandIn};
#[cfg(unix)]
use super::merge_sheet_tests::{confirm, folder, looked, merged_view, open_sheet, panel_says, ready_view};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::gitops::PrState;
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::time::{Duration, Instant};

/// The Changes panel is open on the folder of the task, and read its pull request (open, its checks done) `ago` ago.
#[cfg(unix)]
fn the_panel_is_open_on(cx: &mut TestAppContext, window: &Opened, root: &Path, ago: Duration) {
    let then = Instant::now().checked_sub(ago).expect("the machine has been up for that long");
    window
        .handle
        .update(cx, |_, _, cx| {
            window.workspace.update(cx, |ws, _| {
                ws.files.tree = Some(crate::files::Tree::far(root.to_path_buf()));
                ws.files.open = true;
                let prs = &mut ws.files.card.ship.prs;
                prs.root = Some(root.to_path_buf());
                prs.last = Some(Ok(Some(pr_of(12))));
                prs.watcher.record(then, &Ok(Some(pr_of(12))));
            })
        })
        .expect("the window is open");
}

/// The poll of the panel looks at GitHub, as `card_follow` does when its look is due.
#[cfg(unix)]
fn the_panel_looks(cx: &mut TestAppContext, window: &Opened, root: &Path) {
    window.handle.update(cx, |_, _, cx| window.workspace.update(cx, |ws, cx| ws.ship_poll(root, cx))).expect("the window is open");
}

/// Whether the panel has a look out that has not been delivered to it.
#[cfg(unix)]
fn a_look_is_out(cx: &mut TestAppContext, window: &Opened) -> bool {
    cx.update(|cx| window.workspace.read(cx).files.card.ship.prs.reading.is_some())
}

/// How many times the stand-in `gh` was asked for the pull request.
#[cfg(unix)]
fn views(gh: &StandIn) -> usize {
    gh.calls().iter().filter(|call| call.starts_with("pr view")).count()
}

/// Lets the scheduler run until `gh` has been asked `count` times, and no further: the answer is then on its way to the window and has
/// not been delivered (the task that asked is woken, and is the next to run).
#[cfg(unix)]
fn until_asked(cx: &mut TestAppContext, gh: &StandIn, count: usize) {
    for _ in 0..100 {
        if views(gh) >= count {
            return;
        }
        cx.executor().tick();
    }
    panic!("`gh pr view` was asked {} times of {count}: {:?}", views(gh), gh.calls());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_look_of_the_panel_that_is_out_when_a_merge_ends_does_not_decide_what_the_panel_says_after_it(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("look-out"), folder("look-out"));
    gh.view(&ready_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    // The panel read the pull request three minutes ago, so its look is due and it goes out: GitHub says open, and the answer is on its way.
    the_panel_is_open_on(cx, &sheet, &root, Duration::from_secs(180));
    the_panel_looks(cx, &sheet, &root);
    until_asked(cx, &gh, 1);
    assert!(a_look_is_out(cx, &sheet));

    // The merge ends before that answer is delivered, and the end of the merge asks the panel to look again.
    gh.view(&merged_view(12));
    sheet.handle.update(cx, |_, _, cx| sheet.workspace.update(cx, |ws, cx| ws.ship_pr_changed(cx))).expect("the window is open");
    cx.run_until_parked();

    assert_eq!(
        panel_says(cx, &sheet),
        Some(PrState::Merged),
        "the line `ship pr:` of the panel and its chip say what GitHub says after the merge, and not what a look sent before it said: {:?}",
        gh.calls()
    );
    assert_eq!(views(&gh), 2, "the look that was out is given up and a new one is made: {:?}", gh.calls());
    assert!(!a_look_is_out(cx, &sheet));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_end_of_a_merge_does_not_wait_for_a_look_of_the_panel_that_is_slow_to_come_back(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("look-slow"), folder("look-slow"));
    gh.view(&ready_view(12));
    gh.after_the_merge(&merged_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    the_panel_is_open_on(cx, &sheet, &root, Duration::from_secs(60));
    // A look went out 20 seconds ago, to a `gh` that is slow, and has not come back: the rules hold every other look back for 180 seconds
    // (`gitops::watcher::STUCK`), and a merge that ends now would have said `open` all that time.
    let twenty_seconds_ago = Instant::now().checked_sub(Duration::from_secs(20)).expect("the machine has been up for that long");
    sheet
        .handle
        .update(cx, |_, _, cx| {
            sheet.workspace.update(cx, |ws, cx| {
                let prs = &mut ws.files.card.ship.prs;
                prs.watcher.begin(twenty_seconds_ago);
                prs.reading = Some(cx.spawn(async move |_, _| std::future::pending::<()>().await));
            })
        })
        .expect("the window is open");
    assert!(a_look_is_out(cx, &sheet));

    confirm(cx, &sheet);

    assert_eq!(gh.merges(), ["pr merge 12 --squash"], "{:?}", gh.calls());
    assert_eq!(
        panel_says(cx, &sheet),
        Some(PrState::Merged),
        "the end of the merge does not wait for a look that is out: {:?}",
        gh.calls()
    );
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_refresh_of_the_chip_leaves_the_look_that_is_out_to_answer_and_a_hand_that_clicks_again_asks_no_more(cx: &mut TestAppContext) {
    let (gh, root) = (StandIn::new("look-refresh"), folder("look-refresh"));
    gh.view(&ready_view(12));
    let sheet = open_sheet(cx, &root, looked(Some(pr_of(12))));
    the_panel_is_open_on(cx, &sheet, &root, Duration::from_secs(180));
    the_panel_looks(cx, &sheet, &root);
    until_asked(cx, &gh, 1);

    // The person's own Refresh is not an event of GitHub's: it does not cancel the look that is about to answer (the watcher's rule is that
    // two looks are never less than 15 seconds apart, however often the person asks for one).
    for _ in 0..3 {
        sheet.handle.update(cx, |_, _, cx| sheet.workspace.update(cx, |ws, cx| ws.ship_refresh_pr(cx))).expect("the window is open");
    }
    assert!(a_look_is_out(cx, &sheet), "the look that is out is not given up by a click");
    cx.run_until_parked();

    assert_eq!(views(&gh), 1, "{:?}", gh.calls());
    assert!(!a_look_is_out(cx, &sheet), "the look that was out answered");
    assert_eq!(panel_says(cx, &sheet), Some(PrState::Open));
}
