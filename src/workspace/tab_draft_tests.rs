//! Files let go on the tab of a Thread that is not in front (`tab_draft.rs`): in the strip and in the list, on a tab of one pane and on the cards of a stack. A window of GPUI's test platform with
//! a stand-in Thread in each pane, told what an agent would say: nothing is started and nothing is asked of the system. The files are let go as a file manager lets them go
//! (`FileDropEvent`: they come in over a point, move on it and are let go), which is the platform's own event and not a real drag of the system.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::tab_draft::{self, Aim};
use super::*;
use crate::chat::Event;
use crate::chat_ui::ChatView;
use crate::reasons::{Reason, Spot};
use crate::config::{TabsHide, TabsLayout};
use crate::testkit::steps::{press_at, release_at, settle, wait, with};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, FileDropEvent, PlatformInput, TestAppContext};
use std::time::Duration;

/// The Thread in front, a Thread behind it, a stack of two Threads, a Terminal and a last Thread: a tab each, in this order.
const FRONT: PaneId = 9811;
const BACK: PaneId = 9812;
const HEAD: PaneId = 9813;
const TAIL: PaneId = 9814;
const SHELL: PaneId = 9815;
const LAST: PaneId = 9816;
const TABS: [&[PaneId]; 5] = [&[FRONT], &[BACK], &[HEAD, TAIL], &[SHELL], &[LAST]];
const THREADS: [PaneId; 5] = [FRONT, BACK, HEAD, TAIL, LAST];

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program of a pane tells, as the pump of the pane does.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A window with the five tabs in the strip or in the list as `layout` says, the first in front with the keyboard in its Thread.
fn scene(cx: &mut TestAppContext, layout: TabsLayout) -> Scene {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.tabs_hide = TabsHide::Never;
        for (n, panes) in TABS.iter().enumerate() {
            tab_of(&mut ws, panes, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    for pane in THREADS {
        let hello = Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("tab-draft-{pane}")) };
        tell(cx, &workspace, pane, &[Event::Reset, hello]);
    }
    settle(cx, handle);
    with(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(FRONT, window, cx));
    settle(cx, handle);
    (guard, handle, workspace)
}

/// Some files and a folder of a test's own, which are gone with it.
struct Fixtures {
    dir: PathBuf,
}

impl Fixtures {
    fn new(label: &str) -> Fixtures {
        let dir = std::env::temp_dir().join(format!("cursio-tab-draft-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder")).expect("a folder");
        for name in ["a.txt", "b.txt", "c.txt", "d.txt", "front.txt", "kept.txt"] {
            std::fs::write(dir.join(name), format!("words of {name}\n")).expect("a file");
        }
        Fixtures { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn paths(&self, names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| self.path(name)).collect()
    }

    /// The path as the Thread keeps it: text.
    fn kept(&self, names: &[&str]) -> Vec<String> {
        self.paths(names).iter().map(|path| path.to_string_lossy().into_owned()).collect()
    }
}

impl Drop for Fixtures {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn chat_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

fn attached(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).attached())
}

fn draft_text(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).draft(cx))
}

fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, text: &str) {
    let chat = chat_of(cx, workspace, pane);
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(text, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What was written to the program of a pane: an agent that was sent a message or started would have been.
fn written_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).written_bytes())
}

fn active(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).active)
}

fn tab_id(cx: &mut TestAppContext, workspace: &Entity<Workspace>, ix: usize) -> u64 {
    cx.update(|cx| workspace.read(cx).tabs[ix].id)
}

fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    with(cx, handle, workspace, |ws, window, cx| ws.panes[&pane].holds_keyboard(window, cx))
}

/// What the pane that has the keyboard in the tab in front says, as a note: the words, and whether they are of a fault.
fn note(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&ws.tabs[ws.active].focused].note.as_ref().map(|note| (note.text.clone(), note.bad))
    })
}

/// The note of the pane in front, taken: the next one is read on its own.
fn take_note(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    let said = note(cx, workspace);
    cx.update(|cx| {
        workspace.update(cx, |ws, _| {
            let focused = ws.tabs[ws.active].focused;
            ws.panes.get_mut(&focused).expect("the pane").note = None;
        })
    });
    said
}

/// The middle of the control called `name`, once a frame has drawn it.
fn centre_of(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> gpui_kit::Point<gpui_kit::Pixels> {
    for _ in 0..3 {
        spots(cx, handle, prefix);
    }
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", spots(cx, handle, prefix).keys().collect::<Vec<_>>()));
    point(px(x), px(y))
}

/// Files come in over `at` and move on it: what is under it is lit, if it would take them.
fn carry(cx: &mut TestAppContext, handle: AnyWindowHandle, at: gpui_kit::Point<gpui_kit::Pixels>, paths: &[PathBuf]) {
    let carried = ExternalPaths(paths.to_vec().into());
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position: at, paths: carried }), cx);
        window.render_frame(cx);
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position: at }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The files that are over the window are let go at `at`.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, at: gpui_kit::Point<gpui_kit::Pixels>) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position: at }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The files leave the window without being let go (Escape, or the pointer taken away).
fn leave(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Exited), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Files carried over a control and let go on it.
fn drop_on(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str, paths: &[PathBuf]) {
    let at = centre_of(cx, handle, prefix, name);
    carry(cx, handle, at, paths);
    let_go(cx, handle, at);
}

