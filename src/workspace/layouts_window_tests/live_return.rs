//! Two named layouts, two stacks that are compared, and the screen of the window that goes in the middle of the comparison, in windows of GPUI's test platform with stand-in panes: nothing is started, no
//! agent is run and no file is written. The Threads are told what an agent would tell, long enough to be read well away from both ends, and what they say late (an answer after the panes were moved, one after
//! the screen went) is told the way the pump of a pane tells it. What is looked at is what a person would find once it is over, at each step: every pane is the very pane it was (the same terminal), each Thread
//! has the words in its field and is read at the message where it was read, a shell is read where it was, the keyboard is where the layout or the comparison says (and in the pane's own field, which is
//! GPUI's focus and not only the window's idea of it), no session is in two panes, and the window is whole on the screen that is left. `rejoin.rs` and `screens.rs` ask these of one step each; the layouts,
//! the comparison and the screen going are put together here. No test here pins a word, a size or a colour of the window.

use super::rejoin::{each_pane_in_one_tab, no_session_twice, words_in};
use super::screens::{reach_past, window_size};
use super::*;
use crate::chat::{AskKind, Event, How, Item, PreviewRow};

/// How many turns each Thread of the scene has said: three items each, so that a reader can stand well away from both ends of it.
const TURNS: usize = 20;

/// The items that the two Threads are read at when the scene is made, as the list is put (`read_at_for_test`): far from each other, and far from both ends.
const FIRST_READ: usize = 22;
const SECOND_READ: usize = 37;

/// What the person said in the turn `n`.
fn asked(n: usize) -> String {
    format!("message {n}")
}

/// What the agent answered in the turn `n`.
fn answered(n: usize) -> String {
    format!("Answer {n}: what was found in the files, in a few words.")
}

