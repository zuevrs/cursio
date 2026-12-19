//! The Files panel and the text that is being changed in it, through a large tree while other programs write. The tree is made by the test in a folder of its own (about two thousand files,
//! about twelve hundred rows listed, folders open five deep and in two wide branches). The person has a file open for changing deep in it, with a row picked, the list scrolled and a change
//! typed and selected; other programs then rewrite, make, take away and rename files in the other branches in bursts, and another Thread writes the very file that is being changed. What is held
//! here is what the person finds where they left it (the open folders, the picked row, the place in the list while rows come in above it, the typed text and its selection), what the window did
//! for it (how many readings of the disk and how many lists made again, which are printed with the time and never held to a time), that a change that clashed is compared, carried and saved on
//! what the disk holds, and that `Changed in this Thread` lists a file only when the Thread's own calls name it, for each Thread and for each project. Nothing here reaches a network, an agent, or
//! a file of a person's.

use super::at_revision_tests::{Opened, settle};
use super::edit_outside_writer_tests::{BEGAN, FIRST, SECOND, ask, begin, compared, dirty, field_text, on_disk, press, save_key, select, selection, stage_of, theirs_text};
use super::follow_tests::{Folder, frames, show, write};
use super::*;
use crate::acp::Detail;
use crate::chat::{Event, How};
use crate::disk::Change;
use crate::files::Mark;
use crate::files_list::{Anchor, id_of, pitch};
use crate::gitops::{File, Kind};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, window};
use crate::workspace::ship::{Group, Row};
use gpui_kit::component::tree::TreeItem;
use gpui_kit::{AnyWindowHandle, Entity, SharedString, TestAppContext};
use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

/// How many bursts the other programs make, and how many files each of the wide folders has.
const WAVES: usize = 6;
const WIDE: usize = 120;

/// The tree that the test made, and the places in it that matter.
struct Project {
    folder: Folder,
    /// The file that is changed, at the bottom of the chain.
    target: PathBuf,
    /// The folders that stand open in the panel, the parent of each before it, besides the chain that the file is in.
    open: Vec<PathBuf>,
    /// Every folder that has to be open at every step: the chain and `open`.
    shown: Vec<PathBuf>,
    /// The open folders of the two wide branches (four of the first, which is above the chain in the list, then four of the second, which is below it), where the other programs work.
    busy: Vec<PathBuf>,
}

impl Project {
    fn root(&self) -> &Path {
        &self.folder.0
    }

    /// The path of a file from the root of the project, as git says it.
    fn from_root(&self, path: &Path) -> String {
        path.strip_prefix(self.root()).expect("the file is in the project").to_string_lossy().replace('\\', "/")
    }
}

/// Two wide branches of eight folders with a hundred and twenty files each (four of each open), and a chain of five folders (each with fourteen files and a side folder of three, the last
/// with a hundred and fifty files) that the file lies at the bottom of.
fn project(tag: &str) -> Project {
    let folder = Folder::new(tag);
    let root = folder.0.clone();
    let mut open = vec![root.join("alpha"), root.join("omega")];
    let mut busy = Vec::new();
    for (branch, short) in [("alpha", "a"), ("omega", "o")] {
        for ix in 0..8 {
            let dir = root.join(branch).join(format!("{short}{ix:02}"));
            fs::create_dir_all(&dir).unwrap();
            for file in 0..WIDE {
                fs::write(dir.join(format!("n{file:03}.rs")), "// code\n").unwrap();
            }
            if ix < 4 {
                open.push(dir.clone());
                busy.push(dir);
            }
        }
    }
    let mut chain = Vec::new();
    let mut dir = root.clone();
    for name in ["middle", "core", "net", "proto"] {
        dir = dir.join(name);
        let side = dir.join("side");
        fs::create_dir_all(&side).unwrap();
        for file in 0..14 {
            fs::write(dir.join(format!("l{file:02}.rs")), "// code\n").unwrap();
        }
        for file in 0..3 {
            fs::write(side.join(format!("s{file}.rs")), "// code\n").unwrap();
        }
        chain.push(dir.clone());
    }
    let wire = dir.join("wire");
    fs::create_dir_all(&wire).unwrap();
    for file in 0..150 {
        fs::write(wire.join(format!("m{file:03}.rs")), "// code\n").unwrap();
    }
    chain.push(wire.clone());
    let target = wire.join("m120.rs");
    write(&target, BEGAN, 1);
    // A side folder in the middle of the chain is open too.
    open.push(root.join("middle").join("core").join("side"));
    let shown = chain.iter().chain(open.iter()).cloned().collect();
    Project { folder, target, open, shown, busy }
}