/// The targets that were lit, of those that were asked while files were over them, in the order they were asked.
fn lit(asked: &[(Aim, bool)]) -> Vec<Aim> {
    let mut aims: Vec<Aim> = Vec::new();
    for (aim, on) in asked {
        if *on && !aims.contains(aim) {
            aims.push(*aim);
        }
    }
    aims
}

/// The control that is the tab at `ix` as a whole: its chip in the strip, its row in the list.
fn tab_control(layout: TabsLayout, ix: usize) -> (&'static str, String) {
    match layout {
        TabsLayout::Horizontal => ("tab-", format!("tab-{ix}")),
        _ => ("side-tab-", format!("side-tab-{ix}")),
    }
}

const LAYOUTS: [TabsLayout; 2] = [TabsLayout::Horizontal, TabsLayout::Vertical];

#[gpui_kit::test]
fn files_over_a_tab_light_that_tab_alone_and_let_go_they_go_onto_its_message_and_nowhere_else(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("core");
        let (_guard, handle, workspace) = scene(cx, layout);
        let (prefix, chip) = tab_control(layout, 1);
        type_into(cx, handle, &workspace, FRONT, "front words");
        type_into(cx, handle, &workspace, BACK, "back words");
        let chat = chat_of(cx, &workspace, FRONT);
        cx.update(|cx| chat.update(cx, |chat, cx| chat.attach(&files.paths(&["front.txt"]), cx)));
        assert!(keyboard_in(cx, handle, &workspace, FRONT), "{layout:?}: the keyboard is in the Thread in front");
        let (written_front, written_back) = (written_to(cx, &workspace, FRONT), written_to(cx, &workspace, BACK));

        let at = centre_of(cx, handle, prefix, &chip);
        let _ = tab_draft::take_lights();
        carry(cx, handle, at, &files.paths(&["a.txt"]));
        let asked = tab_draft::take_lights();
        let back = tab_id(cx, &workspace, 1);
        assert_eq!(lit(&asked), [Aim::tab(back)], "{layout:?}: the tab under the pointer is the one target that lights: {asked:?}");
        let_go(cx, handle, at);

        assert_eq!(attached(cx, &workspace, BACK), files.kept(&["a.txt"]), "{layout:?}: the file is on the message of the tab it was let go on");
        assert_eq!(draft_text(cx, &workspace, BACK), "back words", "{layout:?}: its words are where they were");
        assert_eq!(attached(cx, &workspace, FRONT), files.kept(&["front.txt"]), "{layout:?}: the message in front has what it had");
        assert_eq!(draft_text(cx, &workspace, FRONT), "front words", "{layout:?}: and its words");
        for other in [HEAD, TAIL, LAST] {
            assert!(attached(cx, &workspace, other).is_empty(), "{layout:?}: no other Thread got it: {other}");
        }
        assert_eq!(active(cx, &workspace), 0, "{layout:?}: the tab in front is still the tab in front");
        assert!(keyboard_in(cx, handle, &workspace, FRONT), "{layout:?}: and the keyboard is where it was");
        assert!(!keyboard_in(cx, handle, &workspace, BACK), "{layout:?}: no focus went to the tab that took the files");
        assert_eq!(written_to(cx, &workspace, FRONT), written_front, "{layout:?}: nothing was sent to the agent in front");
        assert_eq!(written_to(cx, &workspace, BACK), written_back, "{layout:?}: nor to the agent that took the files: they are a draft and are not sent");
        let said = note(cx, &workspace).expect("the person is told");
        assert_eq!(said, ("Added 1 file to tab 1".to_string(), false), "{layout:?}");
    }
}

