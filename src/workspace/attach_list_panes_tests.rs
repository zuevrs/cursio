//! The complete list of a row's files (`chat_ui::attach_row`) in a tab of two Threads that are both narrow: each pane draws the one row of the files of its field and the chip `More N` that
//! opens the list, the list is opened by a press or by the keys, walked, a file is taken off from it, and it is put away. The keyboard is where the person is, which is the line to write in
//! of the pane whose list it was, and the window says that this pane is the one that has it. The window is GPUI's test platform with the app's own keys; the panes are stand-ins that have
//! been told they are Threads, and the files are small ones of this run's own. Nothing runs and nothing is sent.

use super::float_window_tests::{Scene, open, run, settle};
use super::popover_kit::{click_at, spots};
use super::*;
use crate::chat::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Keystroke, Modifiers, TestAppContext};

const LEFT: PaneId = 41;
const RIGHT: PaneId = 42;

/// The most files that a field keeps for one message: a row that has more than it has room for is made with these.
const MOST: usize = crate::chat::MOST_FILES_WITH_A_MESSAGE;

/// A window that is drawn for ever is ended here after two minutes of drawing and says so, and does not hold the lock of the windows against every other test for the ten that the
/// general bound gives it.
fn bounded() -> crate::testkit::wall::Moved {
    crate::testkit::wall::move_bound(std::time::Duration::from_secs(120), std::time::Duration::ZERO)
}

/// What the agent says of a session that is ready, with a question and its answer, so that the pane is a Thread with rows and a field.
fn a_thread(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("attach-list-{pane}")) },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of 900 by 700 points with the two Threads side by side, so that each pane is a little over 400 points wide: a row of files there draws two or three of them and the chip `More N`.
fn two_narrow_threads(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[LEFT, RIGHT]]);
    let (handle, workspace) = (scene.1, scene.2.clone());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(900.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    for pane in [LEFT, RIGHT] {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx)));
    }
    cx.run_until_parked();
    frames(cx, handle);
    scene
}

/// The window draws until the Threads have been told how wide their rows are (the first frame plans from a guess, the next from what was drawn) and what the window asks of a frame is done.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        settle(cx, handle);
    }
}

fn chat_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<crate::chat_ui::ChatView> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

/// One more small file, of this run's own, goes along with the next message of `pane`.
fn attach_one(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    let held = attached(cx, workspace, pane).len();
    let dir = crate::testkit::scratch::fresh("attach-list-panes");
    let path = dir.join(format!("pane{pane}-file{held}.txt"));
    std::fs::write(&path, format!("file {held}")).expect("a file of this run's own");
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.attach(&[path], cx)));
    cx.run_until_parked();
    frames(cx, handle);
    assert_eq!(attached(cx, workspace, pane).len(), held + 1, "pane {pane} was given the file");
}

fn attached(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).attached())
}

fn draft_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).draft(cx))
}

/// The counts that the chips `More N` of the window say, from the names that a script knows their words by (`chat-file-more-words-more-4`), the smallest first.
fn chips_say(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let prefix = "chat-file-more-words-more-";
    let mut counts: Vec<usize> = spots(cx, handle, prefix).keys().filter_map(|name| name.strip_prefix(prefix)?.parse().ok()).collect();
    counts.sort_unstable();
    counts
}

/// The two Threads with files in their fields, as many as it takes for each to leave some out of its row: the right pane two, the left pane enough to say another count than the right
/// pane's. Where the files stand is the plan of the row at the width of the pane, so the count is found out and not taken for granted. Returns what the chip of the left pane and
/// of the right pane say.
fn scene_with_overflow(cx: &mut TestAppContext) -> (Scene, (usize, usize)) {
    let scene = two_narrow_threads(cx);
    let (handle, workspace) = (scene.1, scene.2.clone());
    // The chip of one pane is the only one in the window while the other has no files, so each count is known by whose it is.
    let mut right = Vec::new();
    while !right.first().is_some_and(|hidden| *hidden >= 2) && attached(cx, &workspace, RIGHT).len() < MOST {
        attach_one(cx, handle, &workspace, RIGHT);
        right = chips_say(cx, handle);
        assert!(right.len() <= 1, "no other pane has files: {right:?}");
    }
    assert!(right.first().is_some_and(|hidden| *hidden >= 2), "the right pane leaves two files out of its row: {right:?} with {} files", attached(cx, &workspace, RIGHT).len());
    let mut both = chips_say(cx, handle);
    while both.len() < 2 && attached(cx, &workspace, LEFT).len() < MOST {
        attach_one(cx, handle, &workspace, LEFT);
        both = chips_say(cx, handle);
    }
    assert_eq!(both.len(), 2, "both panes draw a chip and each says its own count: {both:?}");
    let left = both.iter().copied().find(|count| *count != right[0]).expect("two counts");
    (scene, (left, right[0]))
}

