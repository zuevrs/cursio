//! More lines around a change, in a window of GPUI's test platform: a folder of the test's own with real git (so the lines are what git says),
//! the change over the panes, the row that opens twenty more lines pressed as the mouse presses it, and the keys `z` and `shift-z` pressed
//! through the window's own dispatch. What is pinned: where the rows stand, what a press opens and where, that the place in the change stays
//! as it was, that what is staged, what is not and the whole change are opened alike, in the unified view and in the split one, that a line
//! that was opened is no line of a piece and takes no comment, that a file that is too long, a new one and a binary one have no row and say
//! so, and that a file that changed between the two readings is never drawn between the pieces of the other.

use super::*;
use crate::disk::Change;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::fs;
use std::process::Command;

// ---- a folder with git ----------------------------------------------------------------------------------------------------------------

/// A folder of the test's own, taken away when the test is over.
pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Folder {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join(format!("cursio-peek-more-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs git for a test's own setup, as nobody in particular and with no hooks of whoever runs the tests.
pub(super) fn git(dir: &Path, args: &[&str]) {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
}

/// `count` lines, `line 1` and on, with those of `at` written over (`changed 50`).
fn text(count: usize, at: &[usize]) -> String {
    (1..=count).map(|number| if at.contains(&number) { format!("changed {number}\n") } else { format!("line {number}\n") }).collect()
}

/// A project with `f.txt` of `count` lines committed, then written over at `at` and not staged.
pub(super) fn project(name: &str, count: usize, at: &[usize]) -> Folder {
    let folder = Folder::new(name);
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("f.txt"), text(count, &[])).unwrap();
    git(dir, &["add", "f.txt"]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    fs::write(dir.join("f.txt"), text(count, at)).unwrap();
    folder
}

// ---- a window --------------------------------------------------------------------------------------------------------------------------

pub(super) struct Scene {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) workspace: Entity<Workspace>,
}

/// A window with one tab, the real keys bound, and the project in `folder`; `split` is the side by side view of a change.
pub(super) fn scene(cx: &mut TestAppContext, folder: &Path, split: bool) -> Scene {
    let folder = folder.to_path_buf();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.files.tree = Some(files::Tree::far(folder));
        // The panel follows the folder of the pane in front and puts its own tree in place of one that it did not make, as it does at the first frame after it opens: what the window is handed by hand stays.
        ws.files.following = ws.current_directory(cx);
        ws.config.diff_view = if split { crate::config::DiffView::Split } else { crate::config::DiffView::Unified };
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    Scene { _guard: guard, handle, workspace }
}

/// One frame of the window, a little time after the last one, and what was asked away from the window comes back.
pub(super) fn frame(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        crate::widgets::advance_clock(Duration::from_millis(300));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The change of `path` over the panes, as a click in the list of changes opens it, and frames until it is read.
pub(super) fn open(cx: &mut TestAppContext, scene: &Scene, path: &str, mark: files::Mark, scope: Option<gitops::Scope>) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.card_peek(Change { path: path.to_string(), mark, from: None }, scope, window, cx))
    })
    .expect("the window is open");
    for _ in 0..16 {
        frame(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| !matches!(peek.state, Looked::Reading))) {
            return;
        }
    }
    panic!("the change was not read");
}

/// A key as a person presses it, through the window's own dispatch, and the frames after it.
pub(super) fn press(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    cx.update_window(scene.handle, |_, window, cx| window.press(keys, cx)).expect("the window is open");
    cx.run_until_parked();
    frame(cx, scene);
    frame(cx, scene);
}

/// A click on a control of the change, and the frames after it (the file is read for the first one).
pub(super) fn press_on(cx: &mut TestAppContext, scene: &Scene, prefix: &str, name: &str) {
    click(cx, scene.handle, prefix, name);
    cx.run_until_parked();
    frame(cx, scene);
    frame(cx, scene);
}

/// A row that is pressed, or a key, without the mouse: for a row that is far down the change, where the middle of its box is not on the screen.
fn ask(cx: &mut TestAppContext, scene: &Scene, what: more::Ask) {
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.peek_more(what, cx)));
    cx.run_until_parked();
    frame(cx, scene);
    frame(cx, scene);
}

