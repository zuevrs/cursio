//! What a row of the Sessions panel says of the copy that its session was in, and what that costs: the list builds every row that is in sight at every frame, and each row asks
//! `projects::copy_name_in`, which reads the copies of the project and the git of the folder from the disk. The disk is asked about the copies once for the list of rows, as
//! many times as the list has folders and not as many as it has rows; and a copy that a Task makes or archives is said at the next frame, with the same words as before.

use super::*;
use crate::testkit::projects::copy_names_tests::{a_project, archive_copy, base, make_copy};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::TestAppContext;

/// `count` sessions of the project that were, in turn, in the folder of the project, in the copy and in a folder that is neither: the folders that the rows ask about.
fn sessions_in(app: &Path, copy: &Path, other: &Path, count: usize) -> Vec<sessions::Past> {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_791_800_000);
    (0..count)
        .map(|ix| sessions::Past {
            product: sessions::Product::Claude,
            id: format!("copy-session-{ix:03}"),
            title: format!("Session {ix:03}"),
            cwd: [app.to_path_buf(), copy.join("src"), other.to_path_buf()][ix % 3].clone(),
            at: at - Duration::from_secs(ix as u64 * 60),
            file: None,
            named: false,
            archived: false,
        })
        .collect()
}

/// A window whose Sessions panel is open on the project `app`, with no list yet.
fn panel_of(cx: &mut TestAppContext, app: &Path) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        ws.files.tree = Some(files::Tree::far(app.to_path_buf()));
        ws.ask_for_the_sessions();
        // Mended to the new fact (b3722, the Sessions pack a part five): `more` is how many rows were asked for after the first ones, and every row is listed at `READ_ALL`.
        ws.files.card.more = READ_ALL;
        ws.found.clear();
        ws
    })
}

/// A frame of the body of the sessions, in which the rows in sight are built as the list builds them. How many rows were built.
fn frame(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &gpui_kit::Entity<Workspace>) -> usize {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let _ = ws.earlier_card_body(260.0, 1400.0, window, cx);
        });
    })
    .expect("the window is open");
    view.read_with(cx, |ws, _| ws.files.card.sessions_rows_drawn.get())
}

/// The list is read (a list of `count` sessions takes the place of the one before: a new list, as a read of the disk makes), and drawn: how many rows were built, how many times
/// the disk was asked about copies in that first frame, and how many times in each of the three frames after it, in which nothing changed.
fn drawn_with(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &gpui_kit::Entity<Workspace>, list: Vec<sessions::Past>, app: &Path) -> (usize, usize, Vec<usize>) {
    view.update(cx, |ws, _| ws.files.card.set_test_earlier(app.to_path_buf(), list));
    let before = crate::testkit::disk::asks();
    let rows = frame(cx, handle, view);
    let first = crate::testkit::disk::asks() - before;
    let after = (0..3)
        .map(|_| {
            let before = crate::testkit::disk::asks();
            frame(cx, handle, view);
            crate::testkit::disk::asks() - before
        })
        .collect();
    (rows, first, after)
}

#[gpui_kit::test]
fn the_disk_is_asked_about_copies_for_the_list_and_not_for_each_row_at_each_frame(cx: &mut TestAppContext) {
    let dir = base("copy-reads");
    let (app, copy, other) = (a_project(&dir), dir.join("fix-one"), dir.join("elsewhere"));
    make_copy(&app, &copy);
    let (_guard, handle, view) = panel_of(cx, &app);

    let (few, first_few, after_few) = drawn_with(cx, handle, &view, sessions_in(&app, &copy, &other, 3), &app);
    let (many, first_many, after_many) = drawn_with(cx, handle, &view, sessions_in(&app, &copy, &other, 24), &app);
    eprintln!("asks of the disk about copies: {few} rows built: {first_few} in the first frame, {after_few:?} in the three after; {many} rows built: {first_many}, {after_many:?}");

    assert_eq!(few, 3, "all the rows of a short list are built");
    assert!(many >= 12, "a long list builds the rows in sight, and they are many: {many}");
    assert_eq!(first_many, first_few, "the first frame of a list asks about each folder of the rows, not about each row: {many} rows asked {first_many} times, {few} rows {first_few}");
    assert_eq!(after_many, after_few, "a frame in which nothing changed asks as often for {many} rows as for {few}: {after_many:?} against {after_few:?}");
}

#[gpui_kit::test]
fn a_copy_that_a_task_makes_or_archives_is_said_at_the_next_frame_with_the_words_that_were_said(cx: &mut TestAppContext) {
    let dir = base("copy-made");
    let (app, copy, other) = (a_project(&dir), dir.join("fix-one"), dir.join("elsewhere"));
    let (_guard, handle, view) = panel_of(cx, &app);
    let here = copy.join("src");
    // What the row of a session that was in the copy asks, and what the disk says to the same question.
    let said = |cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>| view.read_with(cx, |ws, _| ws.copy_name_of(&here));
    view.update(cx, |ws, _| ws.files.card.set_test_earlier(app.clone(), sessions_in(&app, &copy, &other, 3)));

    frame(cx, handle, &view);
    assert_eq!(said(cx, &view), None, "there is no copy yet: the folder is the folder of none");

    // A Task makes the copy: the list that stands is the one that was read before it, and the next frame says the copy.
    make_copy(&app, &copy);
    frame(cx, handle, &view);
    assert_eq!(said(cx, &view), Some("fix-one".to_string()), "the copy was made: its name is said at the next frame");
    assert_eq!(said(cx, &view), projects::copy_name_in(&app, &here), "the row says what `copy_name_in` says");

    // And the Task is archived: git takes the copy away, and the next frame does not say it any more.
    archive_copy(&app, &copy);
    frame(cx, handle, &view);
    assert_eq!(said(cx, &view), None, "the copy was archived: no name is said at the next frame");
    assert_eq!(said(cx, &view), projects::copy_name_in(&app, &here), "the row says what `copy_name_in` says");
}
