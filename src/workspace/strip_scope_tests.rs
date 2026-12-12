//! The strip's scope in a window of GPUI's test platform (`build311_horizontal_project_chip`, his A912a and A912b): the chip at the left of the tabs names one project and the strip
//! shows only its tabs; the tabs it leaves out are not closed; the tab in front is always in the strip and the scope follows whatever brings a tab to the front; the last tab of a
//! scope closing makes it every project again; the menu of the chip lists the projects that have tabs and does what its rows say; the scope is kept with the layout. The panes are
//! stand-ins (a closed session, nothing is spawned), each in the folder of its project, which the window looks at as it does for a person (`follow_projects`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::strip_scope::{Facts, Line, Listed, Target, plan, restored, typed_folder, words_of};
// The one test that reads it types a path of the Unix kind, so a system that is not Unix has no use for it.
#[cfg(unix)]
use super::strip_scope::path_typed;
use super::*;
use crate::config::TabsLayout;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

// ---- what the menu says, without a window --------------------------------------------------------------------------------------

fn listed(root: &str, name: &str, tabs: usize) -> Listed {
    Listed { root: PathBuf::from(root), name: name.to_string(), tabs, status: None, locked: false, ink: None }
}

fn facts(listed: Vec<Listed>, loose: usize, scope: Option<&str>) -> Facts {
    Facts { listed, loose, scope: scope.map(PathBuf::from), local: true, home: Some(PathBuf::from("/Users/me")) }
}

/// The lines of a plan in a word each, so that a whole menu is one comparison.
fn said(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            Line::Rule => "---".to_string(),
            Line::Nothing => "nothing".to_string(),
            Line::Row(Target::All) => "all".to_string(),
            Line::Row(Target::Project(root)) => root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            Line::Row(Target::Folder(path)) => format!("folder:{}", path.display()),
            Line::Row(Target::OpenFolder) => "open".to_string(),
            Line::Row(Target::AddComputer) => "computer".to_string(),
        })
        .collect()
}

fn two_projects() -> Facts {
    facts(vec![listed("/w/alpha", "alpha", 2), listed("/w/beta", "beta", 1)], 1, None)
}

#[test]
fn the_menu_lists_all_projects_each_project_that_has_tabs_a_hairline_and_the_doors() {
    // MENDED to the new fact (his A1146d, rule 8): the last door, `Past sessions…`, is gone (the test below says why).
    assert_eq!(said(&plan(&two_projects(), "", None)), ["all", "alpha", "beta", "---", "open", "computer"]);
    assert_eq!(two_projects().tabs(), 4, "the tabs of both projects and the one of none");
}

/// His A1146d: the menu of the chip holds the projects and the two ways to ADD one (a folder, a computer), and no line that opens the Sessions. Every layout has another way to them:
/// the clock beside the chip in the strip (at any width: it is the one thing of the bar's row that never gives way, and the chip is the folder alone under 576 points), their
/// past rows in the list of the vertical tabs (its funnel has the switch), and a line of the `...` menu where the person hid the clock or the list is put away. A line here was a second door
/// to the one room, and the words that found it find nothing now.
#[test]
fn the_menu_has_no_line_that_opens_the_sessions_and_the_words_that_found_it_find_nothing() {
    for (what, facts) in [
        ("two projects", two_projects()),
        ("a computer's window", Facts { local: false, ..two_projects() }),
        ("one project", facts(vec![listed("/w/alpha", "alpha", 2)], 0, None)),
    ] {
        let doors: Vec<String> = said(&plan(&facts, "", None)).into_iter().skip_while(|line| line != "---").skip(1).collect();
        assert!(doors == ["open", "computer"] || doors == ["computer"], "{what}: the doors under the hairline are the ways to add a project and no more: {doors:?}");
    }
    for word in ["past", "sessions", "earlier"] {
        assert_eq!(said(&plan(&two_projects(), word, None)), ["nothing"], "`{word}` is the word of no row of the menu");
    }
}

