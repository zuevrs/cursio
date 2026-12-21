//! The tree of the Files panel in a big project, in a window that is drawn: waves of writes around the row that is picked while the list is scrolled, a project that is left while its folders are
//! being read, and the files of a Thread through both. The project is made of temporary files and is big in how many folders are open (two levels) and how many rows the list holds. The counts
//! are of what the window did (readings of the disk, lists made again) and are asserted; the times are only printed, and nothing here is held to a time.

use crate::acp::Detail;
use crate::chat::{Event, How};
use crate::config::TabsLayout;
use crate::files_list::{Anchor, id_of, pitch};
use crate::gitops::{File, Kind};
use crate::probe;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, window};
use crate::workspace::ship::{Group, Row as Changed};
use super::*;
use gpui_kit::component::tree::{TreeItem, TreeState};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, SharedString, TestAppContext, point, px, size};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

/// How big the project is: `tops` folders with `subs` folders in each (both levels are open), and `files` files in each of those.
#[derive(Clone, Copy)]
struct Shape {
    tops: usize,
    subs: usize,
    files: usize,
}

impl Shape {
    fn sub(self, dir: &Path, top: usize, sub: usize) -> PathBuf {
        dir.join(format!("top{top:02}")).join(format!("sub{sub:02}"))
    }

    /// The number of the file that is picked: well down its folder, with room above it for the rows that the window shows and for what is made above it, and below it for what is made, renamed
    /// and removed there.
    fn picked(self) -> usize {
        self.files * 11 / 20
    }
}

/// The project: a repository of its own (so that a pane in it is in this project and its tree is this one), the folders, and the files in them.
fn project(tag: &str, shape: Shape) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-burst-large-{tag}-{}-{}", std::process::id(), NEXT_DIR.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".git")).unwrap();
    for top in 0..shape.tops {
        for sub in 0..shape.subs {
            let folder = shape.sub(&dir, top, sub);
            fs::create_dir_all(&folder).unwrap();
            for file in 0..shape.files {
                fs::write(folder.join(format!("f{file:04}.rs")), "// code\n").unwrap();
            }
        }
        fs::write(dir.join(format!("top{top:02}")).join("notes.md"), "words\n").unwrap();
    }
    for n in 0..10 {
        fs::write(dir.join(format!("root{n}.toml")), "x = 1\n").unwrap();
    }
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

struct Scene {
    _guard: probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with a Tab of one pane for each place, the first in front, and the panel open on its files.
fn scene(cx: &mut TestAppContext, places: &[&Path]) -> Scene {
    let places: Vec<PathBuf> = places.iter().map(|at| at.to_path_buf()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        for (ix, at) in places.iter().enumerate() {
            let pane = ix as u32 + 1;
            tab_of(&mut ws, &[pane], &format!("tab {pane}"), window, cx);
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
        }
        ws.files.open = true;
        ws.files.card.view = card::View::Files;
        ws.focus_current(window, cx);
        ws
    });
    let scene = Scene { _guard: guard, handle, view };
    frames(cx, &scene);
    scene
}