/// `count` turns as a window hears them from the turn `from` on: a message of the person, a short answer and the end of the turn.
fn turns(from: usize, count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in from..from + count {
        said.push(Event::User { text: asked(n), queued: false, files: Vec::new() });
        said.push(Event::Said { text: answered(n), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// `count` answers of the agent from the turn `from` on, with no message of the person: that one takes a reader to the end of the Thread, and an answer that comes late does not.
fn answers(from: usize, count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in from..from + count {
        said.push(Event::Said { text: answered(n), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// What the program of `pane` tells, as the pump of the pane does it: the events, and the one `notify` that ends a batch of them (a batch that is only heard leaves the list as it was).
fn tell(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The Thread in `pane` is read away from its end: its list stands at `item`, as for a reader who went back to a message by hand.
fn read_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, item: usize) {
    let chat = cx.update(|cx| view.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.read_at_for_test(item, cx)));
    settle(cx, handle);
}

/// The item at the top of the list of the Thread in `pane` when it is read away from its end, and none when its end is in sight, as the last frame that was drawn has it.
fn at_top(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().and_then(|chat| chat.read(cx).reading_place(cx)))
}

/// Whether a Thread that is read at `now` is read where it was read at `then`: the same message, or the one next to it that the edge of a row may show. A Thread that is not read away from
/// its end is read nowhere, which is no place that was kept.
fn read_near(now: Option<usize>, then: Option<usize>) -> bool {
    matches!((now, then), (Some(now), Some(then)) if now.abs_diff(then) <= 1)
}

/// Whether the keyboard is in `pane` as GPUI has it: in the field of its Thread, or on its screen.
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> bool {
    act(cx, handle, view, |ws, window, cx| ws.panes.get(&pane).is_some_and(|held| held.holds_keyboard(window, cx)))
}

/// The monitor that the window stands on is unplugged, and another screen is left: the system has not said yet where the window went.
fn unplug_own_screen(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.simulate_display_added(gpui_kit::DisplayId::new(3), None);
    let own = cx.update_window(handle, |_, window, cx| window.display(cx).map(|display| display.id())).expect("the window is open").expect("the window is on a screen");
    cx.simulate_display_removed(own);
    settle(cx, handle);
}

/// What did not hold, said together at the end of a scene: one run tells which steps failed and not only the first.
#[derive(Default)]
struct Gaps(Vec<String>);

impl Gaps {
    fn that(&mut self, held: bool, step: &str, what: impl FnOnce() -> String) {
        if !held {
            self.0.push(format!("{step}: {}", what()));
        }
    }

    fn end(self) {
        assert!(self.0.is_empty(), "{}", self.0.join("\n"));
    }
}

/// The scene, as it stood when the comparison began, for each step to be asked against.
struct Stage {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    /// The tabs as the layout `desk` keeps them (the Threads in a stack each), which is how they stand when the scene is made, and as `travel` keeps them (the Threads side by side in the first tab).
    desk: Vec<(Option<String>, Vec<PaneId>)>,
    travel: Vec<(Option<String>, Vec<PaneId>)>,
    /// The numbers of the tabs in the order of the row, as the tabs stand when the scene is made, which is the order that the end of a comparison gives them back in.
    ids: Vec<u64>,
    panes: Vec<(PaneId, u64)>,
    /// How far up the two shells, the third pane of each stack, are read, and how many lines tall each was then: a shell is read up from its foot, so that a place is only the same where the height is.
    shells: [usize; 2],
    grids: [usize; 2],
    /// Where the Threads of panes 2 and 5 are read, as their frames have it: the first in the tab in front, the second once its tab was shown.
    reads: [Option<usize>; 2],
}

/// Whether the tabs numbered `now` are the tabs numbered `then`, in whatever order: a layout that is picked makes each of its tabs in the open tab that holds most of its panes (the tab keeps its number, and what
/// hangs on it), which can give the numbers another order in the row and never other numbers. No tab is made or lost for it.
fn same_tabs(now: &[u64], then: &[u64]) -> bool {
    let (mut now, mut then) = (now.to_vec(), then.to_vec());
    now.sort_unstable();
    then.sort_unstable();
    now == then
}

/// Two stacks of three panes and a tab of one pane. The second pane of each stack is a Thread that has said twenty turns and has words in its field, and the third is a shell that is read a few lines
/// up. Two layouts are kept on two screens: `desk` on the screen of a monitor that is plugged in beside the one that is built in, with a Thread in each stack, and `travel` on the built-in screen, with the two Threads
/// side by side in the first tab. The tabs stand as `desk` has them, with the keyboard in the first Thread, and each Thread and each shell is read away from its end where its stack shows it.
fn stage(cx: &mut TestAppContext) -> Stage {
    let (guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5, 6], None), ("docs", &[7], None)], 0, false);
    for pane in [2, 5] {
        make_thread(cx, handle, &view, pane, pane);
        tell(cx, &view, pane, &turns(0, TURNS));
        type_in(cx, handle, &view, pane, &format!("words in {pane}"));
    }
    let items = cx.update(|cx| view.read(cx).panes[&2].terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    assert!(items >= 3 * TURNS, "the Thread has said what it was told: {items} items");
    let panes = identity(cx, &view);

    cx.simulate_display_added(gpui_kit::DisplayId::new(2), None);
    act(cx, handle, &view, |ws, window, cx| {
        ws.active = 0;
        ws.tabs[0].focused = 2;
        ws.tabs[1].focused = 5;
        ws.window_state = Some(WindowState { x: 1512.0, y: 0.0, width: 2400.0, height: 1300.0, maximized: false });
        ws.focus_current(window, cx);
    });
    pick(cx, handle, &view, "desk");
    let desk = tabs(cx, &view);
    assert_eq!(named::counts(&kept_layouts(cx, &view)[0]), (3, 7), "the layout has the three tabs and their seven panes");

    let (solo, pair) = (tab_id(cx, &view, "solo"), tab_id(cx, &view, "pair"));
    act(cx, handle, &view, |ws, window, cx| {
        ws.move_pane_picked(5, solo, window, cx);
        ws.move_pane_picked(1, pair, window, cx);
        ws.move_pane_picked(3, pair, window, cx);
        ws.active = 0;
        ws.tabs[0].focused = 5;
        ws.window_state = Some(WindowState { x: 0.0, y: 38.0, width: 1200.0, height: 800.0, maximized: false });
        ws.focus_current(window, cx);
    });
    let arranged = tabs(cx, &view);
    assert_eq!(arranged[0].1.len(), 2, "the two Threads are side by side in the first tab: {arranged:?}");
    pick(cx, handle, &view, "travel");
    let travel = tabs(cx, &view);
    assert_eq!(named::counts(&kept_layouts(cx, &view)[1]), (3, 7));

    pick(cx, handle, &view, "desk");
    assert_eq!(tabs(cx, &view), desk, "the first layout puts the tabs back as it kept them");
    assert_eq!(front(cx, &view), (0, 2), "with the keyboard in the pane that had it");
    assert_eq!(identity(cx, &view), panes, "and no pane was started, closed or made again");

    // Each Thread and each shell is read away from its end where its stack shows it: the first stack in the tab in front, the second once its tab was shown. A shell that was read before its tab was drawn would
    // be given the height of its pane by the first frame, and no longer be read where it was.
    read_at(cx, handle, &view, 2, FIRST_READ);
    let first = at_top(cx, &view, 2);
    let first_shell = read_up(cx, &view, 3);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    read_at(cx, handle, &view, 5, SECOND_READ);
    let second = at_top(cx, &view, 5);
    let second_shell = read_up(cx, &view, 6);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx, handle);
    assert!(first.is_some() && second.is_some(), "each Thread is read away from its end, and says where: {first:?} {second:?}");
    let shells = [first_shell, second_shell];
    assert!(shells.iter().all(|read| *read > 0), "the shells are read a few lines up: {shells:?}");
    assert_eq!(front(cx, &view), (0, 2), "the tab that was in front is in front again, with the keyboard in the Thread of its stack");
    let grids = [shell_rows(cx, &view, 3), shell_rows(cx, &view, 6)];
    let ids = tab_ids(cx, &view);
    Stage { _guard: guard, handle, view, desk, travel, ids, panes, shells, grids, reads: [first, second] }
}

/// What no layout, no comparison and no screen may change, asked at `step`; what does not hold is put in `gaps`. `drawn` are the Threads that stand in the window now, each with its place in `stage.reads`:
/// a Thread that is not drawn says nothing of where it is read.
fn as_it_was(gaps: &mut Gaps, step: &str, cx: &mut TestAppContext, stage: &Stage, drawn: &[(PaneId, usize)]) {
    let view = &stage.view;
    let panes = identity(cx, view);
    gaps.that(panes == stage.panes, step, || format!("a pane was started, closed or made again: {panes:?}"));
    let words = words_in(cx, view, &[2, 5]);
    gaps.that(words == ["words in 2", "words in 5"], step, || format!("the words in the fields are {words:?}"));
    let shells = [place_read(cx, view, 3), place_read(cx, view, 6)];
    gaps.that(shells == stage.shells, step, || {
        let grids = [shell_rows(cx, view, 3), shell_rows(cx, view, 6)];
        format!("the shells are read at {shells:?} lines up of {grids:?} lines, and were read at {:?} lines up of {:?}", stage.shells, stage.grids)
    });
    gaps.that(no_session_twice(cx, view), step, || "a session is in two panes".to_string());
    gaps.that(each_pane_in_one_tab(cx, view), step, || "a pane is in no tab, or in two".to_string());
    for (pane, which) in drawn {
        let now = at_top(cx, view, *pane);
        gaps.that(read_near(now, stage.reads[*which]), step, || format!("the Thread in pane {pane} is read at {now:?}, and was read at {:?}", stage.reads[*which]));
    }
}

/// The window is whole on the screen it is on, which is what is left of the screens: it reaches no further than the right edge and the foot of it, and is not below the least it works at.
fn whole_on_the_screen(gaps: &mut Gaps, step: &str, cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let (right, foot) = reach_past(cx, handle);
    gaps.that(right <= 0.5 && foot <= 0.5, step, || format!("the window reaches {right} points past the right edge and {foot} past the foot of its screen"));
    let (width, height) = window_size(cx, handle);
    gaps.that(width >= 560.0 && height >= 360.0, step, || format!("the window is {width} x {height}, below the least it works at"));
}

#[gpui_kit::test]
fn two_layouts_picked_one_after_the_other_in_a_comparison_whose_screen_went_put_both_stacks_back_as_they_were(cx: &mut TestAppContext) {
    let stage = stage(cx);
    let (handle, view) = (stage.handle, stage.view.clone());
    let mut gaps = Gaps::default();

    // A Thread of each stack, side by side. The keyboard is in the first.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(2, 5, window, cx));
    settle(cx, handle);
    gaps.that(compare_on(cx, &view), "side by side", || "the two Threads are not compared".to_string());
    let compared = tabs(cx, &view);
    let (at, keys) = front(cx, &view);
    gaps.that(compared[at].1 == [2, 5] && keys == 2, "side by side", || format!("the comparison is not in front with the keyboard in its first pane: {compared:?} at {at}, keyboard in {keys}"));
    gaps.that(keyboard_in(cx, handle, &view, 2), "side by side", || "the keyboard is not in the field of the first Thread".to_string());
    as_it_was(&mut gaps, "side by side", cx, &stage, &[(2, 0), (5, 1)]);

    // The agent of the second answers while they are side by side: nothing moves a reader and nothing takes the keyboard.
    tell(cx, &view, 5, &answers(TURNS, 2));
    settle(cx, handle);
    as_it_was(&mut gaps, "a late answer of the second", cx, &stage, &[(2, 0), (5, 1)]);
    gaps.that(keyboard_in(cx, handle, &view, 2), "a late answer of the second", || "the keyboard left the first Thread".to_string());

    // The screen goes: the comparison stays as it is.
    unplug_own_screen(cx, handle);
    gaps.that(compare_on(cx, &view), "the screen went", || "the comparison ended".to_string());
    let now = tabs(cx, &view);
    gaps.that(now == compared, "the screen went", || format!("the tabs moved: {now:?} for {compared:?}"));
    as_it_was(&mut gaps, "the screen went", cx, &stage, &[(2, 0), (5, 1)]);
    gaps.that(keyboard_in(cx, handle, &view, 2), "the screen went", || "the keyboard left the first Thread".to_string());

    // The answer of the first comes after that of the second, though it began first.
    tell(cx, &view, 2, &answers(TURNS, 1));
    settle(cx, handle);
    as_it_was(&mut gaps, "a late answer of the first", cx, &stage, &[(2, 0), (5, 1)]);

    // The layout `travel` is picked on the page of the comparison: it ends, and the layout is put over the tabs as they are at home. The window is made whole on the screen that is left.
    pick(cx, handle, &view, "travel");
    gaps.that(!compare_on(cx, &view), "travel", || "the comparison is still on".to_string());
    let now = tabs(cx, &view);
    gaps.that(now == stage.travel, "travel", || format!("the tabs are {now:?}, and the layout kept {:?}", stage.travel));
    let ids = tab_ids(cx, &view);
    gaps.that(same_tabs(&ids, &stage.ids), "travel", || format!("a tab was made or lost: {ids:?} for {:?}", stage.ids));
    let held = front(cx, &view);
    gaps.that(held == (0, 5), "travel", || format!("the keyboard is in {held:?}, and the layout kept it in pane 5 of the first tab"));
    gaps.that(keyboard_in(cx, handle, &view, 5), "travel", || "the keyboard is not in the field of the Thread that had it".to_string());
    as_it_was(&mut gaps, "travel", cx, &stage, &[(2, 0), (5, 1)]);
    whole_on_the_screen(&mut gaps, "travel", cx, handle);

    // The layout of the desk is picked again: the Threads are in a stack each as they were, and the one that was left behind in the other stack is read where it was when its tab is shown.
    pick(cx, handle, &view, "desk");
    let now = tabs(cx, &view);
    gaps.that(now == stage.desk, "the desk", || format!("the tabs are {now:?}, and the layout kept {:?}", stage.desk));
    let ids = tab_ids(cx, &view);
    gaps.that(same_tabs(&ids, &stage.ids), "the desk", || format!("a tab was made or lost: {ids:?} for {:?}", stage.ids));
    let held = front(cx, &view);
    gaps.that(held == (0, 2), "the desk", || format!("the keyboard is in {held:?}, and the layout kept it in pane 2 of the first tab"));
    gaps.that(keyboard_in(cx, handle, &view, 2), "the desk", || "the keyboard is not in the field of the Thread that had it".to_string());
    as_it_was(&mut gaps, "the desk", cx, &stage, &[(2, 0)]);
    whole_on_the_screen(&mut gaps, "the desk", cx, handle);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    as_it_was(&mut gaps, "the second stack shown", cx, &stage, &[(5, 1)]);
    gaps.that(keyboard_in(cx, handle, &view, 5), "the second stack shown", || "the keyboard is not in the Thread of the tab that was shown".to_string());
    gaps.end();
}

#[gpui_kit::test]
fn a_screen_that_goes_while_two_stacks_are_compared_changes_nothing_and_the_end_returns_both_with_their_words_and_places(cx: &mut TestAppContext) {
    let stage = stage(cx);
    let (handle, view) = (stage.handle, stage.view.clone());
    let mut gaps = Gaps::default();

    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(2, 5, window, cx));
    settle(cx, handle);
    gaps.that(compare_on(cx, &view), "side by side", || "the two Threads are not compared".to_string());
    // The two began a turn each, the second ends first, the screen goes, and the first ends after it.
    tell(cx, &view, 2, &[Event::Started]);
    tell(cx, &view, 5, &[Event::Started]);
    tell(cx, &view, 5, &answers(TURNS, 1));
    settle(cx, handle);
    unplug_own_screen(cx, handle);
    tell(cx, &view, 2, &answers(TURNS, 1));
    settle(cx, handle);
    gaps.that(compare_on(cx, &view), "the screen went", || "the comparison ended".to_string());
    as_it_was(&mut gaps, "the screen went", cx, &stage, &[(2, 0), (5, 1)]);
    gaps.that(keyboard_in(cx, handle, &view, 2), "the screen went", || "the keyboard left the first Thread".to_string());

    // The person puts them back: every pane is in the stack it came from, as it stood.
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });
    settle(cx, handle);
    gaps.that(!compare_on(cx, &view), "home", || "the comparison is still on".to_string());
    let now = tabs(cx, &view);
    gaps.that(now == stage.desk, "home", || format!("the tabs are {now:?}, and they stood as {:?}", stage.desk));
    let ids = tab_ids(cx, &view);
    gaps.that(ids == stage.ids, "home", || format!("a tab was made or lost: {ids:?} for {:?}", stage.ids));
    let held = front(cx, &view);
    gaps.that(held == (0, 2), "home", || format!("the keyboard is in {held:?}, and it was in pane 2 of the first tab"));
    gaps.that(keyboard_in(cx, handle, &view, 2), "home", || "the keyboard is not in the field of the Thread that had it".to_string());
    as_it_was(&mut gaps, "home", cx, &stage, &[(2, 0)]);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    as_it_was(&mut gaps, "home, the second stack shown", cx, &stage, &[(5, 1)]);
    gaps.end();
}

