//! How long the window's thread is held by a project of a hundred thousand files (the Files card, its search, the one search) and by five thousand Sessions in the list. A tool, not a
//! check (`testkit/holds.rs` says how a hold is told): nothing is asserted, and nothing is made unless `CURSIO_BIG_TSV` names the file that the rows are added to. The project is a folder
//! that a script made (`CURSIO_BIG_PROJECT`), so that the files are real files on the disk.
//! `CURSIO_BIG_TSV=/tmp/big.tsv CURSIO_BIG_PROJECT=/tmp/p/tree cargo test --release --features offscreen big_case_files -- --nocapture`.

use super::panel_window_tests::{Project, files_window};
use super::*;
use crate::config::InterfaceStyle;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::testkit::holds::{Holds, Table, asked, size_of};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use gpui_kit::test::TestWindowExt as _;

/// One frame of the window, timed: the clocks go on by a frame and the tasks that wait run (one hold), then the window draws (another).
pub(super) fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, tasks: &mut Holds, drawn: &mut Holds) {
    tasks.time(|| {
        cx.executor().advance_clock(Duration::from_micros(16_700));
        crate::widgets::advance_clock(Duration::from_micros(16_700));
        cx.run_until_parked();
    });
    drawn.time(|| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    });
}

pub(super) fn frames_run(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, frames: usize) -> Holds {
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    for _ in 0..frames {
        frame(cx, handle, view, &mut tasks, &mut drawn);
    }
    tasks.with(drawn)
}

/// The wheel moves what is under the point `moves` times by `points`, each time followed by a frame: the handler is one hold, and the tasks and the frame are others.
pub(super) fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, at: (f32, f32), points: f32, moves: usize) -> (Holds, Holds) {
    let (mut handler, mut tasks, mut drawn) = (Holds::default(), Holds::default(), Holds::default());
    for _ in 0..moves {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(at.0), px(at.1)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(points))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        handler.time(|| {
            cx.update_window(handle, |_, window, cx| window.dispatch_event(event, cx)).expect("the window is open");
        });
        frame(cx, handle, view, &mut tasks, &mut drawn);
    }
    (handler, tasks.with(drawn))
}

/// The control `name` is pressed as a mouse presses it (the frame that draws it first is not counted): the handler of the press is one hold, and the tasks and the frame after it are others.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, prefix: &str, name: &str) -> (Holds, Holds) {
    let mut at = None;
    for _ in 0..6 {
        spots(cx, handle, prefix);
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(px(x), px(y));
    let (mut handler, mut tasks, mut drawn) = (Holds::default(), Holds::default(), Holds::default());
    handler.time(|| {
        cx.update_window(handle, |_, window, cx| {
            let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
            window.dispatch_event(down.to_platform_input(), cx);
            let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 };
            window.dispatch_event(up.to_platform_input(), cx);
        })
        .expect("the window is open");
    });
    frame(cx, handle, view, &mut tasks, &mut drawn);
    (handler, tasks.with(drawn))
}

/// Letters typed into whatever has the keyboard, one at a time: the handler of the key is one hold, and the tasks and the frame that follow are others.
pub(super) fn type_letters(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, letters: &str) -> (Holds, Holds) {
    let (mut handler, mut tasks, mut drawn) = (Holds::default(), Holds::default(), Holds::default());
    let os = cx.read(|cx| cx.platform_info().os);
    for letter in letters.chars() {
        let key = gpui_kit::Keystroke::parse_with_os(&letter.to_string(), os).expect("a letter is a key");
        handler.time(|| cx.dispatch_keystroke(handle, key));
        frame(cx, handle, view, &mut tasks, &mut drawn);
    }
    (handler, tasks.with(drawn))
}

fn rows_of_the_tree(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize) {
    view.read_with(cx, |ws, _| (ws.files.tree.as_ref().map_or(0, |tree| tree.rows().len()), ws.files.list_rows))
}

/// The folders of the project that are at its first level, by name.
fn first_level(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir() && !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))).collect())
        .unwrap_or_default();
    dirs.sort();
    dirs
}

/// What opening folders came to: the click, the listing's read where the disk is read, the arrival of the listing in the window, and the frames around them.
#[derive(Default)]
struct Opening {
    clicked: Holds,
    read: Holds,
    arrived: Holds,
    framed: Holds,
    entries: usize,
}