/// The window is drawn until it stands still. The clock of the tasks is left where it is: the timer that reads the folders now and then does not come, so what is read is what the test wakes.
fn frames(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..3 {
        cx.update_window(scene.handle, |_, window, cx| {
            window.resize(size(px(1200.0), px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
    }
}

fn go_to_tab(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    click(cx, scene.handle, "tab-", &format!("tab-{ix}"));
    assert_eq!(scene.view.read_with(cx, |ws, _| ws.active), ix, "the click on tab-{ix} brings its tab to the front");
}

fn list_of(cx: &mut TestAppContext, scene: &Scene) -> Entity<TreeState> {
    scene.view.read_with(cx, |ws, _| ws.files.list.clone().expect("the panel made its list"))
}

/// How far down the list is scrolled, and how tall its window on the rows is, as the last frame left them.
fn window_of(cx: &mut TestAppContext, scene: &Scene) -> (f32, f32) {
    list_of(cx, scene).read_with(cx, |list, _| {
        let handle = list.scroll_handle().0.borrow();
        (-f32::from(handle.base_handle.offset().y), handle.last_item_size.map_or(0.0, |size| f32::from(size.item.height)))
    })
}

/// How tall the window on the rows is, which the frames of the panel are meant to have laid out. A harness that left none has one stood in for, as the tests of the anchor do, and says so.
fn viewport(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    let (_, height) = window_of(cx, scene);
    if height > 0.0 {
        return height;
    }
    eprintln!("NO WINDOW: the frames left no window on the rows of the list; one of twenty rows is stood in for");
    let tall = 20.0 * pitch();
    list_of(cx, scene).update(cx, |list, _| {
        list.scroll_handle().0.borrow_mut().last_item_size = Some(gpui_kit::ItemSize { item: size(px(300.0), px(tall)), contents: size(px(300.0), px(1_000_000.0)) });
    });
    tall
}

/// How far below the top of the window the top of a row is, in points; none where the list has no such row.
fn y_of(cx: &mut TestAppContext, scene: &Scene, id: &SharedString) -> Option<f32> {
    let top = window_of(cx, scene).0;
    list_of(cx, scene).read_with(cx, |list, _| list.index_of(id).map(|ix| ix as f32 * pitch() - top))
}

fn index_of(cx: &mut TestAppContext, scene: &Scene, id: &SharedString) -> Option<usize> {
    list_of(cx, scene).read_with(cx, |list, _| list.index_of(id))
}

fn picked_of(cx: &mut TestAppContext, scene: &Scene) -> Option<SharedString> {
    list_of(cx, scene).read_with(cx, |list, _| list.selected_item().map(|item| item.id.clone()))
}

/// The place of the list as it stands: the row that it keeps still and how far into it the list is (`Anchor`).
fn place_of(cx: &mut TestAppContext, scene: &Scene) -> Option<(SharedString, f32)> {
    list_of(cx, scene).read_with(cx, |list, _| Anchor::of(list).map(|anchor| (anchor.row().clone(), anchor.inside())))
}

/// The row is picked and the list is scrolled so that it is `part` of the way down the window.
fn show_picked(cx: &mut TestAppContext, scene: &Scene, id: &SharedString, part: f32) {
    list_of(cx, scene).update(cx, |list, cx| list.set_selected_item(Some(&TreeItem::new(id.clone(), "")), cx));
    let height = viewport(cx, scene);
    let ix = index_of(cx, scene, id).expect("the row is in the list");
    let top = (ix as f32 * pitch() - height * part).max(0.0);
    list_of(cx, scene).update(cx, |list, _| list.scroll_handle().0.borrow().base_handle.set_offset(point(px(0.0), px(-top))));
    frames(cx, scene);
}

fn open_folders(cx: &mut TestAppContext, scene: &Scene) -> Vec<PathBuf> {
    scene.view.read_with(cx, |ws, _| ws.files.tree.as_ref().map(|tree| tree.wanted()).unwrap_or_default())
}

fn rows_in(cx: &mut TestAppContext, scene: &Scene) -> Vec<files::Row> {
    scene.view.read_with(cx, |ws, _| ws.files.tree.as_ref().map(|tree| tree.rows()).unwrap_or_default())
}

fn root_of(cx: &mut TestAppContext, scene: &Scene) -> Option<PathBuf> {
    scene.view.read_with(cx, |ws, _| ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()))
}

fn readings(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.view.read_with(cx, |ws, _| ws.files.local_readings.get())
}

fn rebuilds(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.view.read_with(cx, |ws, _| ws.files.list_rebuilds.get())
}

/// What the watcher does when it has heard the files change: the open folders are read again.
fn wake(cx: &mut TestAppContext, scene: &Scene) {
    scene.view.update(cx, |ws, cx| ws.refresh_local_in_background(cx));
}

/// Every folder of both levels is opened, as a person opens them one after the other, and the window reads what was not answered in a blink.
fn open_two_levels(cx: &mut TestAppContext, scene: &Scene, dir: &Path, shape: Shape) {
    scene.view.update(cx, |ws, cx| {
        let tree = ws.files.tree.as_mut().expect("the panel follows the pane");
        for top in 0..shape.tops {
            tree.toggle(&dir.join(format!("top{top:02}")));
            for sub in 0..shape.subs {
                tree.toggle(&shape.sub(dir, top, sub));
            }
        }
        ws.sync_files_list(cx);
    });
    wake(cx, scene);
    cx.run_until_parked();
    frames(cx, scene);
}

/// One wave of writes in `folder`, around the file that is picked (its number is `at`): files that sort between the top of the window and it, and files that sort below it, two renamed (one on
/// each side), three removed, some written over, and a folder. Says how many rows it put above the picked file, and how many rows the tree gained in all.
fn write_wave(folder: &Path, at: usize, wave: usize) -> (usize, isize) {
    let name = |n: usize| folder.join(format!("f{n:04}.rs"));
    let (mut above, mut net) = (0usize, 0isize);
    for i in 0..36 {
        fs::write(folder.join(format!("f{:04}-w{wave}-{i:02}.rs", at - 12 + i % 8)), "// new\n").unwrap();
        above += 1;
        net += 1;
    }
    for i in 0..24 {
        fs::write(folder.join(format!("f{:04}-w{wave}-b{i:02}.rs", at + 3 + i % 6)), "// new\n").unwrap();
        net += 1;
    }
    let (up, down) = (at - 2 - wave, at + 2 + wave);
    fs::rename(name(up), folder.join(format!("f{up:04}-moved-w{wave}.rs"))).unwrap();
    fs::rename(name(down), folder.join(format!("f{down:04}-moved-w{wave}.rs"))).unwrap();
    for i in 0..3 {
        fs::remove_file(name(at + 12 + wave * 3 + i)).unwrap();
        net -= 1;
    }
    for i in 0..10 {
        fs::write(name(at - 20 + i), "// changed\n").unwrap();
    }
    // A folder sorts before every file, so it is above the picked file too.
    fs::create_dir(folder.join(format!("new-dir-w{wave}"))).unwrap();
    (above + 1, net + 1)
}

/// What a wave cost, as it is printed.
struct Cost {
    wave: usize,
    folders: usize,
    rows: usize,
    /// From the wake to the list that is made again: the folders read on the background executor and the landing, all of it on the one thread of a test.
    whole_ms: u128,
    /// The same folders read one after the other, by what the reading does for each (`disk::list_with`).
    read_ms: u128,
    entries: usize,
    /// The list made again from the rows of the tree, once more (`sync_files_list`): what the window's own thread does when a reading lands with news.
    rebuild_ms: u128,
    /// One frame of the window with that list.
    frame_ms: u128,
    readings: usize,
    rebuilds: usize,
    /// Where the picked row would stand if only the row at the top were kept, and where it stands.
    would_stand: f32,
    stands: f32,
}

/// Waves of writes in the folder of the picked file, in a window that is drawn, with the list scrolled so that the picked row is two thirds of the way down the window. After each wave the picked
/// row is the same row, in sight and where it was on the screen, the folders of both levels are open, every file that was made is in the tree, and the disk was read once (twice at most, for a
/// wake that came while it was), the list made once, and an idle window reads nothing.
fn waves_of_writes(cx: &mut TestAppContext, tag: &str, shape: Shape, waves: usize) -> Vec<Cost> {
    let dir = project(tag, shape);
    let scene = scene(cx, &[dir.as_path()]);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(dir.as_path()), "the panel follows the pane");
    open_two_levels(cx, &scene, &dir, shape);

    let (folder, at) = (shape.sub(&dir, shape.tops / 2, shape.subs / 2), shape.picked());
    let picked = id_of(&folder.join(format!("f{at:04}.rs")));
    show_picked(cx, &scene, &picked, 0.67);
    let (open_before, height) = (open_folders(cx, &scene), viewport(cx, &scene));
    let y_before = y_of(cx, &scene, &picked).expect("the picked row is in the list");
    assert!(y_before > height / 3.0 && y_before + pitch() <= height + 0.5, "the picked row is in the lower part of the window: {y_before} of {height}");
    let (rows_start, index_start) = (rows_in(cx, &scene).len(), index_of(cx, &scene, &picked).unwrap());
    eprintln!("[{tag}] {} folders open, {rows_start} rows, a window of {} rows, the picked row is row {index_start} and stands at {y_before:.0} of {height:.0}", open_before.len(), (height / pitch()) as usize);

    let (mut costs, mut gone_down, mut gained) = (Vec::new(), 0usize, 0isize);
    for wave in 0..waves {
        let (readings_before, rebuilds_before) = (readings(cx, &scene), rebuilds(cx, &scene));
        let (above, net) = write_wave(&folder, at, wave);
        let began = Instant::now();
        wake(cx, &scene);
        cx.run_until_parked();
        let whole_ms = began.elapsed().as_millis();
        frames(cx, &scene);
        let (made_readings, made_rebuilds) = (readings(cx, &scene) - readings_before, rebuilds(cx, &scene) - rebuilds_before);
        gone_down += above;
        gained += net;

        assert_eq!(picked_of(cx, &scene), Some(picked.clone()), "the picked row is the same row (wave {wave})");
        assert_eq!(open_folders(cx, &scene), open_before, "the folders of both levels are open as they were (wave {wave})");
        let rows = rows_in(cx, &scene).len();
        assert_eq!(rows as isize, rows_start as isize + gained, "every file that was made is in the tree, a renamed one once and a removed one not at all (wave {wave})");
        assert_eq!(index_of(cx, &scene, &picked), Some(index_start + gone_down), "the files that sort above the picked row came in above it (wave {wave})");
        let y = y_of(cx, &scene, &picked).expect("the picked row is in the list");
        assert!(y >= 0.0 && y + pitch() <= height + 0.5, "the picked row is in sight (wave {wave}): {y} of {height}");
        assert!((y - y_before).abs() < 0.5, "and where it was on the screen (wave {wave}): {y_before} then, {y} now");
        assert!(made_readings <= 2, "a wave is read once, and once more at most (wave {wave}): {made_readings}");
        assert_eq!(made_rebuilds, 1, "a wave makes the list once and not for each file (wave {wave})");
        // What is not changing is not read: frames that are drawn read no folder and make no list.
        let (idle_readings, idle_rebuilds) = (readings(cx, &scene), rebuilds(cx, &scene));
        frames(cx, &scene);
        assert_eq!((readings(cx, &scene), rebuilds(cx, &scene)), (idle_readings, idle_rebuilds), "an idle window reads nothing (wave {wave})");

        // What it cost, measured on its own and after the checks, so that it changes none of them.
        let folders = open_folders(cx, &scene);
        let began = Instant::now();
        let entries: usize = folders.iter().map(|folder| crate::disk::list_with(folder, false).entries.len()).sum();
        let read_ms = began.elapsed().as_millis();
        let rebuild_ms = scene
            .view
            .update(cx, |ws, cx| {
                ws.files.list_revision = None;
                ws.files.list_made = 0;
                let began = Instant::now();
                ws.sync_files_list(cx);
                began.elapsed()
            })
            .as_millis();
        let began = Instant::now();
        cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        let frame_ms = began.elapsed().as_millis();
        let stands = y_of(cx, &scene, &picked).expect("the picked row is in the list");
        assert!((stands - y_before).abs() < 0.5, "the list made again once more keeps it too (wave {wave}): {stands}");
        costs.push(Cost {
            wave,
            folders: folders.len(),
            rows,
            whole_ms,
            read_ms,
            entries,
            rebuild_ms,
            frame_ms,
            readings: made_readings,
            rebuilds: made_rebuilds,
            would_stand: y_before + gone_down as f32 * pitch(),
            stands,
        });
    }
    let _ = fs::remove_dir_all(&dir);
    costs
}

fn print_costs(label: &str, costs: &[Cost]) {
    for cost in costs {
        eprintln!(
            "[{label}] wave {}: {} rows in {} open folders; wake to landed {} ms; the folders read alone {} ms ({} entries); the list made again {} ms; one frame {} ms; readings {}, lists {}; the picked row stands at {:.0} (kept by the row at the top it would stand at {:.0})",
            cost.wave, cost.rows, cost.folders, cost.whole_ms, cost.read_ms, cost.entries, cost.rebuild_ms, cost.frame_ms, cost.readings, cost.rebuilds, cost.stands, cost.would_stand
        );
    }
}

/// The waves are in a project of sixteen folders with eighty files in each of them. For the numbers of a big one (twelve thousand files, a hundred and thirty folders open) the same test is run
/// with the variable `CURSIO_TREE_BURST_BIG` set: `CURSIO_TREE_BURST_BIG=1 cargo test ... the_picked_row_stays_in_sight -- --nocapture`. It is no `#[ignore]`: the lint counts those.
#[gpui_kit::test]
fn the_picked_row_stays_in_sight_through_waves_of_writes_around_it(cx: &mut TestAppContext) {
    let big = std::env::var_os("CURSIO_TREE_BURST_BIG").is_some();
    let shape = if big { Shape { tops: 12, subs: 10, files: 100 } } else { Shape { tops: 4, subs: 4, files: 80 } };
    let costs = waves_of_writes(cx, if big { "big" } else { "waves" }, shape, if big { 6 } else { 4 });
    print_costs(if big { "big" } else { "waves" }, &costs);
}

/// The files that are picked to be added to a prompt, as the panel counts them.
fn chosen_of(cx: &mut TestAppContext, scene: &Scene) -> Vec<PathBuf> {
    scene.view.read_with(cx, |ws, _| ws.files_chosen())
}

/// Files are picked for a prompt in a project of sixteen folders with eighty files in each, and another program writes a burst around them: many files made, renamed and written over in the folder of the
/// picked row, and two of the files that are picked removed and renamed. The files that are picked and are still there stay picked, in the order they were picked in, and the ones that are not there are
/// let go of, so that the bar does not offer a name that is gone. The picked row stays the same row where it was on the screen, and the folders of both levels stay open.
#[gpui_kit::test]
fn the_files_picked_for_a_prompt_stay_through_a_burst_and_the_ones_that_are_gone_are_let_go_of(cx: &mut TestAppContext) {
    let shape = Shape { tops: 4, subs: 4, files: 80 };
    let dir = project("picks", shape);
    let scene = scene(cx, &[dir.as_path()]);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(dir.as_path()), "the panel follows the pane");
    open_two_levels(cx, &scene, &dir, shape);

    let (folder, at) = (shape.sub(&dir, shape.tops / 2, shape.subs / 2), shape.picked());
    let file = |n: usize| folder.join(format!("f{n:04}.rs"));
    let picked = id_of(&file(at));
    show_picked(cx, &scene, &picked, 0.67);
    let open_before = open_folders(cx, &scene);
    let y_before = y_of(cx, &scene, &picked).expect("the picked row is in the list");
    let (rows_start, index_start) = (rows_in(cx, &scene).len(), index_of(cx, &scene, &picked).unwrap());
    // Four files are picked, in this order: one below the picked row that stays, the two that are removed and renamed, and one in another open folder that stays.
    let elsewhere = shape.sub(&dir, 0, 0).join("f0003.rs");
    let chosen = vec![file(at + 5), file(at + 6), file(at + 7), elsewhere.clone()];
    scene.view.update(cx, |ws, cx| {
        for path in &chosen {
            ws.file_chosen(path, cx);
        }
    });
    assert_eq!(chosen_of(cx, &scene), chosen, "the four files are picked, in the order they were picked in");

    let (above, net) = write_wave(&folder, at, 0);
    fs::remove_file(file(at + 6)).unwrap();
    fs::rename(file(at + 7), folder.join(format!("f{:04}-moved.rs", at + 7))).unwrap();
    wake(cx, &scene);
    cx.run_until_parked();
    frames(cx, &scene);

    assert_eq!(chosen_of(cx, &scene), vec![file(at + 5), elsewhere.clone()], "the removed file and the renamed one are let go of, and the two that are there stay picked in their order");
    assert_eq!(picked_of(cx, &scene), Some(picked.clone()), "the picked row is the same row");
    assert_eq!(open_folders(cx, &scene), open_before, "the folders of both levels are open as they were");
    assert_eq!(rows_in(cx, &scene).len() as isize, rows_start as isize + net - 1, "every file that was made is in the tree, a renamed one once and a removed one not at all");
    assert_eq!(index_of(cx, &scene, &picked), Some(index_start + above), "the files that sort above the picked row came in above it");
    let y = y_of(cx, &scene, &picked).expect("the picked row is in the list");
    assert!((y - y_before).abs() < 0.5, "the list stands where it did on the screen: {y_before} then, {y} now");
    // A window that is idle asks the disk nothing and keeps the same files picked.
    let idle = readings(cx, &scene);
    frames(cx, &scene);
    assert_eq!(readings(cx, &scene), idle, "an idle window reads nothing");
    assert_eq!(chosen_of(cx, &scene), vec![file(at + 5), elsewhere], "and the files are picked as they were");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_reading_that_is_out_when_the_project_is_left_changes_nothing_in_the_one_that_is_shown_and_the_one_that_was_left_comes_back_read(cx: &mut TestAppContext) {
    let shape = Shape { tops: 2, subs: 3, files: 80 };
    let (a, b) = (project("stale-a", shape), project("stale-b", shape));
    let scene = scene(cx, &[a.as_path(), b.as_path()]);
    let (folder_a, folder_b, at) = (shape.sub(&a, 1, 1), shape.sub(&b, 1, 1), shape.picked());

    // The first project: both levels open, and the list scrolled well down its folder.
    assert_eq!(root_of(cx, &scene).as_deref(), Some(a.as_path()));
    open_two_levels(cx, &scene, &a, shape);
    let picked_a = id_of(&folder_a.join(format!("f{at:04}.rs")));
    show_picked(cx, &scene, &picked_a, 0.67);
    let open_a = open_folders(cx, &scene);

    // The second: its own, as a person makes it, and left with its own row picked.
    go_to_tab(cx, &scene, 1);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(b.as_path()));
    open_two_levels(cx, &scene, &b, shape);
    let picked_b = id_of(&folder_b.join(format!("f{:04}.rs", at - 7)));
    show_picked(cx, &scene, &picked_b, 0.5);
    let open_b = open_folders(cx, &scene);

    // Back in the first: its tree is the one that was left, open as it was, and its list is where it was left.
    go_to_tab(cx, &scene, 0);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(a.as_path()));
    assert_eq!(open_folders(cx, &scene), open_a, "the folders that were open are open");
    let (left_row, left_inside) = place_of(cx, &scene).expect("the list is scrolled");
    let (rows_left, index_left) = (rows_in(cx, &scene).len(), index_of(cx, &scene, &picked_a).expect("the row that was picked is in the list"));

    // A reading of the first project's folders has read the disk and has not landed yet: the task that begins it, and the work that reads the folders.
    wake(cx, &scene);
    assert!(cx.executor().tick(), "the task that begins the reading");
    assert!(cx.executor().tick(), "the work that reads the folders");
    assert!(scene.view.read_with(cx, |ws, _| ws.files.refreshing_local.is_some()), "the reading has read the disk and has not landed");
    // Files are written after it read them, and the watcher says so: the wake is held for one more reading.
    let (above, net) = write_wave(&folder_a, at, 0);
    wake(cx, &scene);
    assert!(scene.view.read_with(cx, |ws, _| ws.files.refresh_again), "the wake that came while the folders were read is held");

    // The panel goes to the second project with that reading still out. The reading is let go, and what it was owed with it: the second project is read once, as a tree that was put away is.
    let before_switch = readings(cx, &scene);
    go_to_tab(cx, &scene, 1);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(b.as_path()));
    assert!(scene.view.read_with(cx, |ws, _| ws.files.refreshing_local.is_none() && !ws.files.refresh_again), "nothing of the first project's reading is left");
    assert_eq!(readings(cx, &scene) - before_switch, 1, "the second project was read once for coming back, and not again for the first project's wake");
    assert_eq!(open_folders(cx, &scene), open_b, "the second project's folders are open as they were left");
    let b_rows = rows_in(cx, &scene);
    assert!(
        b_rows.iter().all(|row| match row {
            files::Row::Item { entry, .. } => entry.path.starts_with(&b),
            _ => true,
        }),
        "no row of the first project is in the second one's tree"
    );

    // The second project's row is picked, and the list scrolled; then the last wake of the first project's watcher comes after the switch.
    show_picked(cx, &scene, &picked_b, 0.5);
    let (b_y, b_top, b_readings, b_rebuilds) = (y_of(cx, &scene, &picked_b), window_of(cx, &scene).0, readings(cx, &scene), rebuilds(cx, &scene));
    wake(cx, &scene);
    cx.run_until_parked();
    frames(cx, &scene);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(b.as_path()));
    assert_eq!(picked_of(cx, &scene), Some(picked_b.clone()), "the second project's row is still picked");
    assert_eq!(y_of(cx, &scene, &picked_b), b_y, "and where it was on the screen");
    assert_eq!(window_of(cx, &scene).0, b_top, "the list is scrolled as far as it was");
    assert_eq!(open_folders(cx, &scene), open_b, "the folders are as open as they were");
    assert_eq!(rows_in(cx, &scene), b_rows, "and the rows are those of the second project's disk, which nothing wrote in");
    assert_eq!(readings(cx, &scene) - b_readings, 1, "the late wake is one reading of the project that is shown");
    assert_eq!(rebuilds(cx, &scene) - b_rebuilds, 0, "which found nothing new, so no list was made");

    // Back in the first project: what was written while its reading was out and while it was away is there with no timer and no wake, and the list is where it was left.
    let before_back = (readings(cx, &scene), rebuilds(cx, &scene));
    go_to_tab(cx, &scene, 0);
    frames(cx, &scene);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(a.as_path()));
    assert_eq!(open_folders(cx, &scene), open_a, "the folders that were open are open");
    assert_eq!(rows_in(cx, &scene).len() as isize, rows_left as isize + net, "the files that were made, renamed and removed meanwhile are in the tree");
    assert_eq!(index_of(cx, &scene, &picked_a), Some(index_left + above), "the files that sort above the picked one are above it");
    let (row, inside) = place_of(cx, &scene).expect("the list is scrolled");
    assert_eq!(row, left_row, "the row that was at the top when the project was left is at the top again, though rows came in above it");
    assert!((inside - left_inside).abs() < 0.5, "and as far into it as it was: {left_inside} then, {inside} now");
    assert_eq!(readings(cx, &scene) - before_back.0, 1, "the project that came back was read once, and not again and again");
    // The list is made for the tree that was put away and again for what the reading found in it, or once when the two meet in one frame; never for each file.
    assert!((1..=2).contains(&(rebuilds(cx, &scene) - before_back.1)), "and its list was made once or twice, and not for each file");
    let _ = (fs::remove_dir_all(&a), fs::remove_dir_all(&b));
}