#[gpui_kit::test]
fn closing_a_neighbour_during_comparison_returns_both_readers_to_their_stacks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5], None)], 0, false);
    let ids = tab_ids(cx, &view);
    let mut places = Vec::new();
    for (tab, pane, item) in [(0, 1, FIRST_READ), (1, 4, SECOND_READ)] {
        act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(tab, window, cx));
        make_thread(cx, handle, &view, pane, pane);
        tell(cx, &view, pane, &turns(0, TURNS));
        type_in(cx, handle, &view, pane, &format!("draft {pane}"));
        read_at(cx, handle, &view, pane, item);
        places.push(at_top(cx, &view, pane).expect("the reader is away from the end"));
    }
    let mut panes = identity(cx, &view);
    panes.retain(|(id, _)| *id != 2);
    act(cx, handle, &view, |ws, window, cx| {
        ws.select_tab_at(0, window, cx);
        ws.begin_compare(1, 4, window, cx);
    });
    settle(cx, handle);
    assert!(compare_on(cx, &view));
    act(cx, handle, &view, |ws, window, cx| ws.request_close_pane(2, false, window, cx));
    settle(cx, handle);
    assert_eq!(identity(cx, &view), panes);
    act(cx, handle, &view, |ws, window, cx| assert!(ws.end_compare(window, cx)));
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), named_tabs(&[("solo", &[1, 3]), ("pair", &[4, 5])]));
    assert_eq!(tab_ids(cx, &view), ids);
    assert_eq!(identity(cx, &view), panes);
    assert!(no_session_twice(cx, &view) && each_pane_in_one_tab(cx, &view));
    assert_eq!(words_in(cx, &view, &[1, 4]), ["draft 1", "draft 4"]);
    assert_eq!(front(cx, &view), (0, 1));
    assert_eq!(at_top(cx, &view, 1), Some(places[0]));
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    assert_eq!(at_top(cx, &view, 4), Some(places[1]));
}