impl Opening {
    fn put(&self, table: &Table, label: &str) {
        table.put(&format!("{label}_click_handler"), self.clicked);
        table.put(&format!("{label}_listing_read_off_the_thread"), self.read);
        table.put(&format!("{label}_listing_arrives_in_the_window"), self.arrived);
        table.put(&format!("{label}_frames_around"), self.framed);
        table.note(&format!("{label}_entries_listed"), self.entries);
    }
}

/// A folder opens as the window opens it: the click is one hold (the folder is open and waits), the listing is read where the disk is read (`list_dir_in_background`, which is not
/// the window's thread) and is told to the tree when it has come (a hold of the window's thread), then the frame.
fn open_folder(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, dir: &Path, into: &mut Opening) {
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    into.clicked.time(|| {
        view.update(cx, |ws, cx| {
            if let Some(tree) = ws.files.tree.as_mut() {
                tree.toggle_deferred(dir);
            }
            ws.sync_files_list(cx);
            cx.notify();
        });
    });
    frame(cx, handle, view, &mut tasks, &mut drawn);
    let listing = into.read.time(|| crate::disk::list_with(dir, false));
    into.entries += listing.entries.len();
    into.arrived.time(|| {
        view.update(cx, |ws, cx| {
            let Some(tree) = ws.files.tree.as_mut() else { return };
            if tree.fill(dir, listing) {
                ws.sync_files_list(cx);
                cx.notify();
            }
        });
    });
    frame(cx, handle, view, &mut tasks, &mut drawn);
    into.framed = into.framed.with(tasks.with(drawn));
}