/// What the harness is told of the lines around the pieces.
fn more_of(cx: &mut TestAppContext, scene: &Scene) -> String {
    let said = cx.update(|cx| {
        let mut out = String::new();
        scene.workspace.read(cx).peek_describe(&mut out, cx);
        out
    });
    said.lines().find(|line| line.starts_with("peek more:")).unwrap_or("(nothing is said of more lines)").to_string()
}

/// The numbers of the lines that were opened and are drawn, by the names they have.
fn opened(cx: &mut TestAppContext, scene: &Scene) -> Vec<usize> {
    let mut numbers: Vec<usize> =
        drawn(cx, scene.handle, "peek-context-").iter().filter_map(|name| name.strip_prefix("peek-context-")?.parse().ok()).collect();
    numbers.sort_unstable();
    numbers
}

/// The rows that are drawn, by their numbers.
fn rows(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    drawn(cx, scene.handle, "peek-more-")
}

/// What the lines opened in each stretch say, as `number: text`, from what the window holds (the names above carry only numbers).
fn said_lines(cx: &mut TestAppContext, scene: &Scene) -> Vec<Vec<String>> {
    cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at");
        let Looked::Shown(shown) = &peek.state else { panic!("the change is not shown") };
        let plan = peek.more.plan(shown).expect("the pieces hold together");
        plan.stretches
            .iter()
            .map(|stretch| {
                stretch.top.iter().chain(&stretch.bottom).map(|line| format!("{}: {}", line.new.unwrap_or(0), line.text)).collect()
            })
            .collect()
    })
}

/// How far the list of the review is scrolled, as the offset of a scroll is: nothing at the top, and less than nothing once it went down.
pub(super) fn offset_of(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    cx.update(|cx| scene.workspace.read(cx).files.card.pile.as_ref().map_or(0.0, |pile| f32::from(pile.list.scroll_px_offset_for_scrollbar().y)))
}

/// How far the list of the review can be scrolled at most.
pub(super) fn most_of(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    cx.update(|cx| scene.workspace.read(cx).files.card.pile.as_ref().map_or(0.0, |pile| f32::from(pile.list.max_offset_for_scrollbar().y)))
}

/// The list is brought to an offset (less than nothing for a place down in it), as a drag of its scrollbar does, and a frame is drawn from there.
pub(super) fn scroll_to(cx: &mut TestAppContext, scene: &Scene, offset: f32) {
    cx.update(|cx| {
        let pile = scene.workspace.read(cx).files.card.pile.as_ref().expect("a review is open");
        pile.list.set_offset_from_scrollbar(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(offset)));
    });
    frame(cx, scene);
}

/// What the list shows to the eye: the top of what is under the head that stays at the top of it, in the window, and how tall that is.
pub(super) fn view_of(cx: &mut TestAppContext, scene: &Scene) -> (f32, f32) {
    cx.update(|cx| {
        let workspace = scene.workspace.read(cx);
        let pile = workspace.files.card.pile.as_ref().expect("a review is open");
        let head = f32::from(crate::scale::px(Workspace::card_head_height(&pile.entries[pile.at])));
        let bounds = pile.list.viewport_bounds();
        (f32::from(bounds.top()) + head, f32::from(bounds.size.height) - head)
    })
}

/// Where the block `ix` of the change that is read begins in the window now (the blocks are the pieces one for one and a last one after them).
pub(super) fn block_top(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> f32 {
    cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at");
        let tops = peek.draw.tops.borrow();
        *tops.get(ix).filter(|top| !top.is_nan()).expect("the block is drawn")
    })
}