/// What a Thread's engine says when it begins a turn in `cwd` and edits the files, one call for each (a name that is whole needs no folder to be read against).
fn thread_that_wrote(session: &str, cwd: &Path, files: &[PathBuf]) -> Vec<Event> {
    let mut said = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some(session.into()) }];
    said.extend(a_turn_that_wrote(session, 0, files));
    said
}

/// A turn of a Thread that is going on, in which it edits the files.
fn a_turn_that_wrote(session: &str, turn: usize, files: &[PathBuf]) -> Vec<Event> {
    let mut said = vec![Event::User { text: format!("change the files ({session}, {turn})"), queued: false, files: Vec::new() }, Event::Started];
    for (ix, file) in files.iter().enumerate() {
        let (id, name) = (format!("{session}-{turn}-{ix}"), file.to_string_lossy().into_owned());
        said.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {name}"), kind: "edit".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded { id, title: format!("Edit {name}"), ok: true, details: vec![Detail::File(name), Detail::Added("x".into())], stopped: false });
    }
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

fn hear(cx: &mut TestAppContext, scene: &Scene, pane: u32, said: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(said, cx));
    });
    cx.run_until_parked();
}

/// The rows of git for a project: each path is from its root, and each is a file that has changed.
fn changed(paths: &[String]) -> Vec<Changed> {
    paths.iter().map(|path| Changed { group: Group::Changes, file: File { path: path.clone(), worktree: Some(Kind::Modified), ..File::default() }, settled: false }).collect()
}

