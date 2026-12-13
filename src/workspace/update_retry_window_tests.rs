//! `Retry` on the row of Cursio where the download of a newer version failed (`Act::Download`, `Workspace::update_download_again`). The row used to ask for a look, and a look does not fetch: one made
//! within a minute is answered from memory, and `download::due` leaves a version whose last try ended badly alone for a day, so `Retry` came to nothing and the row stood as it was. What is read
//! here is how the download stands (`update_standing`) and what the window told its shell of it, in order. The windows are GPUI's test platform; `curl` is the stand-in of
//! `update_download_window_tests.rs`, which counts each start that asked for a file.

#[cfg(unix)]
use super::door_tests::quiet_workspace;
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::update_download_window_tests::{BODY, gets, heard, may, standing, the_file, world};
#[cfg(unix)]
use super::update_now_window_tests::{REPO, folder, press, start_downloading};
#[cfg(unix)]
use super::update_told::Act;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::update_check::download::Standing;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How the second try of a download ends.
#[cfg(unix)]
enum Second {
    Whole,
    FailsAgain,
}

/// The table: what the stand-in serves for the file the second time, and how the row must come to stand. The first try always fails (the file does not match its sum).
#[cfg(unix)]
const CELLS: [(&str, &[u8], Second); 2] = [("the file is right now", BODY, Second::Whole), ("the file is wrong again", b"abe", Second::FailsAgain)];

/// A press on `Retry` of the page, as the window hears it.
#[cfg(unix)]
fn retry(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_from_settings(Act::Download, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_on_a_failed_download_fetches_again_the_same_day_and_the_row_says_how_it_ended(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    for (at, (what, body, ends)) in CELLS.iter().enumerate() {
        let dir = folder(&format!("retry-{at}"));
        world(&dir);
        std::fs::write(dir.join("dmg.bin"), b"abd").unwrap();
        let (_guard, handle, workspace) = window(cx, quiet_workspace);
        let told = heard(cx, &workspace);
        start_downloading(cx, &workspace, &dir, Some(REPO));
        press(cx, &workspace);
        let failed = standing(cx, &workspace);
        assert!(matches!(failed, Standing::Failed(_)), "{what}: the first try fails: {failed:?}");
        let first = gets(&dir);
        // A look after the minute leaves a failure of the same day alone: this is why `Retry` could not be a look.
        cx.update(|cx| workspace.update(cx, |ws, _| ws.update.pressed = ws.update.pressed.map(|at| at - 61)));
        press(cx, &workspace);
        assert_eq!(gets(&dir), first, "{what}: a look does not fetch again within the day");
        std::fs::write(dir.join("dmg.bin"), body).unwrap();
        told.borrow_mut().clear();
        retry(cx, handle, &workspace);
        assert_eq!(gets(&dir), first + 2, "{what}: Retry asks for the sum and the file again, whatever the day says");
        let said = told.borrow().clone();
        assert_eq!(said.first(), Some(&Standing::Going), "{what}: it goes first: {said:?}");
        match ends {
            Second::Whole => {
                assert_eq!(standing(cx, &workspace), Standing::Whole(the_file(&dir)), "{what}");
                assert_eq!(said.last(), Some(&Standing::Whole(the_file(&dir))), "{what}: and the end is told");
            }
            Second::FailsAgain => {
                assert_eq!(standing(cx, &workspace), failed, "{what}: the row says the failure again, in its words");
                assert_eq!(said.last(), Some(&failed), "{what}: and the end is told");
            }
        }
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn retry_where_no_download_can_begin_changes_the_row_and_does_not_stand_as_it_was(cx: &mut TestAppContext) {
    if !may() {
        return;
    }
    let dir = folder("retry-none");
    world(&dir);
    std::fs::write(dir.join("dmg.bin"), b"abd").unwrap();
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let told = heard(cx, &workspace);
    start_downloading(cx, &workspace, &dir, Some(REPO));
    press(cx, &workspace);
    let failed = standing(cx, &workspace);
    assert!(matches!(failed, Standing::Failed(_)), "the first try fails: {failed:?}");
    // The program that fetches is gone: nothing can begin, and the press must not leave the row as if it had.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.update.program = None));
    let gone = gets(&dir);
    retry(cx, handle, &workspace);
    assert_eq!(gets(&dir), gone, "nothing was started");
    let now = standing(cx, &workspace);
    assert!(matches!(now, Standing::Failed(_)) && now != failed, "the row says that it could not begin: {now:?}");
    assert_eq!(told.borrow().last(), Some(&now), "and the page is told");
}
