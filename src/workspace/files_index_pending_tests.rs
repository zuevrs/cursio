//! The files of a project that have not all been read, in the Files panel's search and in the one search: `early.rs` is known (the tree has read the folder) and `sub/later.rs` is still on its way.
//! What each place says of a word that nothing known goes with is that the rest is being read; a read that did not come back with a list is told as that, with why and `Try again`, and is not a
//! project with no file; a list that comes is looked through again without a key; and what is asked of one project never lands in another. Every read of the files is the test's own
//! (`files_read::scripted`): it waits until the test says what it came to, so the order is the test's. The words are the window's own (`tr!`), so nothing here pins a word or a look.

use super::files_read::{RETRY_AFTER, scripted};
use super::list_letters_tests::{press, stand};
use super::*;
use crate::testkit::steps::wait;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, size};
use std::time::Duration;

/// A window on one project, with every read of the files held by the test.
struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    dir: PathBuf,
    reads: scripted::Reads,
}

/// What the project holds: the names at its top, and the names in its folder `sub`.
fn files_of(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// The whole of the project of `scene`: what a read that comes brings.
fn whole() -> Vec<String> {
    files_of(&["early.rs", "sub/later.rs"])
}

/// A window on a project that holds `top` at its top and `below` in `sub`; with `panel` the Files panel is open (and follows the project), without it only the one search can ask for the files.
fn scene_with(cx: &mut TestAppContext, tag: &str, top: &[&str], below: &[&str], panel: bool) -> Scene {
    let reads = scripted::reads();
    let (guard, handle, view, dir) = stand(cx, tag, top, false);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    for name in below {
        std::fs::write(dir.join("sub").join(name), "text\n").unwrap();
    }
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            ws.tabs[0].kept_with = Some(dir.clone());
            if !panel {
                ws.files.tree = None;
            }
        })
    });
    if panel {
        press(cx, handle, "cmd-alt-f");
    }
    Scene { _guard: guard, handle, view, dir, reads }
}

/// The project with `early.rs` at its top and `sub/later.rs` under it.
fn scene(cx: &mut TestAppContext, tag: &str) -> Scene {
    scene_with(cx, tag, &["early.rs"], &["later.rs"], true)
}

/// Text typed as a person types it into the field that has the keyboard.
fn type_text(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.input(text, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
}

/// `words` typed in the search of the Files panel in place of what was there (the key selects it all).
fn search_files(cx: &mut TestAppContext, scene: &Scene, words: &str) {
    press(cx, scene.handle, "cmd-shift-b");
    type_text(cx, scene.handle, words);
}

/// What the Files panel found for what is typed, by path.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    view.read_with(cx, |ws, _| {
        let index = ws.files.index.as_ref();
        ws.files.found.iter().filter_map(|at| index.and_then(|index| index.files.get(*at)).cloned()).collect()
    })
}

/// The one search opened with `query` typed in it.
fn open_search(cx: &mut TestAppContext, scene: &Scene, query: &str) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.open_one(query, window, cx))).expect("the window is open");
    cx.executor().run_until_parked();
}

/// What the one search lists and says now.
struct Said {
    rows: usize,
    /// The sentence and the line under it, for the list that has no rows.
    nothing: String,
    hint: Option<String>,
    /// All of what the search tells of itself (`Palette::describe`).
    told: String,
}

impl Said {
    /// The row that the keys are on, as the search tells it.
    fn chosen(&self) -> Option<&str> {
        self.told.lines().find_map(|line| line.strip_prefix("  > "))
    }
}

fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Said {
    cx.update(|cx| {
        let palette = view.read(cx).palette.clone().expect("the one search is open");
        let palette = palette.read(cx);
        let told = palette.describe(cx);
        let first = told.lines().next().unwrap_or_default();
        let rows = first.rsplit(", ").next().and_then(|tail| tail.split(' ').next()).and_then(|count| count.parse().ok()).unwrap_or_else(|| panic!("the first line of {told:?} ends with a count of rows"));
        let (nothing, hint) = palette.said_when_empty(cx);
        Said { rows, nothing, hint, told }
    })
}

