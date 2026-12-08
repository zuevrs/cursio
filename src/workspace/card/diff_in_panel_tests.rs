//! A change is looked at in the panel (his A1089a, way B of the sessions study, the second half): `render_peek` fills the body of the Changes tab, at the right of the list where the panel is wide
//! enough for both, under it where the panel is narrow and high, and alone where it is narrow and low (`diff_columns`). Which way in opens which change on which tab in windows 900, 1280 and
//! 1600 points wide, with the panel shut, on the Files or on the Changes; that the panes keep the room they have whether a change is looked at or not, so a change never covers one; what a change
//! that is gone says in the panel; what Esc, shutting the panel and the key that takes the keyboard to the list do to it; what a window with no room for the panel does; and what `Review` of the
//! Thread's card opens. GPUI's test platform with the app's keys; the project is a real repository of five changed files made once for the process (`project`), and one test makes a repository of its own for a
//! change that is gone. The sums of the tab come first, with no window.

use super::diff_columns::{BESIDE_LEAST, ChangeSeen, Changes, HAIRLINE, LIST_WIDTH, UNDER_LEAST_HEIGHT, changes_columns, changes_parts};
use super::*;
use crate::chat::{Event, How};
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::peek::Looked;
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::process::Command;
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The project of the windows: a folder that is a real repository, with five files committed and then written over (`src/mod_0.rs` to `src/mod_4.rs`), made once for all the tests of the process
/// and never changed by them. The panel asks git about its folder whenever it is open and has seen something change, so a made-up folder would answer `not a repository` and empty the list
/// that the window was handed; here what git says is what the window was handed.
fn project() -> &'static Path {
    static PROJECT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PROJECT.get_or_init(|| {
        let made = crate::testkit::scratch::process_dir("diff-in-panel-project");
        std::fs::create_dir_all(made.join("src")).unwrap();
        let dir = crate::os_fs::canonical(&made).unwrap_or(made);
        git(&dir, &["init", "-q", "-b", "main"]);
        for ix in 0..5 {
            std::fs::write(dir.join(format!("src/mod_{ix}.rs")), "one\ntwo\nthree\n").unwrap();
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "Start"]);
        for ix in 0..5 {
            std::fs::write(dir.join(format!("src/mod_{ix}.rs")), "one\ntwo\nthree\nfour\n").unwrap();
        }
        dir
    })
}

#[test]
fn the_changes_tab_shares_its_room_beside_from_661_wide_under_from_411_high_and_gives_the_diff_all_of_it_below() {
    // (the panel, the body of the tab under its head, a change is looked at, what the tab draws)
    let table: [(f32, f32, bool, Changes); 15] = [
        // No change is looked at: the list has the tab, whatever its size.
        (324.0, 100.0, false, Changes::List),
        (900.0, 700.0, false, Changes::List),
        // The panels of windows 900, 1280 and 1600 wide (442, 632 and 792) with a body of 700: the two narrower ones put the diff under the list, the widest beside it.
        (442.0, 700.0, true, Changes::Under { list: 280.0 }),
        (632.0, 700.0, true, Changes::Under { list: 280.0 }),
        (792.0, 700.0, true, Changes::Beside { list: LIST_WIDTH }),
        // Beside from the list's width, a hairline and the diff's least (400); one point less is under.
        (661.0, 700.0, true, Changes::Beside { list: LIST_WIDTH }),
        (660.0, 700.0, true, Changes::Under { list: 280.0 }),
        // Under: the list has 40 per cent of the body, never less than 170 and never so much that the diff has less than 240.
        (500.0, 411.0, true, Changes::Under { list: 170.0 }),
        (500.0, 500.0, true, Changes::Under { list: 200.0 }),
        (500.0, 1000.0, true, Changes::Under { list: 400.0 }),
        // A body lower than the two least together gives the diff the whole tab.
        (500.0, 410.0, true, Changes::Diff),
        (324.0, 100.0, true, Changes::Diff),
        // A wide panel is beside however low it is: the list and the diff each have all the height there is.
        (900.0, 200.0, true, Changes::Beside { list: LIST_WIDTH }),
        (BESIDE_LEAST, 100.0, true, Changes::Beside { list: LIST_WIDTH }),
        (BESIDE_LEAST - 0.5, UNDER_LEAST_HEIGHT - 0.5, true, Changes::Diff),
    ];
    for (panel, body, open, how) in table {
        assert_eq!(changes_columns(panel, body, open), how, "a panel {panel} wide, its body {body} high, a change is looked at: {open}");
    }
}

