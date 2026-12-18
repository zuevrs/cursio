//! The tree of the Files panel through a burst of files that are made and renamed in a folder that is open: a wake that comes while the folders are being read is answered, and the picked
//! row, the open folders and the place in the list stay where they were. The counts are of what the window did (readings of the disk, lists made again), and are printed with the time the
//! burst took, which is only to be looked at: nothing here is held to a time.

use super::*;
use crate::files_list::{Anchor, id_of, pitch};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::component::tree::TreeItem;
use gpui_kit::{Entity, TestAppContext};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn scratch(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("cursio-files-burst-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// A project with `src` (`m000.rs` and on) and `docs`, both open, and the Files panel showing it. The guard of the window is the caller's to hold.
fn project_with_open_folders(cx: &mut TestAppContext, dir: &Path, in_src: usize) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (src, docs) = (dir.join("src"), dir.join("docs"));
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&docs).unwrap();
    for ix in 0..in_src {
        fs::write(src.join(format!("m{ix:03}.rs")), "// code\n").unwrap();
    }
    for ix in 0..10 {
        fs::write(docs.join(format!("d{ix:02}.md")), "words\n").unwrap();
    }
    let (guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |t, _| t.cwd = Some(dir.to_path_buf()));
        }
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws.files.following = Some(dir.to_path_buf());
        let mut tree = files::Tree::new(dir.to_path_buf());
        tree.toggle(&src);
        tree.toggle(&docs);
        ws.files.tree = Some(tree);
        ws
    });
    cx.run_until_parked();
    (guard, view)
}

fn rows_of(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.files.tree.as_ref().map_or(0, |tree| tree.rows().len()))
}

fn readings(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.files.local_readings.get())
}

fn rebuilds(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.files.list_rebuilds.get())
}

fn wake(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    view.update(cx, |ws, cx| ws.refresh_local_in_background(cx));
}

/// A reading of the folders has read the disk and has not landed yet, and then three hundred files are made in `src`, and the panel is woken fifty times for them. Says how many rows the tree gained
/// and how many readings of the disk were made. With `held` false the wakes are let go as the panel let them go before it held one: the burst is then left for the slow timer.
fn burst_in_a_reading(cx: &mut TestAppContext, tag: &str, held: bool) -> (usize, usize) {
    let dir = scratch(tag);
    let (_guard, view) = project_with_open_folders(cx, &dir, 20);
    let src = dir.join("src");
    let before = rows_of(cx, &view);
    let first = readings(cx, &view);

    // A reading begins, and reads the disk as it is: the foreground task hands the work over, and the work is done. It has not landed yet.
    wake(cx, &view);
    assert!(cx.executor().tick(), "the task that begins the reading");
    assert!(cx.executor().tick(), "the work that reads the folders");
    assert!(view.read_with(cx, |ws, _| ws.files.refreshing_local.is_some()), "the reading has read the disk and has not landed");

    // The burst comes after that read, and every file of it wakes the panel: a watcher says so for each change it hears, whatever it has said before.
    for ix in 0..300 {
        fs::write(src.join(format!("new-{ix:03}.rs")), "// new\n").unwrap();
    }
    for _ in 0..50 {
        wake(cx, &view);
    }
    if held {
        assert!(view.read_with(cx, |ws, _| ws.files.refresh_again), "the wakes are held, not dropped");
    } else {
        view.update(cx, |ws, _| ws.files.refresh_again = false);
    }
    cx.run_until_parked();

    assert!(view.read_with(cx, |ws, _| ws.files.refreshing_local.is_none() && !ws.files.refresh_again), "nothing is owed after that");
    let (gained, made) = (rows_of(cx, &view) - before, readings(cx, &view) - first);
    let _ = fs::remove_dir_all(&dir);
    (gained, made)
}

#[gpui_kit::test]
fn a_wake_that_comes_while_the_folders_are_being_read_is_answered_by_one_more_reading(cx: &mut TestAppContext) {
    let (rows, made) = burst_in_a_reading(cx, "held", true);
    eprintln!("burst of 300 files in a reading, as it is: rows +{rows} in {made} readings");

    assert_eq!(rows, 300, "the burst that came while a reading was out is in the tree, and not left for the slow timer");
    assert_eq!(made, 2, "the reading that was out, and one more for all the wakes that came while it was: not one for each");
}

/// The numbers of the same burst as the panel took it before it held a wake, for the test above to be read with: the reading that was out had read the disk before the burst, its landing was
/// the only one, and the tree was left as it was until the slow timer. What is held here is the lever (`refresh_again` let go), not the way the panel works now.
#[gpui_kit::test]
fn the_burst_of_a_reading_is_missed_when_the_wakes_are_let_go(cx: &mut TestAppContext) {
    let (rows, made) = burst_in_a_reading(cx, "lost", false);
    eprintln!("burst of 300 files in a reading, as it was: rows +{rows} in {made} reading");

    assert_eq!((rows, made), (0, 1), "with the wakes let go the reading that was out is the only one, and it did not see the burst");
}