#[test]
fn all_projects_is_no_row_for_one_project_alone_and_is_always_the_way_out_of_a_scope() {
    let one = |loose: usize, scope: Option<&str>| said(&plan(&facts(vec![listed("/w/alpha", "alpha", 2)], loose, scope), "", None));
    assert_eq!(one(0, None), ["alpha", "---", "open", "computer"], "it would only say the project again");
    assert_eq!(one(1, None)[0], "all", "a tab of none is the one more thing to be all of");
    assert_eq!(one(0, Some("/w/alpha"))[0], "all", "a scope that is on has its way out, always");
}

#[test]
fn a_computers_window_has_no_open_folder_door_and_its_other_doors_are_the_same() {
    let far = Facts { local: false, ..two_projects() };
    assert_eq!(said(&plan(&far, "", None)), ["all", "alpha", "beta", "---", "computer"]);
}

#[test]
fn typing_narrows_every_row_alike_and_a_field_nothing_matches_says_so() {
    let facts = two_projects();
    assert_eq!(said(&plan(&facts, "alp", None)), ["alpha"], "a project by its name, with no hairline when no door is left");
    assert_eq!(said(&plan(&facts, "  ALPHA ", None)), ["alpha"], "lower case, and spaces round the words do not count");
    assert_eq!(said(&plan(&facts, "comp", None)), ["computer"], "the doors are rows of the field too");
    assert_eq!(said(&plan(&facts, "all proj", None)), ["all"], "every word, in any order of the letters of the row");
    assert_eq!(said(&plan(&facts, "zzz", None)), ["nothing"]);
    assert_eq!(said(&plan(&facts, "   ", None)), said(&plan(&facts, "", None)), "a field of spaces says nothing, so every row stays");
}

#[test]
fn a_folder_that_was_typed_is_the_first_row() {
    let facts = two_projects();
    assert_eq!(said(&plan(&facts, "/w/new", Some(PathBuf::from("/w/new")))), ["folder:/w/new"]);
    assert_eq!(said(&plan(&facts, "", Some(PathBuf::from("/w/new"))))[0], "folder:/w/new", "and it stands before `All projects`");
}

#[test]
fn the_words_of_a_query_are_lower_case_and_apart_at_any_space() {
    assert_eq!(words_of("  Foo   BAR "), ["foo", "bar"]);
    assert!(words_of("   ").is_empty());
}

#[cfg(unix)]
#[test]
fn a_line_is_a_path_when_it_begins_with_a_tilde_or_a_root_and_a_word_is_none() {
    let home = Path::new("/Users/me");
    assert_eq!(path_typed("/w/new", None), Some(PathBuf::from("/w/new")));
    assert_eq!(path_typed("  /w/new  ", None), Some(PathBuf::from("/w/new")), "the spaces round it are not part of it");
    assert_eq!(path_typed("~/code", Some(home)), Some(PathBuf::from("/Users/me/code")));
    assert_eq!(path_typed("~", Some(home)), Some(home.to_path_buf()));
    assert_eq!(path_typed("~/code", None), None, "with no home to go to there is no folder");
    assert_eq!(path_typed("alpha", Some(home)), None, "a word is a name to search for");
    assert_eq!(path_typed("src/lib", Some(home)), None, "and so is a relative path: there is no folder to be relative to");
    assert_eq!(path_typed("", Some(home)), None);
}

