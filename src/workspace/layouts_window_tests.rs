//! Named layouts (`layouts.rs`) and two panes of different tabs shown side by side (`compare_panes.rs`), in windows of GPUI's test platform with stand-in panes: a closed session, made-up shells, nothing
//! is started and no real agent is run. What is looked at is where the panes and the tabs are afterwards, that each pane is the very pane it was (the same terminal, the same words in its field, the same
//! reading place) and that nothing was closed or made for the change. How an arrangement is worked out is `named_layouts/tests.rs` and `compare/tests.rs`, without a window and with simulated screens.
//! No test here pins a word, a size or a colour of the window, and none of them says that the window looks right: that is for a native capture.

use super::door_tests::{quiet_workspace, tab_of};
use super::float_window_tests::run as act;
use super::plus_door_tests::right_press;
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::config::{TabsLayout, WindowState};
use crate::named_layouts as named;
use crate::palette::Command;
use crate::testkit::steps::settle;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};

mod live_return;
mod rejoin;
mod screens;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs `tabs` (a name, the panes of its row and the project it is kept with), the tab at `front` in front, the app's keys, and the tabs along the top or in the list at the side.
fn scene(cx: &mut TestAppContext, tabs: &[(&str, &[PaneId], Option<&str>)], front: usize, vertical: bool) -> Scene {
    let tabs: Vec<(String, Vec<PaneId>, Option<String>)> = tabs.iter().map(|(name, panes, project)| (name.to_string(), panes.to_vec(), project.map(str::to_string))).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = if vertical { TabsLayout::Vertical } else { TabsLayout::Horizontal };
        for (name, panes, project) in &tabs {
            tab_of(&mut ws, panes, name, window, cx);
            ws.tabs.last_mut().expect("the tab was just made").kept_with = project.as_ref().map(PathBuf::from);
        }
        ws.active = front;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The words are typed a letter at a time, as a hand does.
fn type_words(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    let keys: Vec<String> = words.to_lowercase().chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, handle, &keys.join(" "));
}

/// What the open palette says it lists, as a script reads it.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

fn is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette.is_some())
}

/// A command is run as a pick of the palette runs it, and the window draws what followed.
fn open_page(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    act(cx, handle, view, |ws, window, cx| ws.run_command(command, window, cx));
}

/// The tabs in the order of the row, each with its name and its panes.
fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(Option<String>, Vec<PaneId>)> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| (tab.name.clone(), tab.root.leaves())).collect())
}

fn named_tabs(list: &[(&str, &[PaneId])]) -> Vec<(Option<String>, Vec<PaneId>)> {
    list.iter().map(|(name, panes)| (Some(name.to_string()), panes.to_vec())).collect()
}

/// The numbers of the tabs, in the order of the row.
fn tab_ids(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<u64> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.id).collect())
}

fn tab_id(cx: &mut TestAppContext, view: &Entity<Workspace>, name: &str) -> u64 {
    cx.update(|cx| view.read(cx).tabs.iter().find(|tab| tab.name.as_deref() == Some(name)).map(|tab| tab.id)).unwrap_or_else(|| panic!("no tab is named {name}"))
}

fn place_of(cx: &mut TestAppContext, view: &Entity<Workspace>, name: &str) -> usize {
    cx.update(|cx| view.read(cx).tabs.iter().position(|tab| tab.name.as_deref() == Some(name))).unwrap_or_else(|| panic!("no tab is named {name}"))
}

/// The place in the row of the tab in front, and the pane that has the keyboard in it.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

/// Each pane of the window with the number of its terminal entity: a pane that was closed, started or made again is a different line, so what stays the same is the same programs.
fn identity(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(PaneId, u64)> {
    cx.update(|cx| {
        let mut all: Vec<(PaneId, u64)> = view.read(cx).panes.iter().map(|(id, pane)| (*id, pane.terminal.entity_id().as_u64())).collect();
        all.sort_unstable();
        all
    })
}

/// The layouts that a person made, in the order they were made, without the one that a switch keeps behind itself.
fn kept_layouts(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<named::Layout> {
    cx.update(|cx| view.read(cx).layouts.list.iter().filter(|layout| !layout.automatic).cloned().collect())
}

fn compare_on(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).compare_on().is_some())
}

/// What a program that began a conversation would have told, with the session of the pane `session_of`: a Thread is the same Thread in another pane when the session is the same.
fn conversation(pane: PaneId, session_of: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("layouts-test-{session_of}")) },
    ]
}

/// The pane shows a Thread with the session of the pane `session_of`.
fn make_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, session_of: PaneId) {
    thread_that_heard(cx, handle, view, pane, &conversation(pane, session_of));
}

/// The pane shows a Thread whose program has told `events`, before the view of the Thread is made, as a window that opens over a pane that has begun already finds it.
fn thread_that_heard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, events: &[crate::chat::Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    settle(cx, handle);
    act(cx, handle, view, |ws, window, cx| {
        if ws.panes[&pane].chat.is_none() {
            let terminal = ws.panes[&pane].terminal.clone();
            let theme = ws.theme;
            let chat = cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx));
            ws.panes.get_mut(&pane).expect("the pane is open").chat = Some(chat);
        }
    });
}

/// Words are typed in the field of the Thread in `pane` and not sent.
fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, words: &str) {
    let chat = cx.update(|cx| view.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread");
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn draft_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// The shell of `pane` has said many lines and is read a few of them up: the reading place that no layout and no comparison may move. How far up it is, as the terminal counts it.
fn read_up(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| {
            let mut term = terminal.term.lock();
            let lines: String = (0..200).map(|n| format!("line {n}\r\n")).collect();
            Processor::<StdSyncHandler>::new().advance(&mut *term, lines.as_bytes());
            term.scroll_display(Scroll::Delta(7));
            term.grid().display_offset()
        })
    })
}

fn place_read(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.read(cx).term.lock().grid().display_offset()
    })
}