#[gpui_kit::test]
fn what_has_no_thread_to_take_files_is_not_lit_and_says_why_when_they_are_let_go(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("noThread");
        let (_guard, handle, workspace) = scene(cx, layout);
        let (prefix, chip) = tab_control(layout, 3);
        let at = centre_of(cx, handle, prefix, &chip);
        let _ = tab_draft::take_lights();
        carry(cx, handle, at, &files.paths(&["a.txt"]));
        let asked = tab_draft::take_lights();
        let shell = tab_id(cx, &workspace, 3);
        assert!(lit(&asked).is_empty(), "{layout:?}: a Terminal is lit by nothing: {asked:?}");
        assert!(asked.contains(&(Aim::tab(shell), false)), "{layout:?}: the Terminal was asked: {asked:?}");
        let_go(cx, handle, at);
        for pane in THREADS {
            assert!(attached(cx, &workspace, pane).is_empty(), "{layout:?}: nothing went to {pane}");
        }
        assert_eq!(note(cx, &workspace), Some((crate::reasons::Reason::DropNoThread.at(crate::reasons::Spot::Notice).to_string(), false)), "{layout:?}");
        assert_eq!(active(cx, &workspace), 0);
    }
}

/// A point `from_right` points in from the right edge of the control called `name`, in the middle of its height: on the control itself and on none of the cards that it holds.
fn by_right_edge(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str, from_right: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    centre_of(cx, handle, prefix, name);
    let (x, y, width, height, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    point(px(x + width - from_right), px(y + height / 2.0))
}

/// The card of the stack of the tab at `ix` that stands in `slot`: a card of the strip, or the zone of the card in the fan of the list.
fn card_control(layout: TabsLayout, ix: usize, slot: usize) -> (&'static str, String) {
    match layout {
        TabsLayout::Horizontal => ("tab-disc-", format!("tab-disc-{ix}-{slot}")),
        _ => ("side-drop-", format!("side-drop-{ix}-{slot}")),
    }
}

/// What was said where the person is looking, as the table of reasons has it.
fn said_as(reason: Reason) -> Option<(String, bool)> {
    Some((reason.at(Spot::Notice).to_string(), false))
}

#[gpui_kit::test]
fn on_a_stack_the_card_under_the_pointer_takes_the_files_and_the_tab_as_a_whole_asks_which(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("stack");
        let (_guard, handle, workspace) = scene(cx, layout);
        let stack = tab_id(cx, &workspace, 2);
        let mut took = Vec::new();
        for (slot, name) in ["a.txt", "b.txt"].into_iter().enumerate() {
            // The sidebar exposes individual pane targets once the files reach the row.
            if layout == TabsLayout::Vertical {
                let over = centre_of(cx, handle, "side-tab-", "side-tab-2");
                carry(cx, handle, over, &files.paths(&[name]));
                settle(cx, handle);
            }
            let (prefix, card) = card_control(layout, 2, slot);
            let at = centre_of(cx, handle, prefix, &card);
            let _ = tab_draft::take_lights();
            if layout == TabsLayout::Vertical {
                carry_on(cx, handle, at);
            } else {
                carry(cx, handle, at, &files.paths(&[name]));
            }
            let asked = tab_draft::take_lights();
            let aims = lit(&asked);
            let [Aim { tab, pane: Some(pane) }] = aims.as_slice() else { panic!("{layout:?}: card {slot} lights one target and no other: {asked:?}") };
            assert_eq!(*tab, stack, "{layout:?}: it is a card of this stack");
            let_go(cx, handle, at);
            assert_eq!(attached(cx, &workspace, *pane), files.kept(&[name]), "{layout:?}: card {slot} took the file that was let go on it");
            let said = note(cx, &workspace).expect("the person is told").0;
            assert!(said.starts_with("Added 1 file to ") && !said.contains(" in "), "{layout:?}: the note names the Thread that took the file, not the tab that holds it: {said}");
            took.push(*pane);
        }
        took.sort();
        assert_eq!(took, [HEAD, TAIL], "{layout:?}: the two cards are the two Threads of the stack, one file each");
        for other in [FRONT, BACK, LAST] {
            assert!(attached(cx, &workspace, other).is_empty(), "{layout:?}: no Thread outside the stack got a file: {other}");
        }
        assert_eq!(active(cx, &workspace), 0, "{layout:?}: the tab in front is where it was");

        // The tab as a whole is no one's: no Thread of the stack is the one in front, the last used or the first, and the files say which of them.
        let (prefix, chip) = tab_control(layout, 2);
        let at = by_right_edge(cx, handle, prefix, &chip, 6.0);
        let _ = take_note(cx, &workspace);
        let _ = tab_draft::take_lights();
        carry(cx, handle, at, &files.paths(&["c.txt"]));
        let asked = tab_draft::take_lights();
        assert!(lit(&asked).is_empty(), "{layout:?}: the tab of several Threads is lit by nothing: {asked:?}");
        let_go(cx, handle, at);
        assert_eq!(note(cx, &workspace), said_as(Reason::DropSeveralPanes), "{layout:?}");
        assert_eq!(attached(cx, &workspace, HEAD).len() + attached(cx, &workspace, TAIL).len(), 2, "{layout:?}: and nothing more went to either");
    }
}

