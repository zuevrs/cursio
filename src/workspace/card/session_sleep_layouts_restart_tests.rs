//! Named layouts and the comparison of two stacks, through a restart, with a snoozed session that woke early. A window is closed in the middle of a comparison after the agent of a snoozed session asked, and
//! is opened again over what it wrote. It still has the layouts of its project, found again by the sessions of the Threads whatever numbers the panes have now, and the layout from before; its tabs stand in the
//! order they had, each with the Thread that had its keyboard; and putting a layout back, going back, or ending a new comparison (on its own, or by the pick of a layout) leaves every tab, keyboard and Thread
//! where the layout says, every field with its words and every snooze as the questions left it, while a second sleeping session whose agent asks comes back once, for that question, and nothing is said to an
//! agent by anything but a person.
//!
//! The two windows are windows of GPUI's test platform under ONE hold of the window lock, because the snoozes are one file for the whole process. Panes are stand-ins: no agent is run and no program is
//! started. A real restart of the app, a real screen and a real agent are what a run on a Mac exercises, and none of that is here. No test here pins a word, a size or a colour.

use super::*;
use crate::named_layouts as named;

/// The project of the two stacks, and the project of the tab with the shell. A layout finds a Thread by its session, which a restart does not change, and a shell only by its number, which it does: the shell is
/// of another project, so that no layout of the stacks holds it.
const APP: &str = "/p/app";
const DOCS: &str = "/p/docs";

/// Where every tab and every keyboard stand: the tabs in the order of the row (each with its name and its Threads in the order of the arrangement, a dash for the shell), which tab is in front, and the Thread that
/// has the keyboard in each tab. All by session, for the number of a pane says nothing once the window is opened again.
#[derive(Clone, Debug, PartialEq)]
struct Standing {
    tabs: Vec<(Option<String>, Vec<String>)>,
    front: usize,
    keyboards: Vec<String>,
}

fn standing(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Standing {
    let held = sessions_by_pane(cx, view);
    let by_session = |pane: &PaneId| held.get(pane).cloned().unwrap_or_else(|| "-".to_string());
    let rows = stack_rows(cx, view);
    let (front, focused): (usize, Vec<PaneId>) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.tabs.iter().map(|tab| tab.focused).collect::<Vec<PaneId>>())
    });
    Standing {
        tabs: rows.iter().map(|(name, panes)| (name.clone(), panes.iter().map(&by_session).collect::<Vec<String>>())).collect(),
        front,
        keyboards: focused.iter().map(&by_session).collect(),
    }
}

/// The layouts that the window keeps, the one from before among them.
fn kept_layouts(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<named::Layout> {
    cx.update(|cx| view.read(cx).layouts.list.clone())
}

/// The names of the layouts that a person made, in the order they were made.
fn kept_names(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    kept_layouts(cx, view).into_iter().filter(|layout| !layout.automatic).map(|layout| layout.name).collect()
}

/// The two stacks are of one project and the tab with the shell is of another, as the person's folders would have it.
fn in_projects(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    act(cx, handle, view, |ws, _, _| {
        for (tab, root) in ws.tabs.iter_mut().zip([APP, APP, DOCS]) {
            tab.kept_with = Some(PathBuf::from(root));
        }
    });
}

/// The tab of a comparison is of the project of the panes in it, as every tab is that holds the panes of a folder. A stand-in pane has no folder, so that tab is kept with the project by hand.
fn compare_tab_in_its_project(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    act(cx, handle, view, |ws, _, _| {
        let at = ws.active;
        ws.tabs[at].kept_with = Some(PathBuf::from(APP));
    });
}

/// A row of the page of layouts is picked, as the page does it.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, row: named::Pick) {
    act(cx, handle, view, |ws, window, cx| ws.layout_picked(row, window, cx));
}