/// A window over the project with the chain revealed and the folders open, and two tabs of one pane each, in the project: the panel follows the folder that the pane in front is in, so that what
/// the test opened is not taken for another project's tree.
fn window_over(cx: &mut TestAppContext, project: &Project) -> Opened {
    let (root, target, open) = (project.root().to_path_buf(), project.target.clone(), project.open.clone());
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71], "one", window, cx);
        tab_of(&mut ws, &[72], "two", window, cx);
        ws.active = 0;
        for pane in [71, 72] {
            if let Some(pane) = ws.panes.get(&pane) {
                pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
            }
        }
        ws.files.following = Some(root.clone());
        let mut tree = crate::files::Tree::new(root);
        tree.reveal(&target);
        for dir in &open {
            tree.toggle(dir);
        }
        ws.files.tree = Some(tree);
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn readings(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| ws.files.local_readings.get())
}

fn rebuilds(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| ws.files.list_rebuilds.get())
}

/// The window is woken for what changed on the disk, as a watcher wakes it for every change that it hears of.
fn wake(cx: &mut TestAppContext, opened: &Opened) {
    opened.2.update(cx, |ws, cx| ws.refresh_local_in_background(cx));
}

/// What one burst of another program did to the tree.
struct Burst {
    rewritten: usize,
    deleted: usize,
    created: usize,
    renamed: usize,
}

impl Burst {
    /// How many rows the tree gained: what was made less what was taken away.
    fn gained(&self) -> usize {
        self.created - self.deleted
    }
}

/// What git says of a file that a program changed.
fn note(project: &Project, changes: &mut BTreeMap<String, Change>, path: &Path, mark: Mark, from: Option<String>) {
    let path = project.from_root(path);
    changes.insert(path.clone(), Change { path, mark, from });
}

/// What another program does to the tree in one burst, away from the file that is being changed: in one open folder seventy-six files are rewritten, four are taken away and ten are made, in
/// another six are renamed, and in two of the bursts a folder that is shut is renamed. What git would say of it goes into `changes`.
fn the_other_program(project: &Project, wave: usize, changes: &mut BTreeMap<String, Change>) -> Burst {
    let mut burst = Burst { rewritten: 0, deleted: 0, created: 0, renamed: 0 };
    let folder = &project.busy[wave % project.busy.len()];
    for ix in 40..116 {
        let file = folder.join(format!("n{ix:03}.rs"));
        fs::write(&file, format!("// rewritten in burst {wave}\n")).unwrap();
        note(project, changes, &file, Mark::Modified, None);
        burst.rewritten += 1;
    }
    for ix in 116..WIDE {
        let file = folder.join(format!("n{ix:03}.rs"));
        fs::remove_file(&file).unwrap();
        note(project, changes, &file, Mark::Deleted, None);
        burst.deleted += 1;
    }
    for ix in 0..10 {
        let file = folder.join(format!("z-{wave}-{ix:02}.rs"));
        fs::write(&file, "// made\n").unwrap();
        note(project, changes, &file, Mark::Untracked, None);
        burst.created += 1;
    }
    let renaming = &project.busy[(wave + 1) % project.busy.len()];
    for ix in 0..6 {
        let (was, now) = (renaming.join(format!("n{:03}.rs", wave * 6 + ix)), renaming.join(format!("r{wave}-{ix}.rs")));
        fs::rename(&was, &now).unwrap();
        let from = project.from_root(&was);
        changes.remove(&from);
        note(project, changes, &now, Mark::Renamed, Some(from));
        burst.renamed += 1;
    }
    if wave == 2 || wave == 4 {
        let (branch, short) = if wave == 2 { ("alpha", "a") } else { ("omega", "o") };
        let branch = project.root().join(branch);
        fs::rename(branch.join(format!("{short}07")), branch.join(format!("{short}07-moved"))).unwrap();
    }
    burst
}

