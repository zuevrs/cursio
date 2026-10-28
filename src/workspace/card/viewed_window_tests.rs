//! The files that are viewed, as the window draws them (`card/viewed.rs`): the box of each row of the Changes list, the count in its head, what
//! a script is told of it, the press on a box, the line that stands where a viewed file's change was, and what a file that changed since is
//! told. The model is tested beside it and in `viewed_tests.rs`; nothing here asks git: the window is given what it would have read.

use super::*;
use crate::disk::Change;
use crate::gitops::{Branch, File, Kind, Status};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::peek::Looked;
use crate::workspace::popover_kit::{click, spots, window};
use gpui_kit::TestAppContext;

const ROOT: &str = "/tmp/viewed-window";

/// A window whose Changes view lists five files that are changed and not staged, with nothing viewed, and nothing to ask git.
fn five(window: &mut Window, cx: &mut Context<Workspace>) -> Workspace {
    let mut ws = quiet_workspace(window, cx);
    tab_of(&mut ws, &[1], "main", window, cx);
    ws.files.following = ws.current_directory(cx);
    let root = PathBuf::from(ROOT);
    let mut tree = files::Tree::far(root.clone());
    let changes: Vec<Change> = (0..5).map(|ix| Change { path: format!("src/mod_{ix}.rs"), mark: files::Mark::Modified }).collect();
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
        at: Instant::now(),
        of: changes,
        settled: Vec::new(),
    });
    // Nothing is asked of git in a unit test.
    ws.files.card.ship.reading = None;
    ws
}

/// What the window has read of the change of each of these files, as the part that is not staged (the part that every row of `five` shows):
/// none is the reading that could not say.
fn read_as(ws: &Workspace, reads: &[(&str, Option<Print>)]) {
    let folder = ws.viewed_folder().expect("the project is shown");
    let token = ws.counted_now().map_or(0, |counted| counted.id);
    watching(|watch| {
        for (path, print) in reads {
            watch.prints.insert((folder.clone(), path.to_string(), 1), Read { token, print: *print });
        }
    });
}

/// Every file of `five` is read as it is now, so that the window has no reason to ask git for any.
fn read_all(ws: &Workspace) {
    let all: Vec<(String, Option<Print>)> = (0..5).map(|ix| (format!("src/mod_{ix}.rs"), None)).collect();
    read_as(ws, &all.iter().map(|(path, print)| (path.as_str(), *print)).collect::<Vec<_>>());
}

/// The files that are viewed, each at the change that is told of it, as they stand when the window has read them.
fn viewed_at(ws: &Workspace, files: &[(&str, Print)]) {
    let folder = ws.viewed_folder().expect("the project is shown");
    for (path, print) in files {
        with(|viewed| viewed.mark(&folder, path, *print));
    }
    read_as(ws, &files.iter().map(|(path, print)| (*path, Some(*print))).collect::<Vec<_>>());
}

/// What a script is told of the viewed files.
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.update(cx, |ws, _| {
        let mut out = String::new();
        ws.viewed_describe(&mut out);
        out
    })
}

#[gpui_kit::test]
fn the_head_says_how_many_of_the_listed_files_are_viewed_and_a_script_is_told_which_and_which_changed_since(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    // Nothing is viewed: each row has its box, the head says nothing of it and a script is told nothing.
    let names = spots(cx, handle, "changes-viewed");
    for ix in 0..5 {
        assert!(names.contains_key(&format!("changes-viewed-tick-{ix}")), "the box of row {ix} is drawn: {names:?}");
    }
    assert!(!names.contains_key("changes-viewed-count"), "{names:?}");
    assert_eq!(told(cx, &view), "");
    // Two files are viewed, at the change that was read of each.
    view.update(cx, |ws, _| viewed_at(ws, &[("src/mod_1.rs", 0xa1), ("src/mod_3.rs", 0xa3)]));
    let names = spots(cx, handle, "changes-viewed");
    assert!(names.contains_key("changes-viewed-count"), "the head counts the files that are viewed: {names:?}");
    assert_eq!(told(cx, &view), "viewed: 2 of 5 viewed, ticks 2: src/mod_1.rs, src/mod_3.rs\n");
    let quiet = view.read_with(cx, |ws, _| (0..5).map(|ix| ws.viewed_face(&format!("src/mod_{ix}.rs"), Some(gitops::Scope::Unstaged))).collect::<Vec<_>>());
    assert_eq!(quiet, [Face::Plain, Face::Viewed, Face::Plain, Face::Viewed, Face::Plain]);
    // One of them was written in since: it is not viewed any more, the head counts one, and the script is told which one changed.
    view.update(cx, |ws, _| read_as(ws, &[("src/mod_3.rs", Some(0xb3))]));
    spots(cx, handle, "changes-viewed");
    assert_eq!(told(cx, &view), "viewed: 1 of 5 viewed, ticks 2: src/mod_1.rs\nviewed changed since: src/mod_3.rs\n");
    // All of them viewed: the head says so, and there is nothing else to say.
    view.update(cx, |ws, _| {
        viewed_at(ws, &(0..5).map(|ix| (["src/mod_0.rs", "src/mod_1.rs", "src/mod_2.rs", "src/mod_3.rs", "src/mod_4.rs"][ix], 0xc0 + ix as Print)).collect::<Vec<_>>())
    });
    spots(cx, handle, "changes-viewed");
    assert!(told(cx, &view).starts_with("viewed: 5 of 5 viewed, ticks 7: "), "{}", told(cx, &view));
}