/// What the list of changes shows with the funnel `Changed in this Thread` on, for the project that the panel shows, and how many it left out. The window keeps what is asked of the lists for the
/// project that is shown, as every frame does, and the funnel asks the Thread in front what it wrote.
fn funnelled(cx: &mut TestAppContext, scene: &Scene, paths: &[String]) -> (Vec<String>, usize) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.ship_keep(window, cx))).expect("the window is open");
    scene.view.update(cx, |ws, cx| {
        if !ws.files.card.changes_filter.only_thread {
            ws.changes_filter_flip_thread(cx);
        }
        ws.thread_files_follow(cx);
        let (kept, hidden) = ws.changes_filtered(changed(paths), card::ReviewScope::Uncommitted);
        (kept.into_iter().map(|row| row.file.path).collect(), hidden)
    })
}

#[gpui_kit::test]
fn the_changes_of_each_thread_are_told_apart_through_a_burst_and_a_switch_of_the_project(cx: &mut TestAppContext) {
    let shape = Shape { tops: 1, subs: 1, files: 80 };
    let (a, b) = (project("who-a", shape), project("who-b", shape));
    let scene = scene(cx, &[a.as_path(), b.as_path()]);
    let (folder_a, folder_b) = (shape.sub(&a, 0, 0), shape.sub(&b, 0, 0));
    let rel = |name: &str| format!("top00/sub00/{name}");
    // The same relative paths are changed in both projects: git lists them for each, and only a Thread's own calls say which of them it wrote.
    let listed: Vec<String> = ["f0010.rs", "f0011.rs", "f0020.rs", "manual.rs"].iter().map(|name| rel(name)).collect();

    // One Thread works in each project, in a Tab of its own: the first writes f0010 and f0011 of the first project, the second f0020 of the second.
    hear(cx, &scene, 1, &thread_that_wrote("one", &a, &[folder_a.join("f0010.rs"), folder_a.join("f0011.rs")]));
    hear(cx, &scene, 2, &thread_that_wrote("two", &b, &[folder_b.join("f0020.rs")]));
    assert_eq!(root_of(cx, &scene).as_deref(), Some(a.as_path()));
    assert_eq!(funnelled(cx, &scene, &listed), (vec![rel("f0010.rs"), rel("f0011.rs")], 2), "the first Thread's files in the first project: f0020 is the other Thread's, in the other project");

    // A burst: the first Thread goes on writing while the second project is in front, and the second Thread writes there too.
    go_to_tab(cx, &scene, 1);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(b.as_path()));
    let burst: Vec<PathBuf> = (0..30).map(|n| folder_a.join(format!("f{:04}-burst.rs", 30 + n))).collect();
    hear(cx, &scene, 1, &a_turn_that_wrote("one", 1, &burst));
    assert_eq!(
        funnelled(cx, &scene, &listed),
        (vec![rel("f0020.rs")], 3),
        "the second project shows the second Thread's file and none of the first Thread's, though two of them have the same path there"
    );
    hear(cx, &scene, 2, &a_turn_that_wrote("two", 1, &[folder_b.join("f0021.rs")]));
    let more: Vec<String> = listed.iter().cloned().chain([rel("f0021.rs")]).collect();
    assert_eq!(funnelled(cx, &scene, &more), (vec![rel("f0020.rs"), rel("f0021.rs")], 3), "what the second Thread went on to write is its own now");

    // Back in the first: its files are its own, the burst among them, and the second Thread's are not.
    go_to_tab(cx, &scene, 0);
    assert_eq!(root_of(cx, &scene).as_deref(), Some(a.as_path()));
    let burst_paths: Vec<String> = (0..30).map(|n| rel(&format!("f{:04}-burst.rs", 30 + n))).collect();
    let everything: Vec<String> = listed.iter().cloned().chain(burst_paths.iter().cloned()).chain([rel("f0021.rs")]).collect();
    let want: Vec<String> = [rel("f0010.rs"), rel("f0011.rs")].into_iter().chain(burst_paths).collect();
    assert_eq!(funnelled(cx, &scene, &everything), (want, 3), "the first Thread's files, those of its burst too, and not f0020 or f0021, which the other Thread wrote in the other project");
    let _ = (fs::remove_dir_all(&a), fs::remove_dir_all(&b));
}