#[gpui_kit::test]
fn a_tab_is_named_by_its_number_so_a_move_or_a_new_name_changes_nothing_and_a_tab_that_closed_is_told_so(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("identity");
        let (_guard, handle, workspace) = scene(cx, layout);
        let back = tab_id(cx, &workspace, 1);
        let (prefix, chip) = tab_control(layout, 1);
        let at = centre_of(cx, handle, prefix, &chip);
        carry(cx, handle, at, &files.paths(&["a.txt"]));
        // While the files are over the tab it is given another name and moved a place along. What the strip draws where the pointer is names another tab now, and the files go to the one
        // under them, wherever it stands and whatever it is called: the target is a tab's number, never its place or its title.
        with(cx, handle, &workspace, |ws, window, cx| {
            ws.tabs[1].name = Some("renamed".to_string());
            ws.move_tab_by(1, 1, window, cx);
        });
        assert_eq!(tab_id(cx, &workspace, 2), back, "{layout:?}: the tab moved one place along");
        let (prefix, chip) = tab_control(layout, 2);
        let now = centre_of(cx, handle, prefix, &chip);
        let _ = tab_draft::take_lights();
        carry_on(cx, handle, now);
        assert_eq!(lit(&tab_draft::take_lights()), [Aim::tab(back)], "{layout:?}: the tab that moved is the one that is lit where it is now");
        let_go(cx, handle, now);
        assert_eq!(attached(cx, &workspace, BACK), files.kept(&["a.txt"]), "{layout:?}: the files went to the Thread of that tab, where it is now");
        for other in [FRONT, HEAD, TAIL, LAST] {
            assert!(attached(cx, &workspace, other).is_empty(), "{layout:?}: and to no other: {other}");
        }
        assert_eq!(note(cx, &workspace), Some(("Added 1 file to renamed".to_string(), false)), "{layout:?}: the tab is called what it is called now");

        // A tab that is closed while the files are over it takes nothing, and the Thread that has the keyboard does not take them in its place. What the strip draws where it stood is
        // not it: files let go on a place that no tab has go nowhere, and a drop that was aimed at the tab before it closed is told it is gone.
        let last = tab_id(cx, &workspace, 4);
        let (prefix, chip) = tab_control(layout, 4);
        let at = centre_of(cx, handle, prefix, &chip);
        carry(cx, handle, at, &files.paths(&["b.txt"]));
        with(cx, handle, &workspace, |ws, window, cx| ws.close_tab_for_good(4, window, cx));
        assert!(cx.update(|cx| workspace.read(cx).tabs.iter().all(|tab| tab.id != last)), "{layout:?}: the tab is closed");
        leave(cx, handle);
        let _ = take_note(cx, &workspace);
        let paths = files.paths(&["b.txt"]);
        with(cx, handle, &workspace, |ws, window, cx| ws.drop_files_on(Aim::tab(last), &paths, window, cx));
        assert_eq!(note(cx, &workspace), said_as(Reason::DropTabGone), "{layout:?}");
        for pane in [FRONT, HEAD, TAIL] {
            assert!(attached(cx, &workspace, pane).is_empty(), "{layout:?}: nothing was put on the Thread of another tab: {pane}");
        }
        assert_eq!(attached(cx, &workspace, BACK), files.kept(&["a.txt"]), "{layout:?}: the tab that took the first file has just it");

        // A pane that is not in the tab that a drop names is gone for it, as a pane that left a stack is.
        let (stack, front_tab) = (tab_id(cx, &workspace, 1), tab_id(cx, &workspace, 0));
        let _ = take_note(cx, &workspace);
        let paths = files.paths(&["c.txt"]);
        with(cx, handle, &workspace, |ws, window, cx| ws.drop_files_on(Aim::card(stack, FRONT), &paths, window, cx));
        assert_eq!(note(cx, &workspace), said_as(Reason::DropTabGone), "{layout:?}: pane {FRONT} is in tab {front_tab}, not in tab {stack}");
        assert!(attached(cx, &workspace, FRONT).is_empty(), "{layout:?}");
    }
}

#[gpui_kit::test]
fn two_tabs_of_one_name_are_told_apart_as_the_strip_tells_them_and_each_takes_its_own_files(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("twins");
        let (_guard, handle, workspace) = scene(cx, layout);
        with(cx, handle, &workspace, |ws, _, _| ws.tabs[4].name = Some("tab 1".to_string()));
        settle(cx, handle);
        let titles: Vec<String> = cx.update(|cx| {
            let ws = workspace.read(cx);
            let agents = ws.agents(cx);
            ws.tab_titles(&agents, cx).iter().map(|title| title.to_string()).collect()
        });
        assert_ne!(titles[1], titles[4], "{layout:?}: the strip tells the two apart: {titles:?}");
        let (prefix, chip) = tab_control(layout, 4);
        drop_on(cx, handle, prefix, &chip, &files.paths(&["a.txt"]));
        assert_eq!(attached(cx, &workspace, LAST), files.kept(&["a.txt"]), "{layout:?}: the tab that was let go on took it");
        assert!(attached(cx, &workspace, BACK).is_empty(), "{layout:?}: its twin did not");
        assert_eq!(note(cx, &workspace), Some((format!("Added 1 file to {}", titles[4]), false)), "{layout:?}: the note names it as the strip does");
    }
}