/// The window's own words for the four things that a list of files can be, so that no word is pinned: which one is said is what is asked.
fn reading() -> String {
    tr!("Reading the files of this project\u{2026}").to_string()
}
fn failed() -> String {
    tr!("The files did not load").to_string()
}
fn no_files() -> String {
    tr!("No files in this project").to_string()
}
fn no_match() -> String {
    tr!("Nothing matches").to_string()
}

/// The read that is asked for was asked for, and the window has heard what it came to.
fn answer(cx: &mut TestAppContext, scene: &Scene, nth: usize, answer: Result<Vec<String>, String>) -> bool {
    let heard = scene.reads.answer(nth, answer);
    cx.executor().run_until_parked();
    heard
}

#[gpui_kit::test]
fn the_panel_that_knows_early_and_waits_for_later_says_that_it_reads_and_lists_early_when_it_is_typed(cx: &mut TestAppContext) {
    let scene = scene(cx, "panel-pending");
    search_files(cx, &scene, "later");
    assert_eq!(scene.reads.asked(), 1, "the files of the project were asked for once");
    assert_eq!(scene.reads.root_of(0), scene.dir, "and for the project that the panel follows");
    assert!(listed(cx, &scene.view).is_empty(), "nothing that is known goes with the word");
    assert!(!drawn(cx, scene.handle, "state-files-reading").is_empty(), "the panel says that the files are read");
    assert!(drawn(cx, scene.handle, "state-files-nomatch").is_empty(), "and not that no file matches");
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty(), "and not that they did not load");
    // What is known and goes with the words is listed, and picked, while the rest is on its way.
    search_files(cx, &scene, "early");
    assert_eq!(listed(cx, &scene.view), ["early.rs"]);
    assert!(!drawn(cx, scene.handle, "files-found-").is_empty(), "the file is a row of the list");
    assert_eq!(scene.reads.asked(), 1, "a second word is looked for in what is known, and asks for nothing");
    // The list comes: the word that nothing known went with is found in it, and the panel no longer reads.
    assert!(answer(cx, &scene, 0, Ok(whole())));
    search_files(cx, &scene, "later");
    assert_eq!(listed(cx, &scene.view), ["sub/later.rs"]);
    assert!(drawn(cx, scene.handle, "state-files-reading").is_empty());
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn a_word_that_no_known_file_goes_with_is_told_as_reading_in_the_one_search_in_every_narrowing(cx: &mut TestAppContext) {
    let scene = scene(cx, "search-pending");
    // The panel has `early.rs` among what it knows and its read of the rest is out: the one search borrows that list.
    search_files(cx, &scene, "later");
    for query in ["/later", "later.rs"] {
        open_search(cx, &scene, query);
        let said = said(cx, &scene.view);
        assert_eq!(said.rows, 0, "{query}: no known file goes with it: {}", said.told);
        assert_eq!(said.nothing, reading(), "{query}: the files that are not read yet may have it: {}", said.told);
        assert_ne!(said.nothing, no_match(), "{query}: it is not that nothing matches");
        press(cx, scene.handle, "escape");
    }
    assert_eq!(scene.reads.asked(), 1, "the one search borrowed the panel's list and began no read of its own");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn a_known_file_that_goes_with_the_word_stays_listed_and_chosen_while_the_rest_is_read_and_when_it_comes(cx: &mut TestAppContext) {
    let scene = scene_with(cx, "search-partial-match", &["early.rs", "early_two.rs"], &["early_three.rs", "later.rs"], true);
    search_files(cx, &scene, "early");
    open_search(cx, &scene, "/early");
    let before = said(cx, &scene.view);
    assert_eq!(before.rows, 2, "both known files that go with the word are listed: {}", before.told);
    // The keys are moved off the best match by hand, and what they are on is what they stay on when the whole list is looked through again.
    press(cx, scene.handle, "down");
    let moved = said(cx, &scene.view);
    let chosen = moved.chosen().expect("a row is chosen").to_string();
    assert_ne!(Some(chosen.as_str()), before.chosen(), "the keys moved");
    let all = files_of(&["early.rs", "early_two.rs", "sub/early_three.rs", "sub/later.rs"]);
    assert!(answer(cx, &scene, 0, Ok(all)));
    let after = said(cx, &scene.view);
    assert_eq!(after.rows, 3, "the file that the read brought is listed with the two that were known: {}", after.told);
    assert_eq!(after.chosen(), Some(chosen.as_str()), "the keys are where they were put: {}", after.told);
    assert!(after.told.contains("query \"/early\""), "and what was typed is still typed: {}", after.told);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn the_list_that_comes_is_looked_through_again_in_the_panel_and_in_the_one_search_with_no_key(cx: &mut TestAppContext) {
    let scene = scene(cx, "list-comes");
    search_files(cx, &scene, "later");
    open_search(cx, &scene, "/later");
    assert_eq!(said(cx, &scene.view).rows, 0);
    assert!(answer(cx, &scene, 0, Ok(whole())));
    let now = said(cx, &scene.view);
    assert_eq!(now.rows, 1, "the one search that is open lists the file that the read brought: {}", now.told);
    assert_eq!(listed(cx, &scene.view), ["sub/later.rs"], "and so does the panel");
    assert_eq!(scene.reads.asked(), 1, "the project was read once for the two places");
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn a_computer_that_does_not_answer_is_a_failure_in_the_panel_and_not_a_list_with_no_match_in_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "panel-failed");
    search_files(cx, &scene, "later");
    assert!(answer(cx, &scene, 0, Err("no route to the computer".to_string())));
    assert!(drawn(cx, scene.handle, "state-files-index-failed").iter().any(|name| name == "state-files-index-failed"), "the panel says that the files did not load");
    assert!(drawn(cx, scene.handle, "state-files-nomatch").is_empty(), "and not that no file matches");
    assert!(drawn(cx, scene.handle, "state-files-reading").is_empty(), "and not that it still reads");
    scene.view.read_with(cx, |ws, _| {
        let index = ws.files.index.as_ref().expect("what the tree has read is still what is known");
        assert!(index.partial && !index.files.is_empty(), "the failure was not put in the place of a list: a complete list with nothing in it is what a project with no file is");
        assert!(ws.files.index_failed.as_ref().is_some_and(|failed| failed.why.contains("no route")));
    });
    // What was known stays found: a word that goes with a known file is listed all the same.
    search_files(cx, &scene, "early");
    assert_eq!(listed(cx, &scene.view), ["early.rs"]);
    // Nothing is asked again at every key.
    search_files(cx, &scene, "laterx");
    assert_eq!(scene.reads.asked(), 1, "a read that has just failed is not asked again for the next word");
    // `Try again` forgets the failure and reads once more: the panel reads, and the list that comes is a list.
    search_files(cx, &scene, "later");
    click(cx, scene.handle, "files-index-failed-try-again", "files-index-failed-try-again");
    cx.executor().run_until_parked();
    assert_eq!(scene.reads.asked(), 2);
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty(), "no failure is told while the files are read again");
    assert!(!drawn(cx, scene.handle, "state-files-reading").is_empty());
    assert!(answer(cx, &scene, 1, Ok(whole())));
    assert_eq!(listed(cx, &scene.view), ["sub/later.rs"]);
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty(), "a failure that was mended is not told again");
    // A word that no file of the whole project goes with is what it says: no match, and not a failure.
    search_files(cx, &scene, "laterx");
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty());
    assert!(!drawn(cx, scene.handle, "state-files-nomatch").is_empty());
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn a_project_with_no_file_is_a_list_with_nothing_in_it_and_is_told_so_in_both_places(cx: &mut TestAppContext) {
    let scene = scene_with(cx, "no-files", &[], &[], true);
    search_files(cx, &scene, "later");
    open_search(cx, &scene, "/later");
    assert_eq!(said(cx, &scene.view).nothing, reading(), "the read is not done: a project that may have the file");
    assert!(answer(cx, &scene, 0, Ok(Vec::new())));
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty());
    assert!(!drawn(cx, scene.handle, "state-files-nomatch").is_empty(), "the panel says that no file matches");
    let now = said(cx, &scene.view);
    assert_eq!(now.nothing, no_files(), "the one search says that the project has none: {}", now.told);
    assert!(now.hint.is_none() && !now.told.contains("button:"), "and has no `Try again` for a list that was read: {}", now.told);
    press(cx, scene.handle, "escape");
    open_search(cx, &scene, "later.rs");
    let all = said(cx, &scene.view);
    assert_eq!(all.rows, 0);
    assert!(all.nothing != reading() && all.nothing != failed(), "a list that was read has nothing more to wait for: {}", all.told);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn the_one_search_tells_a_failed_read_with_why_and_try_again_and_a_list_that_comes_takes_it_away(cx: &mut TestAppContext) {
    let scene = scene(cx, "search-failed");
    search_files(cx, &scene, "later");
    open_search(cx, &scene, "/later");
    assert!(answer(cx, &scene, 0, Err("no route to the computer".to_string())));
    let now = said(cx, &scene.view);
    assert_eq!((now.rows, now.nothing.as_str()), (0, failed().as_str()), "the files did not load: {}", now.told);
    assert!(now.hint.as_deref().is_some_and(|why| why.contains("no route")), "and why: {}", now.told);
    assert!(now.told.contains("button:"), "and there is a way to try again: {}", now.told);
    assert_ne!(now.nothing, no_files(), "it is not a project that has none");
    // The unnarrowed list says the same of a word that matches nothing else: the files are among what it did not look through.
    press(cx, scene.handle, "escape");
    open_search(cx, &scene, "later.rs");
    assert_eq!(said(cx, &scene.view).nothing, failed());
    // `Try again` asks for the files once more and the search says that it reads; the list that comes is looked through, and the failure is gone.
    click(cx, scene.handle, "palette-files-try-again", "palette-files-try-again");
    cx.executor().run_until_parked();
    assert_eq!(scene.reads.asked(), 2);
    assert_eq!(said(cx, &scene.view).nothing, reading());
    assert!(answer(cx, &scene, 1, Ok(whole())));
    let after = said(cx, &scene.view);
    assert_eq!(after.rows, 1, "the list that came is looked through with no key, in the list that was not narrowed too: {}", after.told);
    assert!(!after.told.contains("button:"), "{}", after.told);
    // A word that no file of the whole project goes with is none of the three: not read, not failed, and not a project with no file.
    press(cx, scene.handle, "escape");
    open_search(cx, &scene, "/zzzz");
    let none = said(cx, &scene.view);
    assert_eq!(none.rows, 0);
    assert!(none.nothing != reading() && none.nothing != failed() && none.nothing != no_files(), "{}", none.told);
    assert!(!none.told.contains("button:"), "{}", none.told);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn the_search_that_reads_for_itself_tells_a_failure_and_a_project_with_no_file_apart(cx: &mut TestAppContext) {
    let scene = scene_with(cx, "search-alone", &["early.rs"], &["later.rs"], false);
    open_search(cx, &scene, "/later");
    assert_eq!(scene.reads.asked(), 1, "no panel reads: the search asks for the files itself");
    assert_eq!(scene.reads.root_of(0), scene.dir);
    assert_eq!(said(cx, &scene.view).nothing, reading());
    assert!(answer(cx, &scene, 0, Err("no route to the computer".to_string())));
    let now = said(cx, &scene.view);
    assert_eq!(now.nothing, failed(), "{}", now.told);
    assert!(now.told.contains("button:") && now.hint.is_some(), "{}", now.told);
    // `Try again`, and the project turns out to have no file: that is a different thing to say.
    click(cx, scene.handle, "palette-files-try-again", "palette-files-try-again");
    cx.executor().run_until_parked();
    assert_eq!(scene.reads.asked(), 2);
    assert!(answer(cx, &scene, 1, Ok(Vec::new())));
    let after = said(cx, &scene.view);
    assert_eq!(after.nothing, no_files(), "{}", after.told);
    assert!(!after.told.contains("button:"), "{}", after.told);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn a_failure_is_asked_again_when_it_is_old_by_a_key_or_by_the_clock_and_never_before(cx: &mut TestAppContext) {
    let scene = scene(cx, "failed-retry");
    search_files(cx, &scene, "later");
    assert!(answer(cx, &scene, 0, Err("no route to the computer".to_string())));
    search_files(cx, &scene, "laterx");
    assert_eq!(scene.reads.asked(), 1, "a key right after the failure asks for nothing");
    scene.view.update(cx, |ws, cx| ws.index_retry_if_due(cx));
    cx.executor().run_until_parked();
    assert_eq!(scene.reads.asked(), 1, "nor does the clock");
    wait(cx, RETRY_AFTER + Duration::from_secs(1));
    // The panel keeps saying that the files did not load while the retry is out: only a list takes the failure away.
    scene.view.update(cx, |ws, cx| ws.index_retry_if_due(cx));
    cx.executor().run_until_parked();
    assert_eq!(scene.reads.asked(), 2, "the clock asks again when the failure is old");
    assert!(!drawn(cx, scene.handle, "state-files-index-failed").is_empty());
    assert!(answer(cx, &scene, 1, Err("still no route".to_string())));
    search_files(cx, &scene, "later");
    assert_eq!(scene.reads.asked(), 2, "the new failure is young again");
    wait(cx, RETRY_AFTER + Duration::from_secs(1));
    // A key that changes the words (the same words typed again change nothing, and look for nothing).
    search_files(cx, &scene, "late");
    assert_eq!(scene.reads.asked(), 3, "a key asks again when the failure is old");
    assert!(answer(cx, &scene, 2, Ok(whole())));
    assert_eq!(listed(cx, &scene.view), ["sub/later.rs"], "the list that came is looked through with no key more");
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty());
    let _ = std::fs::remove_dir_all(&scene.dir);
}

#[gpui_kit::test]
fn the_one_search_that_stays_open_asks_for_the_files_again_when_the_failure_is_old(cx: &mut TestAppContext) {
    let scene = scene_with(cx, "search-retry", &["early.rs"], &["later.rs"], false);
    open_search(cx, &scene, "/later");
    assert!(answer(cx, &scene, 0, Err("no route to the computer".to_string())));
    wait(cx, Duration::from_secs(3));
    assert_eq!(scene.reads.asked(), 1, "it is not asked again while the failure is young");
    wait(cx, RETRY_AFTER + Duration::from_secs(1));
    wait(cx, RETRY_AFTER);
    assert_eq!(scene.reads.asked(), 2, "the open search asks again by itself");
    assert_eq!(said(cx, &scene.view).nothing, failed(), "and says that the files did not load until a list has come");
    assert!(answer(cx, &scene, 1, Ok(whole())));
    let now = said(cx, &scene.view);
    assert_eq!(now.rows, 1, "{}", now.told);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

/// Two windows' worth of projects in two Tabs: each is a repository of its own with `early.rs` at its top and `sub/later.rs` under it, and the first is in front.
struct Pair {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    first: PathBuf,
    second: PathBuf,
    reads: scripted::Reads,
}

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-files-pending-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join("early.rs"), "text\n").unwrap();
    std::fs::write(dir.join("sub").join("later.rs"), "text\n").unwrap();
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

/// The window is drawn until it stands still.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.resize(size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.executor().advance_clock(Duration::from_millis(400));
        crate::widgets::advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
    }
}

