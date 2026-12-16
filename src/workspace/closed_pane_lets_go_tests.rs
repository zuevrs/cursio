//! A pane that is closed lets go of what it made: its views, the terminal under it, for a Thread the field that the words are written in, and the place its head
//! has in the walk of the Tab key. A handle that
//! something still holds keeps its whole entity alive, with everything that entity owns and every timer it started, so each pane that was opened and closed
//! would stay behind. The panes are stand-ins on GPUI's test platform (a closed session, nothing is spawned). What is looked at is whether the handles still
//! lead to something once the window has drawn a few times after the close, which is when anything that waited on a frame or on a short timer has had its turn.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::testkit::steps::{settle, settle_clock, with};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a pane made, by name, each as a question that says whether it is still alive.
pub(super) type Made = Vec<(&'static str, Box<dyn Fn() -> bool>)>;

/// A window of two tabs: the first has one pane, `pane`, and the second a stand-in shell, so that closing the first leaves a window. What `told` is what the first pane's
/// program said (a Thread when it said hello), and a Thread has its view as it has once the window has heard the pane say that it holds one.
fn scene(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane], "first", window, cx);
        tab_of(&mut ws, &[pane + 1], "shell", window, cx);
        ws.active = 0;
        if !told.is_empty() {
            ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            ws.chat_changed(pane, window, cx);
        }
        ws
    })
}

fn hello() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some("s-one".into()) }]
}

/// One turn that is over, after the hello.
fn spoken() -> Vec<Event> {
    let turn = [
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The build is green.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 3 },
    ];
    hello().into_iter().chain(turn).collect()
}

pub(super) fn watch<T: 'static>(made: &mut Made, name: &'static str, entity: &Entity<T>) {
    let weak = entity.downgrade();
    made.push((name, Box::new(move || weak.upgrade().is_some())));
}

/// What the pane has made, as it stands in the window.
pub(super) fn made_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Made {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&pane];
        let mut made: Made = Vec::new();
        watch(&mut made, "the view of its screen", &pane.view);
        watch(&mut made, "its terminal", &pane.terminal);
        watch(&mut made, "its document view", &pane.tsp);
        if let Some(chat) = &pane.chat {
            watch(&mut made, "the view of its Thread", chat);
            watch(&mut made, "the field of its Thread", &chat.read(cx).composer);
        }
        made
    })
}

/// The pane is drawn, closed by the key's own way (`request_close_pane`), and the window draws on; the names of what is still alive are told.
fn alive_after_close(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>, then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> Vec<&'static str> {
    alive_after(cx, pane, told, then, |ws, window, cx| ws.request_close_pane(pane, false, window, cx))
}

/// `alive_after_close` with the close that `close` makes: the key's own way asks first about a pane where an agent works or waits, and `Stop and close` is what ends such a pane.
fn alive_after(
    cx: &mut TestAppContext,
    pane: PaneId,
    told: Vec<Event>,
    then: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>),
    close: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>),
) -> Vec<&'static str> {
    let (_guard, handle, workspace) = scene(cx, pane, told);
    // The pane is drawn, as it is while a person has it in front of them.
    settle(cx, handle);
    settle(cx, handle);
    with(cx, handle, &workspace, then);
    settle(cx, handle);
    let made = made_by(cx, &workspace, pane);
    assert!(!made.is_empty(), "the pane made something");
    with(cx, handle, &workspace, close);
    assert!(cx.update(|cx| !workspace.read(cx).panes.contains_key(&pane)), "the pane is gone from the window");
    for _ in 0..4 {
        settle(cx, handle);
    }
    the_keyboard_goes_to_the_palette_and_back(cx, handle, &workspace);
    made.into_iter().filter(|(_, alive)| alive()).map(|(name, _)| name).collect()
}

/// The window keeps the input handler of the field that last had the keyboard until another field takes it: one field for the whole window, never one for each pane that was
/// closed. So the keyboard goes to the search of the palette and back before what is left is counted.
pub(super) fn the_keyboard_goes_to_the_palette_and_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    with(cx, handle, workspace, |ws, window, cx| ws.toggle_palette(window, cx));
    settle(cx, handle);
    settle(cx, handle);
    with(cx, handle, workspace, |ws, window, cx| ws.toggle_palette(window, cx));
    for _ in 0..2 {
        settle(cx, handle);
    }
}