/// Where the panel stands: the folders that were to be open and are not, the row that is picked, the place in the list, and how many rows the tree has.
struct Standing {
    shut: Vec<PathBuf>,
    picked: Option<String>,
    place: Option<Anchor>,
    rows: usize,
}

fn standing(cx: &mut TestAppContext, opened: &Opened, project: &Project) -> Standing {
    opened.2.read_with(cx, |ws, cx| {
        let tree = ws.files.tree.as_ref().expect("the tree");
        let list = ws.files.list.as_ref().expect("the list").read(cx);
        Standing {
            shut: project.shown.iter().filter(|dir| !tree.is_open(dir)).cloned().collect(),
            picked: list.selected_item().map(|item| item.id.to_string()),
            place: Anchor::of(list),
            rows: tree.rows().len(),
        }
    })
}

/// The file is open for changing in a window over the project, with a change typed and selected, and the list is scrolled.
struct Begun {
    opened: Opened,
    typed: Option<String>,
    selected: Range<usize>,
    before: Standing,
    /// The row at the top of the list when it was scrolled, and where it stood among the rows.
    top: SharedString,
    at: usize,
}

fn begun(cx: &mut TestAppContext, project: &Project) -> Begun {
    let opened = window_over(cx, project);
    show(cx, &opened, &project.target);
    settle(cx, opened.1);
    begin(cx, &opened);
    assert_eq!(stage_of(cx, &opened), "editing");
    press(cx, &opened, "x");
    let selected = 2..4;
    select(cx, &opened, selected.clone());
    let typed = field_text(cx, &opened);
    assert_eq!(typed.as_deref(), Some("xa\nb\nc\nd\ne\n"), "the person typed before the first line");

    // The row of the file is picked, and the list is scrolled to the middle of its folder, a third of a row into the row at its top.
    let list = opened.2.read_with(cx, |ws, _| ws.files.list.clone().expect("the panel made its list"));
    let picked = id_of(&project.target);
    list.update(cx, |list, cx| list.set_selected_item(Some(&TreeItem::new(picked.clone(), "")), cx));
    let top = id_of(&project.target.parent().expect("the folder").join("m100.rs"));
    let at = list.read_with(cx, |list, _| list.index_of(&top)).expect("the row is in the list");
    list.update(cx, |list, _| {
        list.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-(at as f32 * pitch() + pitch() / 3.0))));
    });
    let before = standing(cx, &opened, project);
    assert!(before.shut.is_empty() && before.place.is_some(), "the panel stands as the test left it: {:?}", before.shut);
    assert_eq!(before.picked.as_deref(), Some(&*picked));
    eprintln!("large tree: {} rows listed, {} folders open, the list scrolled to row {at}", before.rows, project.shown.len());
    Begun { opened, typed, selected, before, top, at }
}

