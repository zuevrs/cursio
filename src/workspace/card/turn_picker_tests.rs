//! The picker of the turns on the Changes side, in a window: a Thread that ended turns offers them, an older one is looked at in the list and
//! in the diff view and is read only, the choice stays with the Thread, and a Thread with one turn or none has the group of the last turn
//! and nothing else. The agent is a stand-in: the turns are made by the checkpoints of a temporary git folder, as the engine makes them.

use super::tests::{changes_shown, order};
use super::*;
use crate::chat::{Event, How};
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

const SCOPE: &str = "chat-window-picker";

/// One turn as the engine keeps it: a checkpoint, the work, a checkpoint.
fn turn(dir: &Path, work: impl FnOnce(&Path)) {
    crate::testkit::checkpoint::on_turn_start(SCOPE, dir).unwrap();
    work(dir);
    crate::testkit::checkpoint::on_turn_end(SCOPE, dir).unwrap();
}

/// A project in which three turns were kept: the first changed `a.rs` and made `n.rs`, the second changed `b.rs` and took `c.rs` away, the
/// third changed `a.rs` again.
fn three_turns(scratch: &Scratch) -> &Path {
    let dir = scratch.create();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(dir).status().unwrap().success());
    for file in ["a.rs", "b.rs", "c.rs"] {
        std::fs::write(dir.join(file), "one\n").unwrap();
    }
    turn(dir, |dir| {
        std::fs::write(dir.join("a.rs"), "one\nfirst\n").unwrap();
        std::fs::write(dir.join("n.rs"), "new\n").unwrap();
    });
    turn(dir, |dir| {
        std::fs::write(dir.join("b.rs"), "one\nsecond\n").unwrap();
        std::fs::remove_file(dir.join("c.rs")).unwrap();
    });
    turn(dir, |dir| std::fs::write(dir.join("a.rs"), "one\nfirst\nthird\n").unwrap());
    dir
}

/// What the Thread of those turns says: each begins with a message and ends with the mark of its checkpoint.
fn thread_said(dir: &Path, cwd: &Path, turns: &[(&str, usize)]) -> Vec<Event> {
    let mut said = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: cwd.display().to_string(), ready: true, session: Some("sess-picker".into()) }];
    for (at, (words, files)) in turns.iter().enumerate() {
        said.push(Event::User { text: words.to_string(), queued: false, files: Vec::new() });
        said.push(Event::Started);
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        said.push(Event::Checkpoint { turn: at as u32 + 1, scope: SCOPE.into(), root: dir.display().to_string(), files: *files });
    }
    said
}

const THREE: [(&str, usize); 3] = [("fix the parser", 2), ("now the docs", 2), ("tidy up", 1)];

/// A window with a Thread (pane 81) and a shell (82) in a tab, the Changes side on `dir`'s `app` folder, and the Thread's words said.
fn opened(cx: &mut TestAppContext, dir: &Path, turns: &[(&str, usize)]) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    let root = dir.join("app");
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81, 82], "main", window, cx);
        ws.files.following = ws.current_directory(cx);
        changes_shown(&mut ws, &root);
        ws
    });
    let cwd = view.read_with(cx, |ws, cx| ws.current_directory(cx)).unwrap_or_else(|| dir.to_path_buf());
    hears(cx, &view, &thread_said(dir, &cwd, turns));
    settle(cx, handle, &view, &root);
    (guard, handle, view)
}

/// A frame asks for the turns and for the files of the turn that is picked, out of the way of the window; the next one has them.
fn settle(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &gpui_kit::Entity<Workspace>, root: &Path) {
    for _ in 0..3 {
        view.update(cx, |ws, _| changes_shown(ws, root));
        let _ = spots(cx, handle, "turn-");
        cx.run_until_parked();
    }
}

fn names(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, prefix: &str) -> Vec<String> {
    spots(cx, handle, prefix).into_keys().collect()
}