/// One way for a Thread to be unable to take files just now, made as the window itself makes it, how it is undone, and the sentence that says why.
struct Unavailable {
    state: &'static str,
    make: fn(&mut Workspace),
    undo: fn(&mut Workspace),
    reason: Reason,
}

fn unavailable() -> Vec<Unavailable> {
    vec![
        Unavailable {
            state: "behind the agent's own screen",
            make: |ws| ws.panes.get_mut(&BACK).expect("the pane").chat_shown = false,
            undo: |ws| ws.panes.get_mut(&BACK).expect("the pane").chat_shown = true,
            reason: Reason::DropThreadHidden,
        },
        Unavailable {
            state: "a page where no agent is chosen yet",
            make: |ws| ws.panes.get_mut(&BACK).expect("the pane").page = true,
            undo: |ws| ws.panes.get_mut(&BACK).expect("the pane").page = false,
            reason: Reason::DropNoAgent,
        },
        Unavailable {
            state: "being moved to another project",
            make: |ws| ws.panes.get_mut(&BACK).expect("the pane").attaching = Some(thread_attach::Attaching { token: 1, candidate: None, picked: PathBuf::new() }),
            undo: |ws| ws.panes.get_mut(&BACK).expect("the pane").attaching = None,
            reason: Reason::DropThreadBusy,
        },
    ]
}

#[gpui_kit::test]
fn a_thread_that_cannot_take_files_just_now_is_not_lit_and_says_why_and_takes_them_when_it_can_again(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        for Unavailable { state, make, undo, reason } in unavailable() {
            let files = Fixtures::new("unavailable");
            let (_guard, handle, workspace) = scene(cx, layout);
            with(cx, handle, &workspace, |ws, _, _| make(ws));
            settle(cx, handle);
            let (prefix, chip) = tab_control(layout, 1);
            let at = centre_of(cx, handle, prefix, &chip);
            let _ = tab_draft::take_lights();
            carry(cx, handle, at, &files.paths(&["a.txt"]));
            let asked = tab_draft::take_lights();
            assert!(lit(&asked).is_empty(), "{layout:?}, {state}: nothing is lit: {asked:?}");
            let_go(cx, handle, at);
            assert_eq!(note(cx, &workspace), said_as(reason), "{layout:?}, {state}");
            for pane in THREADS {
                assert!(attached(cx, &workspace, pane).is_empty(), "{layout:?}, {state}: nothing was put on {pane}");
            }
            assert_eq!(active(cx, &workspace), 0, "{layout:?}, {state}");

            // The files were not kept for later, and once the Thread can take them a drop is as good as any.
            with(cx, handle, &workspace, |ws, _, _| undo(ws));
            settle(cx, handle);
            assert!(attached(cx, &workspace, BACK).is_empty(), "{layout:?}, {state}: nothing is put on it by the Thread coming back");
            drop_on(cx, handle, prefix, &chip, &files.paths(&["b.txt"]));
            assert_eq!(attached(cx, &workspace, BACK), files.kept(&["b.txt"]), "{layout:?}, {state}: it takes the next drop");
        }
    }
}

#[gpui_kit::test]
fn folders_still_open_as_tabs_from_a_tab_and_a_drop_of_both_kinds_or_of_what_is_gone_does_nothing_at_all(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("kinds");
        let (_guard, handle, workspace) = scene(cx, layout);
        let (prefix, chip) = tab_control(layout, 1);
        let tabs = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).tabs.len());
        assert_eq!(tabs(cx), 5);

        // Files and a folder together are no drop that does one thing: nothing opens and nothing is attached.
        drop_on(cx, handle, prefix, &chip, &files.paths(&["a.txt", "folder"]));
        assert_eq!(tabs(cx), 5, "{layout:?}: no tab opened for the folder of a mixed drop");
        assert_eq!(note(cx, &workspace), said_as(Reason::DropMixed), "{layout:?}");
        assert!(attached(cx, &workspace, BACK).is_empty(), "{layout:?}: and no file went along");
        let _ = take_note(cx, &workspace);

        // What is not there says so.
        drop_on(cx, handle, prefix, &chip, &files.paths(&["missing.txt"]));
        assert_eq!(note(cx, &workspace), said_as(Reason::DropGone), "{layout:?}");
        assert!(attached(cx, &workspace, BACK).is_empty(), "{layout:?}");
        let _ = take_note(cx, &workspace);

        // A folder let go on a tab opens as a tab, as it does anywhere on the strip.
        drop_on(cx, handle, prefix, &chip, &files.paths(&["folder"]));
        assert_eq!(tabs(cx), 6, "{layout:?}: the folder opened as a tab");
        for pane in THREADS {
            assert!(attached(cx, &workspace, pane).is_empty(), "{layout:?}: and no Thread got it as a file: {pane}");
        }
    }
}