#[gpui_kit::test]
fn a_shell_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7101, Vec::new(), |_, _, _| {});
    assert!(alive.is_empty(), "a shell that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_that_said_nothing_and_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7111, hello(), |_, _, _| {});
    assert!(alive.is_empty(), "a Thread that said nothing and was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_with_words_in_its_field_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7121, hello(), |ws, window, cx| {
        let chat = ws.panes[&7121].chat.clone().expect("the Thread has its view");
        chat.update(cx, |chat, cx| chat.add_text("a few words", window, cx));
    });
    assert!(alive.is_empty(), "a Thread with words in its field that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_with_a_finished_turn_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7131, spoken(), |_, _, _| {});
    assert!(alive.is_empty(), "a Thread with a finished turn that was closed still holds: {alive:?}");
}

/// The place that the Tab key stops at in the head of a pane is kept by the name of the pane, and goes with the pane: a window that opens and closes panes for days does not keep
/// one, and the focus it was given, for every pane that it ever had.
#[gpui_kit::test]
fn the_tab_stop_of_the_head_of_a_closed_pane_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 7141, Vec::new());
    settle(cx, handle);
    settle(cx, handle);
    let kept = |cx: &mut TestAppContext| -> Vec<String> {
        cx.update(|cx| workspace.read(cx).files.card.stops.borrow().keys().filter(|name| name.starts_with("pane-head-")).cloned().collect())
    };
    assert!(kept(cx).contains(&"pane-head-7141".to_string()), "the head of a pane that is drawn has its stop");
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(7141, false, window, cx));
    for _ in 0..2 {
        settle(cx, handle);
    }
    assert!(!kept(cx).contains(&"pane-head-7141".to_string()), "the stop of the head of the pane that was closed is still kept: {:?}", kept(cx));
}

/// A Thread whose field had the keyboard, and then lost it to the tab in front, is closed from behind: the window had kept that field as the one that last had the keyboard, and nothing was drawn
/// that could have taken it back, so the field stayed in the window after its Thread was gone.
#[gpui_kit::test]
fn a_thread_that_had_the_keyboard_and_is_closed_from_behind_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7151, hello(), |ws, window, cx| {
        ws.active = 1;
        ws.focus_current(window, cx);
    });
    assert!(alive.is_empty(), "a Thread that had the keyboard and was closed from behind still holds: {alive:?}");
}

/// A Thread with a little of each kind of row that it draws: a thought, a tool that ran and printed, an answer with a table and a block of code in it, a note of the window's own, and a turn that
/// is over.
fn every_kind_of_row() -> Vec<Event> {
    let turn = [
        Event::User { text: "Fix the build and say what changed".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Thought { text: "The manifest names a crate that is gone.".into() },
        Event::ToolBegan { id: "call-1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "call-1".into(), title: "cargo test".into(), ok: true, details: vec![crate::chat::Detail::Output("12 passed".into())], stopped: false },
        Event::Said { text: "| file | change |\n|---|---|\n| `src/a.rs` | fixed |\n\n```rust\nfn main() {}\n```\n".into(), fresh: true },
        Event::Note { text: "Saved to the Thread".into(), bad: false },
        Event::Done { how: How::Fine, words: "Done".into(), secs: 9 },
    ];
    hello().into_iter().chain(turn).collect()
}

/// A Thread that waits at a question of the agent's: a turn at work, and a card that asks to run something.
fn waiting_at_a_question() -> Vec<Event> {
    let turn = [
        Event::User { text: "Run the tests".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 1 },
        Event::Ask {
            id: 1,
            what: crate::chat::AskKind::Permission,
            title: "Run the tests?".into(),
            details: vec![crate::chat::Detail::Output("$ cargo test".into())],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: crate::chat::Shape::default(),
        },
    ];
    hello().into_iter().chain(turn).collect()
}

/// A Thread at work: a turn that has begun and not ended, with a tool in hand.
fn at_work() -> Vec<Event> {
    let turn = [
        Event::User { text: "Fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("reading".into()), secs: 4 },
        Event::ToolBegan { id: "call-2".into(), title: "cargo build".into(), kind: "execute".into(), parent: None, agent: None, args: None },
    ];
    hello().into_iter().chain(turn).collect()
}

#[gpui_kit::test]
fn a_thread_with_every_kind_of_row_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_close(cx, 7161, every_kind_of_row(), |_, _, _| {});
    assert!(alive.is_empty(), "a Thread with a thought, a tool, a table, a block of code and a note that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_that_waits_at_a_question_and_is_closed_for_good_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after(cx, 7171, waiting_at_a_question(), |_, _, _| {}, |ws, window, cx| ws.close_tab_for_good(0, window, cx));
    assert!(alive.is_empty(), "a Thread that waited at a question and was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_thread_at_work_that_is_closed_for_good_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after(cx, 7181, at_work(), |_, _, _| {}, |ws, window, cx| ws.close_tab_for_good(0, window, cx));
    assert!(alive.is_empty(), "a Thread at work that was closed still holds: {alive:?}");
}

/// A Thread writes down the folder that it looks in for the files its answers name (`file_chip::keep_root`) under its own number in the app, and no Thread that is made later is given that
/// number: what a closed Thread leaves in that table stays for as long as the app runs. The Thread beside it, which stays, keeps its own.
#[gpui_kit::test]
fn the_folder_that_a_closed_thread_looked_in_for_files_is_let_go_of_and_the_thread_beside_it_keeps_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7191, 7192], "threads", window, cx);
        tab_of(&mut ws, &[7193], "shell", window, cx);
        ws.active = 0;
        for pane in [7191, 7192] {
            ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&hello(), cx));
            ws.chat_changed(pane, window, cx);
        }
        ws
    });
    settle(cx, handle);
    settle(cx, handle);
    let views = cx.update(|cx| {
        let ws = workspace.read(cx);
        [7191, 7192].map(|pane| ws.panes[&pane].chat.as_ref().expect("the pane is a Thread").entity_id())
    });
    let folder = |view| crate::chat_ui::file_folder_kept(view);
    assert!(
        folder(views[0]).is_some() && folder(views[1]).is_some(),
        "the frame of each Thread writes down the folder it looks in: {:?}",
        views.map(folder)
    );
    let made = made_by(cx, &workspace, 7191);
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(7191, false, window, cx));
    for _ in 0..4 {
        settle(cx, handle);
    }
    the_keyboard_goes_to_the_palette_and_back(cx, handle, &workspace);
    let alive: Vec<&str> = made.into_iter().filter(|(_, alive)| alive()).map(|(name, _)| name).collect();
    assert!(alive.is_empty(), "the Thread that was closed still holds: {alive:?}");
    assert_eq!(folder(views[0]), None, "the folder of the Thread that was closed is not kept");
    assert!(folder(views[1]).is_some(), "the Thread that stayed has its folder still: {:?}", folder(views[1]));
}