#[test]
fn a_folder_that_was_typed_is_looked_for_on_a_disk_that_may_not_answer_and_no_key_waits_for_it() {
    let outer = crate::testkit::scratch::fresh("strip-scope-typed");
    let folder = outer.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let (typed, gone) = (folder.display().to_string(), outer.join("gone").display().to_string());
    let here = two_projects();
    assert_eq!(typed_folder(&typed, &here), Some(folder.clone()), "a folder that is there is a row");
    assert_eq!(typed_folder(&gone, &here), None, "and one that is not is none");
    assert_eq!(typed_folder(&typed, &Facts { local: false, ..two_projects() }), None, "a Computer's window has no disk of this Mac to look in");
    let place = crate::stuck_disk::place_of("scope", &outer);
    let release = crate::testkit::stuck_disk::hold_out(&place);
    let began = std::time::Instant::now();
    assert_eq!(typed_folder(&typed, &here), None, "a disk that does not answer is not known to hold the folder: no row, and no key waits for it");
    assert_eq!(typed_folder(&typed, &here), None, "and the next key is turned away at once");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the keys were held by the disk");
    release.send(()).unwrap();
    crate::testkit::stuck_disk::until_back(&place);
    assert_eq!(typed_folder(&typed, &here), Some(folder), "the row is there again once the disk has answered");
}

#[test]
fn a_window_begins_with_the_scope_the_layout_kept_when_its_tabs_come_back_and_its_folder_is_there() {
    let alpha = || Some(PathBuf::from("/w/alpha"));
    assert_eq!(restored(alpha(), true, true, |_| true), alpha());
    assert_eq!(restored(alpha(), true, true, |_| false), None, "a folder that is gone is every project again");
    assert_eq!(restored(alpha(), false, true, |_| true), None, "a window whose panes do not outlive it has no tab of the scope to come back");
    assert_eq!(restored(alpha(), true, false, |_| false), alpha(), "a Computer's folders cannot be looked at from here: they are taken as there");
    assert_eq!(restored(None, true, true, |_| true), None);
}

// ---- the window --------------------------------------------------------------------------------------------------------------

/// The folders of the projects of a test: real ones in the temp folder, for a scope whose folder is gone is let go of where the layout is written.
pub(super) struct Places {
    pub(super) base: PathBuf,
    pub(super) alpha: PathBuf,
    pub(super) beta: PathBuf,
    /// A folder that is in no project, unless a test says it is one (`open_knowing`).
    pub(super) elsewhere: PathBuf,
}

impl Places {
    pub(super) fn new(name: &str) -> Places {
        // The temp folder of a Mac is a link (`/var` is `/private/var`): the folders are told as the system tells them.
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
        let base = base.join(format!("cursio-strip-scope-{}-{name}", std::process::id()));
        let (alpha, beta, elsewhere) = (base.join("alpha"), base.join("beta"), base.join("elsewhere"));
        for folder in [&alpha, &beta, &elsewhere] {
            std::fs::create_dir_all(folder.join("src")).expect("a folder");
        }
        Places { base, alpha, beta, elsewhere }
    }
}

impl Drop for Places {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// Time passes for what eases in, and what was asked away from the window comes back.
pub(super) fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// A window `width` points wide with five tabs, the first in front: `a one` and `a two` in the folder of the project `alpha`, `b one` and `b two` in `beta`'s, and `loose` in a folder that is
/// in no project. The folders of the panes have been looked at, as they are a moment after a window opens.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, places: &Places) -> Scene {
    let scene = open_knowing(cx, width, layout, places, &[places.alpha.clone(), places.beta.clone()]);
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        let roots: Vec<Option<PathBuf>> = (0..5).map(|ix| ws.tab_root_at(ix)).collect();
        assert_eq!(roots, [Some(places.alpha.clone()), Some(places.beta.clone()), Some(places.alpha.clone()), None, Some(places.beta.clone())], "the folders were looked at");
    });
    scene
}