#[gpui_kit::test]
fn the_files_keep_their_order_a_file_that_is_along_already_is_not_put_twice_and_what_does_not_fit_is_told(cx: &mut TestAppContext) {
    let files = Fixtures::new("counts");
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    let (prefix, chip) = tab_control(TabsLayout::Horizontal, 1);
    let said = |cx: &mut TestAppContext| take_note(cx, &workspace);

    drop_on(cx, handle, prefix, &chip, &files.paths(&["c.txt", "a.txt", "b.txt"]));
    assert_eq!(attached(cx, &workspace, BACK), files.kept(&["c.txt", "a.txt", "b.txt"]), "they go along in the order they were let go");
    assert_eq!(said(cx), Some(("Added 3 files to tab 1".to_string(), false)));

    drop_on(cx, handle, prefix, &chip, &files.paths(&["a.txt", "d.txt"]));
    assert_eq!(attached(cx, &workspace, BACK), files.kept(&["c.txt", "a.txt", "b.txt", "d.txt"]), "the file that was along stays where it was and the new one comes after");
    assert_eq!(said(cx), Some(("Added 1 file to tab 1".to_string(), false)));

    drop_on(cx, handle, prefix, &chip, &files.paths(&["a.txt"]));
    assert_eq!(attached(cx, &workspace, BACK).len(), 4, "a file that is along already is not put again");
    assert_eq!(said(cx), Some(("1 file is in the message of tab 1 already".to_string(), false)));

    // Up to the most that a message takes, and then no more: what did not fit is counted, and said as a fault.
    let most = crate::chat::MOST_FILES_WITH_A_MESSAGE;
    let extra: Vec<PathBuf> = (0..most + 2).map(|n| files.path(&format!("extra-{n}.txt"))).collect();
    for path in &extra {
        std::fs::write(path, "x").expect("a file");
    }
    drop_on(cx, handle, prefix, &chip, &extra);
    assert_eq!(attached(cx, &workspace, BACK).len(), most, "the message holds the most it can");
    let (words, bad) = said(cx).expect("the person is told");
    assert!(bad && words.starts_with(&format!("Added {} of {} files to tab 1", most - 4, most + 2)), "{words}");

    drop_on(cx, handle, prefix, &chip, &files.paths(&["front.txt", "kept.txt"]));
    assert_eq!(attached(cx, &workspace, BACK).len(), most, "a full message takes none");
    assert_eq!(said(cx), Some(("Nothing was added to tab 1: the files could not be attached".to_string(), true)));
}

#[gpui_kit::test]
fn files_that_are_carried_away_without_being_let_go_leave_nothing_behind_and_the_next_drop_still_lands(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("cancel");
        let (_guard, handle, workspace) = scene(cx, layout);
        let (prefix, chip) = tab_control(layout, 1);
        let at = centre_of(cx, handle, prefix, &chip);
        let _ = tab_draft::take_lights();
        carry(cx, handle, at, &files.paths(&["a.txt"]));
        assert_eq!(lit(&tab_draft::take_lights()).len(), 1, "{layout:?}: the tab is lit while the files are over it");
        leave(cx, handle);
        assert!(attached(cx, &workspace, BACK).is_empty(), "{layout:?}: nothing was attached");
        assert_eq!(note(cx, &workspace), None, "{layout:?}: nothing was said");
        assert_eq!(active(cx, &workspace), 0, "{layout:?}");
        assert!(keyboard_in(cx, handle, &workspace, FRONT), "{layout:?}: the keyboard is where it was");
        let _ = tab_draft::take_lights();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        assert!(tab_draft::take_lights().is_empty(), "{layout:?}: nothing is lit once the files are gone");
        // A let-go with nothing carried is no drop.
        let_go(cx, handle, at);
        assert!(attached(cx, &workspace, BACK).is_empty(), "{layout:?}: no drag, no drop");
        // And the next drop is as good as the first.
        drop_on(cx, handle, prefix, &chip, &files.paths(&["b.txt"]));
        assert_eq!(attached(cx, &workspace, BACK), files.kept(&["b.txt"]), "{layout:?}");
    }
}