/// The panel is where the person left it: every folder that was open is open, the same row is picked, the list shows the same row at its top and as far into it, the tree has the rows that
/// it should (`gained` more than at the start), and the row at the top has gone down the list by as many rows as came in above it.
fn holds(cx: &mut TestAppContext, project: &Project, began: &Begun, gained: usize, above: usize, why: &str) {
    let now = standing(cx, &began.opened, project);
    assert!(now.shut.is_empty(), "every folder that was open is open ({why}): shut now {:?}", now.shut);
    assert_eq!(now.picked, began.before.picked, "the picked row is the same row ({why})");
    let (was, is) = (began.before.place.as_ref().expect("the list was scrolled"), now.place.as_ref().expect("the list is still scrolled"));
    assert_eq!(is.row(), was.row(), "the row at the top of the list is the same row ({why})");
    assert!((is.inside() - was.inside()).abs() < 0.01, "and as far into it as it was ({why}): {} then, {} now", was.inside(), is.inside());
    assert_eq!(now.rows, began.before.rows + gained, "the tree has the rows that came in and none that did not ({why})");
    let list = began.opened.2.read_with(cx, |ws, _| ws.files.list.clone().expect("the list"));
    let down = list.read_with(cx, |list, _| list.index_of(&began.top)).expect("the row at the top is still listed");
    assert_eq!(down, began.at + above, "the row at the top has gone down by the rows that came in above it, and no further ({why})");
}

/// The text that is being changed is where the person left it: what was typed, the selection, and that it is still theirs and not the file's.
fn text_holds(cx: &mut TestAppContext, began: &Begun, why: &str) {
    assert_eq!(field_text(cx, &began.opened), began.typed, "what was typed is where it was ({why})");
    assert_eq!(selection(cx, &began.opened), Some(began.selected.clone()), "and so is the selection ({why})");
    assert!(dirty(cx, &began.opened), "it is still the person's change ({why})");
}

/// Another program writes the file that is being changed, and the window is told as the viewer tells it.
fn another_thread_writes(cx: &mut TestAppContext, opened: &Opened, path: &Path, text: &str, second: u64) {
    write(path, text, second);
    ask(cx, opened, |ws, _, cx| ws.preview_edit_look(cx));
    cx.run_until_parked();
}

/// The bursts: for each, the other program writes, the window is woken twenty times for it, a frame is drawn, and what the person left is looked for. Every burst's numbers are printed. With
/// `same_path` the file that is being changed is written by another Thread after the second burst and again after the fourth.
fn through_the_waves(cx: &mut TestAppContext, project: &Project, began: &Begun, same_path: bool, changes: &mut BTreeMap<String, Change>) {
    let opened = &began.opened;
    let (mut gained, mut above, mut all) = (0, 0, Burst { rewritten: 0, deleted: 0, created: 0, renamed: 0 });
    let (readings_before, rebuilds_before, all_began) = (readings(cx, opened), rebuilds(cx, opened), Instant::now());
    for wave in 0..WAVES {
        let (waves_readings, waves_rebuilds, wave_began) = (readings(cx, opened), rebuilds(cx, opened), Instant::now());
        let burst = the_other_program(project, wave, changes);
        gained += burst.gained();
        // The first four folders are of the branch that is listed above the chain: what comes in there comes in above the row at the top.
        if wave < 4 {
            above += burst.gained();
        }
        let list: Vec<Change> = changes.values().cloned().collect();
        ask(cx, opened, |ws, _, _| {
            if let Some(tree) = ws.files.tree.as_mut() {
                tree.set_changes(list);
            }
        });
        for _ in 0..20 {
            wake(cx, opened);
        }
        cx.run_until_parked();
        frames(cx, opened);
        let why = format!("burst {wave}");
        holds(cx, project, began, gained, above, &why);
        let (now_readings, now_rebuilds) = (readings(cx, opened) - waves_readings, rebuilds(cx, opened) - waves_rebuilds);
        assert!(now_readings <= 2, "a burst is read once, and once more at most ({why}): {now_readings}");
        assert!(now_rebuilds <= 1, "a burst makes the list once and not for each file ({why}): {now_rebuilds}");
        eprintln!(
            "large tree burst {wave}: {} rewritten, {} made, {} taken away, {} renamed, {} ms, rows {}, the row at the top {above} rows further down, readings +{now_readings}, list rebuilds +{now_rebuilds}",
            burst.rewritten,
            burst.created,
            burst.deleted,
            burst.renamed,
            wave_began.elapsed().as_millis(),
            began.before.rows + gained
        );
        all.rewritten += burst.rewritten;
        all.created += burst.created;
        all.deleted += burst.deleted;
        all.renamed += burst.renamed;

        if same_path && wave == 1 {
            another_thread_writes(cx, opened, &project.target, FIRST, 5);
            assert_eq!(stage_of(cx, opened), "changed", "the other Thread's write is said, with the person's change kept");
            assert_eq!(theirs_text(cx, opened).as_deref(), Some(FIRST));
            assert_eq!(on_disk(&project.target), FIRST);
        }
        if same_path && wave == 3 {
            another_thread_writes(cx, opened, &project.target, SECOND, 6);
            assert_eq!(stage_of(cx, opened), "changed");
            assert_eq!(theirs_text(cx, opened).as_deref(), Some(SECOND), "the bar is about the file as it is now");
            assert_eq!(on_disk(&project.target), SECOND);
        }
        text_holds(cx, began, &why);
        if !same_path {
            assert_eq!(stage_of(cx, opened), "editing", "nothing was said of the file ({why})");
        }
    }
    eprintln!(
        "large tree in {WAVES} bursts: {} rewritten, {} made, {} taken away, {} renamed, {} ms in all, rows {} -> {}, readings +{}, list rebuilds +{}",
        all.rewritten,
        all.created,
        all.deleted,
        all.renamed,
        all_began.elapsed().as_millis(),
        began.before.rows,
        standing(cx, opened, project).rows,
        readings(cx, opened) - readings_before,
        rebuilds(cx, opened) - rebuilds_before
    );
    assert!(rebuilds(cx, opened) > rebuilds_before, "the list was made again as the tree changed");
}