#[test]
fn the_parts_of_the_tab_fill_its_room_with_a_hairline_between_them_and_a_part_that_is_not_drawn_has_none() {
    let (panel, body) = (792.0, 700.0);
    let ((list_w, list_h), (diff_w, diff_h)) = changes_parts(Changes::Beside { list: LIST_WIDTH }, panel, body);
    assert_eq!((list_w + HAIRLINE + diff_w, list_h, diff_h), (panel, body, body), "side by side: the widths and the line fill the panel, each part has the whole height");
    let ((list_w, list_h), (diff_w, diff_h)) = changes_parts(Changes::Under { list: 280.0 }, 442.0, body);
    assert_eq!((list_w, diff_w, list_h + HAIRLINE + diff_h), (442.0, 442.0, body), "one over the other: each part has the whole width, the heights and the line fill the body");
    assert_eq!(changes_parts(Changes::List, panel, body), ((panel, body), (0.0, 0.0)), "no change: the list is all of the tab");
    assert_eq!(changes_parts(Changes::Diff, panel, body), ((0.0, 0.0), (panel, body)), "alone: the diff is all of it");
}

/// What a program that began a conversation in `folder` would have told: pane 1 is a Thread once it has heard it.
fn conversation(folder: &Path) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: folder.display().to_string(), ready: true, session: Some("diff-in-panel".into()) },
        Event::User { text: "change the engine".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of one pane whose Changes view lists five files that are changed and not staged (`src/mod_0.rs` to `src/mod_4.rs` of `project`), already read as git says them so that no frame waits for an
/// answer, the panel open on the Changes.
fn listed(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    crate::app::bind_keys(cx);
    let mut ws = quiet_workspace(window, cx);
    tab_of(&mut ws, &[1], "main", window, cx);
    ws.files.following = ws.current_directory(cx);
    let root = project().to_path_buf();
    let mut tree = files::Tree::far(root.clone());
    let changes: Vec<Change> = (0..5).map(|ix| Change { path: format!("src/mod_{ix}.rs"), mark: files::Mark::Modified, from: None }).collect();
    let status_files: Vec<File> = changes
        .iter()
        .map(|change| File { path: change.path.clone(), from: None, index: None, worktree: Some(Kind::Modified), conflict: None, untracked: false })
        .collect();
    let counts = changes.iter().map(|change| (change.path.clone(), diff::Count { added: 3, removed: 1, binary: false })).collect();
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
        // A read is believed for six seconds of the wall clock and then git is asked again, which in a folder that is no repository would put the empty state in place of the list;
        // dated ahead it is fresh for as long as the test runs.
        at: Instant::now() + Duration::from_secs(3600),
        of: changes,
        settled: Vec::new(),
    });
    ws.files.card.ship.reading = None;
    // A window that has just opened has the keyboard in its pane, as a person's has: the keys of the window reach it from there, and a panel that is shut or opened by the keys leaves it there.
    ws.focus_current(window, cx);
    ws
}

/// How the panel is found by the way in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Found {
    Shut,
    OnTheFiles,
    OnTheChanges,
}

/// The window of `listed`, `width` wide and `height` high and drawn, with the panel as `found` says.
fn opened(cx: &mut TestAppContext, width: f32, height: f32, found: Found) -> Opened {
    let opened = window(cx, listed);
    resize(cx, opened.1, width, height);
    match found {
        Found::OnTheChanges => {}
        Found::OnTheFiles => step(cx, &opened, |ws, window, cx| ws.card_open(View::Files, window, cx)),
        Found::Shut => step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx)),
    }
    opened
}