/// A click made as the mouse makes it: the button goes down on the control called `name`, a frame is drawn, and it comes up on it.
fn click_on(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) {
    centre_of(cx, handle, prefix, name);
    let at = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    press_at(cx, handle, at);
    cx.run_until_parked();
    release_at(cx, handle, at);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_click_back_to_the_thread_that_took_the_files_and_to_one_that_has_not_begun_shows_each_as_it_was(cx: &mut TestAppContext) {
    for layout in LAYOUTS {
        let files = Fixtures::new("back");
        let (_guard, handle, workspace) = scene(cx, layout);
        let first = chat_of(cx, &workspace, BACK).entity_id();
        drop_on(cx, handle, tab_control(layout, 1).0, &tab_control(layout, 1).1, &files.paths(&["a.txt"]));
        let prefix = tab_control(layout, 0).0;
        for ix in [1, 0, 4, 0, 1, 2, 0, 1, 0] {
            click_on(cx, handle, prefix, &format!("{prefix}{ix}"));
            assert_eq!(active(cx, &workspace), ix, "{layout:?}: the click on tab {ix} brought it to the front");
        }
        assert_eq!(chat_of(cx, &workspace, BACK).entity_id(), first, "{layout:?}: it is the Thread that took the files, not another that was made in its place");
        assert_eq!(attached(cx, &workspace, BACK), files.kept(&["a.txt"]), "{layout:?}: the files are on its message still");
        assert!(attached(cx, &workspace, FRONT).is_empty() && attached(cx, &workspace, LAST).is_empty(), "{layout:?}: a Thread that has not begun has no files it was not given");
    }
}

/// The files that are carried move on to `at`: what is under it is lit if it would take them.
fn carry_on(cx: &mut TestAppContext, handle: AnyWindowHandle, at: gpui_kit::Point<gpui_kit::Pixels>) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position: at }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn tray_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).stack_tray.borrow().is_open())
}

#[gpui_kit::test]
fn a_rest_of_the_files_over_a_stack_opens_its_tray_and_a_target_of_it_takes_them_and_a_drag_that_ends_puts_it_away(cx: &mut TestAppContext) {
    let layout = TabsLayout::Horizontal;
    let files = Fixtures::new("tray");
    let (_guard, handle, workspace) = scene(cx, layout);
    let stack = tab_id(cx, &workspace, 2);
    let (prefix, door) = card_control(layout, 2, 0);
    let at = centre_of(cx, handle, prefix, &door);
    carry(cx, handle, at, &files.paths(&["a.txt"]));
    assert!(!tray_open(cx, &workspace), "files that have only just come are no rest: no tray yet");
    wait(cx, tab_tray::OPEN_AFTER + Duration::from_millis(50));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(tray_open(cx, &workspace), "files that rest on the stack open the tray, as a pointer that rests does");

    // A target of the tray is a Thread of the stack, and what is carried on to it is lit and let go there.
    let target = centre_of(cx, handle, "tab-tray-", "tab-tray-2-1");
    let _ = tab_draft::take_lights();
    carry_on(cx, handle, target);
    let asked = tab_draft::take_lights();
    let aims = lit(&asked);
    let [Aim { tab, pane: Some(pane) }] = aims.as_slice() else { panic!("one target of the tray is lit and no other: {asked:?}") };
    assert_eq!(*tab, stack);
    let_go(cx, handle, target);
    assert_eq!(attached(cx, &workspace, *pane), files.kept(&["a.txt"]), "the Thread that the target stands for took the file");
    let other = if *pane == HEAD { TAIL } else { HEAD };
    assert!(attached(cx, &workspace, other).is_empty(), "and its neighbour in the stack did not");
    assert!(!tray_open(cx, &workspace), "the tray goes with the drag");
    assert_eq!(active(cx, &workspace), 0, "the tab in front is where it was");

    // A drag that is cancelled while the tray is open puts it away too, and one that only passes over opens none.
    carry(cx, handle, at, &files.paths(&["b.txt"]));
    wait(cx, tab_tray::OPEN_AFTER + Duration::from_millis(50));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(tray_open(cx, &workspace));
    leave(cx, handle);
    assert!(!tray_open(cx, &workspace), "no drag, no tray");
    carry(cx, handle, at, &files.paths(&["c.txt"]));
    leave(cx, handle);
    wait(cx, tab_tray::OPEN_AFTER + Duration::from_millis(50));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(!tray_open(cx, &workspace), "files that passed over and went away opened nothing");
    assert_eq!(attached(cx, &workspace, HEAD).len() + attached(cx, &workspace, TAIL).len(), 1, "and nothing was put anywhere by the two that were cancelled");

    // Files that rest on the chip of the stack, away from its cards, open the tray too: the choice is shown before a drop on the chip has to refuse.
    let (prefix, chip) = tab_control(layout, 2);
    let on_title = by_right_edge(cx, handle, prefix, &chip, 6.0);
    carry(cx, handle, on_title, &files.paths(&["d.txt"]));
    wait(cx, tab_tray::OPEN_AFTER + Duration::from_millis(50));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(tray_open(cx, &workspace), "files that rest on the chip of a stack open its tray");
    leave(cx, handle);
    assert!(!tray_open(cx, &workspace), "and it goes with them");
}