/// How many lines tall the shell of `pane` is. A shell takes the size of its pane when the pane is first drawn, and how far up it is read is counted from its foot, so that a place is only the same where
/// the height is.
fn shell_rows(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.read(cx).term.lock().screen_lines()
    })
}

/// The panes of a saved tree, in order.
fn panes_saved(node: &crate::config::NodeState) -> Vec<u32> {
    match node {
        crate::config::NodeState::Leaf { pane, .. } => vec![*pane],
        crate::config::NodeState::Split { first, second, .. } => panes_saved(first).into_iter().chain(panes_saved(second)).collect(),
    }
}

// ---- layouts: kept by a name, put back by picking it ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_name_typed_keeps_the_tabs_and_picking_it_puts_every_pane_back_as_the_same_pane_with_its_words_and_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1], None), ("pair", &[2, 3], None), ("docs", &[4], None)], 0, false);
    make_thread(cx, handle, &view, 3, 3);
    type_in(cx, handle, &view, 3, "do not lose this");
    let place = read_up(cx, &view, 2);
    assert!(place > 0, "the shell is read a few lines up");
    act(cx, handle, &view, |ws, _, _| {
        ws.tabs[1].focused = 3;
        if let Node::Split { ratio, .. } = &mut ws.tabs[1].root {
            *ratio = 0.3;
        }
        ws.window_state = Some(WindowState { x: 40.0, y: 50.0, width: 1000.0, height: 700.0, maximized: false });
    });
    let before = tabs(cx, &view);
    let before_ids = tab_ids(cx, &view);
    let panes = identity(cx, &view);

    // The tabs are kept under a name that is typed on the page.
    open_page(cx, handle, &view, Command::Layouts);
    assert!(is_open(cx, &view), "the page of the layouts opens, with no layout in it yet");
    type_words(cx, handle, "review");
    press(cx, handle, "enter");
    assert!(!is_open(cx, &view), "the page is closed once the tabs are kept");
    let kept = kept_layouts(cx, &view);
    assert_eq!(kept.len(), 1, "one layout was kept");
    assert_eq!(kept[0].name, "review");
    assert_eq!(named::counts(&kept[0]), (3, 4), "three tabs and four panes");
    assert_eq!(kept[0].window.as_ref().map(|saved| (saved.x, saved.y, saved.width, saved.height)), Some((40.0, 50.0, 1000.0, 700.0)), "the place and size of the window are kept with it");

    // Picked while the tabs stand as they were kept, it moves nothing.
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "review");
    press(cx, handle, "enter");
    assert_eq!(tabs(cx, &view), before, "the layout is in place already");
    assert_eq!(tab_ids(cx, &view), before_ids, "and no tab was made again");

    // The panes are moved about by hand: one to the first tab, and the only pane of the last tab beside the pane that is left of the second (its tab ends with it).
    let (solo, pair) = (tab_id(cx, &view, "solo"), tab_id(cx, &view, "pair"));
    act(cx, handle, &view, |ws, window, cx| {
        ws.move_pane_picked(2, solo, window, cx);
        ws.move_pane_picked(4, pair, window, cx);
    });
    let scattered = tabs(cx, &view);
    assert_ne!(scattered, before, "the panes were moved about");

    // The layout is picked by its name: the panes that are open are in the shape that was kept, and each is the pane it was.
    open_page(cx, handle, &view, Command::Layouts);
    let page = says(cx, &view);
    assert!(page.contains("review"), "the page lists the layout: {page}");
    type_words(cx, handle, "review");
    press(cx, handle, "enter");
    assert!(!is_open(cx, &view), "the page is closed with the pick");
    assert_eq!(tabs(cx, &view), before, "every pane is in the tab it was kept in, each tab as it was kept");
    assert_eq!(identity(cx, &view), panes, "no pane was started, closed or made again: each is the same terminal as before");
    assert_eq!(draft_of(cx, &view, 3), "do not lose this", "the words in the field of the Thread are where they were");
    assert_eq!(place_read(cx, &view, 2), place, "the shell is read where it was");
    let (keys, share) = cx.update(|cx| {
        let tab = &view.read(cx).tabs[1];
        (tab.focused, if let Node::Split { ratio, .. } = &tab.root { *ratio } else { 0.0 })
    });
    assert_eq!(keys, 3, "the keyboard is in the pane that had it");
    assert!((share - 0.3).abs() < 0.001, "and the share that the first pane had is kept: {share}");

    // What the switch took away is one row of the page, and picking it puts back the arrangement from before.
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, &tr!("Back to the layout from before"));
    press(cx, handle, "enter");
    assert_eq!(tabs(cx, &view), scattered, "the arrangement from before the switch is back");
    assert_eq!(identity(cx, &view), panes);
    assert_eq!(draft_of(cx, &view, 3), "do not lose this");
}

#[gpui_kit::test]
fn a_thread_that_is_not_open_is_left_out_and_listed_and_found_again_by_its_session(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("work", &[1, 2], None), ("notes", &[3], None)], 0, false);
    make_thread(cx, handle, &view, 2, 2);
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "work");
    press(cx, handle, "enter");
    assert_eq!(named::counts(&kept_layouts(cx, &view)[0]), (2, 3), "two tabs and three panes are kept");

    // The Thread is closed since.
    act(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(2, window, cx));
    let closed = tabs(cx, &view);
    assert_eq!(closed, named_tabs(&[("work", &[1]), ("notes", &[3])]));
    let panes = identity(cx, &view);

    // The page says that one pane is not open; picking the layout moves nothing, starts nothing, and the Thread stays in the layout.
    open_page(cx, handle, &view, Command::Layouts);
    let page = says(cx, &view);
    assert!(page.contains(&tr_f!("{n} not open", n = 1).to_string()), "the row says how many panes of the layout are not open: {page}");
    type_words(cx, handle, "work");
    press(cx, handle, "enter");
    assert_eq!(tabs(cx, &view), closed, "the panes that are open stand as they did");
    assert_eq!(identity(cx, &view), panes, "nothing was started to bring the Thread back");
    assert_eq!(named::counts(&kept_layouts(cx, &view)[0]), (2, 3), "the Thread is still in the layout");

    // The same Thread is open again in a pane of its own (its session was resumed): the layout finds it by who it is and puts it where it was kept.
    act(cx, handle, &view, |ws, window, cx| tab_of(ws, &[9], "again", window, cx));
    make_thread(cx, handle, &view, 9, 2);
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "work");
    press(cx, handle, "enter");
    assert_eq!(tabs(cx, &view), named_tabs(&[("work", &[1, 9]), ("notes", &[3])]), "the Thread is beside the pane it stood by, and the tab that it was in ended with nothing closed");
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&9)), "it is the same pane");
}