/// The offset of the list that puts the block `ix` of the change that is read at the top of what is seen, under its head: what a hop to it leaves.
pub(super) fn offset_for(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> f32 {
    let (under, _) = view_of(cx, scene);
    offset_of(cx, scene) + (under - block_top(cx, scene, ix))
}

fn both(first: std::ops::RangeInclusive<usize>, second: std::ops::RangeInclusive<usize>) -> Vec<usize> {
    first.chain(second).collect()
}

// ---- the rows and what a press opens ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_row_stands_before_between_and_after_the_pieces_and_a_press_opens_twenty_lines_there(cx: &mut TestAppContext) {
    let project = project("rows", 200, &[50, 150]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1", "peek-more-2"], "over the first piece, between, and under the last");
    // Until the file is read nobody knows how long the last stretch is, so it offers twenty and no `all`.
    assert_eq!(drawn(cx, scene.handle, "peek-all-"), ["peek-all-0", "peek-all-1"]);
    assert_eq!(
        more_of(cx, &scene),
        "peek more: file not read, 0 opened [0: 0+0, row of 46] [1: 0+0, row of 93] [2: 0+0, row of unknown length]"
    );
    assert!(opened(cx, &scene).is_empty());
    // A press on the row between the pieces: the file is read, and ten lines come from each piece.
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert_eq!(
        more_of(cx, &scene),
        "peek more: file 200 lines, 20 opened [0: 0+0, row of 46] [1: 10+10, row of 73] [2: 0+0, row of 47]"
    );
    assert_eq!(opened(cx, &scene), both(54..=63, 137..=146), "the ten under the first piece and the ten over the second");
    assert_eq!(drawn(cx, scene.handle, "peek-all-"), ["peek-all-0", "peek-all-1", "peek-all-2"], "the file is known now");
    // The rows stand where lines are still hidden: between the two there are still 73.
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1", "peek-more-2"]);
    // The first row of a file opens upwards from the piece, and the last one downwards from it.
    press_on(cx, &scene, "peek-more-", "peek-more-0");
    // The last row is further down than the window shows by now, where the middle of its box is not on the screen: it is pressed without the mouse.
    ask(cx, &scene, more::Ask::Step(2));
    assert_eq!(opened(cx, &scene), [27..=46, 54..=63, 137..=146, 154..=173].into_iter().flatten().collect::<Vec<_>>());
    // The lines are the lines of the file, with their own words.
    let said = said_lines(cx, &scene);
    assert_eq!(said[0].first().map(String::as_str), Some("27: line 27"));
    assert_eq!(said[1].last().map(String::as_str), Some("146: line 146"));
    assert_eq!(said[2].last().map(String::as_str), Some("173: line 173"));
}

#[gpui_kit::test]
fn the_link_opens_the_whole_stretch_where_it_is_two_hundred_lines_or_fewer_and_the_row_goes(cx: &mut TestAppContext) {
    let project = project("all", 200, &[50, 150]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    // MENDED to the new fact: after the first press the row stands further down than the part of the change that is drawn, where the middle of its box is not on the screen, so the second press is
    // asked as the link asks it, without the mouse (as the last row is in the test of the rows).
    ask(cx, &scene, more::Ask::Step(1));
    assert_eq!(opened(cx, &scene), both(54..=73, 127..=146));
    // 53 are left: the link says so, and opens them all. In the panel the link is further down the change than the part that is drawn shows, where the middle of its box is not on the screen and
    // a press would land on what is there: it is asked as the link asks it, without the mouse (as the last row is in the test of the rows).
    ask(cx, &scene, more::Ask::All(1));
    assert_eq!(more_of(cx, &scene), "peek more: file 200 lines, 93 opened [0: 0+0, row of 46] [1: 73+20, no row] [2: 0+0, row of 47]");
    assert_eq!(opened(cx, &scene), (54..=146).collect::<Vec<_>>(), "the stretch is whole, one line after the other");
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-2"], "a stretch that is all open has no row");
}

#[gpui_kit::test]
fn a_stretch_of_more_than_two_hundred_lines_offers_twenty_and_not_all_of_it(cx: &mut TestAppContext) {
    let project = project("long_stretch", 1000, &[100, 900]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1", "peek-more-2"]);
    // The first stretch is 96 lines and the second is 793: only the first has the link.
    assert_eq!(drawn(cx, scene.handle, "peek-all-"), ["peek-all-0"]);
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert_eq!(drawn(cx, scene.handle, "peek-all-"), ["peek-all-0", "peek-all-2"], "97 of the last are hidden: it has the link");
    assert_eq!(opened(cx, &scene), both(104..=113, 887..=896));
}

#[gpui_kit::test]
fn z_opens_twenty_lines_around_the_piece_that_is_read_and_shift_z_opens_every_stretch(cx: &mut TestAppContext) {
    let project = project("keys", 400, &[50, 150, 250, 350]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    // The first piece is at the top of what is seen: twenty over it and twenty under it.
    press(cx, &scene, "z");
    assert_eq!(opened(cx, &scene), both(27..=46, 54..=73));
    assert_eq!(
        more_of(cx, &scene),
        "peek more: file 400 lines, 40 opened [0: 0+20, row of 26] [1: 20+0, row of 73] [2: 0+0, row of 93] [3: 0+0, row of 93] [4: 0+0, row of 47]"
    );
    // The piece that is read is the one whose block is at the top of what is seen. The stretch before the third piece is opened by three presses
    // of its row, which makes the block long enough to be scrolled to, and then the third piece is brought to the top.
    for _ in 0..3 {
        ask(cx, &scene, more::Ask::Step(2));
    }
    let third = offset_for(cx, &scene, 2);
    scroll_to(cx, &scene, third);
    press(cx, &scene, "z");
    // Twenty more over the third piece (from the stretch before it) and twenty more under it (from the one after it); the first is as it was.
    assert_eq!(
        more_of(cx, &scene),
        "peek more: file 400 lines, 140 opened [0: 0+20, row of 26] [1: 20+0, row of 73] [2: 30+50, row of 13] [3: 20+0, row of 73] [4: 0+0, row of 47]"
    );
    assert_eq!(opened(cx, &scene), [27..=46, 54..=73, 154..=183, 197..=246, 254..=273].into_iter().flatten().collect::<Vec<_>>());
    // Every stretch whole, in one press.
    press(cx, &scene, "shift-z");
    assert_eq!(
        more_of(cx, &scene),
        "peek more: file 400 lines, 372 opened [0: 0+46, no row] [1: 93+0, no row] [2: 43+50, no row] [3: 93+0, no row] [4: 47+0, no row]"
    );
    assert!(rows(cx, &scene).is_empty(), "nothing is hidden any more");
}

#[gpui_kit::test]
fn the_palette_lists_show_more_lines_where_a_change_has_lines_to_show_and_does_what_z_does(cx: &mut TestAppContext) {
    use crate::palette::{Choice, Command as Word};
    let project = project("palette", 400, &[50, 150, 250, 350]);
    let scene = scene(cx, project.path(), false);
    let listed = |cx: &mut TestAppContext| {
        cx.update(|cx| scene.workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Word::ShowMoreLines)))
    };
    assert_eq!(Word::ShowMoreLines.title(), "Show more lines");
    assert!(!listed(cx), "no change is open, so there is nothing to show more of");
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert!(listed(cx), "a change with stretches that are not shown has the line");
    // The line does what the key does: twenty lines on each side of the first piece, which is the one that is read. The palette that ran it
    // has gone away and given the keyboard to the pane, and the change has it back, so that the next `z` is not typed into the shell.
    let kept = cx
        .update_window(scene.handle, |_, window, cx| {
            scene.workspace.update(cx, |ws, cx| {
                ws.focus_current(window, cx);
                let taken = !ws.peek_focus.is_focused(window);
                ws.run_command(Word::ShowMoreLines, window, cx);
                (taken, ws.peek_focus.is_focused(window))
            })
        })
        .expect("the window is open");
    assert_eq!(kept, (true, true), "the keyboard was the pane's, and the change has it after the line is run");
    cx.run_until_parked();
    frame(cx, &scene);
    frame(cx, &scene);
    assert_eq!(opened(cx, &scene), both(27..=46, 54..=73));
    // Once every stretch is whole there is nothing more to show, and the palette does not offer it.
    press(cx, &scene, "shift-z");
    assert!(rows(cx, &scene).is_empty());
    assert!(!listed(cx), "every stretch is shown");
    // A new file is all put in, so it has no stretch to open.
    fs::write(project.path().join("new.txt"), text(30, &[])).unwrap();
    open(cx, &scene, "new.txt", files::Mark::Untracked, None);
    assert!(!listed(cx), "a file that is all put in has nothing hidden");
}

#[gpui_kit::test]
fn at_most_six_hundred_lines_are_opened_and_the_change_says_so(cx: &mut TestAppContext) {
    let project = project("cap", 3000, &[1000, 2000]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(rows(cx, &scene).len(), 3);
    // Every stretch whole is 2,000 lines and more: the room is 600 and it is given from the top of the file down.
    press(cx, &scene, "shift-z");
    let said = more_of(cx, &scene);
    assert_eq!(
        said,
        "peek more: file 3000 lines, 600 opened [0: 0+600, no row] [1: 0+0, no row] [2: 0+0, no row], says \"That is as many lines as are opened around a change (600).\""
    );
    assert_eq!(opened(cx, &scene), (397..=996).collect::<Vec<_>>());
    assert!(rows(cx, &scene).is_empty(), "a row that gives nothing is not drawn");
    // The keys give nothing more, and the change is still there.
    press(cx, &scene, "z");
    assert_eq!(more_of(cx, &scene), said);
}

#[gpui_kit::test]
fn opening_lines_leaves_the_place_in_the_change_and_the_pieces_where_they_were(cx: &mut TestAppContext) {
    let project = project("place", 400, &[50, 150, 250, 350]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    for _ in 0..3 {
        ask(cx, &scene, more::Ask::Step(1));
    }
    // Scrolled down by 300 points: lines are opened over what is seen and under it, and the place is the offset of the scroll, which nothing
    // here sets.
    scroll_to(cx, &scene, -300.0);
    let before = offset_of(cx, &scene);
    assert_eq!(before, -300.0);
    ask(cx, &scene, more::Ask::Step(0));
    ask(cx, &scene, more::Ask::Step(4));
    assert_eq!(offset_of(cx, &scene), before, "the place is the same");
    // The pieces are the same pieces: their heads are not touched, and what is done to a piece is done to the one it was.
    let heads = cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().unwrap();
        let Looked::Shown(shown) = &peek.state else { panic!("the change is not shown") };
        shown.hunks.iter().map(|hunk| hunk.head.split(" @@").next().unwrap_or_default().to_string()).collect::<Vec<_>>()
    });
    assert_eq!(heads, ["@@ -47,7 +47,7", "@@ -147,7 +147,7", "@@ -247,7 +247,7", "@@ -347,7 +347,7"]);
    let third = cx.update(|cx| scene.workspace.read(cx).files.card.peek_hunk(2));
    assert_eq!(third.map(|(path, head, scope)| (path, head.starts_with("@@ -247,7 +247,7 @@"), scope)), Some(("f.txt".to_string(), true, Some(gitops::Scope::Unstaged))));
}

#[gpui_kit::test]
fn a_row_that_is_seen_is_pressed_by_the_mouse_and_what_is_over_it_does_not_move(cx: &mut TestAppContext) {
    let project = project("mouse", 200, &[50, 150]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    let first = offset_of(cx, &scene);
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    press_on(cx, &scene, "peek-more-", "peek-more-0");
    assert_eq!(more_of(cx, &scene), "peek more: file 200 lines, 40 opened [0: 0+20, row of 26] [1: 10+10, row of 73] [2: 0+0, row of 47]");
    assert_eq!(offset_of(cx, &scene), first, "nothing scrolled");
}

// ---- what is read, and of what ----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn what_is_staged_what_is_not_and_the_whole_change_are_opened_alike(cx: &mut TestAppContext) {
    let project = project("scopes", 200, &[]);
    let dir = project.path();
    // Line 50 is staged, line 150 is not: three ways to look at the one file.
    fs::write(dir.join("f.txt"), text(200, &[50])).unwrap();
    git(dir, &["add", "f.txt"]);
    fs::write(dir.join("f.txt"), text(200, &[50, 150])).unwrap();
    let scene = scene(cx, dir, false);
    // What is staged: one piece, and a row under it.
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Staged));
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1"]);
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert_eq!(opened(cx, &scene), (54..=73).collect::<Vec<_>>());
    assert_eq!(said_lines(cx, &scene)[1].first().map(String::as_str), Some("54: line 54"));
    // What is not staged: one piece, and the lines over it.
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert!(opened(cx, &scene).is_empty(), "a change that is looked at again begins as it was");
    press_on(cx, &scene, "peek-more-", "peek-more-0");
    assert_eq!(opened(cx, &scene), (127..=146).collect::<Vec<_>>());
    // Line 50 is changed in the index and in the file alike, so it is no change of this part and is shown as it is: a line of the file.
    assert_eq!(said_lines(cx, &scene)[0].first().map(String::as_str), Some("127: line 127"));
    // The whole change since the last commit: both pieces, and the stretch between them is read from the one wide diff.
    open(cx, &scene, "f.txt", files::Mark::Modified, None);
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1", "peek-more-2"]);
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert_eq!(opened(cx, &scene), both(54..=63, 137..=146));
}