// A comparison has no project of its own: its tab is of the project of the pane that stands first in it, and the tab that is in front again when it ends is the one that was in front when it began,
// which can be another project's. The page of the layouts is of the first, so what it lists is what is picked or kept, and not what is found under the other.
#[gpui_kit::test]
fn a_layout_picked_or_kept_on_the_page_of_a_comparison_is_of_the_project_the_page_lists(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5], None), ("docs", &[6], Some("/p/docs"))], 0, false);
    // The tabs that no project holds are kept under a name while the first of them is in front.
    let (project, other) = cx.update(|cx| (view.read(cx).layout_project(0), view.read(cx).layout_project(2)));
    assert_eq!(other, "/p/docs", "the third tab is kept with a project");
    assert_ne!(project, other, "and the first two are of another");
    pick(cx, handle, &view, "home");
    let home = tabs(cx, &view);
    let kept = kept_layouts(cx, &view);
    assert_eq!((kept.len(), kept[0].project.as_str()), (1, project.as_str()), "the layout is of the project of the tab that was in front");
    assert_eq!(named::counts(&kept[0]), (2, 5), "two tabs and their five panes: the tab of the other project is not in it");

    // A pane is moved by hand, so that there is something to put back. The tab of the other project is in front, and two panes of the others are compared.
    let (pair, docs) = (tab_id(cx, &view, "pair"), place_of(cx, &view, "docs"));
    act(cx, handle, &view, |ws, window, cx| ws.move_pane_picked(3, pair, window, cx));
    assert_ne!(tabs(cx, &view), home, "a pane was moved");
    act(cx, handle, &view, |ws, window, cx| {
        ws.active = docs;
        ws.begin_compare(1, 4, window, cx);
    });
    assert!(compare_on(cx, &view), "the two panes are side by side");
    let (page, back) = cx.update(|cx| {
        let ws = view.read(cx);
        let back = ws.tabs.iter().position(|tab| tab.name.as_deref() == Some("docs")).expect("the tab of the other project is there");
        (ws.layout_project(ws.active), ws.layout_project(back))
    });
    assert_eq!((page.as_str(), back.as_str()), (project.as_str(), other.as_str()), "the comparison is of the project of the first panes, and the tab that is in front when it ends is of another");

    pick(cx, handle, &view, "home");
    assert!(!compare_on(cx, &view), "the comparison is over");
    assert_eq!(tabs(cx, &view), home, "the layout that the page listed is put over the tabs of its project, though the tab of another project is in front again");
    assert_eq!(kept_layouts(cx, &view).len(), 1, "and no layout was made for the other project");

    // The same page keeps tabs under a name: the layout is of the project the page was opened for.
    act(cx, handle, &view, |ws, window, cx| {
        ws.active = docs;
        ws.begin_compare(1, 4, window, cx);
    });
    assert!(compare_on(cx, &view));
    pick(cx, handle, &view, "again");
    assert!(!compare_on(cx, &view), "the comparison is over");
    let kept = kept_layouts(cx, &view);
    let again = kept.iter().find(|layout| layout.name == "again").expect("the layout was kept");
    assert_eq!(again.project, project, "it is of the project of the page");
    assert_eq!(named::counts(again), (2, 5), "it holds the tabs of that project and their panes, as they are at home");
}