#[gpui_kit::test]
fn a_tab_opened_after_the_layout_stays_and_a_tab_closed_since_is_not_made_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("a", &[1, 2], None), ("b", &[3], None), ("c", &[4], None)], 0, false);
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "set");
    press(cx, handle, "enter");
    // A tab is opened, the tab `b` is closed with its only pane, and the pane of `c` is joined to the first tab.
    act(cx, handle, &view, |ws, window, cx| {
        tab_of(ws, &[5], "d", window, cx);
        ws.close_pane_by_id(3, window, cx);
    });
    let first = tab_id(cx, &view, "a");
    act(cx, handle, &view, |ws, window, cx| ws.move_pane_picked(4, first, window, cx));
    let left: Vec<String> = tabs(cx, &view).into_iter().map(|(name, _)| name.unwrap_or_default()).collect();
    assert_eq!(left, ["a", "d"], "two tabs are left: the closed one is gone and the one of pane 4 ended with it");
    let panes = identity(cx, &view);

    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "set");
    press(cx, handle, "enter");
    assert_eq!(tabs(cx, &view), named_tabs(&[("a", &[1, 2]), ("c", &[4]), ("d", &[5])]), "the tab of pane 4 is made again, the tab that was opened since stays after the layout's, and the closed one is not made");
    assert_eq!(identity(cx, &view), panes, "no pane was started or closed");
    assert_eq!(named::counts(&kept_layouts(cx, &view)[0]), (3, 4), "the layout still has what it was kept with");
}

/// The floats of the tab `tab` as they stand, first popped out first.
fn floats_of(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: u64) -> Vec<float::Float> {
    cx.update(|cx| view.read(cx).float.of(tab).to_vec())
}

/// The panes that are in the tree of the tab at `place`, in numbers order: the panes that float are not among them.
fn tiled(cx: &mut TestAppContext, view: &Entity<Workspace>, place: usize) -> Vec<PaneId> {
    let mut panes = tabs(cx, view)[place].1.clone();
    panes.sort_unstable();
    panes
}

/// The page of the layouts is opened and the layout `name` picked.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, name: &str) {
    open_page(cx, handle, view, Command::Layouts);
    type_words(cx, handle, name);
    press(cx, handle, "enter");
}

/// The tab `a` of panes 1 to 4 and the tab `b` of pane 5, with panes 2 and 3 floating over `a`: pane 2 in the top left corner at a size of its own and with the keyboard, pane 3 in the top right corner at another size.
fn two_floats(cx: &mut TestAppContext) -> (Scene, u64) {
    let scene = scene(cx, &[("a", &[1, 2, 3, 4], None), ("b", &[5], None)], 0, false);
    let (handle, view) = (scene.1, scene.2.clone());
    act(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 2;
        assert!(ws.pop_out_at(2, Some(float::Corner::TopLeft), window, cx), "the pane is popped out");
        assert!(ws.pop_out_at(3, Some(float::Corner::TopRight), window, cx), "and so is another");
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("a float").size = Some(float::model::Size { w: 0.4, h: 0.3 });
        ws.float.get_mut(tab, 3).expect("a float").size = Some(float::model::Size { w: 0.25, h: 0.5 });
    });
    let first = tab_id(cx, &view, "a");
    assert_eq!(floats_of(cx, &view, first).len(), 2, "two panes float over the tab");
    (scene, first)
}

// A layout keeps how each float stands (its corner, its size, whether it is put away) and putting the layout back floats the pane again there: this was a test that said the pane is docked, from when a
// layout kept no frame for a float (MENDED to the new fact; the pane that is docked where the layout kept no frame is the test after this one).
#[gpui_kit::test]
fn a_floating_pane_floats_again_in_its_corner_and_at_its_size_when_the_layout_is_put_back_and_is_not_lost(cx: &mut TestAppContext) {
    let ((_guard, handle, view), first) = two_floats(cx);
    pick(cx, handle, &view, "float");
    let kept = kept_layouts(cx, &view);
    assert_eq!(named::counts(&kept[0]), (2, 5), "the floating panes are counted with the layout");
    assert_eq!(kept[0].tabs[0].frames.len(), 2, "and how each stands is kept");
    let (panes, stood) = (identity(cx, &view), floats_of(cx, &view, first));

    // The layout is picked while the tabs stand as it says: nothing is moved, and the floats stay.
    pick(cx, handle, &view, "float");
    assert_eq!(floats_of(cx, &view, first), stood, "the layout is in place already");
    assert_eq!(tiled(cx, &view, 0), [1, 4]);

    // The floats are put back in the split by hand, and the layout floats them again, each as it stood: in its own corner, at its own size, over the pane it floated over.
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.return_to_split(2, window, cx) && ws.return_to_split(3, window, cx), "both panes are docked");
    });
    assert!(floats_of(cx, &view, first).is_empty());
    assert_eq!(tiled(cx, &view, 0), [1, 2, 3, 4]);
    pick(cx, handle, &view, "float");
    assert_eq!(floats_of(cx, &view, first), stood, "each float is as it was, and the first popped out is still the first");
    assert_eq!(tiled(cx, &view, 0), [1, 4], "the floats are in no tree");
    assert_eq!(front(cx, &view), (0, 2), "the keyboard is in the float that had it");
    assert_eq!(identity(cx, &view), panes, "they are the same panes: nothing was started, closed or made again");

    // The layouts are written with the window and read back by one that starts again, with the corner and the size of each float.
    let all = cx.update(|cx| view.read(cx).layouts_saved());
    let state = cx.update(|cx| view.read(cx).state(cx));
    let back: crate::config::State = serde_json::from_str(&serde_json::to_string(&state).expect("the layouts are written")).expect("and read");
    let read = super::layouts::Kept::from_saved(&back, true).list;
    assert_eq!(read, all, "a window that starts again has the layouts as they were, frames included");
    let frames = &read.iter().find(|layout| layout.name == "float").expect("the layout that was kept").tabs[0].frames;
    let words: Vec<(u32, &str, Option<(f32, f32)>)> = frames.iter().map(|frame| (frame.pane, frame.corner.as_str(), frame.size)).collect();
    assert_eq!(words, [(2, "top-left", Some((0.4, 0.3))), (3, "top-right", Some((0.25, 0.5)))]);

    // What the switch took away is what the way back puts back, and the panes were docked when the layout was picked: so they are docked again.
    pick(cx, handle, &view, &tr!("Back to the layout from before"));
    assert!(floats_of(cx, &view, first).is_empty(), "the layout from before had the panes docked");
    assert_eq!(tiled(cx, &view, 0), [1, 2, 3, 4], "each in the tab with the others");
    assert_eq!(identity(cx, &view), panes, "and no pane was lost");
}