/// How many panes of the layout `name` (the one from before when there is none) have no open Thread of the same session in the window now.
fn not_open(cx: &mut TestAppContext, view: &Entity<Workspace>, name: Option<&str>) -> usize {
    cx.update(|cx| {
        let ws = view.read(cx);
        let layout = match name {
            Some(name) => named::find_named(&ws.layouts.list, APP, name),
            None => named::previous(&ws.layouts.list, APP),
        }
        .expect("the window keeps that layout");
        named::plan(layout, &ws.layout_live(&ws.layout_places(APP), cx)).missing.len()
    })
}

#[gpui_kit::test]
fn a_window_closed_in_the_middle_of_a_comparison_after_an_early_wake_keeps_its_named_layouts_and_every_tab_keyboard_and_order_through_layouts_and_new_comparisons(cx: &mut TestAppContext) {
    let _noon = at_noon();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("sleep-layouts-restart");
    let _places = reading_file::use_test_dir("sleep-layouts-restart");
    let list = the_sessions();
    let (_guard, handle, view) = window_of_stacks(cx, list.clone());
    let _fresh = Fresh::file();
    let _looking = Looking::now();
    // No server is there: a word that a Thread says counts as sent when the link is pretended up, so that anything that went out by itself is seen.
    let _link = crate::terminal::pretend_link_up();
    ChatView::forget_told();
    look(cx, &view);
    in_projects(cx, handle, &view);
    let session = |n: usize| list[n - 1].id.clone();

    // Four sessions sleep until their agents need the person, and each is taken up by a Thread that has said twenty turns, is at work and has words in its field: two stacks of two, and a tab with a shell.
    for past in &list {
        put_to_sleep(cx, handle, &view, past, None);
    }
    for (pane, past) in (1..).zip(&list) {
        thread_in(cx, handle, &view, pane, &past.id);
        tell(cx, &view, pane, &lived(TURNS));
        at_work(cx, &view, pane, &past.id);
        type_words(cx, handle, &view, pane, &format!("words {pane}"));
    }
    assert!(list.iter().all(asleep), "taking a session up does not wake it");
    let mut words: Vec<String> = (1..=4).map(|pane| format!("words {pane}")).collect();
    let start = standing(cx, &view);
    assert_eq!(
        start.tabs,
        vec![
            (Some("solo".to_string()), vec![session(1), session(2)]),
            (Some("pair".to_string()), vec![session(3), session(4)]),
            (Some("docs".to_string()), vec!["-".to_string()]),
        ],
        "two stacks of two Threads, and a tab with a shell",
    );

    // The person keeps the tabs of the project as they stand, moves the fourth Thread to the first stack and keeps that too, and goes back to the first layout. Going back leaves "the layout from before".
    pick(cx, handle, &view, named::Pick::Save("home".to_string()));
    let solo = tab_numbers(cx, &view)[0];
    act(cx, handle, &view, |ws, window, cx| ws.move_pane_picked(4, solo, window, cx));
    let wide = standing(cx, &view);
    assert_ne!(wide.tabs, start.tabs, "the fourth Thread went to the first stack");
    pick(cx, handle, &view, named::Pick::Save("wide".to_string()));
    assert_eq!(kept_names(cx, &view), ["home", "wide"], "both layouts are kept, in the order they were made");
    pick(cx, handle, &view, named::Pick::Switch("home".to_string()));
    assert_eq!(standing(cx, &view), start, "the first layout puts every Thread in its stack and every keyboard where it was when the layout was kept");

    // The keyboard of the second stack is in its second Thread; this is how the tabs stand when the first comparison begins.
    act(cx, handle, &view, |ws, _, _| ws.tabs[1].focused = 4);
    let stood = standing(cx, &view);
    assert_eq!(stood.tabs, start.tabs, "the stacks are as they were");
    assert_eq!(stood.keyboards[1], session(4), "the keyboard of the second stack is in its second Thread");
    let focused_before: Vec<PaneId> = cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect());

    // The first Thread of each stack is shown beside the other, and the agent of the third session asks while they are: it is back, once, for its question.
    wait(cx, Duration::from_secs(60));
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    assert!(comparing(cx, &view), "the two panes are side by side");
    let woke = the_question_comes(cx, handle, &view, &list, "while compared");
    type_words(cx, handle, &view, 3, " more");
    words[2] = "words 3 more".to_string();

    // The window is closed in the middle of the comparison, as a close does it: the words that a pause has not written are written, and what is written has every tab as the end of the comparison would
    // leave it, each with its keyboard, and the layouts that the person made.
    cx.update(|cx| view.update(cx, |ws, cx| ws.keep_drafts(cx)));
    let state = cx.update(|cx| view.read(cx).state(cx));
    let written: Vec<(Option<String>, Vec<u32>)> = state.tabs.iter().map(|tab| (tab.name.clone(), leaves_saved(&tab.root))).collect();
    assert_eq!(
        written,
        vec![(Some("solo".to_string()), vec![1, 2]), (Some("pair".to_string()), vec![3, 4]), (Some("docs".to_string()), vec![5])],
        "what is written in the middle of the comparison has each Thread in its own stack",
    );
    assert_eq!(state.tabs.iter().map(|tab| tab.focused).collect::<Vec<_>>(), focused_before, "and the keyboard of every tab where it was");
    assert_eq!(state.active, stood.front, "and the tab that was in front in front");
    assert_eq!(state.layouts, kept_layouts(cx, &view), "the layouts are written with the tabs");
    let layouts_written = state.layouts.clone();

    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    let ids: Vec<&str> = list.iter().map(|past| past.id.as_str()).collect();
    let _disk = crate::workspace::carry_on::sessions_on_disk(&ids);
    let (handle, view) = restarted(cx, state.clone(), list.clone());
    // A window of a new run has the layouts that the file holds from the moment it is made (`Workspace::new`); `restarted` makes it empty and gives it the tabs, so the layouts are given here.
    cx.update(|cx| view.update(cx, |ws, _| ws.layouts = crate::workspace::layouts::Kept::from_saved(&state, true)));
    let told = told_from_now_on(cx, &view);
    look(cx, &view);
    let made: Vec<PaneId> = list.iter().map(|past| pane_resuming(cx, &view, &past.id)).collect();
    for ((pane, past), number) in made.iter().zip(&list).zip(1..) {
        comes_up_again(cx, &view, *pane, number, &past.id);
    }
    quiet(cx, handle);

    // Every tab stands in its place in the row with its Threads in their order and its keyboard in the Thread that had it, and no comparison is brought back.
    assert!(!comparing(cx, &view), "a comparison is not brought back");
    assert_eq!(standing(cx, &view), stood, "the tabs, their Threads, their keyboards and the tab in front are as they were");
    let numbers = tab_numbers(cx, &view);
    let still_whole = |cx: &mut TestAppContext, asked: &[usize], woke: &[Stand], stage: &str| {
        assert!(each_pane_in_one_tab(cx, &view), "{stage}: each pane is in one tab and in no other");
        assert_eq!(cx.update(|cx| view.read(cx).panes.len()), 5, "{stage}: no pane was made or lost: the four Threads and the shell");
        assert_eq!(tab_numbers(cx, &view), numbers, "{stage}: no tab was made or lost");
        let fields: Vec<String> = made.iter().map(|pane| field_in(cx, &view, *pane)).collect();
        assert_eq!(fields, words, "{stage}: the words in every field are where they were");
        only_the_askers_are_back(&list, asked, woke, stage);
        assert!(said_in_words().is_empty(), "{stage}: nothing was said to an agent by itself: {:?}", said_in_words());
    };
    still_whole(cx, &[2], &woke, "after the restart");
    assert!(back_lines(&told).is_empty(), "nothing is said to be back: {:?}", back_lines(&told));

    // The layouts are the ones that were written, and each finds its Threads again by their sessions, though the panes are numbered again.
    assert_eq!(kept_layouts(cx, &view), layouts_written, "the layouts of the project, and the one from before, are as they were written");
    assert_eq!(kept_names(cx, &view), ["home", "wide"], "and the person's own are in the order they were made");
    for name in [Some("home"), Some("wide"), None] {
        assert_eq!(not_open(cx, &view, name), 0, "every Thread of the layout {name:?} is found again by its session");
    }

    // Going back is the layout from before: the stacks with the fourth Thread in the first, which the first window left when it went back to the first layout. Going back again is the tabs as they were.
    pick(cx, handle, &view, named::Pick::Undo);
    assert_eq!(standing(cx, &view), wide, "going back puts every Thread, keyboard and tab where the layout from before had them");
    still_whole(cx, &[2], &woke, "after going back");
    pick(cx, handle, &view, named::Pick::Undo);
    assert_eq!(standing(cx, &view), stood, "going back again puts every tab, Thread and keyboard where the window was closed");
    still_whole(cx, &[2], &woke, "after going back again");

    // A comparison begun in this window: the agent of the fourth session asks while it goes on, and the person picks the layout with the fourth Thread in the first stack. The comparison ends first, its panes
    // go home, and the layout is put over the tabs; going back then has the tabs as they were before the comparison.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(made[0], made[2], window, cx));
    assert!(comparing(cx, &view), "the first Thread of each stack is shown beside the other again");
    compare_tab_in_its_project(cx, handle, &view);
    at_work(cx, &view, made[3], &list[3].id);
    asks(cx, handle, &view, made[3]);
    let woke_two = vec![woke[0], stand(&list[3])];
    only_the_askers_are_back(&list, &[2, 3], &woke_two, "while compared again");
    assert!(said_in_words().is_empty(), "nothing was said to an agent by itself: {:?}", said_in_words());
    pick(cx, handle, &view, named::Pick::Switch("wide".to_string()));
    assert!(!comparing(cx, &view), "picking a layout ends the comparison");
    assert_eq!(standing(cx, &view), wide, "the layout is put over the tabs that the panes went home to");
    still_whole(cx, &[2, 3], &woke_two, "after the layout was picked while compared");
    pick(cx, handle, &view, named::Pick::Undo);
    assert_eq!(standing(cx, &view), stood, "going back has every tab, Thread and keyboard as they were before the comparison");
    still_whole(cx, &[2, 3], &woke_two, "after going back from the layout that ended a comparison");

    // Another comparison, of the second Thread of each stack, ends on its own: the panes go home to the stacks they came from, each tab with its keyboard.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(made[1], made[3], window, cx));
    assert!(comparing(cx, &view), "the second Thread of each stack is shown beside the other");
    let ended = act(cx, handle, &view, |ws, window, cx| ws.end_compare(window, cx));
    assert!(ended, "the comparison that was on is ended");
    assert!(!comparing(cx, &view), "and none is on");
    assert_eq!(standing(cx, &view), stood, "the panes are back in the stacks they came from, in their order, each tab with its keyboard");
    still_whole(cx, &[2, 3], &woke_two, "after the second comparison");

    // The layouts by name still work, and each puts the tabs as it kept them.
    pick(cx, handle, &view, named::Pick::Switch("wide".to_string()));
    assert_eq!(standing(cx, &view), wide, "the layout with the fourth Thread in the first stack is put back by name");
    still_whole(cx, &[2, 3], &woke_two, "after the layout 'wide'");
    pick(cx, handle, &view, named::Pick::Switch("home".to_string()));
    assert_eq!(standing(cx, &view), start, "the first layout is put back by name, with the keyboards it kept");
    still_whole(cx, &[2, 3], &woke_two, "after the layout 'home'");
    assert!(back_lines(&told).is_empty(), "still nothing is said to be back: {:?}", back_lines(&told));
}