/// The agent of `pane` says that it is on its way (`ready` false) or up (`ready` true), with the session of the pane.
fn hello_of(pane: PaneId, ready: bool) -> Event {
    Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready, session: Some(format!("layouts-test-{pane}")) }
}

/// The rows that are read from the file of a session to stand while the session comes: the exchanges that the Thread will be told, as words and nothing else.
fn rows_read_first() -> Event {
    let rows = (0..TURNS).flat_map(|n| [PreviewRow { user: true, text: asked(n), at: None }, PreviewRow { user: false, text: answered(n), at: None }]).collect();
    Event::Preview { rows }
}

/// What a Thread that goes back to a session is told first: the agent is on its way, and the rows that were read from the file of the session.
fn first_of_a_load(pane: PaneId) -> Vec<Event> {
    vec![Event::Reset, hello_of(pane, false), rows_read_first()]
}

/// What the program of `pane` tells once it has the session: how much there is, the session, and that the agent is up. Each is a batch of its own, as the pump of a pane tells them.
fn the_session_comes(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    tell(cx, view, pane, &[Event::Loading { total: 3 * TURNS as u64 }]);
    tell(cx, view, pane, &turns(0, TURNS));
    tell(cx, view, pane, &[hello_of(pane, true), Event::Resumed { loaded: true, told: 0 }]);
}