#[gpui_kit::test]
fn the_open_folders_the_picked_row_the_place_and_the_typed_text_stay_through_bursts_in_other_branches_of_a_large_tree(cx: &mut TestAppContext) {
    let project = project("large-tree-bursts");
    let began = begun(cx, &project);
    let mut changes = BTreeMap::new();
    through_the_waves(cx, &project, &began, false, &mut changes);
    assert_eq!(stage_of(cx, &began.opened), "editing");
    assert_eq!(on_disk(&project.target), BEGAN, "nothing was written to the file that is being changed");
    // Saved after it all, the file has the person's change.
    press(cx, &began.opened, save_key());
    assert_eq!(on_disk(&project.target), "xa\nb\nc\nd\ne\n");
    assert_eq!(stage_of(cx, &began.opened), "editing");
    let gained = WAVES * 6;
    holds(cx, &project, &began, gained, 4 * 6, "after the save");
}

#[gpui_kit::test]
fn a_change_that_clashed_with_another_thread_is_compared_carried_and_saved_while_the_large_tree_stays_as_it_was(cx: &mut TestAppContext) {
    let project = project("large-tree-same-path");
    let began = begun(cx, &project);
    let mut changes = BTreeMap::new();
    through_the_waves(cx, &project, &began, true, &mut changes);
    let opened = &began.opened;
    assert_eq!(stage_of(cx, opened), "changed", "the bar stood through the bursts");
    assert_eq!(theirs_text(cx, opened).as_deref(), Some(SECOND));

    // The person compares, carries the change onto what the disk holds, and tries the save again.
    compared(cx, opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    let carried = "xa\nb\nc\nd\ne\nf\ng\n";
    assert_eq!(field_text(cx, opened).as_deref(), Some(carried), "the person's change is on the file that both programs wrote");
    press(cx, opened, save_key());
    assert_eq!(on_disk(&project.target), carried, "the retry is written on what the disk holds");
    assert_eq!(stage_of(cx, opened), "editing");
    assert!(!dirty(cx, opened));
    holds(cx, &project, &began, WAVES * 6, 4 * 6, "after the retry");
}

// ---- Changed in this Thread --------------------------------------------------------------------------------------------------------------

/// What a Thread's engine says when it begins a turn in `folder` and edits the files, one call for each.
fn thread_that_wrote(folder: &str, session: &str, files: &[String]) -> Vec<Event> {
    let mut said = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: folder.into(), ready: true, session: Some(session.into()) }];
    said.extend(a_turn_that_wrote(session, files));
    said
}