/// The window made `width` by `height` points and told that it was, as the platform does, and drawn.
fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// Time goes by (what eases in has come in, what was asked of the background has been answered) and two frames are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// What the window was in the last frame: where the panes stand, the panel (open or not, its tab, how wide it was drawn), which change is looked at and how the Changes tab shared its room for it.
#[derive(Debug)]
struct Seen {
    panes: Vec<(PaneId, Rect)>,
    open: bool,
    view: View,
    panel: f32,
    change: Option<ChangeSeen>,
    path: Option<String>,
}

impl Seen {
    fn pane(&self, id: PaneId) -> Rect {
        self.panes.iter().find(|(pane, _)| *pane == id).unwrap_or_else(|| panic!("pane {id} is not drawn")).1
    }
}

fn seen(cx: &mut TestAppContext, opened: &Opened) -> Seen {
    opened.2.read_with(cx, |ws, _| Seen {
        panes: ws.layout.panes.to_vec(),
        open: ws.files.open,
        view: ws.files.card.view,
        panel: ws.files.drawn.get(),
        change: ws.files.change_seen.get(),
        path: ws.files.card.peek.as_ref().map(|peek| peek.path.clone()),
    })
}

/// What a step does to the window, then time goes by and the window is drawn.
fn step<T>(cx: &mut TestAppContext, opened: &Opened, what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> T) -> T {
    let done = cx
        .update_window(opened.1, |_, window, cx| opened.2.update(cx, |ws, cx| what(ws, window, cx)))
        .expect("the window is open");
    settle(cx, opened.1);
    done
}

fn press(cx: &mut TestAppContext, opened: &Opened, keys: &str) {
    cx.update_window(opened.1, |_, window, cx| window.press(keys, cx)).expect("the window is open");
    settle(cx, opened.1);
}

/// A way in: what opens a change in a window, and the file that it opens when the list has not been walked.
type Way = fn(&mut TestAppContext, &Opened, Found);

fn ways() -> [(&'static str, Way, &'static str); 5] {
    [
        ("a row of the list pressed", |cx, opened, found| {
            assert_eq!(found, Found::OnTheChanges, "a row can only be pressed where the list is drawn");
            click(cx, opened.1, "change-", "change-2");
            settle(cx, opened.1);
        }, "src/mod_2.rs"),
        ("Return on the second row of the list", |cx, opened, _| {
            press(cx, opened, "cmd-alt-c");
            press(cx, opened, "down");
            press(cx, opened, "enter");
        }, "src/mod_1.rs"),
        ("Next unviewed file", |cx, opened, _| step(cx, opened, |ws, window, cx| ws.viewed_walk(window, cx)), "src/mod_0.rs"),
        ("Previous file", |cx, opened, _| step(cx, opened, |ws, window, cx| ws.viewed_back(window, cx)), "src/mod_4.rs"),
        ("a change asked for by name, as the rows of a Thread's card and of a commit do", |cx, opened, _| {
            step(cx, opened, |ws, window, cx| ws.card_peek(Change { path: "src/mod_3.rs".to_string(), mark: files::Mark::Modified, from: None }, Some(gitops::Scope::Unstaged), window, cx))
        }, "src/mod_3.rs"),
    ]
}