fn pair(cx: &mut TestAppContext, tag: &str, panel: bool) -> Pair {
    let reads = scripted::reads();
    let (first, second) = (project(&format!("{tag}-first")), project(&format!("{tag}-second")));
    let places = [first.clone(), second.clone()];
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = crate::config::TabsLayout::Horizontal;
        for (ix, at) in places.iter().enumerate() {
            let pane = ix as u32 + 1;
            tab_of(&mut ws, &[pane], &format!("tab {pane}"), window, cx);
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
            ws.tabs[ix].kept_with = Some(at.clone());
        }
        ws.files.open = panel;
        ws.focus_current(window, cx);
        ws
    });
    let pair = Pair { _guard: guard, handle, view, first, second, reads };
    frames(cx, pair.handle);
    pair
}

fn go_to_tab(cx: &mut TestAppContext, pair: &Pair, ix: usize) {
    click(cx, pair.handle, "tab-", &format!("tab-{ix}"));
    frames(cx, pair.handle);
    assert_eq!(pair.view.read_with(cx, |ws, _| ws.active), ix, "the click on tab-{ix} brings its tab to the front");
}

/// The words in the search of the Files panel.
fn typed_in_panel(cx: &mut TestAppContext, pair: &Pair) -> String {
    pair.view.read_with(cx, |ws, cx| ws.files_query(cx))
}