/// The Thread in pane 81 hears these events.
fn hears(cx: &mut TestAppContext, view: &gpui_kit::Entity<Workspace>, events: &[Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&81].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

fn picked(view: &gpui_kit::Entity<Workspace>, cx: &TestAppContext) -> Option<u32> {
    view.read_with(cx, |ws, _| ws.files.card.turn.picked.get(&81).copied())
}

#[gpui_kit::test]
fn a_thread_with_turns_that_were_kept_offers_them_and_one_with_one_turn_or_none_does_not(cx: &mut TestAppContext) {
    let scratch = Scratch::new("turn-picker-offer");
    let dir = three_turns(&scratch);
    // No turn was ended: the list is the groups of git and nothing else.
    let (_guard, handle, view) = opened(cx, dir, &[]);
    assert!(names(cx, handle, "turn-").is_empty(), "no turn, no picker");
    // The first turn ends: one turn has nothing to pick between.
    let root = dir.join("app");
    let cwd = view.read_with(cx, |ws, cx| ws.current_directory(cx)).unwrap_or_else(|| dir.to_path_buf());
    hears(cx, &view, &thread_said(dir, &cwd, &THREE[..1])[2..]);
    settle(cx, handle, &view, &root);
    assert!(names(cx, handle, "turn-").is_empty(), "one turn that was kept: no picker, and today's group as it was");
    // The second ends: now there is a choice.
    hears(cx, &view, &thread_said(dir, &cwd, &THREE[..2])[6..]);
    settle(cx, handle, &view, &root);
    let drawn = names(cx, handle, "turn-");
    assert!(drawn.contains(&"turn-picker".to_string()) && drawn.contains(&"turn-picker-older".to_string()), "{drawn:?}");
    assert!(!drawn.contains(&"turn-note".to_string()), "the newest turn needs no note: it is today's group");
}

#[gpui_kit::test]
fn an_older_turn_is_shown_in_the_list_and_the_diff_view_and_is_read_only(cx: &mut TestAppContext) {
    let scratch = Scratch::new("turn-picker-past");
    let dir = three_turns(&scratch);
    let root = dir.join("app");
    let (_guard, handle, view) = opened(cx, dir, &THREE);
    let drawn = names(cx, handle, "turn-");
    assert!(drawn.contains(&"turn-picker".to_string()), "{drawn:?}");
    view.read_with(cx, |ws, _| {
        let kept = &ws.files.card.turn.listing.as_ref().unwrap().kept;
        assert_eq!(kept.iter().map(|one| one.turn.n).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(order(ws), ["a.rs", "b.rs", "c.rs", "n.rs"].map(String::from), "the newest turn: git's rows as they always were");
    });
    assert!(!names(cx, handle, "ship-stage-all").is_empty(), "the group of the last turn has its one Stage all");

    // The arrow before the newest turn goes to turn 2.
    click(cx, handle, "turn-", "turn-picker-older");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(2));
    let drawn = names(cx, handle, "turn-");
    assert!(drawn.contains(&"turn-note".to_string()), "the note says that it is read only: {drawn:?}");
    assert_eq!(drawn.iter().filter(|name| name.starts_with("turn-file-")).count(), 2, "turn 2 changed two files: {drawn:?}");
    view.read_with(cx, |ws, _| {
        let past = ws.files.card.turn.past.as_ref().expect("an older turn is shown");
        let PastState::Read(read) = &past.state else { panic!("the turn was not read") };
        assert_eq!((past.turn.n, read.files.iter().map(|file| file.change.path.as_str()).collect::<Vec<_>>()), (2, vec!["b.rs", "c.rs"]));
    });
    // The dump that the scripts read says where the picker is and what the older turn changed.
    view.read_with(cx, |ws, cx| {
        let mut said = String::new();
        ws.ship_describe(&mut said, cx);
        assert!(said.contains("ship turns: Turn 2 of 3, kept 3 2 1, read only: b.rs M, c.rs D\n"), "{said}");
    });
    // No box to tick, no Stage all, no Discard: rows of a turn that is over are looked at and nothing else.
    let git = names(cx, handle, "ship-");
    assert!(!git.iter().any(|name| name.starts_with("ship-stage") || name.starts_with("ship-discard")), "{git:?}");
    assert!(names(cx, handle, "change-").is_empty(), "git's rows are not drawn under an older turn");

    // A click on a row opens what turn 2 did to that file: its lines, and no way to change the index or to comment on them.
    click(cx, handle, "turn-", "turn-file-0");
    cx.run_until_parked();
    let _ = spots(cx, handle, "peek-");
    view.read_with(cx, |ws, cx| {
        let peek = ws.files.card.peek.as_ref().expect("the change is open");
        assert_eq!((peek.turn, peek.path.as_str(), peek.scope), (Some(2), "b.rs", None));
        let crate::workspace::peek::Looked::Shown(shown) = &peek.state else { panic!("not read: shown as what? {:?}", peek.path) };
        let lines: Vec<&str> = shown.hunks.iter().flat_map(|hunk| hunk.lines.iter().map(|line| line.text.as_str())).collect();
        assert!(lines.iter().any(|line| line.contains("second")), "the line that turn 2 put in: {lines:?}");
        assert!(!lines.iter().any(|line| line.contains("third") || line.contains("first")), "nothing of the other turns: {lines:?}");
        let mut said = String::new();
        ws.peek_describe(&mut said, cx);
        assert!(said.contains("peek: b.rs M +1 -0, 1 hunk, turn 2, read only\n"), "{said}");
    });
    // f3: this line used to name `-file` too (no arrows at all on a turn that is over). An older turn's diff now has the two arrows and keys of
    // the working tree's diff, and they walk the files of THAT turn: the pin of what is absent keeps the other three names, and
    // `the_arrows_and_the_keys_of_an_older_turns_diff_walk_that_turns_files_and_stop_at_its_ends` pins what the arrows do.
    let peeked = names(cx, handle, "peek-");
    assert!(
        !peeked.iter().any(|name| name.contains("stage") || name.contains("discard") || name.starts_with("peek-send")),
        "a turn that is over takes no change of the index and hands no piece to the agent: {peeked:?}"
    );
    // A click on a line of it takes no comment: a comment is about a line of the working tree.
    click(cx, handle, "peek-line-", "peek-line-0-1");
    let peeked = names(cx, handle, "peek-");
    assert!(!peeked.iter().any(|name| name.contains("comment")), "no comment is written on a turn that is over: {peeked:?}");

    // The turn that is not the open one is picked: what was open of the other turn is put away.
    click(cx, handle, "turn-", "turn-picker-older");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(1));
    view.read_with(cx, |ws, _| assert!(ws.files.card.peek.is_none()));
    // The oldest turn has no arrow further back: a click there changes nothing.
    click(cx, handle, "turn-", "turn-picker-older");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(1));
    // The arrow after goes to turn 2 again, and past the newest it stops.
    click(cx, handle, "turn-", "turn-picker-newer");
    click(cx, handle, "turn-", "turn-picker-newer");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), None, "the newest turn is no pick: the group of the last turn is back");
    assert!(names(cx, handle, "turn-note").is_empty());
    assert!(!names(cx, handle, "ship-stage-all").is_empty());
    click(cx, handle, "turn-", "turn-picker-newer");
    assert_eq!(picked(&view, cx), None, "nothing is newer than the newest");
}