#[gpui_kit::test]
fn floats_that_were_moved_about_go_where_the_layout_kept_them_and_the_way_back_puts_them_where_they_were(cx: &mut TestAppContext) {
    let ((_guard, handle, view), first) = two_floats(cx);
    pick(cx, handle, &view, "float");
    let stood = floats_of(cx, &view, first);
    // One float is moved to another corner and made another size, and the other is put away: each on its own.
    act(cx, handle, &view, |ws, _, _| {
        let moved = ws.float.get_mut(first, 2).expect("a float");
        moved.corner = float::Corner::BottomLeft;
        moved.size = Some(float::model::Size { w: 0.3, h: 0.4 });
        ws.float.get_mut(first, 3).expect("a float").minimized = true;
    });
    let moved = floats_of(cx, &view, first);
    assert_ne!(moved, stood);
    pick(cx, handle, &view, "float");
    assert_eq!(floats_of(cx, &view, first), stood, "each float is where the layout kept it, at its size, and drawn");
    pick(cx, handle, &view, &tr!("Back to the layout from before"));
    assert_eq!(floats_of(cx, &view, first), moved, "the way back has each float as it stood before: the one in its other corner and the other put away");
}

#[gpui_kit::test]
fn a_layout_that_kept_no_frame_for_a_floating_pane_docks_it_as_every_layout_did_before_and_loses_no_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("a", &[1, 2, 3], None), ("b", &[4], None)], 0, false);
    act(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 2;
        assert!(ws.pop_out(2, window, cx), "the pane is popped out");
    });
    let first = tab_id(cx, &view, "a");
    pick(cx, handle, &view, "float");
    assert_eq!(named::counts(&kept_layouts(cx, &view)[0]), (2, 4), "the floating pane is counted with the layout");
    // A layout from before frames were kept says which pane floated and nothing of how.
    act(cx, handle, &view, |ws, _, _| ws.layouts.list.iter_mut().flat_map(|layout| layout.tabs.iter_mut()).for_each(|slot| slot.frames.clear()));
    let panes = identity(cx, &view);

    pick(cx, handle, &view, "float");
    assert!(floats_of(cx, &view, first).is_empty(), "the pane is docked in its tab");
    assert_eq!(tiled(cx, &view, 0), [1, 2, 3], "and it is in the tab with the others");
    assert_eq!(identity(cx, &view), panes, "it is the same pane");
}

#[gpui_kit::test]
fn a_float_that_was_put_away_comes_back_put_away_and_the_other_comes_back_drawn_with_the_keyboard(cx: &mut TestAppContext) {
    let ((_guard, handle, view), first) = two_floats(cx);
    act(cx, handle, &view, |ws, _, _| ws.float.get_mut(first, 3).expect("a float").minimized = true);
    let stood = floats_of(cx, &view, first);
    pick(cx, handle, &view, "away");
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.return_to_split(2, window, cx) && ws.return_to_split(3, window, cx));
    });
    pick(cx, handle, &view, "away");
    let back = floats_of(cx, &view, first);
    assert_eq!(back, stood, "each float is as it was");
    assert_eq!(back.iter().map(|float| (float.pane, float.minimized)).collect::<Vec<_>>(), [(2, false), (3, true)], "the one that was put away is put away, and the other is drawn");
    assert_eq!(front(cx, &view), (0, 2), "the keyboard is in the float that is drawn");
}