// A closed row has no second drop target. A drag reveals it until the files leave.
fn fan_targets(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    spots(cx, handle, "side-drop-").contains_key("side-drop-2-1")
}

#[gpui_kit::test]
fn files_over_the_fan_of_a_stack_open_it_and_files_that_go_away_leave_it_shut(cx: &mut TestAppContext) {
    let files = Fixtures::new("fan");
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Vertical);
    assert!(!fan_targets(cx, handle));
    let at = centre_of(cx, handle, "side-mark-", "side-mark-2-0");
    carry(cx, handle, at, &files.paths(&["a.txt"]));
    settle(cx, handle);
    assert!(fan_targets(cx, handle), "files carried over the cards of a stack open its fan");
    // They go away without being let go, and the pointer that is last known to be over the fan is no pointer that arrived: it stays shut.
    leave(cx, handle);
    settle(cx, handle);
    wait(cx, Duration::from_millis(400));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(!fan_targets(cx, handle), "files that went away leave the fan as it was");
    assert!(attached(cx, &workspace, HEAD).is_empty() && attached(cx, &workspace, TAIL).is_empty(), "and nothing was put on a Thread");

    // Files over the row of the stack, away from its cards, open the fan too: the choice is shown before a drop on the row has to refuse.
    let on_title = by_right_edge(cx, handle, "side-tab-", "side-tab-2", 6.0);
    carry(cx, handle, on_title, &files.paths(&["b.txt"]));
    settle(cx, handle);
    assert!(fan_targets(cx, handle), "files over the row of a stack open its fan");
    leave(cx, handle);
    settle(cx, handle);
    assert!(!fan_targets(cx, handle), "and it shuts when they go");
}

#[gpui_kit::test]
fn a_picture_that_is_made_later_goes_on_the_message_it_was_let_go_on_whichever_tab_is_in_front_by_then(cx: &mut TestAppContext) {
    let files = Fixtures::new("picture");
    let picture = files.path("shot.bmp");
    image::RgbImage::new(6, 6).save_with_format(&picture, image::ImageFormat::Bmp).expect("a picture");
    let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
    let (prefix, chip) = tab_control(TabsLayout::Horizontal, 1);
    let at = centre_of(cx, handle, prefix, &chip);
    carry(cx, handle, at, std::slice::from_ref(&picture));
    // Let go, and go to another tab at once: the picture is made on a thread of its own and comes back after both.
    cx.update_window(handle, |_, window, cx| window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position: at }), cx)).expect("the window is open");
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.active = 4;
        ws.focus_current(window, cx);
    });
    cx.run_until_parked();
    settle(cx, handle);
    let kept = attached(cx, &workspace, BACK);
    assert_eq!(kept.len(), 1, "the picture came to the message that it was let go on: {kept:?}");
    assert!(kept[0].ends_with(".png") && kept[0] != picture.to_string_lossy(), "as the PNG that was made of it, and the file that was given is left as it was: {kept:?}");
    for other in [FRONT, HEAD, TAIL, LAST] {
        assert!(attached(cx, &workspace, other).is_empty(), "no other Thread got it: {other}");
    }
    assert_eq!(active(cx, &workspace), 4, "and the tab that the person went to is in front");
}

#[gpui_kit::test]
fn files_put_on_a_message_are_found_there_again_in_a_window_that_comes_up_after_the_first_is_gone(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("tab-draft-restart");
    let files = Fixtures::new("restart");
    {
        let (_guard, handle, workspace) = scene(cx, TabsLayout::Horizontal);
        type_into(cx, handle, &workspace, BACK, "words to keep");
        let (prefix, chip) = tab_control(TabsLayout::Horizontal, 1);
        drop_on(cx, handle, prefix, &chip, &files.paths(&["a.txt", "b.txt"]));
        let chat = chat_of(cx, &workspace, BACK);
        let keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
        let kept = crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the message is kept on the disk as the files were put on it");
        assert_eq!((kept.text.as_str(), kept.files), ("words to keep", files.kept(&["a.txt", "b.txt"])), "the words and both files");
    }
    let (_guard, _handle, workspace) = scene(cx, TabsLayout::Horizontal);
    assert_eq!(attached(cx, &workspace, BACK), files.kept(&["a.txt", "b.txt"]), "the Thread that comes up has the files on its message");
    assert_eq!(draft_text(cx, &workspace, BACK), "words to keep", "and its words");
    assert!(attached(cx, &workspace, FRONT).is_empty(), "the Thread beside it has none");
}