/// The same window, with the folders that are projects (`known`: the ones the person has opened) said by the test: a test that wants three projects names the folder of `loose` too, and
/// `open` leaves it in none.
pub(super) fn open_knowing(cx: &mut TestAppContext, width: f32, layout: TabsLayout, places: &Places, known: &[PathBuf]) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let roots = places.base.display().to_string();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                // The scan of the window would otherwise read the folders of the Mac the test runs on.
                ws.config.project_roots = vec![roots];
                ws.projects.recents = projects::Recents::new(known);
                for (n, name) in ["a one", "b one", "a two", "loose", "b two"].into_iter().enumerate() {
                    tab_of(&mut ws, &[100 + n as PaneId], name, window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    let folders = [places.alpha.clone(), places.beta.clone(), places.alpha.clone(), places.elsewhere.clone(), places.beta.clone()];
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            for (ix, folder) in folders.iter().enumerate() {
                let pane = ws.tabs[ix].focused;
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.join("src")));
            }
            ws.projects.at = None;
            ws.projects.reading = None;
            ws.follow_projects(cx);
        })
    });
    settle(cx);
    (guard, handle, view)
}

/// Runs `run` on the workspace of the scene, in its window.
pub(super) fn with<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

/// The scope is picked as the menu's row picks it.
pub(super) fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, target: Target) {
    with(cx, handle, ws, |ws, window, cx| ws.scope_do(target, window, cx));
    settle(cx);
}

/// What the window does with the scope in its next frame, with the folders looked at.
fn settled(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.run_until_parked();
    cx.update(|cx| ws.update(cx, |ws, cx| ws.settle_scope(cx)));
}

pub(super) fn scope_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<PathBuf> {
    cx.update(|cx| ws.read(cx).strip_scope.clone())
}