// A float over a tab that the layout says nothing of was docked by every switch that moved anything, and so lost its corner and its size (found in a native capture of a switch with two tabs of one
// project): the layout moves the panes it names, and the tabs it knows nothing of stay as they were.
#[gpui_kit::test]
fn a_tab_that_the_layout_says_nothing_of_keeps_its_floating_pane_when_the_layout_is_put_back_over_the_other_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("a", &[1, 2, 3], Some("/p/app"))], 0, false);
    pick(cx, handle, &view, "one");
    // A tab is opened after the layout was kept: a pane floats over it, at a size of its own and with the keyboard. A pane of the first tab floats too, which the layout has docked.
    act(cx, handle, &view, |ws, window, cx| {
        tab_of(ws, &[4, 5], "b", window, cx);
        ws.tabs[1].kept_with = Some(PathBuf::from("/p/app"));
        ws.tabs[1].focused = 5;
        assert!(ws.pop_out_at(5, Some(float::Corner::BottomLeft), window, cx), "a pane of the new tab floats");
        let tab = ws.tabs[1].id;
        ws.float.get_mut(tab, 5).expect("a float").size = Some(float::model::Size { w: 0.3, h: 0.4 });
        assert!(ws.pop_out_at(3, Some(float::Corner::TopRight), window, cx), "and so does a pane of the first tab");
    });
    let (first, second) = (tab_id(cx, &view, "a"), tab_id(cx, &view, "b"));
    let stood = floats_of(cx, &view, second);
    assert_eq!((stood.len(), floats_of(cx, &view, first).len()), (1, 1));
    // The float is a Thread with words in its field, and the shell under it is read a few lines up.
    make_thread(cx, handle, &view, 5, 5);
    type_in(cx, handle, &view, 5, "kept in the float");
    let place = read_up(cx, &view, 4);
    let panes = identity(cx, &view);

    pick(cx, handle, &view, "one");
    assert!(floats_of(cx, &view, first).is_empty(), "the tab that the layout is of stands as it says");
    assert_eq!(tiled(cx, &view, 0), [1, 2, 3]);
    assert_eq!(floats_of(cx, &view, second), stood, "the other tab keeps its float in its corner, at its size and over its pane");
    assert_eq!(tiled(cx, &view, 1), [4], "the float is in no tree");
    assert_eq!(cx.update(|cx| view.read(cx).tabs[1].focused), 5, "and the keyboard of that tab is in it still");
    assert_eq!(identity(cx, &view), panes, "no pane was started, closed or made again");
    assert_eq!(draft_of(cx, &view, 5), "kept in the float", "the words in the field of the float are where they were");
    assert_eq!(place_read(cx, &view, 4), place, "and the shell is read where it was");

    // What the switch took away is put back as it stood, the float of the other tab included.
    pick(cx, handle, &view, &tr!("Back to the layout from before"));
    assert_eq!(floats_of(cx, &view, first).iter().map(|float| float.pane).collect::<Vec<_>>(), [3], "the pane of the first tab floats again");
    assert_eq!(floats_of(cx, &view, second), stood, "and the float of the other tab was never let go");
    assert_eq!(identity(cx, &view), panes);
    assert_eq!(draft_of(cx, &view, 5), "kept in the float");
}

#[test]
fn a_layout_keeps_as_many_floats_as_a_tab_can_have() {
    assert_eq!(named::MOST_FLOATS, float::MAX_FLOATS, "a tab that can have three floats gets three back and no more");
}

#[gpui_kit::test]
fn layouts_belong_to_the_project_of_the_tab_in_front_and_are_written_with_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("app one", &[1], Some("/p/app")), ("app two", &[2], Some("/p/app")), ("web", &[3], Some("/p/web"))], 0, false);
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "pair");
    press(cx, handle, "enter");
    let kept = kept_layouts(cx, &view);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].project, "/p/app", "the layout is the project's of the tab in front");
    assert_eq!(named::counts(&kept[0]), (2, 2), "it holds the tabs of that project and not the one of the other");

    // The page of a tab of the other project lists none of it and the command that takes one away is not offered.
    act(cx, handle, &view, |ws, _, _| ws.active = 2);
    assert!(!cx.update(|cx| view.read(cx).has_layouts_here()), "the other project has no layout to take away");
    open_page(cx, handle, &view, Command::Layouts);
    let page = says(cx, &view);
    assert!(!page.contains("pair"), "the layouts of the other project are not on the page: {page}");
    press(cx, handle, "escape");

    // The window writes them with its layout, and a window that keeps no layout of its own writes none and starts with none.
    let state = cx.update(|cx| view.read(cx).state(cx));
    assert_eq!(state.layouts, kept, "what the window writes has the layouts");
    let text = serde_json::to_string(&state).expect("the layout is written");
    let back: crate::config::State = serde_json::from_str(&text).expect("and read");
    assert_eq!(super::layouts::Kept::from_saved(&back, true).list, kept, "a window that keeps its layout starts with them");
    assert!(super::layouts::Kept::from_saved(&back, false).list.is_empty(), "a window that does not, with none");
}

#[gpui_kit::test]
fn a_layout_kept_while_two_panes_are_compared_is_of_the_tabs_they_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4], None)], 0, false);
    let before = tabs(cx, &view);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    assert!(compare_on(cx, &view));
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "kept");
    press(cx, handle, "enter");
    assert!(!compare_on(cx, &view), "the comparison is over: a layout is of the tabs and not of a temporary one");
    assert_eq!(tabs(cx, &view), before, "every pane is in the tab it came from");
    let kept = kept_layouts(cx, &view);
    assert_eq!(kept.len(), 1);
    assert_eq!(named::counts(&kept[0]), (3, 4), "the layout has the three tabs and their four panes");
}

#[gpui_kit::test]
fn the_names_of_the_built_in_arrangements_are_refused_and_a_layout_is_taken_away_by_its_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("one", &[1], None), ("two", &[2], None)], 0, false);
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "grid");
    press(cx, handle, "enter");
    assert!(kept_layouts(cx, &view).is_empty(), "grid is the name of a built-in arrangement of a new tab: no layout takes it");
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "mine");
    press(cx, handle, "enter");
    assert_eq!(kept_layouts(cx, &view).len(), 1);
    // The page that takes one away lists it, and Return on the row takes it away and nothing else.
    let panes = identity(cx, &view);
    open_page(cx, handle, &view, Command::DeleteLayout);
    let page = says(cx, &view);
    assert!(page.contains("mine"), "the page lists the layout: {page}");
    press(cx, handle, "enter");
    assert!(kept_layouts(cx, &view).is_empty(), "the layout is gone");
    assert_eq!(tabs(cx, &view), named_tabs(&[("one", &[1]), ("two", &[2])]), "and the tabs are as they were");
    assert_eq!(identity(cx, &view), panes);
}