/// The keyboard goes to `pane` as a key of the rail or a click on a disc sends it.
fn give(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    run(cx, handle, workspace, |ws, window, cx| ws.focus_pane(pane, window, cx));
}

/// The pane that the tab in front says has the keyboard.
fn focused_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Whether the keyboard is in the line to write in of this pane's Thread.
fn in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    let chat = chat_of(cx, workspace, pane);
    cx.update_window(handle, |_, window, cx| chat.read(cx).focus.is_focused(window)).expect("the window is open")
}

/// Whether the keyboard is on the chip `More` of this pane's field.
fn on_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    let chat = chat_of(cx, workspace, pane);
    cx.update_window(handle, |_, window, cx| chat.read(cx).stop_handle("chat-file-more", cx).is_focused(window)).expect("the window is open")
}

/// Whether the pane answers that the keyboard is in it: in its line to write in, or in a field that its Thread draws beside it (the list of files is one).
fn holds(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].holds_keyboard(window, cx)).expect("the window is open")
}

fn list_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).field_list_is_open())
}

/// The name of the stop that the keyboard is on, as the last frame that was drawn says it.
fn on_stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).expect("the window is open")
}

/// Where the keyboard is, for the message of a failed check: what the tab in front says, the panes whose line has it, the panes that answer that they have it, and the stop that it is on.
fn said(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> String {
    let fields: Vec<PaneId> = [LEFT, RIGHT].into_iter().filter(|pane| in_field(cx, handle, workspace, *pane)).collect();
    let holders: Vec<PaneId> = [LEFT, RIGHT].into_iter().filter(|pane| holds(cx, handle, workspace, *pane)).collect();
    let stop = on_stop(cx, handle);
    format!("the tab says pane {}; the line to write in has the keyboard in {fields:?}; the panes that hold it: {holders:?}; on the stop {stop:?}", focused_pane(cx, workspace))
}

/// A press of the pointer on the chip `More` of the field of this pane, where the Thread says that it drew it.
fn press_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    let chat = chat_of(cx, workspace, pane);
    let (x, y) = cx.update(|cx| chat.read(cx).field_chip_middle()).expect("the pane drew the chip");
    click_at(cx, handle, x, y);
    frames(cx, handle);
}

/// A press of the pointer on the middle of the control of this name (the names of the lines of a list, of which one list is open in the window).
fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let [x, y, width, height] = *spots(cx, handle, name).get(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    click_at(cx, handle, x + width / 2.0, y + height / 2.0);
    frames(cx, handle);
}

/// A place in the rows of this pane's Thread, under the name in its head and well above its field and the list that hangs from its chip: nothing there takes a press for itself.
fn below_the_head(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (f32, f32) {
    let name = format!("pane-head-name-{pane}");
    let [x, y, width, height] = *spots(cx, handle, "pane-head-name-").get(&name).unwrap_or_else(|| panic!("{name} is not drawn"));
    (x + width / 2.0, y + height + 60.0)
}

/// The keyboard comes to the chip of this pane as Tab brings it, and the window draws.
fn focus_chip(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    let chat = chat_of(cx, workspace, pane);
    cx.update_window(handle, |_, window, cx| {
        let stop = chat.read(cx).stop_handle("chat-file-more", cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-file-more"), "the keyboard is on the chip");
    })
    .expect("the window is open");
}

/// A key (or keys, as `simulate_keystrokes` takes them) is pressed, and the window draws.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    frames(cx, handle);
}

/// Enter is a key down and a key up on the chip (GPUI takes the two for a click).
fn enter(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).expect("the window is open");
    cx.run_until_parked();
    frames(cx, handle);
}

/// A letter is typed, as the system hands it to the app: the key it is on, and the text that the layout makes of it.
fn type_letter(cx: &mut TestAppContext, handle: AnyWindowHandle, letter: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(Keystroke { modifiers: Modifiers::none(), key: letter.to_string(), key_char: Some(letter.to_string()) }, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The letter that was typed is in the line of `pane` and in the line of no other.
fn typed_only_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, step: &str) {
    let drafts: Vec<(PaneId, String)> = [LEFT, RIGHT].into_iter().map(|each| (each, draft_of(cx, workspace, each))).collect();
    let wanted: Vec<(PaneId, String)> = [LEFT, RIGHT].into_iter().map(|each| (each, if each == pane { "q".to_string() } else { String::new() })).collect();
    assert_eq!(drafts, wanted, "{step}: the letter went to the line of pane {pane}");
}

/// The key that takes the keyboard to the previous pane and the one that takes it to the next, as the system of the test has them.
fn pane_previous() -> &'static str {
    if crate::os_words::windows_keys() { "ctrl-shift-[" } else { "cmd-[" }
}