/// The names of what a window's panes made that is still alive once the window has been closed, as the red button of its title bar closes it, and the clock has gone on for a while: the
/// window's own model and what each pane of its two tabs made (`pane` is a Thread told `told`, and a stand-in shell beside it).
fn alive_after_window_closes(cx: &mut TestAppContext, pane: PaneId, told: Vec<Event>) -> Vec<&'static str> {
    let (_guard, handle, workspace) = scene(cx, pane, told);
    settle(cx, handle);
    settle(cx, handle);
    let mut made = made_by(cx, &workspace, pane);
    made.extend(made_by(cx, &workspace, pane + 1));
    watch(&mut made, "the model of the window", &workspace);
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(workspace);
    // What an entity owned is let go of when the app next flushes its effects, and a window that is closed with a Thread that is not at work has nothing left that would update the app
    // (no timer, no frame): the model of the window reads as gone while its panes are still held by it. So each tick of the clock is followed by an update, which is that flush.
    for _ in 0..8 {
        settle_clock(cx);
        cx.update(|_| ());
    }
    made.into_iter().filter(|(_, alive)| alive()).map(|(name, _)| name).collect()
}

/// A window that is closed lets go of its model and of everything that its panes made. Nothing that the window started (a timer that asks the model again, a watch, a table that holds a pane) may
/// keep it: a window that is opened and closed would leave its whole Thread behind.
#[gpui_kit::test]
fn a_window_with_a_finished_thread_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_window_closes(cx, 7301, spoken());
    assert!(alive.is_empty(), "a window with a finished Thread that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_window_with_a_thread_at_work_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_window_closes(cx, 7311, at_work());
    assert!(alive.is_empty(), "a window with a Thread at work that was closed still holds: {alive:?}");
}

#[gpui_kit::test]
fn a_window_with_a_thread_that_waits_at_a_question_that_is_closed_lets_go_of_what_it_made(cx: &mut TestAppContext) {
    let alive = alive_after_window_closes(cx, 7321, waiting_at_a_question());
    assert!(alive.is_empty(), "a window with a Thread that waits at a question that was closed still holds: {alive:?}");
}

/// A view with nothing in it, for the window below.
struct Bare;

impl gpui_kit::Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        gpui_kit::div()
    }
}

/// The same steps as the windows above, with nothing of the app in the window: a view that is alive here is held by the test platform, and one that is alive in the windows above is held by the app.
#[gpui_kit::test]
fn a_window_of_nothing_that_is_closed_lets_go_of_its_view(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |_, _| Bare);
    settle(cx, handle);
    let mut made: Made = Vec::new();
    watch(&mut made, "the view of the window", &view);
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    drop(view);
    for _ in 0..8 {
        settle_clock(cx);
    }
    assert!(made.iter().all(|(_, alive)| !alive()), "the test platform keeps the view of a window that was closed");
}