#[gpui_kit::test]
fn a_project_that_is_left_lets_its_read_go_and_its_failure_with_it_and_what_was_typed_stays_typed(cx: &mut TestAppContext) {
    let pair = pair(cx, "panel-switch", true);
    press(cx, pair.handle, "cmd-shift-b");
    type_text(cx, pair.handle, "later");
    assert_eq!(pair.reads.asked(), 1);
    assert_eq!(pair.reads.root_of(0), pair.first);
    // The first project's read is out when the second is brought to the front: the panel follows it, asks for its files, and the first read lands on nothing.
    go_to_tab(cx, &pair, 1);
    assert_eq!(pair.reads.asked(), 2, "the second project's files are asked for");
    assert_eq!(pair.reads.root_of(1), pair.second);
    assert_eq!(pair.reads.waited_for(), 1, "and the first read is let go of");
    assert!(!pair.reads.answer(0, Ok(vec!["early.rs".to_string()])), "what the first project's read finds has nobody to hear it");
    assert_eq!(typed_in_panel(cx, &pair), "later", "what was typed is still typed");
    assert!(listed(cx, &pair.view).is_empty(), "nothing of the first project is listed in the second");
    // The second read fails; the first project is brought back: it is another project, with nothing told of it, and its files are asked for.
    assert!(pair.reads.answer(1, Err("no route to the computer".to_string())));
    cx.executor().run_until_parked();
    assert!(pair.view.read_with(cx, |ws, _| ws.files.index_failed.as_ref().is_some_and(|failed| failed.root == pair.second)));
    go_to_tab(cx, &pair, 0);
    assert!(pair.view.read_with(cx, |ws, _| ws.files.index_failed.is_none()), "the failure of the project that was left is not told of this one");
    assert_eq!(pair.reads.asked(), 3, "the first project is read afresh");
    assert_eq!(pair.reads.root_of(2), pair.first);
    assert!(pair.reads.answer(2, Ok(whole())));
    cx.executor().run_until_parked();
    assert_eq!(listed(cx, &pair.view), ["sub/later.rs"]);
    assert_eq!(typed_in_panel(cx, &pair), "later");
    for dir in [&pair.first, &pair.second] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[gpui_kit::test]
fn a_search_that_is_opened_in_another_project_lets_the_read_of_the_first_go_and_tells_nothing_of_its_failure(cx: &mut TestAppContext) {
    let pair = pair(cx, "search-switch", false);
    let open = |cx: &mut TestAppContext, query: &str| {
        cx.update_window(pair.handle, |_, window, cx| pair.view.update(cx, |ws, cx| ws.open_one(query, window, cx))).expect("the window is open");
        cx.executor().run_until_parked();
    };
    open(cx, "/later");
    assert_eq!((pair.reads.asked(), pair.reads.root_of(0)), (1, pair.first.clone()));
    // The read of the first project is out when the second is in front and the search is opened there: one read at a time, and the first is let go of.
    press(cx, pair.handle, "escape");
    go_to_tab(cx, &pair, 1);
    open(cx, "/later");
    assert_eq!((pair.reads.asked(), pair.reads.root_of(1)), (2, pair.second.clone()));
    assert_eq!(pair.reads.waited_for(), 1, "only the second project's read is waited for");
    assert!(!pair.reads.answer(0, Ok(whole())), "the first project's list has nobody to hear it");
    assert!(pair.reads.answer(1, Err("no route to the computer".to_string())));
    cx.executor().run_until_parked();
    let told = cx.update(|cx| pair.view.read(cx).palette.clone().expect("the one search is open").read(cx).said_when_empty(cx));
    assert_eq!(told.0, failed());
    // Back in the first project, whose read was let go of: the failure of the second is not told of it, and its files are asked for again.
    press(cx, pair.handle, "escape");
    go_to_tab(cx, &pair, 0);
    open(cx, "/later");
    assert_eq!(pair.reads.asked(), 3);
    assert_eq!(pair.reads.root_of(2), pair.first);
    let told = cx.update(|cx| pair.view.read(cx).palette.clone().expect("the one search is open").read(cx).said_when_empty(cx));
    assert_eq!(told.0, reading(), "this project's files are read; they did not fail");
    for dir in [&pair.first, &pair.second] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[gpui_kit::test]
fn a_retry_that_is_asked_for_while_a_read_is_out_lets_that_read_go_and_a_late_answer_changes_nothing(cx: &mut TestAppContext) {
    let scene = scene(cx, "panel-retry-race");
    search_files(cx, &scene, "later");
    // The read stands still: the panel says so after a while and `Try again` asks once more, letting the first go.
    wait(cx, crate::controls::SLOW_AFTER);
    click(cx, scene.handle, "files-index-try-again", "files-index-try-again");
    cx.executor().run_until_parked();
    assert_eq!(scene.reads.asked(), 2);
    assert_eq!(scene.reads.waited_for(), 1, "the read that stood still is not waited for any more");
    assert!(answer(cx, &scene, 1, Ok(whole())));
    assert_eq!(listed(cx, &scene.view), ["sub/later.rs"]);
    // What the first read says now, when it says anything, is heard by nobody: no failure comes back after a list.
    assert!(!answer(cx, &scene, 0, Err("no route to the computer".to_string())));
    assert!(drawn(cx, scene.handle, "state-files-index-failed").is_empty());
    assert_eq!(listed(cx, &scene.view), ["sub/later.rs"]);
    let _ = std::fs::remove_dir_all(&scene.dir);
}

/// The names that a Windows person's folders have: spaces, an ampersand, brackets, a hash and Cyrillic letters.
const ODD_NAME: &str = "Тест проект с пробелом & Co (draft) #1";

#[gpui_kit::test]
fn a_late_list_of_a_project_that_was_left_lands_in_no_search_and_the_projects_with_odd_names_are_read_each_for_itself(cx: &mut TestAppContext) {
    let pair = pair(cx, ODD_NAME, false);
    let open = |cx: &mut TestAppContext, query: &str| {
        cx.update_window(pair.handle, |_, window, cx| pair.view.update(cx, |ws, cx| ws.open_one(query, window, cx))).expect("the window is open");
        cx.executor().run_until_parked();
    };
    let told = |cx: &mut TestAppContext| cx.update(|cx| pair.view.read(cx).palette.clone().expect("the one search is open").read(cx).said_when_empty(cx));
    for dir in [&pair.first, &pair.second] {
        assert!(dir.to_string_lossy().contains(ODD_NAME), "the folders of the projects have the odd name in them: {}", dir.display());
    }
    open(cx, "/later");
    assert_eq!((pair.reads.asked(), pair.reads.root_of(0)), (1, pair.first.clone()));
    // The search is put away with the read of the first project out, and the second project is in front when the search is opened again: one read at a time, and the first is let go of.
    press(cx, pair.handle, "escape");
    go_to_tab(cx, &pair, 1);
    open(cx, "/later");
    assert_eq!((pair.reads.asked(), pair.reads.root_of(1)), (2, pair.second.clone()));
    assert_eq!(pair.reads.waited_for(), 1, "only the second project's read is waited for");
    // The list of the first project comes in late: nobody hears it, and the search of the second project still reads and lists no file of the first.
    assert!(!pair.reads.answer(0, Ok(whole())), "the first project's list has nobody to hear it");
    cx.executor().run_until_parked();
    let late = said(cx, &pair.view);
    assert_eq!(late.rows, 0, "no file of the first project is listed in the second: {}", late.told);
    assert_eq!(told(cx).0, reading(), "the second project's files are still read");
    // The list of the second project comes: its file is the one that is listed.
    assert!(pair.reads.answer(1, Ok(whole())));
    cx.executor().run_until_parked();
    let own = said(cx, &pair.view);
    assert_eq!(own.rows, 1, "the list of the project in front is looked through with no key: {}", own.told);
    // Back in the first project, whose read was let go of: it is read afresh, and what the second was told is not told of it.
    press(cx, pair.handle, "escape");
    go_to_tab(cx, &pair, 0);
    open(cx, "/later");
    assert_eq!((pair.reads.asked(), pair.reads.root_of(2)), (3, pair.first.clone()));
    assert_eq!(told(cx).0, reading(), "this project's files are read; they did not fail");
    assert!(pair.reads.answer(2, Ok(whole())));
    cx.executor().run_until_parked();
    assert_eq!(said(cx, &pair.view).rows, 1, "the list that comes is the list of this project");
    for dir in [&pair.first, &pair.second] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