/// The words of the session as a Thread that has it holds them: each said once, in the order they were said.
fn the_session() -> Vec<String> {
    (0..TURNS).flat_map(|n| [asked(n), answered(n)]).collect()
}

/// The words that the Thread in `pane` holds, in the order it holds them: the messages of the person and the answers of the agent, and no other row.
fn words_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let Some(log) = view.read(cx).panes[&pane].terminal.read(cx).chat() else { return Vec::new() };
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// What the item `at` of the Thread in `pane` says, where it is a message of the person or an answer.
fn words_at(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, at: usize) -> Option<String> {
    cx.update(|cx| match view.read(cx).panes[&pane].terminal.read(cx).chat()?.items.get(at)? {
        Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
        _ => None,
    })
}

/// Where in the Thread in `pane` the words `said` stand.
fn item_saying(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, said: &str) -> Option<usize> {
    cx.update(|cx| {
        let log = view.read(cx).panes[&pane].terminal.read(cx).chat()?;
        log.items.iter().position(|item| matches!(item, Item::User { text, .. } | Item::Said(text) if text == said))
    })
}

/// What the Thread in `pane` shows when its session is its own: the words of the session once and in the order they were said, and the reader at the message that `at` has for the pane.
fn is_the_session(gaps: &mut Gaps, step: &str, cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, at: &[(PaneId, String)]) {
    let words = words_of(cx, view, pane);
    gaps.that(words == the_session(), step, || format!("the Thread in pane {pane} holds {} words, and not the session once and in the order it was said", words.len()));
    let Some((_, said)) = at.iter().find(|(id, _)| *id == pane) else { return };
    let wanted = item_saying(cx, view, pane, said);
    let now = at_top(cx, view, pane);
    gaps.that(wanted.is_some() && read_near(now, wanted), step, || format!("the reader of pane {pane} is at item {now:?}, and the message they were at is item {wanted:?}"));
}