#[gpui_kit::test]
fn a_layout_kept_where_a_screen_is_gone_fits_the_window_to_the_screens_there_are(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("one", &[1], None), ("two", &[2], None)], 0, false);
    // The layout was kept on a window much larger than any screen, on a second monitor that is not there now.
    act(cx, handle, &view, |ws, _, _| ws.window_state = Some(WindowState { x: 5000.0, y: 200.0, width: 4000.0, height: 3000.0, maximized: false }));
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "wide");
    press(cx, handle, "enter");
    // And one on a small window on the screen that is there.
    act(cx, handle, &view, |ws, _, _| ws.window_state = Some(WindowState { x: 100.0, y: 100.0, width: 700.0, height: 500.0, maximized: false }));
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "small");
    press(cx, handle, "enter");
    let size = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, _| (f32::from(window.bounds().size.width), f32::from(window.bounds().size.height))).expect("the window is open");
    let screen = cx.update(|cx| cx.primary_display().map(|display| display.visible_bounds().size)).expect("the test platform has a screen");
    let (screen_width, screen_height) = (f32::from(screen.width), f32::from(screen.height));

    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "wide");
    press(cx, handle, "enter");
    let (width, height) = size(cx);
    assert!(width <= screen_width + 0.5 && height <= screen_height + 0.5, "the window is whole on the screen: {width} x {height} on {screen_width} x {screen_height}");
    assert!(width >= 560.0 && height >= 360.0, "and not below the least it works at: {width} x {height}");
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "small");
    press(cx, handle, "enter");
    assert_eq!(size(cx), (700.0, 500.0), "a window that was kept small is made that size again");
}

// ---- two panes of different tabs, side by side ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn comparing_the_only_two_tabs_keeps_the_command_that_puts_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("one", &[1], None), ("two", &[2], None)], 0, false);
    let before = tab_ids(cx, &view);
    let panes = identity(cx, &view);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 2, window, cx));
    assert_eq!(tabs(cx, &view).len(), 1);
    assert!(compare_on(cx, &view));
    press(cx, handle, "cmd-p");
    type_words(cx, handle, "compare with");
    press(cx, handle, "enter");
    press(cx, handle, "enter");
    assert!(!compare_on(cx, &view));
    assert_eq!(tab_ids(cx, &view), before);
    assert_eq!(identity(cx, &view), panes);
}

#[gpui_kit::test]
fn two_panes_of_different_tabs_stand_side_by_side_in_one_tab_and_go_home_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    make_thread(cx, handle, &view, 2, 2);
    type_in(cx, handle, &view, 2, "left alone");
    let place = read_up(cx, &view, 4);
    let before = tabs(cx, &view);
    let before_ids = tab_ids(cx, &view);
    let panes = identity(cx, &view);

    // By keys: the palette's command, its page of the panes of the other tabs, and a name typed to pick one.
    press(cx, handle, "cmd-p");
    type_words(cx, handle, "compare with");
    press(cx, handle, "enter");
    assert!(is_open(cx, &view), "a page of the panes of the other tabs is open");
    let page = says(cx, &view);
    assert!(page.contains("pair") && page.contains("docs"), "it lists the panes of the other tabs, each with the tab it is in: {page}");
    type_words(cx, handle, "pair");
    press(cx, handle, "enter");
    assert!(!is_open(cx, &view), "the page is closed once a pane is picked");
    let now = tabs(cx, &view);
    assert!(now.iter().any(|(_, panes)| *panes == vec![1, 3]), "the two panes stand side by side in one tab: {now:?}");
    let mut every: Vec<PaneId> = now.iter().flat_map(|(_, panes)| panes.iter().copied()).collect();
    every.sort_unstable();
    assert_eq!(every, [1, 2, 3, 4, 5], "each pane is in one tab and in no other");
    assert_eq!(identity(cx, &view), panes, "they are the same panes: none was made again or closed");
    assert!(compare_on(cx, &view));
    let (at, keyboard) = front(cx, &view);
    assert_eq!((now[at].1.clone(), keyboard), (vec![1, 3], 1), "the window is in the comparison, with the keyboard in the first pane");
    let sessions = cx.update(|cx| {
        let ws = view.read(cx);
        let places: Vec<usize> = (0..ws.tabs.len()).collect();
        ws.layout_live(&places, cx).sessions
    });
    assert_eq!(sessions.values().collect::<std::collections::BTreeSet<_>>().len(), sessions.len(), "no session is in two panes");

    // The same command while two are compared: the first row of its page puts them back.
    open_page(cx, handle, &view, Command::CompareWith);
    press(cx, handle, "enter");
    assert!(!compare_on(cx, &view), "the comparison is over");
    assert_eq!(tabs(cx, &view), before, "each pane is back in the tab it came from, and the tab that was all one pane is a tab again");
    assert_eq!(tab_ids(cx, &view), before_ids, "with the number it had");
    assert_eq!(identity(cx, &view), panes);
    assert_eq!(draft_of(cx, &view, 2), "left alone", "the words in the field are where they were");
    assert_eq!(place_read(cx, &view, 4), place, "and the shell is read where it was");
    assert_eq!(front(cx, &view), (0, 1), "the tab that was in front is in front again, with the keyboard where it was");
}