#[gpui_kit::test]
fn every_way_in_opens_the_change_in_the_panel_on_its_changes_tab_at_900_1280_and_1600_and_covers_no_pane(cx: &mut TestAppContext) {
    for (way_name, way, file) in ways() {
        for width in [900.0, 1280.0, 1600.0] {
            for found in [Found::Shut, Found::OnTheFiles, Found::OnTheChanges] {
                if way_name.starts_with("a row") && found != Found::OnTheChanges {
                    continue;
                }
                let at = format!("{way_name}, a window {width} wide, the panel found {found:?}");
                let opened = opened(cx, width, 900.0, found);
                let before = seen(cx, &opened);
                way(cx, &opened, found);
                let now = seen(cx, &opened);
                assert!(now.open && now.view == View::Changes, "{at}: the panel is open on the Changes: {now:?}");
                assert_eq!(now.path.as_deref(), Some(file), "{at}: the change is the one that was asked for");
                assert!(now.panel > 0.0, "{at}: the panel is drawn: {now:?}");
                let drawn = now.change.unwrap_or_else(|| panic!("{at}: the change is drawn in the panel: {now:?}"));
                assert_eq!(drawn.panel, now.panel, "{at}: and it is the panel's own width that it is drawn in");
                assert_eq!(drawn.how, changes_columns(drawn.panel, drawn.body, true), "{at}: the tab is shared as the sums say: {drawn:?}");
                assert!(!matches!(drawn.how, Changes::List), "{at}: and a diff is in it: {drawn:?}");
                // The panes stand beside the panel with at least the room they are left: the change is no card over them.
                let thread = now.pane(1);
                assert!(thread.right() <= width - now.panel + 0.01, "{at}: the pane ends where the panel begins: {thread:?} and a panel {} wide", now.panel);
                assert!(thread.w >= PANES_LEAST - 0.01, "{at}: the pane keeps the panes' least: {thread:?}");
                if found != Found::Shut {
                    assert_eq!(now.panes, before.panes, "{at}: the panel was open already, so the change took no room from the panes");
                }
                // The change put away gives no room back, and leaves the panel as it is.
                step(cx, &opened, |ws, window, cx| ws.close_peek(window, cx));
                let after = seen(cx, &opened);
                assert_eq!(after.panes, now.panes, "{at}: the pane has the same room without the change");
                assert!(after.open && after.view == View::Changes && after.change.is_none() && after.path.is_none(), "{at}: the panel stays on the list: {after:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn the_change_stands_under_the_list_in_a_panel_of_900_and_1280_and_beside_it_in_a_panel_of_1600(cx: &mut TestAppContext) {
    // The panel is half of the room: 442, 632 and 792 points. (A figure of the sums, not of a look: which of the two arrangements a width gets.)
    for (width, how) in [(900.0, "under"), (1280.0, "under"), (1600.0, "beside")] {
        let opened = opened(cx, width, 900.0, Found::OnTheChanges);
        step(cx, &opened, |ws, window, cx| ws.viewed_walk(window, cx));
        let now = seen(cx, &opened);
        let drawn = now.change.unwrap_or_else(|| panic!("{width}: the change is drawn: {now:?}"));
        let said = opened.2.read_with(cx, |ws, cx| {
            let mut out = String::new();
            ws.peek_describe(&mut out, cx);
            out
        });
        assert!(said.contains(&format!("change: in the panel | {how} | panel {:.0} |", now.panel)), "{width}: {said}");
        // The diff is in its slot, and the slot is inside the panel at the right of the window.
        let boxes = spots(cx, opened.1, "changes-diff");
        let [x, y, w, h] = boxes.get("changes-diff").copied().unwrap_or_else(|| panic!("{width}: the slot of the change is drawn: {boxes:?}"));
        // (the window keeps a margin of 8 points around its panels)
        assert!(x >= width - 8.0 - now.panel - 0.5 && x + w <= width + 0.5, "{width}: the slot [{x} {w}] is in the panel of {} at the right", now.panel);
        let (_, diff) = changes_parts(drawn.how, drawn.panel, drawn.body);
        assert!((w - diff.0).abs() <= 1.0 && (h - diff.1).abs() <= 1.0, "{width}: the slot is the size of the diff's part: {w}x{h} and {diff:?}");
        assert!(y >= 0.0, "{width}: {y}");
    }
}

#[gpui_kit::test]
fn a_change_that_is_gone_says_so_in_the_panel_where_its_diff_would_have_been(cx: &mut TestAppContext) {
    // A repository of one file that is committed and not changed, as a file that was changed back (or committed from outside) is: its change is gone, and the list that was clicked is old.
    let scratch = Scratch::new("diff-in-panel-gone");
    let dir = scratch.create().to_path_buf();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("f.txt"), "one\ntwo\nthree\n").unwrap();
    git(&dir, &["add", "f.txt"]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    let folder = dir.clone();
    let opened = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
        }
        ws.files.tree = Some(files::Tree::new(folder));
        // The panel follows the folder of the pane in front, which is this one: its tree stays (a folder that the panel did not read itself would be read again, and a scratch folder is known by another name there).
        ws.files.following = ws.current_directory(cx);
        ws.focus_current(window, cx);
        ws
    });
    resize(cx, opened.1, 1280.0, 900.0);
    step(cx, &opened, |ws, window, cx| ws.card_peek(Change { path: "f.txt".to_string(), mark: files::Mark::Modified, from: None }, None, window, cx));
    // The read is git's, on another thread: frames go by until it has answered.
    let began = std::time::Instant::now();
    while began.elapsed() < crate::testkit::slack_for(Duration::from_secs(1))
        && opened.2.read_with(cx, |ws, _| ws.files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Reading)))
    {
        std::thread::sleep(Duration::from_millis(25));
        settle(cx, opened.1);
    }
    let now = seen(cx, &opened);
    assert!(now.open && now.view == View::Changes && now.path.as_deref() == Some("f.txt"), "the panel is open on the Changes with the file that was asked for: {now:?}");
    let said = opened.2.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.peek_describe(&mut out, cx);
        out
    });
    assert!(said.contains("peek: f.txt: It does not differ from the last commit any more."), "the change says that it is gone: {said}");
    assert!(said.contains("change: in the panel |"), "and it says so in the panel: {said}");
    let body = spots(cx, opened.1, "peek-body");
    let slot = spots(cx, opened.1, "changes-diff");
    let ([bx, by, bw, bh], [sx, sy, sw, sh]) = (body.get("peek-body").copied().expect("the body of the change is drawn"), slot.get("changes-diff").copied().expect("the slot is drawn"));
    assert!(bx >= sx - 0.5 && by >= sy - 0.5 && bx + bw <= sx + sw + 0.5 && by + bh <= sy + sh + 0.5, "the body [{bx} {by} {bw} {bh}] is inside the slot [{sx} {sy} {sw} {sh}]");
    // The panel is not shut by it, and the list is still there to pick another file from.
    step(cx, &opened, |ws, window, cx| ws.close_peek(window, cx));
    let list = seen(cx, &opened);
    assert!(list.open && list.view == View::Changes && list.change.is_none(), "Esc puts the change away and leaves the panel on the list: {list:?}");
}