// Two Threads go back to a session each: the last rows of each are read from its file and stand while the session comes. The two stacks are put side by side, the session of the second comes
// before that of the first with a screen going between them, a read of the file that was slow says its rows again at last, and the two are put back. What each Thread shows is its session once,
// in the order it was said, and its reader is at the message they were at; no pane or tab is made or lost and no session is in two panes.
#[gpui_kit::test]
fn two_sessions_that_come_in_the_other_order_while_the_stacks_are_compared_leave_each_reader_at_their_message(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5, 6], None)], 0, false);
    for pane in [2, 5] {
        let terminal = cx.update(|cx| view.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.resumes(format!("layouts-test-{pane}"))));
        thread_that_heard(cx, handle, &view, pane, &first_of_a_load(pane));
    }
    // Each Thread is read away from the end of its rows, the second once its tab is shown.
    read_at(cx, handle, &view, 2, 12);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    read_at(cx, handle, &view, 5, 24);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx, handle);
    let start = (tabs(cx, &view), tab_ids(cx, &view), identity(cx, &view));

    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(2, 5, window, cx));
    settle(cx, handle);
    let mut gaps = Gaps::default();
    gaps.that(compare_on(cx, &view), "side by side", || "the two Threads are not compared".to_string());
    // The message that each reader is at as the two stand side by side, said in the words of the rows that stand now.
    let mut at: Vec<(PaneId, String)> = Vec::new();
    for pane in [2, 5] {
        match at_top(cx, &view, pane).and_then(|item| words_at(cx, &view, pane, item)) {
            Some(said) => at.push((pane, said)),
            None => gaps.that(false, "side by side", || format!("the Thread in pane {pane} is not read at a message of its rows")),
        }
    }

    // The session of the second comes first, the screen goes, and the session of the first comes after it.
    the_session_comes(cx, &view, 5);
    settle(cx, handle);
    is_the_session(&mut gaps, "the second came", cx, &view, 5, &at);
    unplug_own_screen(cx, handle);
    the_session_comes(cx, &view, 2);
    settle(cx, handle);
    // The read of the file that was slow, for the second, comes at last.
    tell(cx, &view, 5, &[rows_read_first()]);
    settle(cx, handle);
    gaps.that(compare_on(cx, &view), "the screen went", || "the comparison ended".to_string());
    for pane in [2, 5] {
        is_the_session(&mut gaps, "both came", cx, &view, pane, &at);
    }

    // The person puts them back.
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });
    settle(cx, handle);
    gaps.that(!compare_on(cx, &view), "home", || "the comparison is still on".to_string());
    let (now_tabs, now_ids, now_panes) = (tabs(cx, &view), tab_ids(cx, &view), identity(cx, &view));
    gaps.that(now_tabs == start.0 && now_ids == start.1, "home", || format!("the tabs are {now_tabs:?}, and they stood as {:?}", start.0));
    gaps.that(now_panes == start.2, "home", || format!("a pane was started, closed or made again: {now_panes:?}"));
    gaps.that(no_session_twice(cx, &view) && each_pane_in_one_tab(cx, &view), "home", || "a session is in two panes, or a pane is in no tab or in two".to_string());
    is_the_session(&mut gaps, "home", cx, &view, 2, &at);
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    is_the_session(&mut gaps, "home, the second stack shown", cx, &view, 5, &at);
    gaps.end();
}

/// The numbers of the questions that the agents of panes 2 and 5 ask: unusual ones, for the stores that every test of the binary shares.
const ASKED_FIRST: u64 = 8201;
const ASKED_SECOND: u64 = 8202;

/// A question of an agent that waits for the person: a card with two ways to answer.
fn a_question(id: u64) -> Event {
    Event::Ask { id, what: AskKind::Question, title: "Which parser?".into(), details: Vec::new(), offers: vec!["Hand-written".into(), "nom".into()], shape: crate::chat::Shape::default() }
}

/// The numbers of the questions that wait in the Thread in `pane` for an answer, in the order they were asked.
fn questions_waiting(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Vec<u64> {
    cx.update(|cx| {
        let Some(log) = view.read(cx).panes[&pane].terminal.read(cx).chat() else { return Vec::new() };
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Ask(ask) if ask.answer.is_none() => Some(ask.id),
                _ => None,
            })
            .collect()
    })
}