/// The tabs that the strip shows, by their places.
fn in_strip(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<usize> {
    cx.update(|cx| ws.read(cx).strip_items().iter().filter_map(|item| if let tabs::Item::Tab(ix) = item { Some(*ix) } else { None }).collect())
}

pub(super) fn report(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    cx.update(|cx| ws.read(cx).scope_report(cx))
}

#[gpui_kit::test]
fn with_no_scope_every_tab_is_in_the_strip_and_the_chip_says_all_projects(cx: &mut TestAppContext) {
    let places = Places::new("all");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    assert_eq!(in_strip(cx, &view), [0, 1, 2, 3, 4]);
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("strip-scope-chip"), "the chip is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    for ix in 0..5 {
        assert!(seen.contains_key(&format!("tab-{ix}")), "tab {ix} is in the strip: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert!(report(cx, &view).starts_with("strip scope: All projects (5 of 5 tabs in the strip)\n"), "{}", report(cx, &view));
    let (chip, first) = (seen["strip-scope-chip"], seen["tab-0"]);
    assert!(chip[0] + chip[2] <= first[0], "the chip is before the tabs: {chip:?} {first:?}");
}

#[gpui_kit::test]
fn a_scope_shows_only_the_tabs_of_its_project_and_closes_none(cx: &mut TestAppContext) {
    let places = Places::new("scope");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    assert_eq!(scope_of(cx, &view), Some(places.alpha.clone()));
    assert_eq!(in_strip(cx, &view), [0, 2], "the tabs of alpha");
    let seen = spots(cx, handle, "");
    for (ix, shown) in [(0, true), (1, false), (2, true), (3, false), (4, false)] {
        assert_eq!(seen.contains_key(&format!("tab-{ix}")), shown, "tab {ix}: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 5, "no tab was closed, and none moved");
    assert!(report(cx, &view).starts_with("strip scope: alpha (2 of 5 tabs in the strip)\n"), "{}", report(cx, &view));
    // The way out is the menu's first row, and the strip is as it was.
    pick(cx, handle, &view, Target::All);
    assert_eq!(scope_of(cx, &view), None);
    assert_eq!(in_strip(cx, &view), [0, 1, 2, 3, 4]);
}

#[gpui_kit::test]
fn a_pinned_tab_stays_in_the_strip_and_a_tab_of_no_project_belongs_to_all_projects_only(cx: &mut TestAppContext) {
    let places = Places::new("pinned");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    assert_eq!(in_strip(cx, &view), [0, 2], "the tab of no project is not in a project's strip");
    cx.update(|cx| view.update(cx, |ws, _| ws.tabs[3].pinned = true));
    assert_eq!(in_strip(cx, &view), [0, 2, 3], "a pinned tab stays wherever it is pinned");
    assert!(cx.update(|cx| !view.read(cx).out_of_scope(3) && view.read(cx).out_of_scope(1)));
}

#[gpui_kit::test]
fn the_keys_that_count_the_tabs_count_the_tabs_of_the_strip(cx: &mut TestAppContext) {
    let places = Places::new("keys");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    assert_eq!(cx.update(|cx| view.read(cx).strip_key_order()), [0, 1, 2, 3, 4]);
    pick(cx, handle, &view, Target::Project(places.beta.clone()));
    assert_eq!(cx.update(|cx| view.read(cx).strip_key_order()), [1, 4], "⌘1 and ⌘2 are the two tabs that are shown, never a tab that is not");
}

#[gpui_kit::test]
fn the_tab_in_front_is_always_in_the_strip_and_the_scope_follows_what_brings_a_tab_to_the_front(cx: &mut TestAppContext) {
    let places = Places::new("follow");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    // A notification, the palette, the Board or a hook: whatever it is, it puts the tab in front.
    with(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    assert!(in_strip(cx, &view).contains(&1), "the tab in front is in the strip at once, before the scope has followed: {:?}", in_strip(cx, &view));
    settled(cx, &view);
    assert_eq!(scope_of(cx, &view), Some(places.beta.clone()), "and the scope is the project of that tab");
    assert_eq!(in_strip(cx, &view), [1, 4]);
    // A tab of no project is every project's.
    with(cx, handle, &view, |ws, window, cx| ws.select_tab_at(3, window, cx));
    settled(cx, &view);
    assert_eq!(scope_of(cx, &view), None, "a tab that is in no project is in `All projects` only");
    assert_eq!(in_strip(cx, &view), [0, 1, 2, 3, 4]);
    // The frame does it too, with nobody asking.
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    with(cx, handle, &view, |ws, window, cx| ws.select_tab_at(4, window, cx));
    spots(cx, handle, "");
    settle(cx);
    assert_eq!(scope_of(cx, &view), Some(places.beta.clone()), "the next frame moves it");
}

#[gpui_kit::test]
fn a_new_tab_is_not_judged_before_its_folder_is_looked_at_and_one_in_the_folder_of_the_scope_keeps_it(cx: &mut TestAppContext) {
    let places = Places::new("new");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    // ⌘T opens a tab in the folder of the pane in front: it is in no project for the moment that its folder has not been looked at.
    with(cx, handle, &view, |ws, window, cx| {
        tab_of(ws, &[200], "new", window, cx);
        ws.panes[&200].terminal.update(cx, |terminal, _| terminal.cwd = Some(places.alpha.join("src")));
        ws.active = ws.tabs.len() - 1;
    });
    cx.update(|cx| view.update(cx, |ws, cx| ws.settle_scope(cx)));
    assert_eq!(scope_of(cx, &view), Some(places.alpha.clone()), "the scope is not let go of for a tab that nobody has asked about yet");
    assert!(in_strip(cx, &view).contains(&5), "the tab is in the strip, being in front");
    cx.update(|cx| view.update(cx, |ws, cx| ws.follow_projects(cx)));
    settled(cx, &view);
    assert_eq!(cx.update(|cx| view.read(cx).tab_root_at(5)), Some(places.alpha.clone()), "its folder was looked at: it is in alpha");
    assert_eq!(scope_of(cx, &view), Some(places.alpha.clone()), "and the scope stays");
    assert_eq!(in_strip(cx, &view), [0, 2, 5]);
}

#[gpui_kit::test]
fn a_new_tab_in_no_project_is_every_projects_once_its_folder_was_looked_at(cx: &mut TestAppContext) {
    let places = Places::new("new-loose");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    with(cx, handle, &view, |ws, window, cx| {
        tab_of(ws, &[201], "new", window, cx);
        ws.panes[&201].terminal.update(cx, |terminal, _| terminal.cwd = Some(places.elsewhere.join("src")));
        ws.active = ws.tabs.len() - 1;
    });
    cx.update(|cx| view.update(cx, |ws, cx| ws.settle_scope(cx)));
    assert_eq!(scope_of(cx, &view), Some(places.alpha.clone()), "not before its folder is looked at");
    cx.update(|cx| view.update(cx, |ws, cx| ws.follow_projects(cx)));
    settled(cx, &view);
    assert_eq!(scope_of(cx, &view), None, "a look after the tab came says it is in no project: `All projects`");
}

#[gpui_kit::test]
fn closing_the_tab_in_front_goes_to_a_tab_of_the_scope_and_the_last_tab_of_a_scope_makes_it_every_project_again(cx: &mut TestAppContext) {
    let places = Places::new("close");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    with(cx, handle, &view, |ws, window, cx| ws.select_tab_at(2, window, cx));
    // `a two` is in front and closes: its neighbour is `loose`, which is not of the scope, and the window never shows another project for it.
    with(cx, handle, &view, |ws, window, cx| ws.close_tab_at(2, window, cx));
    assert_eq!(scope_of(cx, &view), Some(places.alpha.clone()), "alpha still has a tab");
    assert_eq!(cx.update(|cx| view.read(cx).tab_root_at(view.read(cx).active)), Some(places.alpha.clone()), "the tab in front is of the scope");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 4);
    assert_eq!(in_strip(cx, &view), [0]);
    // The last tab of the scope closes: the tabs are every project's again.
    with(cx, handle, &view, |ws, window, cx| ws.close_tab_at(0, window, cx));
    assert_eq!(scope_of(cx, &view), None, "no tab is left of alpha");
    assert_eq!(in_strip(cx, &view).len(), 3, "and every tab that is left is in the strip");
}

#[gpui_kit::test]
fn the_scope_is_kept_with_the_layout_and_a_folder_that_is_gone_is_every_project_again(cx: &mut TestAppContext) {
    let places = Places::new("keep");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    assert_eq!(cx.update(|cx| view.read(cx).state(cx).strip_scope), None, "every project writes nothing");
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    assert_eq!(cx.update(|cx| view.read(cx).state(cx).strip_scope), Some(places.alpha.clone()));
    std::fs::remove_dir_all(&places.alpha).expect("the folder goes");
    cx.update(|cx| view.update(cx, |ws, _| ws.drop_gone_scope()));
    assert_eq!(scope_of(cx, &view), None, "a project whose folder is gone is every project again");
}

#[gpui_kit::test]
fn a_tab_of_another_project_that_asks_shows_a_dot_on_the_chip_and_nothing_when_all_are_in_the_strip(cx: &mut TestAppContext) {
    let places = Places::new("dot");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    let asks = PaneStatus {
        state: AgentState::Waiting,
        message: Some("Which file?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    };
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let pane = ws.tabs[1].focused;
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.status = Some(asks));
        })
    });
    assert!(!spots(cx, handle, "strip-scope-").contains_key("strip-scope-dot"), "every tab is in the strip: the tab says it itself");
    pick(cx, handle, &view, Target::Project(places.alpha.clone()));
    let seen = spots(cx, handle, "strip-scope-");
    assert!(seen.contains_key("strip-scope-dot"), "the tab of beta asks and is not in the strip: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(report(cx, &view).contains("out of sight: needs"), "{}", report(cx, &view));
    pick(cx, handle, &view, Target::Project(places.beta.clone()));
    assert!(!spots(cx, handle, "strip-scope-").contains_key("strip-scope-dot"), "the tab that asks is in the strip now, and the others ask nothing");
}

#[gpui_kit::test]
fn the_chip_opens_a_menu_of_the_projects_that_have_tabs_and_a_row_picks_the_scope(cx: &mut TestAppContext) {
    let places = Places::new("menu");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    click(cx, handle, "strip-scope-", "strip-scope-chip");
    settle(cx);
    let seen = spots(cx, handle, "strip-scope-");
    for name in ["strip-scope-filter", "strip-scope-all", "strip-scope-row-0", "strip-scope-row-1", "strip-scope-open-folder", "strip-scope-add-computer"] {
        assert!(seen.contains_key(name), "{name} is a line of the menu: {:?}", seen.keys().collect::<Vec<_>>());
    }
    // MENDED to the new fact (his A1146d, rule 8): the line `Past sessions…` is gone, the clock beside the chip is the door to them.
    assert!(!seen.contains_key("strip-scope-earlier"), "the menu has no line for the sessions: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(report(cx, &view).contains("strip scope menu: open"), "{}", report(cx, &view));
    assert!(seen.contains_key("strip-scope-all-check"), "the row of the scope in force has the check: {:?}", seen.keys().collect::<Vec<_>>());
    click(cx, handle, "strip-scope-", "strip-scope-row-1");
    settle(cx);
    assert_eq!(scope_of(cx, &view), Some(places.beta.clone()), "the row picked the project");
    assert!(!report(cx, &view).contains("strip scope menu: open"), "and the menu is shut");
    assert_eq!(cx.update(|cx| view.read(cx).active), 1, "the keyboard is in the project's tab that was last in front");
}

#[gpui_kit::test]
fn typing_in_the_field_narrows_the_rows(cx: &mut TestAppContext) {
    let places = Places::new("filter");
    let (_guard, handle, _view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    click(cx, handle, "strip-scope-", "strip-scope-chip");
    settle(cx);
    settle(cx);
    cx.simulate_input(handle, "alp");
    settle(cx);
    let seen = spots(cx, handle, "strip-scope-");
    assert!(seen.contains_key("strip-scope-row-0"), "alpha matches: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(!seen.contains_key("strip-scope-row-1") && !seen.contains_key("strip-scope-all"), "beta and `All projects` do not: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.contains_key("strip-scope-filter"), "the field stays");
}

#[gpui_kit::test]
fn a_folder_that_was_typed_opens_as_a_project_as_open_folder_does(cx: &mut TestAppContext) {
    let places = Places::new("typed");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    let before = cx.update(|cx| view.read(cx).tabs.len());
    pick(cx, handle, &view, Target::Folder(places.elsewhere.clone()));
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), before + 1, "a new tab opens in the folder");
    assert!(cx.update(|cx| view.read(cx).projects.recents.list().contains(&places.elsewhere)), "and the folder is a project that is remembered");
}

/// MENDED to the new fact (his A1146d, rule 8): the chip's line `Past sessions…` was the door this pinned, and it is gone; the command behind it (⌥⌘S, the palette's line) stays, and what it
/// promised stays with it: it asks for the sessions and never shuts them, a second press leaves them open (the clock is the one that toggles).
#[gpui_kit::test]
fn the_command_to_the_sessions_opens_them_and_never_shuts_them(cx: &mut TestAppContext) {
    let places = Places::new("earlier");
    let (_guard, handle, view) = open(cx, 1000.0, TabsLayout::Horizontal, &places);
    assert!(!cx.update(|cx| view.read(cx).files.sessions.open));
    with(cx, handle, &view, |ws, window, cx| ws.run_command(Command::Sessions, window, cx));
    settle(cx);
    assert!(cx.update(|cx| view.read(cx).files.sessions.open), "the door is asked");
    with(cx, handle, &view, |ws, window, cx| ws.run_command(Command::Sessions, window, cx));
    settle(cx);
    assert!(cx.update(|cx| view.read(cx).files.sessions.open), "a door is not a switch: the second press leaves it open");
}

// MENDED (`build_vertical_list_project_chip`, his A983a, «в горизонтальной есть projects, а вертикальной нет»): the list of the vertical tabs has the chip too, in the second row of its
// head (`list_project_chip_tests` says where and how), so one chip is drawn in each layout. It said `(Vertical, false)`: "the list has none".
#[gpui_kit::test]
fn the_chip_is_the_strips_and_the_list_has_it_in_its_head(cx: &mut TestAppContext) {
    let places = Places::new("layouts");
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, _view) = open(cx, 1000.0, layout, &places);
        let seen = spots(cx, handle, "");
        assert!(seen.contains_key("strip-scope-chip"), "{layout:?}: {:?}", seen.keys().collect::<Vec<_>>());
    }
}