// The floats of the two tabs were docked for the comparison and the panes went home docked (found in a native capture of two tabs with a floating pane each): they float again where they stood.
#[gpui_kit::test]
fn the_panes_that_floated_over_the_two_tabs_float_again_where_they_stood_when_the_panes_go_home(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5], None)], 0, false);
    act(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 3;
        assert!(ws.pop_out_at(3, Some(float::Corner::TopLeft), window, cx), "a pane of the first tab floats, with the keyboard");
        assert!(ws.pop_out_at(5, Some(float::Corner::BottomLeft), window, cx), "and so does a pane of the second");
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 3).expect("a float").size = Some(float::model::Size { w: 0.4, h: 0.3 });
    });
    let (solo, pair) = (tab_id(cx, &view, "solo"), tab_id(cx, &view, "pair"));
    let (stood_solo, stood_pair) = (floats_of(cx, &view, solo), floats_of(cx, &view, pair));
    assert_eq!((stood_solo.len(), stood_pair.len()), (1, 1));
    // Both floats are Threads with words in their fields, and the shell that stays tiled in the first tab is read a few lines up.
    make_thread(cx, handle, &view, 3, 3);
    type_in(cx, handle, &view, 3, "first float");
    make_thread(cx, handle, &view, 5, 5);
    type_in(cx, handle, &view, 5, "second float");
    let place = read_up(cx, &view, 2);
    let panes = identity(cx, &view);

    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 4, window, cx));
    assert!(compare_on(cx, &view), "the two panes are side by side");
    act(cx, handle, &view, |ws, window, cx| {
        ws.end_compare(window, cx);
    });
    assert!(!compare_on(cx, &view), "and are home");
    assert_eq!(floats_of(cx, &view, solo), stood_solo, "the pane of the first tab floats in its corner, at its size, over its pane");
    assert_eq!(floats_of(cx, &view, pair), stood_pair, "and so does the pane of the second");
    assert_eq!((tiled(cx, &view, 0), tiled(cx, &view, 1)), (vec![1, 2], vec![4]), "the floats are in no arrangement");
    assert_eq!(front(cx, &view), (0, 3), "the tab that was in front is in front again, with the keyboard in the float that had it");
    assert_eq!(identity(cx, &view), panes, "no pane was started, closed or made again");
    assert_eq!((draft_of(cx, &view, 3), draft_of(cx, &view, 5)), ("first float".to_string(), "second float".to_string()), "the words in the fields of the floats are where they were");
    assert_eq!(place_read(cx, &view, 2), place, "and the shell is read where it was");
}

// A layout is picked while panes of two tabs that hold several panes each stand side by side: the comparison ends first, the layout is put over the tabs as they are at home, and the way back loses nothing.
#[gpui_kit::test]
fn a_layout_picked_while_panes_of_two_stacks_are_side_by_side_ends_the_comparison_and_the_way_back_makes_no_copy(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2, 3], None), ("pair", &[4, 5], None), ("docs", &[6], None)], 0, false);
    make_thread(cx, handle, &view, 2, 2);
    type_in(cx, handle, &view, 2, "in the first stack");
    make_thread(cx, handle, &view, 5, 5);
    type_in(cx, handle, &view, 5, "in the second stack");
    let place = read_up(cx, &view, 3);
    let (home, home_ids, panes) = (tabs(cx, &view), tab_ids(cx, &view), identity(cx, &view));
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "home");
    press(cx, handle, "enter");

    // A pane of the second stack is moved to the first by hand, and that is kept too.
    let solo = tab_id(cx, &view, "solo");
    act(cx, handle, &view, |ws, window, cx| ws.move_pane_picked(5, solo, window, cx));
    let wide = tabs(cx, &view);
    assert_ne!(wide, home, "a pane was moved");
    open_page(cx, handle, &view, Command::Layouts);
    type_words(cx, handle, "wide");
    press(cx, handle, "enter");
    pick(cx, handle, &view, "home");
    assert_eq!(tabs(cx, &view), home);

    // A pane of each stack side by side, and the other layout picked meanwhile.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 4, window, cx));
    assert!(compare_on(cx, &view), "the two panes are side by side");
    pick(cx, handle, &view, "wide");
    assert!(!compare_on(cx, &view), "the comparison is over: a layout is of the tabs and not of a temporary one");
    assert_eq!(tabs(cx, &view), wide, "the layout is put over the tabs as they were at home, with no tab of the comparison left");
    assert_eq!(identity(cx, &view), panes, "no pane was started, closed or made again");
    assert_eq!((draft_of(cx, &view, 2), draft_of(cx, &view, 5)), ("in the first stack".to_string(), "in the second stack".to_string()), "the words in the fields are where they were");
    assert_eq!(place_read(cx, &view, 3), place, "and the shell is read where it was");

    // And back: every pane is in the tab it was, the tabs have the numbers they had, and no Thread is in two panes.
    pick(cx, handle, &view, "home");
    assert_eq!(tabs(cx, &view), home);
    assert_eq!(tab_ids(cx, &view), home_ids, "no tab was made again");
    assert_eq!(identity(cx, &view), panes);
    assert_eq!((draft_of(cx, &view, 2), draft_of(cx, &view, 5)), ("in the first stack".to_string(), "in the second stack".to_string()));
    assert_eq!(place_read(cx, &view, 3), place);
    let sessions = cx.update(|cx| {
        let ws = view.read(cx);
        let places: Vec<usize> = (0..ws.tabs.len()).collect();
        ws.layout_live(&places, cx).sessions
    });
    assert_eq!(sessions.values().collect::<std::collections::BTreeSet<_>>().len(), sessions.len(), "no session is in two panes");
}

#[gpui_kit::test]
fn what_is_done_while_two_panes_are_compared_is_kept_when_they_go_home(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    make_thread(cx, handle, &view, 4, 4);
    make_thread(cx, handle, &view, 5, 5);
    type_in(cx, handle, &view, 4, "typed before");
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 4, window, cx));
    assert!(compare_on(cx, &view));
    // Meanwhile a tab is renamed, a Thread that is not compared gets words, and the one that is gets more.
    let solo = place_of(cx, &view, "solo");
    act(cx, handle, &view, |ws, _, _| ws.tabs[solo].name = Some("mine".into()));
    type_in(cx, handle, &view, 5, "while comparing");
    type_in(cx, handle, &view, 4, " and more");
    act(cx, handle, &view, |ws, window, cx| {
        assert!(ws.end_compare(window, cx), "a comparison was on");
    });
    assert_eq!(tabs(cx, &view), named_tabs(&[("mine", &[1, 2]), ("pair", &[3]), ("docs", &[4, 5])]), "the panes are home, and the name that was given meanwhile is kept");
    assert_eq!(draft_of(cx, &view, 5), "while comparing");
    assert_eq!(draft_of(cx, &view, 4), "typed before and more", "what was typed in a compared Thread is in it still");
}