/// A turn of a Thread that is going on, in which it edits the files.
fn a_turn_that_wrote(session: &str, files: &[String]) -> Vec<Event> {
    let mut said = vec![Event::User { text: format!("change the files ({session})"), queued: false, files: Vec::new() }, Event::Started];
    for (ix, file) in files.iter().enumerate() {
        let id = format!("{session}-{ix}-{}", file.replace(['.', '/'], "-"));
        said.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {file}"), kind: "edit".into(), parent: None, agent: None, args: None });
        said.push(Event::ToolEnded { id, title: format!("Edit {file}"), ok: true, details: vec![Detail::File(file.clone()), Detail::Added("x".into())], stopped: false });
    }
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    said
}

fn hear(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, said: &[Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(said, cx));
    });
    cx.run_until_parked();
}

/// The changes as git lists them: a rename is one row with the new path and where it was.
fn rows_of(changes: &BTreeMap<String, Change>) -> Vec<Row> {
    changes
        .values()
        .map(|change| {
            let (group, kind) = match change.mark {
                Mark::Renamed => (Group::Changes, Some(Kind::Renamed)),
                Mark::Deleted => (Group::Changes, Some(Kind::Deleted)),
                Mark::Untracked => (Group::Untracked, None),
                _ => (Group::Changes, Some(Kind::Modified)),
            };
            Row { group, file: File { path: change.path.clone(), from: change.from.clone(), worktree: kind, untracked: kind.is_none(), ..File::default() }, settled: false }
        })
        .collect()
}

/// What the list shows with the funnel as it stands, and how many files it left out.
fn listed(ws: &Workspace, rows: &[Row]) -> (Vec<String>, usize) {
    let (kept, hidden) = ws.changes_filtered(rows.to_vec(), ReviewScope::Uncommitted);
    (kept.into_iter().map(|row| row.file.path).collect(), hidden)
}

/// The paths of `rows` that `wrote` names, in the order of the rows, either by the new name or by the name that a rename left.
fn named_by(rows: &[Row], wrote: &[String]) -> Vec<String> {
    rows.iter().filter(|row| wrote.contains(&row.file.path) || row.file.from.as_ref().is_some_and(|from| wrote.contains(from))).map(|row| row.file.path.clone()).collect()
}

/// What the Threads of the two tabs wrote in a project that other programs also changed: the first Thread, thirty files of a folder that is shut (the last of which another program then renamed)
/// and a file of the chain that the other Thread wrote too; the other Thread, twenty files of another folder, the file that is being changed, and the shared one.
struct Wrote {
    first: Vec<String>,
    second: Vec<String>,
    shared: String,
    target: String,
}

fn wrote_in(changes: &mut BTreeMap<String, Change>, target: &str) -> Wrote {
    let shared = "middle/l00.rs".to_string();
    let first: Vec<String> = (0..30).map(|ix| format!("alpha/a04/n{ix:03}.rs")).chain([shared.clone()]).collect();
    let second: Vec<String> = (0..20).map(|ix| format!("omega/o04/n{ix:03}.rs")).chain([target.to_string(), shared.clone()]).collect();
    for path in first.iter().chain(second.iter()) {
        changes.insert(path.clone(), Change { path: path.clone(), mark: Mark::Modified, from: None });
    }
    // The program renamed a file that the first Thread wrote: git says it as one row with the new name and where it was.
    let (was, now) = ("alpha/a04/n029.rs".to_string(), "alpha/a04/r-n029.rs".to_string());
    changes.remove(&was);
    changes.insert(now.clone(), Change { path: now, mark: Mark::Renamed, from: Some(was) });
    Wrote { first, second, shared, target: target.to_string() }
}