fn pane_next() -> &'static str {
    if crate::os_words::windows_keys() { "ctrl-shift-]" } else { "cmd-]" }
}

/// The split of the tab is put at `share` for its first pane, and the window draws until the Threads have been told how wide their panes are.
fn split_at(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, share: f32) {
    run(cx, handle, workspace, move |ws, _, cx| {
        if let Node::Split { ratio, .. } = &mut ws.tabs[0].root {
            *ratio = share;
        }
        cx.notify();
    });
    frames(cx, handle);
}

#[gpui_kit::test]
fn a_press_on_the_chip_of_the_pane_beside_gives_the_keyboard_to_that_pane_and_takes_it_back_to_its_line_when_the_list_goes(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    let (left_files, right_files) = (attached(cx, &workspace, LEFT), attached(cx, &workspace, RIGHT));
    // The person is writing in the left pane, and presses the chip of the right one with the pointer: a press on a chip leaves the keyboard where it was.
    give(cx, handle, &workspace, LEFT);
    assert!(in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
    press_chip(cx, handle, &workspace, RIGHT);
    assert!(list_open(cx, &workspace, RIGHT) && !list_open(cx, &workspace, LEFT), "the list of the pane that was pressed is open, and only that");
    // The list is where the keyboard is, so the pane of the list is the pane that the window says has it, and the line of the pane beside has not.
    assert!(holds(cx, handle, &workspace, RIGHT), "{}", said(cx, handle, &workspace));
    assert_eq!(focused_pane(cx, &workspace), RIGHT, "{}", said(cx, handle, &workspace));
    assert!(!in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
    // Escape puts the list away, and the keyboard goes to the line to write in of the pane whose list it was, and not back to the pane that had it before the press.
    key(cx, handle, "escape");
    assert!(!list_open(cx, &workspace, RIGHT), "Escape puts the list away");
    assert!(in_field(cx, handle, &workspace, RIGHT) && !in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
    assert_eq!(focused_pane(cx, &workspace), RIGHT, "{}", said(cx, handle, &workspace));
    // What is typed next is written in that pane's line alone, and every file is where it was.
    type_letter(cx, handle, "q");
    typed_only_in(cx, &workspace, RIGHT, "after Escape");
    assert_eq!((attached(cx, &workspace, LEFT), attached(cx, &workspace, RIGHT)), (left_files, right_files), "no file went or came");
}

#[gpui_kit::test]
fn a_press_beside_the_list_of_the_pane_beside_puts_it_away_and_leaves_the_keyboard_in_the_pane_that_was_pressed(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    give(cx, handle, &workspace, LEFT);
    press_chip(cx, handle, &workspace, RIGHT);
    assert!(list_open(cx, &workspace, RIGHT), "the list is open");
    // A press on the blank room of the right pane, in its rows well above its list: the layer of the list holds the pointer, and the press only puts the list away.
    let (x, y) = below_the_head(cx, handle, RIGHT);
    click_at(cx, handle, x, y);
    frames(cx, handle);
    assert!(!list_open(cx, &workspace, RIGHT), "a press beside the list puts it away");
    assert!(in_field(cx, handle, &workspace, RIGHT) && !in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
    assert_eq!(focused_pane(cx, &workspace), RIGHT, "{}", said(cx, handle, &workspace));
}

#[gpui_kit::test]
fn a_press_in_the_pane_beside_the_pane_of_the_list_puts_the_list_away_and_the_keyboard_is_in_the_line_of_that_pane(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    let (left_files, right_files) = (attached(cx, &workspace, LEFT), attached(cx, &workspace, RIGHT));
    give(cx, handle, &workspace, LEFT);
    press_chip(cx, handle, &workspace, RIGHT);
    assert!(list_open(cx, &workspace, RIGHT) && holds(cx, handle, &workspace, RIGHT), "{}", said(cx, handle, &workspace));
    // A press on the blank room of the left pane is outside the layer of the list: the keyboard goes where the person pressed, and the list that lost it goes.
    let (x, y) = below_the_head(cx, handle, LEFT);
    click_at(cx, handle, x, y);
    frames(cx, handle);
    assert!(!list_open(cx, &workspace, RIGHT), "the list that lost the keyboard is put away");
    assert!(in_field(cx, handle, &workspace, LEFT) && !in_field(cx, handle, &workspace, RIGHT), "{}", said(cx, handle, &workspace));
    assert_eq!(focused_pane(cx, &workspace), LEFT, "{}", said(cx, handle, &workspace));
    type_letter(cx, handle, "q");
    typed_only_in(cx, &workspace, LEFT, "after the press in the pane beside");
    assert_eq!((attached(cx, &workspace, LEFT), attached(cx, &workspace, RIGHT)), (left_files, right_files), "no file went or came");
}

#[gpui_kit::test]
fn a_press_on_the_x_of_a_line_takes_the_file_off_the_pane_of_the_list_and_the_keyboard_stays_in_the_list(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    let (left_files, right_files) = (attached(cx, &workspace, LEFT), attached(cx, &workspace, RIGHT));
    give(cx, handle, &workspace, LEFT);
    press_chip(cx, handle, &workspace, RIGHT);
    // The x of the second line takes that line's file off, in the pane of the list and in no other, and the list stays up with the keyboard in it.
    press_named(cx, handle, "chat-file-list-1-remove");
    let mut wanted = right_files.clone();
    wanted.remove(1);
    assert_eq!(attached(cx, &workspace, RIGHT), wanted, "the second file of the right pane went and no other");
    assert_eq!(attached(cx, &workspace, LEFT), left_files, "nothing of the left pane's files was touched");
    assert!(list_open(cx, &workspace, RIGHT) && holds(cx, handle, &workspace, RIGHT), "{}", said(cx, handle, &workspace));
    assert_eq!(focused_pane(cx, &workspace), RIGHT, "{}", said(cx, handle, &workspace));
    key(cx, handle, "escape");
    assert!(in_field(cx, handle, &workspace, RIGHT) && !in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
}

#[gpui_kit::test]
fn the_keys_walk_the_list_of_one_pane_and_take_its_files_off_until_the_row_has_room_and_escape_leaves_the_keyboard_in_that_panes_line(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), (hidden_left, hidden_right)) = scene_with_overflow(cx);
    let (left_files, right_files) = (attached(cx, &workspace, LEFT), attached(cx, &workspace, RIGHT));
    // The keyboard comes to the chip of the right pane (the left pane has the keyboard in its line before), and Enter opens the list.
    give(cx, handle, &workspace, LEFT);
    focus_chip(cx, handle, &workspace, RIGHT);
    enter(cx, handle);
    assert!(list_open(cx, &workspace, RIGHT) && !list_open(cx, &workspace, LEFT), "Enter on the chip of the right pane opens its list");
    assert!(holds(cx, handle, &workspace, RIGHT) && focused_pane(cx, &workspace) == RIGHT, "{}", said(cx, handle, &workspace));
    // Down walks to the first line and Delete takes its file off, and the keyboard stays in the list, as many times as the row has files that it left out: then it has room for all that are left.
    for taken in 1..=hidden_right {
        key(cx, handle, "down");
        key(cx, handle, "delete");
        assert_eq!(attached(cx, &workspace, RIGHT), right_files[taken..].to_vec(), "file {taken} of the right pane went, in the order that they were put in");
        assert!(holds(cx, handle, &workspace, RIGHT), "after file {taken}: {}", said(cx, handle, &workspace));
    }
    assert_eq!(chips_say(cx, handle), [hidden_left], "the right pane has room for what is left and draws no chip, and the left pane's chip says what it did");
    assert_eq!(attached(cx, &workspace, LEFT), left_files, "nothing of the left pane's files was touched");
    // Escape puts the list away if the pane has not done it already, and the keyboard is in the line of the pane, drawn, with the pane in front for the window.
    if list_open(cx, &workspace, RIGHT) {
        key(cx, handle, "escape");
    }
    assert!(!list_open(cx, &workspace, RIGHT), "the list is put away");
    assert!(in_field(cx, handle, &workspace, RIGHT) && !in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
    assert_eq!(focused_pane(cx, &workspace), RIGHT, "{}", said(cx, handle, &workspace));
    type_letter(cx, handle, "q");
    typed_only_in(cx, &workspace, RIGHT, "after the files went");
}

#[gpui_kit::test]
fn each_pane_has_its_own_chip_and_line_back_when_the_lists_of_both_are_used_in_turn(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    for (pane, beside) in [(LEFT, RIGHT), (RIGHT, LEFT)] {
        give(cx, handle, &workspace, pane);
        focus_chip(cx, handle, &workspace, pane);
        enter(cx, handle);
        assert!(list_open(cx, &workspace, pane) && !list_open(cx, &workspace, beside), "pane {pane}: Enter on its chip opens its list and no other");
        assert_eq!(focused_pane(cx, &workspace), pane, "pane {pane}: {}", said(cx, handle, &workspace));
        // The first Escape puts the list away and the keyboard is on the chip that opened it, the pane's own; the second takes it to the line.
        key(cx, handle, "escape");
        assert!(!list_open(cx, &workspace, pane) && on_chip(cx, handle, &workspace, pane) && !on_chip(cx, handle, &workspace, beside), "pane {pane}: {}", said(cx, handle, &workspace));
        key(cx, handle, "escape");
        assert!(in_field(cx, handle, &workspace, pane) && !in_field(cx, handle, &workspace, beside), "pane {pane}: {}", said(cx, handle, &workspace));
        assert_eq!(focused_pane(cx, &workspace), pane, "pane {pane}: {}", said(cx, handle, &workspace));
    }
}

#[gpui_kit::test]
fn the_key_for_the_previous_pane_leaves_the_pane_whose_list_has_the_keyboard_and_the_list_goes(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    give(cx, handle, &workspace, LEFT);
    press_chip(cx, handle, &workspace, RIGHT);
    assert!(list_open(cx, &workspace, RIGHT), "the list of the right pane is open and has the keyboard");
    // The key is the window's own: it goes from the pane that has the keyboard (the right one, where the list is) to the one before it, and the list that lost the keyboard is put away.
    key(cx, handle, pane_previous());
    assert_eq!(focused_pane(cx, &workspace), LEFT, "Previous pane leaves the pane of the list: {}", said(cx, handle, &workspace));
    assert!(in_field(cx, handle, &workspace, LEFT) && !in_field(cx, handle, &workspace, RIGHT), "{}", said(cx, handle, &workspace));
    assert!(!list_open(cx, &workspace, RIGHT), "the list that has lost the keyboard is put away");
    type_letter(cx, handle, "q");
    typed_only_in(cx, &workspace, LEFT, "after Previous pane");
    // And the key for the next pane goes back to the right pane, to its line.
    key(cx, handle, pane_next());
    assert!(in_field(cx, handle, &workspace, RIGHT) && !in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
}

#[gpui_kit::test]
fn the_list_that_has_the_keyboard_in_a_pane_that_loses_its_room_gives_it_to_the_card_of_the_pane_and_the_line_has_it_when_the_pane_is_wide(cx: &mut TestAppContext) {
    let _bound = bounded();
    let ((_guard, handle, workspace), _) = scene_with_overflow(cx);
    let held = attached(cx, &workspace, RIGHT);
    give(cx, handle, &workspace, LEFT);
    focus_chip(cx, handle, &workspace, RIGHT);
    enter(cx, handle);
    assert!(list_open(cx, &workspace, RIGHT), "the list is open");
    // Down walks to the first line of the list, which is a stop of its own, in the list.
    key(cx, handle, "down");
    assert_eq!(on_stop(cx, handle).as_deref(), Some("chat-file-list-0"), "{}", said(cx, handle, &workspace));
    // The pane is made narrower than 200 points: it draws the card that says so, and no list or field, and the keyboard is not left on what is not drawn.
    split_at(cx, handle, &workspace, 0.9);
    assert!(!spots(cx, handle, "chat-give-up").is_empty(), "the right pane draws the card that says it has no room");
    assert!(in_field(cx, handle, &workspace, RIGHT), "the keyboard is on what the card draws: {}", said(cx, handle, &workspace));
    // The pane is wide again: the list that lost the keyboard is gone, the files are where they were, and the keyboard is in the line of the pane.
    split_at(cx, handle, &workspace, 0.5);
    assert!(spots(cx, handle, "chat-give-up").is_empty(), "the pane has room again");
    assert!(!list_open(cx, &workspace, RIGHT), "the list is put away");
    assert!(in_field(cx, handle, &workspace, RIGHT) && !in_field(cx, handle, &workspace, LEFT), "{}", said(cx, handle, &workspace));
    assert_eq!(attached(cx, &workspace, RIGHT), held, "no file of the right pane went");
    type_letter(cx, handle, "q");
    typed_only_in(cx, &workspace, RIGHT, "after the pane was wide again");
}