#[gpui_kit::test]
fn the_picked_row_the_open_folders_and_the_place_in_the_list_stay_through_bursts_of_new_and_renamed_files(cx: &mut TestAppContext) {
    let dir = scratch("stay");
    let (_guard, view) = project_with_open_folders(cx, &dir, 150);
    let (src, docs) = (dir.join("src"), dir.join("docs"));
    let list = view.read_with(cx, |ws, _| ws.files.list.clone().expect("the panel made its list"));

    // A row is picked, and the list is scrolled to the middle of the folder, a third of a row into the row at its top.
    let picked = id_of(&src.join("m120.rs"));
    list.update(cx, |list, cx| list.set_selected_item(Some(&TreeItem::new(picked.clone(), "")), cx));
    let top = id_of(&src.join("m100.rs"));
    let at = list.read_with(cx, |list, _| list.index_of(&top)).expect("the row is in the list");
    list.update(cx, |list, _| {
        list.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-(at as f32 * pitch() + pitch() / 3.0))));
    });
    let place = list.read_with(cx, |list, _| Anchor::of(list)).expect("a list that is scrolled has a place");
    let rows_before = rows_of(cx, &view);

    let (mut made, mut renamed) = (0, 0);
    let (readings_before, rebuilds_before) = (readings(cx, &view), rebuilds(cx, &view));
    let began = std::time::Instant::now();
    for wave in 0..6 {
        let (waves_readings, waves_rebuilds) = (readings(cx, &view), rebuilds(cx, &view));
        let wave_began = std::time::Instant::now();
        // Fifty files that sort above the row at the top, and fifty that were above it and are named so that they sort below it now.
        for ix in 0..50 {
            fs::write(src.join(format!("a-{wave}-{ix:02}.rs")), "// new\n").unwrap();
            made += 1;
        }
        for ix in 0..50 {
            let was = src.join(format!("m{:03}.rs", wave * 50 + ix));
            if was.exists() && wave * 50 + ix < 100 {
                fs::rename(&was, src.join(format!("z-{wave}-{ix:02}.rs"))).unwrap();
                renamed += 1;
            }
        }
        wake(cx, &view);
        cx.run_until_parked();

        let now = view.read_with(cx, |ws, cx| {
            let tree = ws.files.tree.as_ref().expect("the tree");
            assert!(tree.is_open(&src) && tree.is_open(&docs), "the folders that were open are open (wave {wave})");
            let list = ws.files.list.as_ref().expect("the list").read(cx);
            assert_eq!(list.selected_item().map(|item| item.id.clone()), Some(picked.clone()), "the picked row is the same row (wave {wave})");
            (Anchor::of(list), tree.rows().len(), list.index_of(&top))
        });
        let now_place = now.0.as_ref().expect("the list is still scrolled");
        assert_eq!(now_place.row(), place.row(), "the row at the top of the list is the same row (wave {wave})");
        assert!((now_place.inside() - place.inside()).abs() < 0.01, "and as far into it as it was (wave {wave}): {} then, {} now", place.inside(), now_place.inside());
        assert!(readings(cx, &view) - waves_readings <= 2, "a wave is read once, and once more at most (wave {wave})");
        assert!(rebuilds(cx, &view) - waves_rebuilds <= 1, "a wave makes the list once and not for each file (wave {wave})");
        // How far the row at the top has gone down the list: a place kept as a distance in points, as the list keeps it by itself, would have shown a row that many rows away.
        let gone_down = now.2.map_or(0, |ix| ix as isize - at as isize);
        eprintln!(
            "burst wave {wave}: {} ms, rows {}, readings +{}, list rebuilds +{}, the row at the top is {gone_down} rows further down",
            wave_began.elapsed().as_millis(),
            now.1,
            readings(cx, &view) - waves_readings,
            rebuilds(cx, &view) - waves_rebuilds
        );
    }
    eprintln!(
        "burst of {made} files made and {renamed} renamed in six waves: {} ms in all, rows {} -> {}, readings +{}, list rebuilds +{}",
        began.elapsed().as_millis(),
        rows_before,
        rows_of(cx, &view),
        readings(cx, &view) - readings_before,
        rebuilds(cx, &view) - rebuilds_before
    );
    assert_eq!(rows_of(cx, &view), rows_before + made, "every file that was made is in the tree, and a renamed one is in it once");
    let _ = fs::remove_dir_all(&dir);
}