/// The Thread of the tab `tab` is in front, and the funnel `Changed in this Thread` asks for its files: says what the list shows.
fn asked_of(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize, rows: &[Row]) -> (Vec<String>, usize) {
    view.update(cx, |ws, cx| {
        ws.active = tab;
        ws.thread_files_follow(cx);
        listed(ws, rows)
    })
}

fn flip(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.update(cx, |ws, cx| {
        ws.changes_filter_flip_thread(cx);
        ws.files.card.changes_filter.only_thread
    })
}

#[gpui_kit::test]
fn changed_in_this_thread_lists_only_what_the_threads_calls_name_after_bursts_and_a_clash_in_a_large_tree(cx: &mut TestAppContext) {
    let project = project("large-tree-funnel");
    let began = begun(cx, &project);
    let mut changes = BTreeMap::new();
    through_the_waves(cx, &project, &began, true, &mut changes);
    let opened = &began.opened;
    let target = project.from_root(&project.target);
    changes.insert(target.clone(), Change { path: target.clone(), mark: Mark::Modified, from: None });
    let wrote = wrote_in(&mut changes, &target);
    let root = project.root().to_string_lossy().into_owned();

    hear(cx, &opened.2, 71, &thread_that_wrote(&root, "one", &wrote.first));
    hear(cx, &opened.2, 72, &thread_that_wrote(&root, "two", &wrote.second));
    let rows = rows_of(&changes);
    let (expected_first, expected_second) = (named_by(&rows, &wrote.first), named_by(&rows, &wrote.second));
    eprintln!(
        "large tree funnel: {} changed files listed, the first Thread's are {}, the second's {}, the rest ({}) are nobody's",
        rows.len(),
        expected_first.len(),
        expected_second.len(),
        rows.len() - expected_first.len() - expected_second.len() + 1
    );

    // Nothing is asked: every change is listed.
    let all = asked_of(cx, &opened.2, 0, &rows);
    assert_eq!((all.0.len(), all.1), (rows.len(), 0));
    assert!(flip(cx, &opened.2), "the line asks for the Thread's files");

    let asking = Instant::now();
    let first = asked_of(cx, &opened.2, 0, &rows);
    assert_eq!(first.0, expected_first, "the first Thread's files, and nothing that no call of it named");
    assert_eq!(first.1, rows.len() - expected_first.len());
    assert!(first.0.contains(&"alpha/a04/r-n029.rs".to_string()), "a file that the Thread wrote and another program renamed is still the Thread's");
    assert!(!first.0.contains(&wrote.target), "the file that the other Thread wrote is not this one's");
    let second = asked_of(cx, &opened.2, 1, &rows);
    assert_eq!(second.0, expected_second, "the other Thread's files");
    assert!(second.0.contains(&wrote.target) && second.0.contains(&wrote.shared), "the file that was being changed is the other Thread's, and so is the one that both wrote");
    let both: Vec<&String> = first.0.iter().filter(|path| second.0.contains(path)).collect();
    assert_eq!(both, [&wrote.shared], "only the file that both wrote is in both lists");
    eprintln!("large tree funnel: both Threads asked of {} changes in {} ms", rows.len(), asking.elapsed().as_millis());

    // What the funnel reads out of the Thread is kept while the Thread says nothing more, and is made again when it does.
    let kept = opened.2.read_with(cx, |ws, _| ws.files.card.changes_filter.thread.clone()).expect("the Thread in front was read");
    for _ in 0..50 {
        opened.2.update(cx, |ws, cx| ws.thread_files_follow(cx));
    }
    let still = opened.2.read_with(cx, |ws, _| ws.files.card.changes_filter.thread.clone()).expect("the Thread in front was read");
    assert!(Arc::ptr_eq(&kept, &still), "what a Thread wrote is not read out of its rows again for every frame");
    let more = "omega/o05/n000.rs".to_string();
    changes.insert(more.clone(), Change { path: more.clone(), mark: Mark::Modified, from: None });
    let rows = rows_of(&changes);
    hear(cx, &opened.2, 72, &a_turn_that_wrote("two", std::slice::from_ref(&more)));
    let again = asked_of(cx, &opened.2, 1, &rows);
    assert!(again.0.contains(&more), "the file that the Thread went on to write is its own now");
    let first_again = asked_of(cx, &opened.2, 0, &rows);
    assert!(!first_again.0.contains(&more), "and the first Thread's list is as it was");
}