#[gpui_kit::test]
fn big_case_files_of_a_project(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let Some(dir) = std::env::var_os("CURSIO_BIG_PROJECT").map(PathBuf::from) else { return };
    let name = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let table = Table::new(&format!("files_{name}"));
    // The folder is the script's, and a `Project` takes its folder away when it is dropped: this one is not dropped.
    let project = std::mem::ManuallyDrop::new(Project(dir.clone()));

    let mut opened = Holds::default();
    let (_guard, handle, view) = opened.time(|| files_window(cx, InterfaceStyle::Classic, false, 400.0, &project));
    table.put("open_the_project_in_a_window", opened);
    table.put("frame_at_rest", frames_run(cx, handle, &view, 8));
    let (rows, made) = rows_of_the_tree(cx, &view);
    table.note("rows_of_the_tree_and_of_the_list_at_the_start", format!("{rows} {made}"));

    // The folders of the first level are opened one after the other, as a person opens them: each is a click, a listing that comes and a frame. In the first crates the folder `src`
    // and as many of its folders as `CURSIO_BIG_MODULES` says are opened too; in a project that has one folder of a hundred thousand files it is that one folder that opens.
    let (most, modules) = (size_of("CURSIO_BIG_OPEN", 6), size_of("CURSIO_BIG_MODULES", 25));
    let (mut crates, mut sources, mut folders) = (Opening::default(), Opening::default(), Opening::default());
    for folder in first_level(&dir).into_iter().take(most) {
        open_folder(cx, handle, &view, &folder, &mut crates);
        let source = folder.join("src");
        if source.is_dir() {
            open_folder(cx, handle, &view, &source, &mut sources);
            for module in first_level(&source).into_iter().take(modules) {
                open_folder(cx, handle, &view, &module, &mut folders);
            }
        }
    }
    crates.put(&table, "open_first_level_folders");
    sources.put(&table, "open_the_src_folders");
    folders.put(&table, "open_the_module_folders_each_of_100_files");
    let (rows, made) = rows_of_the_tree(cx, &view);
    table.note("rows_when_opened", format!("{rows} {made}"));
    table.put("frame_at_rest_when_opened", frames_run(cx, handle, &view, 8));

    // The watcher says that files changed: the open folders are listed again (off the thread) and filled into the tree.
    let mut asked = Holds::default();
    asked.time(|| view.update(cx, |ws, cx| ws.refresh_local_in_background(cx)));
    table.put("a_change_is_heard_the_refresh_is_asked_handler", asked);
    let mut came = Holds::default();
    came.time(|| cx.run_until_parked());
    table.put("a_change_is_heard_the_refresh_runs_off_the_thread_included", came);
    table.put("frame_after_the_refresh", frames_run(cx, handle, &view, 4));

    // The list is scrolled: the panel is at the right of the window, and the wheel is turned over its middle.
    let at = (1180.0 - 200.0, 400.0);
    let (handler, frames) = wheel(cx, handle, &view, at, -120.0, 30);
    table.put("scroll_the_list_30_steps_handler", handler);
    table.put("scroll_the_list_30_steps_frames", frames);
    let (handler, frames) = wheel(cx, handle, &view, at, -2400.0, 20);
    table.put("fling_the_list_20_screens_handler", handler);
    table.put("fling_the_list_20_screens_frames", frames);

    // A line of the tree is looked for in the list: the rows of the tree are asked for once for a line.
    let mut found = Holds::default();
    let last = first_level(&dir).into_iter().last();
    if let Some(last) = last {
        found.time(|| {
            view.read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|tree| tree.line_of(&last)));
        });
    }
    table.put("line_of_a_row_in_the_tree", found);

    // Letters that the names of the project have: the tree's are `crate_00/src/module_00/file_000.rs`, the flat folder's are `files/entry_000000.txt`.
    let (first_letter, more_letters) = if name == "flat" { ("e", "nt") } else { ("m", "od") };
    // The search of the card: its field opens, a letter is typed before the files are read (the search looks at what the tree knows), then the files come, then more letters.
    let seen = spots(cx, handle, "");
    if seen.contains_key("files-search") {
        let (handler, frames) = press(cx, handle, &view, "", "files-search");
        table.put("search_field_opens_handler", handler);
        table.put("search_field_opens_frames", frames);
        let (handler, frames) = type_letters(cx, handle, &view, first_letter);
        table.put("search_first_letter_before_the_files_are_read_handler", handler);
        table.put("search_first_letter_before_the_files_are_read_frames", frames);
        let mut read = Holds::default();
        read.time(|| cx.run_until_parked());
        table.put("search_the_files_of_the_project_are_read_to_the_end_with_the_window_off_the_thread_included", read);
        let (handler, frames) = type_letters(cx, handle, &view, more_letters);
        table.put("search_two_more_letters_with_the_files_read_handler", handler);
        table.put("search_two_more_letters_with_the_files_read_frames", frames);
        let (handler, frames) = type_letters(cx, handle, &view, "12");
        table.put("search_two_more_letters_handler", handler);
        table.put("search_two_more_letters_frames", frames);
        let found = view.read_with(cx, |ws, _| (ws.files.found_all, ws.files.index.as_ref().map_or(0, |index| index.files.len())));
        table.note("search_found_and_indexed", format!("{} {}", found.0, found.1));
    } else {
        table.note("search_field", "the control files-search is not drawn");
    }

    // The one search: it opens over the files that were read, and a few letters are typed in it.
    let mut one = Holds::default();
    one.time(|| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_one("", window, cx))).expect("the window is open");
    });
    table.put("one_search_opens", one);
    table.put("one_search_opens_frames", frames_run(cx, handle, &view, 8));
    let (handler, frames) = type_letters(cx, handle, &view, &format!("{first_letter}{more_letters}"));
    table.put("one_search_three_letters_handler", handler);
    table.put("one_search_three_letters_frames", frames);
    let (handler, frames) = type_letters(cx, handle, &view, "93");
    table.put("one_search_two_more_letters_handler", handler);
    table.put("one_search_two_more_letters_frames", frames);
}

/// A window of one pane whose Changes view lists `changes` of the repository `root`, read as git says them so that no frame waits for an answer, the panel open on the Changes.
fn changes_listed(root: PathBuf, changes: Vec<Change>, counts: std::collections::HashMap<String, crate::diff::Count>) -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        let mut tree = files::Tree::far(root.clone());
        let status_files: Vec<File> = changes
            .iter()
            .map(|change| File { path: change.path.clone(), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false })
            .collect();
        tree.set_changes(changes.clone());
        ws.files.tree = Some(tree);
        ws.files.open = true;
        ws.files.card.view = View::Changes;
        ws.files.card.counted = Some(Counted::new(root.clone(), changes.clone(), counts));
        let branch = Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 };
        ws.files.card.ship.read = Some(ship::Read {
            root,
            status: Status { branch, files: status_files, more: 0 },
            branch_changes: None,
            at: Instant::now() + Duration::from_secs(3600),
            of: changes,
            settled: Vec::new(),
        });
        ws.files.card.ship.reading = None;
        ws.focus_current(window, cx);
        ws
    }
}