#[gpui_kit::test]
fn the_menu_of_the_turns_lists_them_newest_first_and_a_choice_stays_with_the_thread(cx: &mut TestAppContext) {
    let scratch = Scratch::new("turn-picker-menu");
    let dir = three_turns(&scratch);
    let root = dir.join("app");
    let (_guard, handle, view) = opened(cx, dir, &THREE);
    click(cx, handle, "turn-", "turn-picker");
    cx.run_until_parked();
    let rows = names(cx, handle, "turn-menu-");
    assert_eq!(rows, ["turn-menu-1", "turn-menu-2", "turn-menu-3"], "one row for each turn that was kept");
    click(cx, handle, "turn-menu-", "turn-menu-1");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(1));
    view.read_with(cx, |ws, _| assert!(ws.files.card.menu.is_none(), "the menu is put away by the choice"));
    assert_eq!(names(cx, handle, "turn-file-").len(), 2, "turn 1 changed a.rs and made n.rs");

    // The shell is in front: it has no turns, and the list is git's. The Thread comes back to the turn that it was left on.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(82, window, cx))).expect("the window is open");
    settle(cx, handle, &view, &root);
    assert!(names(cx, handle, "turn-picker").is_empty(), "a shell has no turns");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(81, window, cx))).expect("the window is open");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(1), "the choice is kept for the Thread while the window lives");
    assert_eq!(names(cx, handle, "turn-file-").len(), 2);
    view.read_with(cx, |ws, _| assert!(ws.files.card.turn.past.as_ref().is_some_and(|past| past.turn.n == 1)));

    // A new turn ends while turn 1 is looked at: the person stays where they were, and the picker says there is one more.
    turn(dir, |dir| std::fs::write(dir.join("b.rs"), "one\nsecond\nfourth\n").unwrap());
    let said = [
        Event::User { text: "one more".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { turn: 4, scope: SCOPE.into(), root: dir.display().to_string(), files: 1 },
    ];
    hears(cx, &view, &said);
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(1));
    view.read_with(cx, |ws, _| {
        let kept = &ws.files.card.turn.listing.as_ref().unwrap().kept;
        assert_eq!(kept.iter().map(|one| one.turn.n).collect::<Vec<_>>(), [4, 3, 2, 1]);
    });
    // The newest row of the menu goes back to the last turn.
    click(cx, handle, "turn-", "turn-picker");
    cx.run_until_parked();
    click(cx, handle, "turn-menu-", "turn-menu-4");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), None);
    assert!(names(cx, handle, "turn-note").is_empty());
}