/// The chip has its words from 576 points and the folder and the dot alone under it, so that the right group of the bar (the update chip of five agents, the search, the menu) stands
/// inside a window of 480 (`update_chip_tests`: it was 25 points over the edge when the chip had its words there). MENDED to the new fact (`build_horizontal_sessions_door`, his A983c,
/// rule 8): it was 540 while the strip had no clock; the clock takes 36 points of the same row at the left, so the width moved by as much (at 540 the right group stood a point past the edge).
#[gpui_kit::test]
fn the_chip_gives_its_words_up_in_a_window_under_576_points(cx: &mut TestAppContext) {
    let places = Places::new("compact");
    let mut at = Vec::new();
    for width in [480.0_f32, 540.0, 575.0, 576.0, 700.0] {
        let (_guard, handle, _view) = open(cx, width, TabsLayout::Horizontal, &places);
        let seen = spots(cx, handle, "");
        // His A1146d: the chip's menu has no line for the sessions because the clock beside the chip is the door to them at every width, the compact chip's too.
        assert!(seen.contains_key("sessions"), "{width}: the clock is drawn beside the chip: {:?}", seen.keys().collect::<Vec<_>>());
        at.push((width, seen["strip-scope-chip"][2]));
    }
    for (width, chip) in &at {
        if *width < 576.0 {
            assert!(*chip <= 56.5, "{width}: under 576 points the chip is the folder and the dot alone, at most 56 points wide: {at:?}");
        } else {
            assert!(*chip > 80.0, "{width}: from 576 points the chip has its words: {at:?}");
        }
    }
}