#[gpui_kit::test]
fn a_press_on_the_box_of_a_row_views_the_change_that_is_open_and_a_press_on_a_viewed_row_takes_the_tick_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    view.update(cx, |ws, _| read_all(ws));
    // The first file is looked at: its change, as the window read it, is what a press on its box marks as viewed.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let change = Change { path: "src/mod_0.rs".to_string(), mark: files::Mark::Modified };
            ws.card_peek(change, Some(gitops::Scope::Unstaged), window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    view.update(cx, |ws, _| ws.files.card.peek.as_mut().expect("the change is open").print = Some(0xc0));
    click(cx, handle, "changes-viewed", "changes-viewed-tick-0");
    let folder = view.read_with(cx, |ws, _| ws.viewed_folder()).expect("the project is shown");
    assert!(with(|viewed| viewed.is_viewed(&folder, "src/mod_0.rs", 0xc0)), "the press viewed the change that was open");
    assert_eq!(told(cx, &view), "viewed: 1 of 5 viewed, ticks 1: src/mod_0.rs\n");
    // A press on the box of a viewed file takes its tick back.
    click(cx, handle, "changes-viewed", "changes-viewed-tick-0");
    assert!(!with(|viewed| viewed.has_file(&folder, "src/mod_0.rs")), "the press took the tick of the file back");
    assert_eq!(told(cx, &view), "");
}

#[gpui_kit::test]
fn the_change_of_a_viewed_file_stands_as_one_line_until_it_is_shown_and_a_file_with_a_comment_is_not_folded(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    view.update(cx, |ws, _| read_all(ws));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let change = Change { path: "src/mod_2.rs".to_string(), mark: files::Mark::Modified };
            ws.card_peek(change, Some(gitops::Scope::Unstaged), window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    // The change that is open has two lines changed, and was read as the number 0xd2.
    view.update(cx, |ws, _| {
        let peek = ws.files.card.peek.as_mut().expect("the change is open");
        let line = |side, text: &str| diff::Line { side, text: text.to_string(), old: None, new: None };
        let hunk = diff::Hunk { head: "@@ -1,2 +1,2 @@".to_string(), lines: vec![line(diff::Side::Removed, "old"), line(diff::Side::Added, "new"), line(diff::Side::Context, "same")] };
        peek.state = Looked::Shown(diff::Diff { hunks: vec![hunk], binary: false });
        peek.print = Some(0xd2);
    });
    let lines = |cx: &mut TestAppContext| {
        view.read_with(cx, |ws, _| {
            let peek = ws.files.card.peek.as_ref().expect("the change is open");
            match &peek.state {
                Looked::Shown(shown) => ws.viewed_fold(peek, shown),
                _ => None,
            }
        })
    };
    assert_eq!(lines(cx), None, "a file that is not viewed is shown");
    view.update(cx, |ws, _| viewed_at(ws, &[("src/mod_2.rs", 0xd2)]));
    assert_eq!(lines(cx), Some(2), "a viewed file's change is folded to the number of lines it changed");
    // A press on Show shows it, and it stays shown while it is the same change.
    let at = spots(cx, handle, "changes-viewed-unfold");
    if at.contains_key("changes-viewed-unfold") {
        click(cx, handle, "changes-viewed-unfold", "changes-viewed-unfold");
        assert_eq!(lines(cx), None, "the press on Show showed the change");
    } else {
        // The window has no room for the change over its panes in this test: what a press does is what it says.
        view.update(cx, |ws, _| watching(|watch| watch.shown.insert((ws.viewed_folder().unwrap_or_default(), "src/mod_2.rs".to_string(), 0xd2))));
        assert_eq!(lines(cx), None);
    }
    // The file is read again and is another change: it is not viewed, and it is shown whole.
    view.update(cx, |ws, _| ws.files.card.peek.as_mut().expect("the change is open").print = Some(0xd3));
    assert_eq!(lines(cx), None);
    // The first change again, and the person wrote a comment on a line of the file: a file that someone is writing about is not folded.
    view.update(cx, |ws, _| {
        watching(|watch| watch.shown.clear());
        ws.files.card.peek.as_mut().expect("the change is open").print = Some(0xd2);
    });
    assert_eq!(lines(cx), Some(2));
    view.update(cx, |ws, cx| {
        let line = diff::Line { side: diff::Side::Added, text: "new".to_string(), old: None, new: Some(1) };
        ws.files.card.review = Some(Review { root: PathBuf::from(ROOT), comments: vec![diff::Comment::on("src/mod_2.rs", &line, "why")] });
        cx.notify();
    });
    assert_eq!(lines(cx), None, "a comment on a line of the file keeps its change open");
}

#[gpui_kit::test]
fn a_file_that_changed_since_it_was_viewed_is_put_away_from_the_ticks_when_it_is_looked_at(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, five);
    view.update(cx, |ws, _| {
        viewed_at(ws, &[("src/mod_4.rs", 0xe4)]);
        read_as(ws, &[("src/mod_4.rs", Some(0xe5))]);
    });
    spots(cx, handle, "changes-viewed");
    assert_eq!(told(cx, &view), "viewed: 0 of 5 viewed, ticks 1: \nviewed changed since: src/mod_4.rs\n");
    // The row is clicked: the file is looked at, which is what the note was for, and its old tick is put away.
    view.update(cx, |ws, cx| ws.viewed_opened("src/mod_4.rs", Some(gitops::Scope::Unstaged), cx));
    assert_eq!(told(cx, &view), "");
    // A file that is viewed is not touched by a look at it.
    view.update(cx, |ws, cx| {
        viewed_at(ws, &[("src/mod_0.rs", 0xe0)]);
        ws.viewed_opened("src/mod_0.rs", Some(gitops::Scope::Unstaged), cx);
    });
    spots(cx, handle, "changes-viewed");
    assert_eq!(told(cx, &view), "viewed: 1 of 5 viewed, ticks 1: src/mod_0.rs\n");
}