#[gpui_kit::test]
fn a_window_on_another_computer_has_no_picker(cx: &mut TestAppContext) {
    let scratch = Scratch::new("turn-picker-far");
    let dir = three_turns(&scratch);
    let (_guard, handle, view) = opened(cx, dir, &THREE);
    assert!(!names(cx, handle, "turn-picker").is_empty());
    view.update(cx, |ws, cx| {
        ws.machine = Some("devbox".into());
        cx.notify();
    });
    settle(cx, handle, &view, &dir.join("app"));
    assert!(names(cx, handle, "turn-picker").is_empty(), "its checkpoints are over there");
}

/// A project in which turn 1 changed `a.rs` and `c.rs` and made `x.rs` (three files, and not `b.rs`, which the working tree's list has between
/// them), and turn 2 changed `a.rs` again, so that turn 1 is an older turn with files to walk between.
fn three_files_in_an_older_turn(scratch: &Scratch) -> &Path {
    let dir = scratch.create();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(dir).status().unwrap().success());
    for file in ["a.rs", "b.rs", "c.rs"] {
        std::fs::write(dir.join(file), "one\n").unwrap();
    }
    turn(dir, |dir| {
        for file in ["a.rs", "c.rs", "x.rs"] {
            std::fs::write(dir.join(file), format!("one\nline of {file}\n")).unwrap();
        }
    });
    turn(dir, |dir| std::fs::write(dir.join("a.rs"), "one\nline of a.rs\nagain\n").unwrap());
    dir
}