#[gpui_kit::test]
fn the_split_view_has_the_same_rows_and_the_same_lines(cx: &mut TestAppContext) {
    let project = project("split", 200, &[50, 150]);
    let scene = scene(cx, project.path(), true);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1", "peek-more-2"]);
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert_eq!(opened(cx, &scene), both(54..=63, 137..=146));
    press(cx, &scene, "shift-z");
    assert_eq!(opened(cx, &scene), [1..=46, 54..=146, 154..=200].into_iter().flatten().collect::<Vec<_>>());
    assert!(rows(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn a_line_that_was_opened_is_no_line_of_a_piece_and_takes_no_comment(cx: &mut TestAppContext) {
    let project = project("comments", 200, &[50, 150]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    let writing = |cx: &mut TestAppContext| cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some()));
    // A click on a line that was opened writes nothing.
    press_on(cx, &scene, "peek-context-", "peek-context-54");
    assert!(!writing(cx), "a comment cannot be about a line that is in no piece");
    // A click on a line of a piece does: the same click, on the line next to it.
    press_on(cx, &scene, "peek-line-", "peek-line-0-0");
    assert!(writing(cx), "a line of a piece takes a comment as it did");
}

// ---- what is refused ---------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_file_of_more_than_five_thousand_lines_has_no_row_when_its_last_piece_shows_it_and_says_why(cx: &mut TestAppContext) {
    let project = project("long_known", 6000, &[5500]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert!(rows(cx, &scene).is_empty(), "no row is drawn for a file that cannot be opened up");
    let said = more_of(cx, &scene);
    assert!(said.contains("says \"More lines are not shown around the change of a file of more than 5,000 lines.\""), "{said}");
    // The key reads nothing for it.
    press(cx, &scene, "z");
    press(cx, &scene, "shift-z");
    assert_eq!(more_of(cx, &scene), said, "nothing was asked and nothing came");
    assert!(opened(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn a_file_of_more_than_five_thousand_lines_is_found_so_when_it_is_read_and_the_rows_go(cx: &mut TestAppContext) {
    // The change is near the top, so what the piece shows does not say how long the file is.
    let project = project("long_read", 6000, &[10]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(rows(cx, &scene), ["peek-more-0", "peek-more-1"]);
    press_on(cx, &scene, "peek-more-", "peek-more-0");
    assert!(rows(cx, &scene).is_empty());
    let said = more_of(cx, &scene);
    assert!(said.contains("file refused: More lines are not shown around the change of a file of more than 5,000 lines."), "{said}");
    assert!(opened(cx, &scene).is_empty());
}

#[gpui_kit::test]
fn a_new_file_and_a_file_with_nothing_hidden_have_no_row_and_a_key_reads_nothing_for_them(cx: &mut TestAppContext) {
    let project = project("nothing", 4, &[2]);
    let dir = project.path();
    // A file git does not know yet: it is all put in.
    fs::write(dir.join("new.txt"), text(30, &[])).unwrap();
    let scene = scene(cx, dir, false);
    open(cx, &scene, "new.txt", files::Mark::Untracked, None);
    assert!(rows(cx, &scene).is_empty());
    press(cx, &scene, "z");
    assert_eq!(more_of(cx, &scene), "peek more: file not read, 0 opened [0: 0+0, no row] [1: 0+0, no row]");
    // A file of four lines with the change at the second: all of it is in the piece, and the file is known to end there.
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert!(rows(cx, &scene).is_empty(), "nothing is hidden");
    press(cx, &scene, "shift-z");
    assert_eq!(more_of(cx, &scene), "peek more: file not read, 0 opened [0: 0+0, no row] [1: 0+0, no row]");
    // A file of six lines with the change in the middle: the three lines under it may be the end of the file, and they may not. MENDED to the new fact: a change that is looked at in a scope is a list of
    // the cards of every file that is changed there, so this file is changed only now, or its row would stand in the list of the file above.
    fs::write(dir.join("g.txt"), text(6, &[])).unwrap();
    git(dir, &["add", "g.txt"]);
    git(dir, &["commit", "-q", "-m", "Six lines"]);
    fs::write(dir.join("g.txt"), text(6, &[3])).unwrap();
    // Three lines under the last piece may be all that is left, and nobody knows until the file is read: there is a row, and it goes when
    // the file is read and there is nothing more in it.
    open(cx, &scene, "g.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(rows(cx, &scene), ["peek-more-1"]);
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert!(rows(cx, &scene).is_empty());
    assert_eq!(more_of(cx, &scene), "peek more: file 6 lines, 0 opened [0: 0+0, no row] [1: 0+0, no row]");
}

// ---- a file that changes ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_file_that_changed_between_the_two_readings_is_read_again_and_no_line_of_the_old_one_is_drawn(cx: &mut TestAppContext) {
    let project = project("moved", 200, &[50, 150]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    // The file is written over after the pieces were read and before the wide reading: line 100 is a change too.
    fs::write(project.path().join("f.txt"), text(200, &[50, 100, 150])).unwrap();
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    for _ in 0..16 {
        frame(cx, &scene);
    }
    let said = more_of(cx, &scene);
    // The change was read again, and it has three pieces now: what was asked of the stretch that is no more is not done for another.
    assert!(said.contains("[3: "), "{said}");
    let numbers = opened(cx, &scene);
    assert!(!numbers.contains(&100), "line 100 was written over, and is a line of a piece now: {numbers:?}");
    assert!(numbers.iter().all(|number| ![50, 100, 150].contains(number)), "{numbers:?}");
    // Press again: the rows are of the three pieces, and what comes is the lines of the file as it is.
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    let numbers = opened(cx, &scene);
    assert!(!numbers.is_empty());
    assert!(numbers.iter().all(|number| ![50, 100, 150].contains(number)), "{numbers:?}");
    for lines in said_lines(cx, &scene) {
        assert!(lines.iter().all(|line| line.split_once(": ").is_some_and(|(_, words)| words.starts_with("line "))), "{lines:?}");
    }
}

#[gpui_kit::test]
fn what_was_opened_stays_when_the_change_is_read_again_with_the_same_pieces_and_goes_when_they_are_not_the_same(cx: &mut TestAppContext) {
    let project = project("follow", 200, &[50, 150]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    press_on(cx, &scene, "peek-more-", "peek-more-1");
    assert_eq!(opened(cx, &scene), both(54..=63, 137..=146));
    // The first change moves two lines down: the same two pieces, and what was opened is where the stretch now is.
    fs::write(project.path().join("f.txt"), text(200, &[52, 150])).unwrap();
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.card_refresh_peek(true, cx)));
    for _ in 0..16 {
        frame(cx, &scene);
    }
    assert_eq!(opened(cx, &scene), both(56..=65, 137..=146), "twenty lines are open between the two pieces still, from the new end of the first");
    // A third change makes three pieces: what was opened was of another change, and is not drawn.
    fs::write(project.path().join("f.txt"), text(200, &[52, 100, 150])).unwrap();
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.card_refresh_peek(true, cx)));
    for _ in 0..16 {
        frame(cx, &scene);
    }
    assert!(opened(cx, &scene).is_empty());
    assert_eq!(rows(cx, &scene).len(), 4, "a row for each of the four stretches");
}

// ---- the words that go to the other computer ------------------------------------------------------------------------------------------------

#[test]
fn the_wide_reading_is_asked_as_the_other_readings_are_with_the_context_it_needs() {
    let words = |path: &str, scope: gitops::Scope| ship::Do::DiffWide { path: path.to_string(), scope, against: None }.words();
    assert_eq!(words("a.rs", gitops::Scope::Unstaged), ["diff", "--context", "5001", "--", "a.rs"]);
    assert_eq!(words("a.rs", gitops::Scope::Staged), ["diff", "--staged", "--context", "5001", "--", "a.rs"]);
    assert_eq!(words("a.rs", gitops::Scope::BranchBase), ["diff", "--base", "--context", "5001", "--", "a.rs"]);
    assert_eq!(words("a.rs", gitops::Scope::Head), ["diff", "--head", "--context", "5001", "--", "a.rs"]);
    // The base that a person picked is named for the part that differs from the base, and for no other part.
    let against = |scope: gitops::Scope| ship::Do::DiffWide { path: "a.rs".to_string(), scope, against: Some("develop".to_string()) }.words();
    assert_eq!(against(gitops::Scope::BranchBase), ["diff", "--against", "develop", "--context", "5001", "--", "a.rs"]);
    assert_eq!(against(gitops::Scope::Staged), ["diff", "--staged", "--context", "5001", "--", "a.rs"]);
    // A name that begins with a dash is a name, as in the other readings.
    assert_eq!(words("-diff.rs", gitops::Scope::Head), ["diff", "--head", "--context", "5001", "--", "./-diff.rs"]);
}

// ---- the marks along the edge -----------------------------------------------------------------------------------------------------------

#[test]
fn rows_drawn_around_the_pieces_stand_in_the_track_of_marks_and_hold_no_change() {
    let piece = |signs: &str| diff::Hunk {
        head: "@@ -1 +1 @@".to_string(),
        lines: signs
            .chars()
            .map(|sign| diff::Line {
                side: match sign {
                    '+' => diff::Side::Added,
                    '-' => diff::Side::Removed,
                    _ => diff::Side::Context,
                },
                text: String::new(),
                old: None,
                new: None,
            })
            .collect(),
    };
    let hunks = [piece(" +- "), piece("+")];
    let plain = row_marks(&hunks, false, MOST_DRAWN);
    assert_eq!(plain.len(), 2 + 4 + 1);
    // No rows around the pieces is the track as it was.
    assert_eq!(row_marks_around(&hunks, false, MOST_DRAWN, &[]), plain);
    assert_eq!(row_marks_around(&hunks, false, MOST_DRAWN, &[0, 0, 0]), plain);
    // Two rows over the first piece, one between and three under the last: they are rows of the track that mark nothing.
    let around = row_marks_around(&hunks, false, MOST_DRAWN, &[2, 1, 3]);
    assert_eq!(around.len(), plain.len() + 6);
    assert!(around[..2].iter().all(|row| *row == RowMark::default()));
    assert_eq!(around[2..7], plain[..5], "the first piece is as it was, after the two rows");
    assert_eq!(around[7], RowMark::default());
    assert_eq!(around[8..10], plain[5..], "the second piece is as it was, after the one");
    assert!(around[10..].iter().all(|row| *row == RowMark::default()));
    // Where the drawing stops, nothing is drawn around the pieces that are left out. Mended to the new fact (b5170): the one row after the lines that are drawn is the row that says how
    // many are left and holds the button that draws them, and it is there where the cut is inside a piece as well as where it is between two.
    let cut = row_marks_around(&hunks, false, 2, &[5, 5, 5]);
    assert_eq!(cut.len(), 5 + 1 + 2 + 1, "the rows over the first piece, its head and two lines, and the row that says how many lines are left out");
}