#[gpui_kit::test]
fn big_case_changes_of_a_repository(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let Some(root) = std::env::var_os("CURSIO_BIG_REPO").map(PathBuf::from) else { return };
    let name = root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let table = Table::new(&format!("changes_{name}"));

    // What git says, read where the disk is read: the list of the changes, their counts, and the text of the one that is opened.
    let (mut listed, mut counted) = (Holds::default(), Holds::default());
    let changes = listed.time(|| crate::disk::status(&root)).expect("the repository has changes");
    let counts = counted.time(|| crate::disk::counts(&root, &changes));
    table.put("off_the_thread_git_status", listed);
    table.put("off_the_thread_git_numstat", counted);
    table.note("changed_files", changes.len());
    let at = size_of("CURSIO_BIG_OPEN", 0).min(changes.len().saturating_sub(1));
    let opened_change = changes[at].clone();
    let (mut text_read, mut parsed) = (Holds::default(), Holds::default());
    let text = text_read.time(|| crate::disk::diff_of(&root, &opened_change.path)).unwrap_or_default();
    let diff = parsed.time(|| crate::diff::parse(&text));
    table.put("off_the_thread_git_diff_of_the_opened_file", text_read);
    table.put("off_the_thread_parse_of_the_diff", parsed);
    table.note("opened_file", &opened_change.path);
    table.note("diff_text_bytes_and_lines_parsed", format!("{} {}", text.len(), diff.hunks.iter().map(|hunk| hunk.lines.len()).sum::<usize>()));
    drop(diff);

    let mut opened = Holds::default();
    let (_guard, handle, view) = opened.time(|| window(cx, changes_listed(root.clone(), changes.clone(), counts)));
    table.put("open_a_window_with_the_changes_listed", opened);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1180.0), gpui_kit::px(760.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    table.put("frames_first_8", frames_run(cx, handle, &view, 8));
    table.put("frame_at_rest_with_the_list", frames_run(cx, handle, &view, 8));

    // The list is scrolled: the panel is at the right of the window.
    let at_list = (1180.0 - 200.0, 400.0);
    let (handler, frames) = wheel(cx, handle, &view, at_list, -120.0, 30);
    table.put("scroll_the_list_30_steps_handler", handler);
    table.put("scroll_the_list_30_steps_frames", frames);

    // The change is opened: the click is one hold, then what is read comes (the read is off the thread, the arrival is not) and is drawn.
    let mut clicked = Holds::default();
    clicked.time(|| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.card_peek(opened_change.clone(), None, window, cx))).expect("the window is open");
    });
    table.put("open_the_change_click_handler", clicked);
    let (mut tasks, mut drawn) = (Holds::default(), Holds::default());
    frame(cx, handle, &view, &mut tasks, &mut drawn);
    table.put("open_the_change_first_frame", tasks.with(drawn));
    let mut arrival = Holds::default();
    arrival.time(|| cx.run_until_parked());
    table.put("open_the_change_everything_that_waits_runs_off_the_thread_included", arrival);
    table.put("first_frames_after_the_change_has_come", frames_run(cx, handle, &view, 4));
    table.put("frame_at_rest_with_the_change", frames_run(cx, handle, &view, 8));
    let at_diff = (1180.0 - 300.0, 400.0);
    let (handler, frames) = wheel(cx, handle, &view, at_diff, -120.0, 30);
    table.put("scroll_the_change_30_steps_handler", handler);
    table.put("scroll_the_change_30_steps_frames", frames);
    let (handler, frames) = wheel(cx, handle, &view, at_diff, -2400.0, 20);
    table.put("fling_the_change_20_screens_handler", handler);
    table.put("fling_the_change_20_screens_frames", frames);
    let seen = view.read_with(cx, |ws, _| {
        ws.files.card.peek.as_ref().map(|peek| match &peek.state {
            crate::workspace::peek::Looked::Shown(shown) => format!("shown {} lines", shown.hunks.iter().map(|hunk| hunk.lines.len()).sum::<usize>()),
            crate::workspace::peek::Looked::Reading => "still reading".to_string(),
            crate::workspace::peek::Looked::Said(said) => format!("said: {said}"),
        })
    });
    table.note("what_the_peek_holds", seen.unwrap_or_else(|| "no peek".to_string()));
}