/// Windows opened and closed one after another, as a person opens one for a Thread and closes it all day: each lets go of what it made, whatever the ones before it left, and the terminal of
/// its Thread that something else still holds (the card of another window, a script) stays what it is without keeping a view of the closed window alive. Once that holder lets go, so does the terminal.
#[gpui_kit::test]
fn windows_opened_and_closed_one_after_another_each_let_go_and_a_terminal_held_elsewhere_keeps_only_itself(cx: &mut TestAppContext) {
    let mut held = Vec::new();
    for round in 0..4 {
        let pane: PaneId = 8300 + 10 * round;
        let (_guard, handle, workspace) = scene(cx, pane, spoken());
        settle(cx, handle);
        settle(cx, handle);
        let mut made = made_by(cx, &workspace, pane);
        // The terminal of the Thread is the one that something else holds, so it is alive for as long as that does, and what is asked is what it takes along.
        made.retain(|(name, _)| *name != "its terminal");
        made.extend(made_by(cx, &workspace, pane + 1));
        watch(&mut made, "the model of the window", &workspace);
        held.push(cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone()));
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        drop(workspace);
        for _ in 0..8 {
            settle_clock(cx);
            cx.update(|_| ());
        }
        let alive: Vec<&'static str> = made.into_iter().filter(|(_, alive)| alive()).map(|(name, _)| name).collect();
        assert!(alive.is_empty(), "round {round}: a terminal that is held elsewhere keeps alive: {alive:?}");
    }
    let weak: Vec<_> = held.iter().map(|terminal| terminal.downgrade()).collect();
    assert!(weak.iter().all(|terminal| terminal.upgrade().is_some()), "what is held is still there");
    drop(held);
    for _ in 0..4 {
        settle_clock(cx);
        cx.update(|_| ());
    }
    assert!(weak.iter().all(|terminal| terminal.upgrade().is_none()), "a terminal that nothing holds any more is still alive");
}

/// A 1 x 1 picture of a colour of its own for each `n`, as the bytes that an answer carries inline.
fn picture(n: usize) -> std::sync::Arc<gpui_kit::Image> {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([(n % 256) as u8, (n / 256) as u8, 7, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    std::sync::Arc::new(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, png))
}

/// The pictures that Threads draw from bytes are held in one room for the whole window, and nothing says whose each one was, so the picture that a Thread drew stays when the Thread is closed. The frames of
/// the Thread beside it give back what is over the room, the one drawn longest ago first, and that is the picture of the Thread that is gone: GPUI lets go of its pixels and its texture with it.
#[gpui_kit::test]
fn the_picture_that_a_closed_thread_drew_is_given_back_once_more_come_than_the_room_holds(cx: &mut TestAppContext) {
    use crate::picture_cache::{ROOM_OF_BYTES, noted, source_of_bytes, start_over};
    let _clock = crate::widgets::step_clock_in_test();
    start_over();
    let shown = picture(900);
    let words = format!("Here it is:\n\n![shot](data:image/png;base64,{})", crate::mcp::base64(&shown.bytes));
    let drew: Vec<Event> = hello()
        .into_iter()
        .chain([
            Event::User { text: "Show me".into(), queued: false, files: Vec::new() },
            Event::Said { text: words, fresh: true },
            Event::Done { how: How::Fine, words: "Done".into(), secs: 1 },
        ])
        .collect();
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7401, 7402], "threads", window, cx);
        ws.active = 0;
        for (pane, told) in [(7401, drew), (7402, hello())] {
            ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            ws.chat_changed(pane, window, cx);
        }
        ws
    });
    for _ in 0..3 {
        settle(cx, handle);
    }
    assert!(noted().contains(&shown.id), "the Thread that said it draws its picture from bytes: {:?}", noted());
    assert!(cx.update(|cx| shown.is_asset_cached(cx)), "and GPUI holds the picture");
    with(cx, handle, &workspace, |ws, window, cx| ws.request_close_pane(7401, false, window, cx));
    // Pictures that others drew, more than the room holds, and the time for the closed Thread's to be the one drawn longest ago and not drawn lately.
    for n in 0..ROOM_OF_BYTES.most + 4 {
        source_of_bytes(&picture(n));
    }
    for _ in 0..8 {
        settle(cx, handle);
    }
    assert!(!noted().contains(&shown.id), "the picture of the Thread that was closed is still held among {} pictures", noted().len());
    assert!(!cx.update(|cx| shown.is_asset_cached(cx)), "and GPUI still holds its pixels");
    assert_eq!(noted().len(), ROOM_OF_BYTES.most, "what is held is no more than the room");
    // The room is kept for the thread that runs the tests, so it is left empty for the test that comes next.
    start_over();
}