/// The window keeps what is asked of the lists for the project that the panel shows, as every frame does.
fn keep(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_keep(window, cx))).unwrap();
}

#[gpui_kit::test]
fn the_funnel_of_a_large_list_is_for_the_project_that_the_panel_shows_and_for_the_thread_in_front(cx: &mut TestAppContext) {
    const ROOT: &str = "/cursio/large-tree/app";
    const ANOTHER: &str = "/cursio/large-tree/another";
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71], "one", window, cx);
        tab_of(&mut ws, &[72], "two", window, cx);
        let panes: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in panes {
            ws.panes[&id].terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from(ROOT)));
        }
        ws.active = 0;
        ws.files.open = true;
        ws.files.following = Some(PathBuf::from(ROOT));
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT)));
        ws
    });
    // Six hundred and forty files that a program rewrote, and the files that the Threads wrote among them.
    let mut changes = BTreeMap::new();
    for (branch, short) in [("alpha", "a"), ("omega", "o")] {
        for ix in 0..4 {
            for file in 40..WIDE {
                let path = format!("{branch}/{short}{ix:02}/n{file:03}.rs");
                changes.insert(path.clone(), Change { path, mark: Mark::Modified, from: None });
            }
        }
    }
    let target = "middle/core/net/proto/wire/m120.rs";
    changes.insert(target.to_string(), Change { path: target.to_string(), mark: Mark::Modified, from: None });
    let wrote = wrote_in(&mut changes, target);
    let rows = rows_of(&changes);
    hear(cx, &view, 71, &thread_that_wrote(ROOT, "one", &wrote.first));
    hear(cx, &view, 72, &thread_that_wrote(ROOT, "two", &wrote.second));
    keep(cx, handle, &view);
    assert!(flip(cx, &view), "the line asks for the Thread's files");
    let (expected_first, expected_second) = (named_by(&rows, &wrote.first), named_by(&rows, &wrote.second));
    assert_eq!(asked_of(cx, &view, 0, &rows).0, expected_first, "the first Thread's files out of {} changes", rows.len());
    assert_eq!(asked_of(cx, &view, 1, &rows).0, expected_second, "the other Thread's files");

    // The panel shows another project: what was asked of the first is not asked of this one, whose list starts whole, and asked there the Threads wrote nothing in it.
    view.update(cx, |ws, _| ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ANOTHER))));
    keep(cx, handle, &view);
    let whole = asked_of(cx, &view, 0, &rows);
    assert_eq!((whole.0.len(), whole.1), (rows.len(), 0), "the other project starts whole");
    assert!(flip(cx, &view), "the line asks for the Thread's files");
    let none = asked_of(cx, &view, 0, &rows);
    assert_eq!((none.0.len(), none.1), (0, rows.len()), "the Threads wrote nothing in this project, and no file is taken for theirs");
    assert_eq!(asked_of(cx, &view, 1, &rows).0.len(), 0);

    // And back: what was asked of the first project is asked again.
    view.update(cx, |ws, _| ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT))));
    keep(cx, handle, &view);
    assert_eq!(asked_of(cx, &view, 0, &rows).0, expected_first, "the project that was left is as it was left");
    assert_eq!(asked_of(cx, &view, 1, &rows).0, expected_second);
}