/// A key pressed in the window as a person presses it, and what it started finished.
fn press_key(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, key: &str) {
    use gpui_kit::test::TestWindowExt as _;
    cx.update_window(handle, |_, window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The change that is looked at: the turn it is of (none for the working tree) and its path.
fn peeking(view: &gpui_kit::Entity<Workspace>, cx: &TestAppContext) -> Option<(Option<u32>, String)> {
    view.read_with(cx, |ws, _| ws.files.card.peek.as_ref().map(|peek| (peek.turn, peek.path.clone())))
}

/// The lines that the change that is looked at shows, as words.
fn peeked_lines(view: &gpui_kit::Entity<Workspace>, cx: &TestAppContext) -> Vec<String> {
    view.read_with(cx, |ws, _| {
        let Some(peek) = ws.files.card.peek.as_ref() else { return Vec::new() };
        let crate::workspace::peek::Looked::Shown(shown) = &peek.state else { return Vec::new() };
        shown.hunks.iter().flat_map(|hunk| hunk.lines.iter().map(|line| line.text.clone())).collect()
    })
}

#[gpui_kit::test]
fn the_arrows_and_the_keys_of_an_older_turns_diff_walk_that_turns_files_and_stop_at_its_ends(cx: &mut TestAppContext) {
    let scratch = Scratch::new("turn-picker-steps");
    let dir = three_files_in_an_older_turn(&scratch);
    let root = dir.join("app");
    let (_guard, handle, view) = opened(cx, dir, &[("a line in each", 3), ("and again", 1)]);
    // The head of a change holds the arrows to the other files from 520 points of its own width (`peek::TOOLS_FROM`), and a panel is half of the room: a window this wide has the change under the list in 632.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(1000.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle, &view, &root);
    click(cx, handle, "turn-", "turn-picker-older");
    settle(cx, handle, &view, &root);
    assert_eq!(picked(&view, cx), Some(1));
    assert_eq!(names(cx, handle, "turn-file-").len(), 3, "turn 1 changed a.rs and c.rs and made x.rs");
    click(cx, handle, "turn-", "turn-file-0");
    cx.run_until_parked();
    let head = names(cx, handle, "peek-");
    assert!(
        head.contains(&"peek-prev-file".to_string()) && head.contains(&"peek-next-file".to_string()),
        "the head of an older turn's diff has the two arrows that the working tree's diff has, by the same names: {head:?}"
    );
    assert_eq!(peeking(&view, cx), Some((Some(1), "a.rs".to_string())));

    // Nothing is before the first file of the turn.
    click(cx, handle, "peek-", "peek-prev-file");
    cx.run_until_parked();
    assert_eq!(peeking(&view, cx), Some((Some(1), "a.rs".to_string())), "Previous at the first file does nothing");
    // Next, Next: the files of the turn, in the order of its rows. b.rs is in the working tree's list between a.rs and c.rs and is not walked to.
    click(cx, handle, "peek-", "peek-next-file");
    cx.run_until_parked();
    let _ = spots(cx, handle, "peek-");
    assert_eq!(peeking(&view, cx), Some((Some(1), "c.rs".to_string())), "Next goes to the next file of THAT turn");
    assert!(peeked_lines(&view, cx).iter().any(|line| line.contains("line of c.rs")), "it is what turn 1 did to c.rs: {:?}", peeked_lines(&view, cx));
    click(cx, handle, "peek-", "peek-next-file");
    cx.run_until_parked();
    assert_eq!(peeking(&view, cx), Some((Some(1), "x.rs".to_string())));
    // Nothing is after the last.
    click(cx, handle, "peek-", "peek-next-file");
    cx.run_until_parked();
    assert_eq!(peeking(&view, cx), Some((Some(1), "x.rs".to_string())), "Next at the last file does nothing");
    // Previous.
    click(cx, handle, "peek-", "peek-prev-file");
    cx.run_until_parked();
    assert_eq!(peeking(&view, cx), Some((Some(1), "c.rs".to_string())));

    // The keys are the same two walks, and the file that they come to is still read only and still of the turn.
    press_key(cx, handle, "]");
    assert_eq!(peeking(&view, cx), Some((Some(1), "x.rs".to_string())));
    press_key(cx, handle, "]");
    assert_eq!(peeking(&view, cx), Some((Some(1), "x.rs".to_string())), "] at the last file does nothing");
    press_key(cx, handle, "[");
    press_key(cx, handle, "[");
    assert_eq!(peeking(&view, cx), Some((Some(1), "a.rs".to_string())));
    press_key(cx, handle, "[");
    assert_eq!(peeking(&view, cx), Some((Some(1), "a.rs".to_string())), "[ at the first file does nothing");
    let _ = spots(cx, handle, "peek-");
    let lines = peeked_lines(&view, cx);
    assert!(lines.iter().any(|line| line.contains("line of a.rs")) && !lines.iter().any(|line| line.contains("again")), "turn 1's lines of a.rs, not turn 2's: {lines:?}");
}