/// Whether the card of the question `id` is drawn in the window.
fn card_is_up(cx: &mut TestAppContext, handle: AnyWindowHandle, id: u64) -> bool {
    !spots(cx, handle, &format!("chat-ask-{id}")).is_empty()
}

// A question waits in the first of two Threads that are side by side, and the second is asked one in the very frame that the person puts the two back. Both fields hold words that were never sent and both Threads
// are read away from their ends: the questions do not take the keyboard from the words (a card never takes it from half a message), each stays in its own Thread once and unanswered, and the words and the places are
// the ones they were, in the tab that is in front and in the one that is shown after it.
#[gpui_kit::test]
fn a_question_that_waits_and_one_that_comes_as_the_comparison_ends_leave_both_fields_places_and_the_keyboard_as_they_were(cx: &mut TestAppContext) {
    let stage = stage(cx);
    let (handle, view) = (stage.handle, stage.view.clone());
    let mut gaps = Gaps::default();

    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(2, 5, window, cx));
    settle(cx, handle);
    gaps.that(compare_on(cx, &view), "side by side", || "the two Threads are not compared".to_string());

    // The agent of the first asks while the two are side by side: the card is up in it, the words in its field and the place it is read at are where they were, and the keyboard stays in its field.
    tell(cx, &view, 2, &[a_question(ASKED_FIRST)]);
    settle(cx, handle);
    gaps.that(card_is_up(cx, handle, ASKED_FIRST), "a question waits", || "the card of the question is not drawn".to_string());
    as_it_was(&mut gaps, "a question waits", cx, &stage, &[(2, 0), (5, 1)]);
    gaps.that(keyboard_in(cx, handle, &view, 2), "a question waits", || "the keyboard left the first Thread".to_string());

    // The agent of the second asks as the two are put back: nothing is drawn between the question and the move.
    act(cx, handle, &view, |ws, window, cx| {
        ws.panes[&5].terminal.update(cx, |terminal, cx| {
            terminal.hears(&[a_question(ASKED_SECOND)], cx);
            cx.notify();
        });
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });
    settle(cx, handle);
    gaps.that(!compare_on(cx, &view), "home", || "the comparison is still on".to_string());
    let now = tabs(cx, &view);
    gaps.that(now == stage.desk, "home", || format!("the tabs are {now:?}, and they stood as {:?}", stage.desk));
    let ids = tab_ids(cx, &view);
    gaps.that(ids == stage.ids, "home", || format!("a tab was made or lost: {ids:?} for {:?}", stage.ids));
    let held = front(cx, &view);
    gaps.that(held == (0, 2), "home", || format!("the keyboard is in {held:?}, and it was in pane 2 of the first tab"));
    gaps.that(keyboard_in(cx, handle, &view, 2) && !keyboard_in(cx, handle, &view, 5), "home", || "the keyboard is not in the Thread that had it, and only there".to_string());
    as_it_was(&mut gaps, "home", cx, &stage, &[(2, 0)]);
    gaps.that(card_is_up(cx, handle, ASKED_FIRST), "home", || "the question of the first Thread no longer waits in its card".to_string());
    gaps.that(!card_is_up(cx, handle, ASKED_SECOND), "home", || "the card of the second Thread is drawn, and its tab is not in front".to_string());
    let waiting = (questions_waiting(cx, &view, 2), questions_waiting(cx, &view, 5));
    gaps.that(waiting == (vec![ASKED_FIRST], vec![ASKED_SECOND]), "home", || format!("the questions that wait are {waiting:?}: one in each Thread, each asked once"));

    // The second stack is shown: its question waits in its card, and its words, its place and the keyboard are the Thread's own.
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    settle(cx, handle);
    as_it_was(&mut gaps, "home, the second stack shown", cx, &stage, &[(5, 1)]);
    gaps.that(card_is_up(cx, handle, ASKED_SECOND) && !card_is_up(cx, handle, ASKED_FIRST), "home, the second stack shown", || "the card of the second question is not the only one drawn".to_string());
    gaps.that(keyboard_in(cx, handle, &view, 5), "home, the second stack shown", || "the keyboard is not in the Thread of the tab that was shown".to_string());

    // The first stack is shown again: the question still waits, and the words and the place are as they were.
    act(cx, handle, &view, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx, handle);
    as_it_was(&mut gaps, "home again", cx, &stage, &[(2, 0)]);
    gaps.that(card_is_up(cx, handle, ASKED_FIRST) && !card_is_up(cx, handle, ASKED_SECOND), "home again", || "the card of the first question is not the only one drawn".to_string());
    gaps.end();
}