/// His A914c: ONE plus on the screen at any time. The strip has its own, the list's foot has one, and the capsule beside the lights has one only where neither is drawn.
#[cfg(unix)]
#[gpui_kit::test]
fn there_is_one_plus_on_the_screen_whatever_the_layout(cx: &mut TestAppContext) {
    let places = Places::new("plus");
    for (name, layout, away) in [("the strip", TabsLayout::Horizontal, false), ("the list", TabsLayout::Vertical, false), ("the list put away", TabsLayout::Vertical, true)] {
        let (_guard, handle, view) = open(cx, 1000.0, layout, &places);
        cx.update(|cx| {
            view.update(cx, |ws, cx| {
                ws.sidebar.away = away;
                cx.notify();
            })
        });
        settle(cx);
        crate::probe::start_counting_places();
        let seen = spots(cx, handle, "");
        assert!(seen.contains_key("new-tab"), "{name}: a plus is drawn: {:?}", seen.keys().collect::<Vec<_>>());
        let twice = crate::probe::names_at_two_places();
        assert!(twice.iter().all(|line| !line.starts_with("new-tab ")), "{name}: and it is the only one: {twice:?}");
        // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the strip's button again (it is no plus, so the count above is as it was), and the capsule of a list put away
        // draws none. MENDED again (his A1234d, rule 8): the clock is the strip's alone; the head of a list that stands has none (his A1212a had put it there).
        assert_eq!(seen.contains_key("sessions"), name == "the strip", "{name}: the clock is the strip's, and a list that stands or is put away has none: {:?}", seen.keys().collect::<Vec<_>>());
    }
}