#[gpui_kit::test]
fn a_tab_that_a_compared_pane_came_from_and_that_is_closed_meanwhile_is_not_brought_back_with_its_other_panes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 4, window, cx));
    // The pane that stayed in `docs` is closed by hand, and with it the tab that it was all of.
    act(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(5, window, cx));
    act(cx, handle, &view, |ws, window, cx| {
        ws.end_compare(window, cx);
    });
    assert_eq!(tabs(cx, &view), named_tabs(&[("solo", &[1, 2]), ("pair", &[3]), ("docs", &[4])]), "pane 4 is in a tab of its name again, alone, and pane 5 stays closed");
    assert!(cx.update(|cx| !view.read(cx).panes.contains_key(&5)));
}

#[gpui_kit::test]
fn a_compared_pane_that_is_moved_to_another_tab_meanwhile_stays_where_it_was_put_and_the_other_goes_home(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    let docs = tab_id(cx, &view, "docs");
    act(cx, handle, &view, |ws, window, cx| ws.move_pane_picked(3, docs, window, cx));
    act(cx, handle, &view, |ws, window, cx| {
        ws.end_compare(window, cx);
    });
    let after = tabs(cx, &view);
    assert_eq!(after.iter().map(|(name, _)| name.clone().unwrap_or_default()).collect::<Vec<_>>(), ["solo", "docs"], "the tab pane 3 came from is not made again: it was moved by hand");
    assert_eq!(after[0].1, [1, 2], "the pane that stayed in the comparison is home");
    let mut moved = after[1].1.clone();
    moved.sort_unstable();
    assert_eq!(moved, [3, 4, 5], "and the one that was moved is where it was put");
}

#[gpui_kit::test]
fn a_window_that_is_saved_in_the_middle_of_a_comparison_writes_the_tabs_as_the_end_would_leave_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, &[("solo", &[1, 2], None), ("pair", &[3], None), ("docs", &[4, 5], None)], 0, false);
    let before = tabs(cx, &view);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    let state = cx.update(|cx| view.read(cx).state(cx));
    let saved: Vec<(Option<String>, Vec<PaneId>)> = state.tabs.iter().map(|tab| (tab.name.clone(), panes_saved(&tab.root))).collect();
    assert_eq!(saved, before, "the file has every pane in the tab it came from, and no tab of the comparison");
    assert_eq!(state.active, 0, "with the tab that was in front in front");
    assert!(compare_on(cx, &view), "and the comparison goes on in the window");
}

/// A comparison is begun with the menu of a tab and a click on a row of the page, and ended with the menu of the comparison's tab, in the strip or in the list.
fn start_and_end_with_the_mouse(cx: &mut TestAppContext, vertical: bool) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = scene(cx, &[("solo", &[1], None), ("pair", &[2], None), ("docs", &[3], None)], 0, vertical);
    let before = tabs(cx, &view);
    let panes = identity(cx, &view);
    let tab = |place: usize| if vertical { format!("side-tab-{place}") } else { format!("tab-{place}") };

    right_press(cx, handle, &tab(0));
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.iter().any(|line| line == "tab-menu-compare-with"), "the menu of a tab has the line: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-compare-with");
    assert!(is_open(cx, &view), "the line opens the page of the panes of the other tabs");
    click(cx, handle, "palette-compare-", "palette-compare-0");
    settle(cx, handle);
    assert!(compare_on(cx, &view), "a click on a row shows the two panes together");
    assert!(tabs(cx, &view).iter().any(|(_, panes)| *panes == vec![1, 2]), "{:?}", tabs(cx, &view));
    assert_eq!(identity(cx, &view), panes, "the same panes");

    let at = front(cx, &view).0;
    right_press(cx, handle, &tab(at));
    click(cx, handle, "tab-menu-", "tab-menu-compare-with");
    click(cx, handle, "palette-compare-", "palette-compare-end");
    settle(cx, handle);
    assert!(!compare_on(cx, &view), "the first row of the page puts the two panes back");
    assert_eq!(tabs(cx, &view), before);
    assert_eq!(identity(cx, &view), panes);
}

#[gpui_kit::test]
fn the_tab_menu_and_the_page_begin_and_end_a_comparison_in_a_strip_along_the_top(cx: &mut TestAppContext) {
    start_and_end_with_the_mouse(cx, false);
}

#[gpui_kit::test]
fn the_tab_menu_and_the_page_begin_and_end_a_comparison_in_a_list_at_the_side(cx: &mut TestAppContext) {
    start_and_end_with_the_mouse(cx, true);
}

#[gpui_kit::test]
fn closing_the_tab_of_the_comparison_puts_the_panes_back_and_closes_nothing_in_a_strip_along_the_top(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = scene(cx, &[("solo", &[1], None), ("pair", &[2], None), ("docs", &[3], None)], 0, false);
    let before = tabs(cx, &view);
    let panes = identity(cx, &view);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    assert!(compare_on(cx, &view));
    let at = front(cx, &view).0;
    let boxes = spots(cx, handle, "tab-");
    assert!(boxes.contains_key(&format!("tab-close-{at}")), "the tab in front has its x: {:?}", boxes.keys().collect::<Vec<_>>());
    click(cx, handle, "tab-close-", &format!("tab-close-{at}"));
    settle(cx, handle);
    assert!(!compare_on(cx, &view), "the x of the comparison's tab ends it");
    assert_eq!(tabs(cx, &view), before, "every pane is in a tab of its own again");
    assert_eq!(identity(cx, &view), panes, "and none was closed");
}

#[gpui_kit::test]
fn closing_the_tab_of_the_comparison_puts_the_panes_back_and_closes_nothing_in_a_list_at_the_side(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = scene(cx, &[("solo", &[1], None), ("pair", &[2], None), ("docs", &[3], None)], 0, true);
    let before = tabs(cx, &view);
    let panes = identity(cx, &view);
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    let at = front(cx, &view).0;
    right_press(cx, handle, &format!("side-tab-{at}"));
    click(cx, handle, "tab-menu-", "tab-menu-close");
    settle(cx, handle);
    assert!(!compare_on(cx, &view), "the line that closes the tab ends the comparison");
    assert_eq!(tabs(cx, &view), before);
    assert_eq!(identity(cx, &view), panes, "and nothing was closed");
}