#[gpui_kit::test]
fn escape_puts_the_change_away_and_not_the_panel_and_gives_the_keyboard_to_the_pane(cx: &mut TestAppContext) {
    let opened = opened(cx, 1280.0, 900.0, Found::OnTheChanges);
    step(cx, &opened, |ws, window, cx| ws.viewed_walk(window, cx));
    let held = |cx: &mut TestAppContext, opened: &Opened| {
        cx.update_window(opened.1, |_, window, cx| {
            let ws = opened.2.read(cx);
            (ws.peek_focus.contains_focused(window, cx), ws.panes[&1].view.read(cx).focus.is_focused(window))
        })
        .unwrap()
    };
    assert_eq!(held(cx, &opened), (true, false), "the change holds the keyboard while it is looked at");
    press(cx, &opened, "escape");
    let now = seen(cx, &opened);
    assert!(now.open && now.view == View::Changes && now.path.is_none() && now.change.is_none(), "Esc put the change away and the panel stays on the list: {now:?}");
    assert_eq!(held(cx, &opened), (false, true), "and the keyboard is the pane's");
}

#[gpui_kit::test]
fn shutting_the_panel_puts_the_change_away_and_it_opens_again_on_the_files_with_the_list_one_key_away(cx: &mut TestAppContext) {
    let opened = opened(cx, 1280.0, 900.0, Found::OnTheChanges);
    step(cx, &opened, |ws, window, cx| ws.viewed_walk(window, cx));
    assert!(seen(cx, &opened).path.is_some(), "a change is looked at");
    step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    let shut = seen(cx, &opened);
    assert!(!shut.open && shut.path.is_none() && shut.change.is_none(), "the panel is shut and nothing of the change is left: {shut:?}");
    step(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    let again = seen(cx, &opened);
    assert!(again.open && again.view == View::Files && again.path.is_none() && again.change.is_none(), "the panel opens on the Files, as it does whatever it showed when it was shut, with no change: {again:?}");
    // The key that shows what changed takes it to the list, and no change is looked at there either.
    press(cx, &opened, "cmd-alt-c");
    let list = seen(cx, &opened);
    assert!(list.open && list.view == View::Changes && list.path.is_none() && list.change.is_none(), "the list is one key away, with no change: {list:?}");
    assert!(opened.2.read_with(cx, |ws, _| ws.changes_list_is_drawn()), "and the list is there");
}

#[gpui_kit::test]
fn a_window_with_no_room_for_the_panel_keeps_the_change_waiting_says_so_and_draws_it_when_the_window_is_wider(cx: &mut TestAppContext) {
    let opened = opened(cx, 600.0, 900.0, Found::OnTheChanges);
    let before = seen(cx, &opened);
    assert_eq!(before.panel, 0.0, "the panel has no room at 600");
    step(cx, &opened, |ws, window, cx| ws.viewed_walk(window, cx));
    let asked = seen(cx, &opened);
    assert!(asked.open && asked.path.as_deref() == Some("src/mod_0.rs"), "the panel is open and the change is asked for: {asked:?}");
    assert_eq!(asked.panel, 0.0, "the panel still has no room");
    assert_eq!(asked.change, None, "so nothing of the change is drawn");
    assert_eq!(asked.panes, before.panes, "and the pane has all of its room: nothing covers it");
    let said = opened.2.read_with(cx, |ws, cx| {
        let mut out = ws.describe_panels();
        ws.peek_describe(&mut out, cx);
        out
    });
    assert!(said.contains("files no room"), "the window says that the panel has no room: {said}");
    assert!(said.contains("change: not drawn"), "and that the change is not drawn: {said}");
    // The keyboard is not held by a change that nobody sees.
    let held = cx.update_window(opened.1, |_, window, cx| opened.2.read(cx).peek_focus.contains_focused(window, cx)).unwrap();
    assert!(!held, "no keyboard is kept for a change that is not drawn");
    // The window made wider: the panel is back and the change that waited is in it.
    resize(cx, opened.1, 1280.0, 900.0);
    let wide = seen(cx, &opened);
    assert!(wide.panel > 0.0 && wide.path.as_deref() == Some("src/mod_0.rs"), "the panel is back with the change that was asked for: {wide:?}");
    assert!(wide.change.is_some_and(|drawn| drawn.panel == wide.panel), "drawn in it: {wide:?}");
}

#[gpui_kit::test]
fn the_key_that_shows_what_changed_puts_away_a_change_that_has_the_tab_alone(cx: &mut TestAppContext) {
    // A window 900 wide and 480 high: a panel of 442 and a body of well under 411, so the change has the whole tab and the list is not drawn.
    let low = opened(cx, 900.0, 480.0, Found::OnTheChanges);
    step(cx, &low, |ws, window, cx| ws.viewed_walk(window, cx));
    let now = seen(cx, &low);
    assert!(now.change.is_some_and(|drawn| drawn.how == Changes::Diff && drawn.body < UNDER_LEAST_HEIGHT), "the change has the tab alone: {now:?}");
    press(cx, &low, "cmd-alt-c");
    let list = seen(cx, &low);
    assert!(list.open && list.view == View::Changes && list.path.is_none() && list.change.is_none(), "the key puts the change away, so that the list is what is there: {list:?}");
    let on_the_list = cx.update_window(low.1, |_, window, cx| low.2.read(cx).card_stop_handle("changes-list", cx).is_focused(window)).unwrap();
    assert!(on_the_list, "and the keyboard is on the list");
    assert_eq!(low.2.read_with(cx, |ws, _| ws.files.card.change_pick), 0, "with the row of the change that was looked at picked");
}

#[gpui_kit::test]
fn the_key_that_shows_what_changed_leaves_a_change_that_stands_beside_the_list_and_takes_the_keyboard_to_the_list(cx: &mut TestAppContext) {
    // A window 1600 wide: the change stands beside the list, and the key only takes the keyboard to the list, on the row of the change. (One window to a test: a second would wait for the first one's hold of the window lock.)
    let wide = opened(cx, 1600.0, 900.0, Found::OnTheChanges);
    step(cx, &wide, |ws, window, cx| ws.card_peek(Change { path: "src/mod_3.rs".to_string(), mark: files::Mark::Modified, from: None }, Some(gitops::Scope::Unstaged), window, cx));
    assert!(seen(cx, &wide).change.is_some_and(|drawn| matches!(drawn.how, Changes::Beside { .. })), "the change is beside the list");
    press(cx, &wide, "cmd-alt-c");
    let kept = seen(cx, &wide);
    assert_eq!(kept.path.as_deref(), Some("src/mod_3.rs"), "the change stays: {kept:?}");
    assert_eq!(wide.2.read_with(cx, |ws, _| ws.files.card.change_pick), 3, "and its row is the pick of the list");
    let on_the_list = cx.update_window(wide.1, |_, window, cx| wide.2.read(cx).card_stop_handle("changes-list", cx).is_focused(window)).unwrap();
    assert!(on_the_list, "the keyboard is on the list that stands beside the change");
}

#[gpui_kit::test]
fn review_in_the_thread_opens_the_panel_on_the_list_and_looks_at_no_file(cx: &mut TestAppContext) {
    for found in [Found::Shut, Found::OnTheFiles] {
        let opened = opened(cx, 1280.0, 900.0, found);
        cx.update(|cx| {
            let terminal = opened.2.read(cx).panes[&1].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&conversation(project()), cx));
        });
        // The Thread said where it works: the panel follows the folder of the pane in front, so what it follows is that one, and the list that the window was handed stays.
        opened.2.update(cx, |ws, cx| ws.files.following = ws.current_directory(cx));
        settle(cx, opened.1);
        let before = seen(cx, &opened);
        let chat = opened.2.read_with(cx, |ws, _| ws.panes[&1].chat.as_ref().expect("pane 1 is a Thread").clone());
        cx.update(|cx| chat.update(cx, |_, cx| cx.emit(crate::chat_ui::ChatEvent::Review)));
        settle(cx, opened.1);
        let now = seen(cx, &opened);
        assert!(now.open && now.view == View::Changes, "{found:?}: the panel is open on the Changes: {now:?}");
        assert!(now.path.is_none() && now.change.is_none(), "{found:?}: no file is looked at: Review names none: {now:?}");
        assert!(now.pane(1).right() <= 1280.0 - now.panel + 0.01, "{found:?}: the Thread stands beside the panel: {:?}", now.pane(1));
        assert!(before.panel == 0.0 || now.panes == before.panes, "{found:?}: a panel that was open took no more room from the Thread");
        let list = opened.2.read_with(cx, |ws, cx| {
            (
                ws.changes_list_is_drawn(),
                ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()),
                ws.files.card.ship.read.as_ref().map(|read| read.root.clone()),
                ws.files.card.ship.trouble.clone(),
                ws.files.following.clone(),
                ws.current_directory(cx),
            )
        });
        assert!(list.0, "{found:?}: the list is there to pick a file from (the tree's folder, the folder of the read, git's trouble, the folder followed, the folder of the pane): {list:?}");
    }
}

/// What a person's own git says, with an identity and with nothing of their settings.
fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git is here"));
    command
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}
