//! What the two lists that ask whether a pane is in a project cost: the Running rows of the Sessions panel (`running_lines`) and the projects of the palette with a mark for each that a tab
//! is in (`project_entries`). A pane whose folder is not the project's own may be in a copy of it, which is known by reading what git keeps for the copies. The disk is asked for the pass and
//! not for each pane: as many panes in a folder as there are, a pass reads as much as it does for one; and a copy made after a pass is seen by the pass that follows it.

use super::session_flat_tests::panel_at_work;
use super::*;
use crate::testkit::projects::copy_names_tests::{a_project, base, make_copy};
use gpui_kit::{Entity, TestAppContext};

const AT_WORK: [(&str, &str); 8] =
    [("one", "Claude"), ("two", "Claude"), ("three", "Claude"), ("four", "Claude"), ("five", "Claude"), ("six", "Claude"), ("seven", "Claude"), ("eight", "Claude")];

/// The two passes with the program of each pane in the folder that `places` gives it, one after the other: for the Running rows how many times the disk was asked and how many rows they gave, and
/// for the projects of the palette how many times and whether they say that a tab is in the project.
fn passes(cx: &mut TestAppContext, view: &Entity<Workspace>, app: &Path, places: &[PathBuf]) -> ((usize, usize), (usize, bool)) {
    cx.update(|cx| {
        for (ix, place) in places.iter().enumerate() {
            let terminal = view.read(cx).panes[&(ix as PaneId + 1)].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.cwd = Some(place.clone()));
        }
        let ws = view.read(cx);
        let before = crate::testkit::disk::asks();
        let rows = ws.running_lines(app, cx).len();
        let running = crate::testkit::disk::asks() - before;
        let before = crate::testkit::disk::asks();
        let listed = ws.project_entries(cx);
        let entries = crate::testkit::disk::asks() - before;
        ((running, rows), (entries, listed.iter().any(|(_, open)| *open)))
    })
}

#[gpui_kit::test]
fn the_disk_is_asked_about_copies_for_the_pass_and_not_for_each_pane_and_a_copy_made_after_a_pass_is_seen_by_the_next(cx: &mut TestAppContext) {
    let dir = base("pane-project-reads");
    let (app, copy, elsewhere) = (a_project(&dir), dir.join("fix-one"), dir.join("elsewhere"));
    std::fs::create_dir_all(elsewhere.join("src")).expect("a folder that is no copy");
    std::fs::create_dir_all(app.join("src")).expect("a folder of the project");
    let (_guard, _handle, view) = panel_at_work(cx, &AT_WORK, Vec::new());
    view.update(cx, |ws, _| {
        // The passes look at the tabs from the one in front on, so that the panes that are outside come before the ones that are in.
        ws.active = 0;
        ws.projects.recents = projects::Recents::new(std::slice::from_ref(&app));
    });
    let places = |outside: usize| -> Vec<PathBuf> { (0..AT_WORK.len()).map(|ix| if ix < outside { elsewhere.join("src") } else { app.join("src") }).collect() };

    let (running_one, entries_one) = passes(cx, &view, &app, &places(1));
    let (running_all, entries_all) = passes(cx, &view, &app, &places(AT_WORK.len()));
    eprintln!("asks of the disk: one pane outside {running_one:?} {entries_one:?}, all {} outside {running_all:?} {entries_all:?}", AT_WORK.len());

    assert_eq!(running_one.1, AT_WORK.len() - 1, "the panes in the project are its rows, and the one outside is not");
    assert_eq!(running_all.1, 0, "no pane is in the project, no row");
    assert!(entries_one.1 && !entries_all.1, "a tab is in the project while a pane is in it and none is when no pane is");
    assert!(
        running_all.0 <= running_one.0,
        "the Running rows asked the disk {} times for {} panes in one folder and {} times for one: the pass reads it once, not once for each pane",
        running_all.0,
        AT_WORK.len(),
        running_one.0
    );
    assert!(
        entries_all.0 <= entries_one.0,
        "the projects asked the disk {} times for {} panes in one folder and {} times for one: the pass reads it once, not once for each pane",
        entries_all.0,
        AT_WORK.len(),
        entries_one.0
    );

    // A copy that is made after a pass is read by the pass that follows it: the panes that were in no project are in one now.
    make_copy(&app, &copy);
    let (running, entries) = passes(cx, &view, &app, &vec![copy.join("src"); AT_WORK.len()]);
    assert_eq!(running.1, AT_WORK.len(), "the panes in the copy are rows of the project once the copy is there");
    assert!(entries.1, "and a tab is in the project");
}
