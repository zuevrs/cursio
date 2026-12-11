//! A pane of Cursor Agent that goes to its other form is held until its conversation is in the store that the form looks in, and is released
//! when the copy has been made (`cursor_bridge`, `fix175`).
//!
//! A window of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned). Cursor Agent's two stores
//! are made by the test, in a folder of its own that the window is told of (`cursor_live::bases_for_test`), never the person's `~/.cursor`. What the
//! window releases a pane with is written down and nothing is started (`keep_releases`): a test of this Mac starts no shell on a pseudo-terminal.

use super::tests::{Kept, keep_releases};
use super::*;
use crate::agents::Form;
use crate::chat;
use crate::cursor_store::Bases;
use crate::testkit::cursor_store::chat_hash;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;
use std::path::{Path, PathBuf};
use crate::testkit::steps::with;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const ID: &str = "d55f0a3e-7c1b-4f1e-9d52-0a1b2c3d4e5f";
const MARKER: &str = "the code word is AMBER-7";

/// A folder for one run of one test: the base of Cursor Agent's files (`cursor`) and the project the conversation is of (`project`).
struct Place {
    dir: PathBuf,
    base: PathBuf,
    root: PathBuf,
}

fn place(name: &str) -> Place {
    let dir = std::env::temp_dir().join(format!("cursio-bridge-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (base, root) = (dir.join("cursor"), dir.join("project"));
    fs::create_dir_all(&base).unwrap();
    fs::create_dir_all(&root).unwrap();
    Place { dir, base, root }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn store_in(dir: &Path, meta: serde_json::Value) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("store.db"), MARKER).unwrap();
    fs::write(dir.join("store.db-wal"), "wal").unwrap();
    fs::write(dir.join("store.db-shm"), "shm").unwrap();
    fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
}

/// The Thread's store of the session, as Cursor Agent's ACP writes it: its `meta.json` has a title and no more.
fn thread_store(place: &Place) {
    store_in(
        &place.base.join("acp-sessions").join(ID),
        serde_json::json!({ "schemaVersion": 1, "cwd": place.root.to_string_lossy(), "title": "Code Word Remembered" }),
    );
}

/// The screen's store of the session, as `cursor-agent` writes it for the folder.
fn screen_store(place: &Place) {
    store_in(
        &chat_dir(place),
        serde_json::json!({ "schemaVersion": 1, "createdAtMs": 1, "hasConversation": true, "updatedAtMs": 2, "cwd": place.root.to_string_lossy() }),
    );
}

fn chat_dir(place: &Place) -> PathBuf {
    place.base.join("chats").join(chat_hash(&place.base, &place.root)).join(ID)
}

fn thread_dir(place: &Place) -> PathBuf {
    place.base.join("acp-sessions").join(ID)
}

fn meta_of(dir: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(dir.join("meta.json")).expect("a meta.json")).expect("it is JSON")
}

/// What the Thread of Cursor Agent is configured to be in these tests: a stand-in (`/bin/sh`: nothing is run in a stand-in pane).
fn stand_in() -> String {
    "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- /bin/sh".to_string()
}

/// A window with one tab and one pane in it, `pane`: the Thread of Cursor Agent in the project at `ID`, or its own screen at the same session.
fn scene(cx: &mut TestAppContext, pane: PaneId, place: &Place, from: Form) -> Scene {
    let root = place.root.clone();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "Cursor Agent".to_string(), command: stand_in() });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(root.clone());
            if from == Form::Chat {
                terminal.started_as(&stand_in());
                let told = [
                    chat::Event::Reset,
                    chat::Event::Hello { who: "Cursor Agent".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(ID.into()) },
                ];
                terminal.hears(&told, cx);
            } else {
                terminal.started_as(&format!("cursor-agent --resume {ID}"));
                terminal.resumes(ID.to_string());
                terminal.process_is("cursor-agent", cx);
                terminal.cwd = Some(root.clone());
                let mut term = terminal.term.lock();
                Processor::<StdSyncHandler>::new().advance(&mut *term, b"\x1b[?1049h\x1b[2J\x1b[H");
            }
        });
        ws
    })
}

/// The press of the switch on `pane`: the pane that takes its place.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> PaneId {
    let opening = with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(opening, pane, "the pane is replaced by the one that opens the other form");
    opening
}

#[gpui_kit::test]
fn a_thread_that_goes_to_its_screen_is_held_until_its_conversation_is_in_the_screens_store(cx: &mut TestAppContext) {
    let place = place("to-screen");
    thread_store(&place);
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 41, &place, Form::Chat);
    let opening = press(cx, handle, &workspace, 41);

    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&opening].terminal.read(cx);
        assert!(terminal.is_held_for_stagger(), "the screen is not started before the conversation is where it looks");
        assert_eq!(terminal.initial_command(), Some(format!("cursor-agent --resume {ID}\r").as_str()), "it is the session that is gone back to");
    });
    assert!(!chat_dir(&place).exists(), "nothing is copied before the old program has ended: the job runs off the window's thread");

    cx.run_until_parked();
    assert_eq!(
        kept.releases(),
        vec![Kept { pane: opening, release: Release { fresh: false, begins_anew: false, says: None }, input: None, session: None }],
        "the pane is released once, to go back to the session it was made for"
    );
    assert_eq!(fs::read_to_string(chat_dir(&place).join("store.db")).unwrap(), MARKER, "the Thread's store is where the screen looks");
    assert_eq!(fs::read_to_string(chat_dir(&place).join("store.db-wal")).unwrap(), "wal");
    let meta = meta_of(&chat_dir(&place));
    assert_eq!(meta["hasConversation"], true, "{meta}");
    assert_eq!(meta["cwd"], serde_json::json!(crate::os_fs::canonical(&place.root).unwrap().to_string_lossy()), "{meta}");
    assert_eq!(fs::read_to_string(thread_dir(&place).join("store.db")).unwrap(), MARKER, "the Thread keeps what it had");
}

#[gpui_kit::test]
fn a_screen_that_goes_to_a_thread_is_held_until_its_conversation_is_in_the_threads_store(cx: &mut TestAppContext) {
    let place = place("to-thread");
    screen_store(&place);
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 42, &place, Form::Terminal);
    let opening = press(cx, handle, &workspace, 42);

    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&opening].terminal.read(cx);
        assert!(terminal.is_held_for_stagger(), "the Thread is not started before the conversation is where it looks");
        let command = terminal.initial_command().unwrap_or_default();
        assert!(command.contains(&format!(" --resume {ID} ")), "it is the session that is gone back to: {command}");
    });
    assert!(!thread_dir(&place).exists(), "nothing is copied before the old program has ended");

    cx.run_until_parked();
    let releases = kept.releases();
    assert_eq!(releases.len(), 1, "{releases:?}");
    assert_eq!(releases[0].release, Release { fresh: false, begins_anew: false, says: None });
    assert_eq!(fs::read_to_string(thread_dir(&place).join("store.db")).unwrap(), MARKER, "the screen's store is where the Thread looks");
    let meta = meta_of(&thread_dir(&place));
    assert!(meta.get("title").is_some(), "the Thread's own shape: a title beside the folder: {meta}");
    assert!(meta.get("hasConversation").is_none(), "the screen's keys are not carried into the Thread's meta: {meta}");
    assert_eq!(fs::read_to_string(chat_dir(&place).join("store.db")).unwrap(), MARKER, "the screen keeps what it had");
}

#[gpui_kit::test]
fn a_copy_that_cannot_be_made_is_told_on_the_card_in_plain_words_and_the_screen_still_opens(cx: &mut TestAppContext) {
    let place = place("refused");
    thread_store(&place);
    // `chats` is a file, so no folder can be made in it for the screen.
    fs::write(place.base.join("chats"), "not a folder").unwrap();
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 43, &place, Form::Chat);
    let opening = press(cx, handle, &workspace, 43);
    cx.run_until_parked();

    let releases = kept.releases();
    assert_eq!(releases.len(), 1, "{releases:?}");
    assert!(!releases[0].release.fresh, "the screen is still started on the session: {:?}", releases[0]);
    let said = workspace.read_with(cx, |ws, _| ws.panes[&opening].switching.as_ref().and_then(|switching| switching.then_says.clone()));
    let said = said.expect("the card says it when it goes out");
    assert!(said.contains("cannot be given the earlier messages of this Thread"), "{said}");
    assert!(said.contains("the Thread still has its messages"), "{said}");
    assert!(!said.contains("os error"), "{said}");
}

#[gpui_kit::test]
fn a_cursor_thread_whose_store_holds_nothing_is_not_taken_for_written_and_the_screen_begins_anew(cx: &mut TestAppContext) {
    let place = place("nothing");
    // The Thread's store holds nothing the agent has said: a folder with a meta and no store.
    fs::create_dir_all(thread_dir(&place)).unwrap();
    fs::write(thread_dir(&place).join("meta.json"), "{}").unwrap();
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 44, &place, Form::Chat);
    let opening = press(cx, handle, &workspace, 44);
    cx.run_until_parked();

    let command = workspace.read_with(cx, |ws, cx| ws.panes[&opening].terminal.read(cx).initial_command().unwrap_or_default().to_string());
    assert_eq!(command, "cursor-agent\r", "no session is gone back to where nothing was written: the screen would open as empty as one asked for a session it does not know");
    assert!(kept.releases().is_empty(), "there was nothing to bring, so no job ran and no pane was held");
    let said = workspace.read_with(cx, |ws, _| ws.panes[&opening].switching.as_ref().and_then(|switching| switching.then_says.clone()));
    // Mended to the new fact (fix174 t3): a Thread with nothing written does not go through the bridge at all, and the pane says what is true of
    // it in the words of `begins_anew_words` (no message was asked, so the agent "starts empty"), not in the bridge's "began a new session".
    assert!(
        said.as_deref().is_some_and(|said| said.contains("This Thread has no messages yet, so Cursor Agent starts empty.")),
        "the person is told that it began anew: {said:?}"
    );
}

#[gpui_kit::test]
fn a_cursor_pane_whose_agent_has_filed_nothing_here_goes_to_its_screen_as_it_did_before_the_bridge(cx: &mut TestAppContext) {
    let place = place("unfiled");
    // The window knows a base for Cursor Agent and neither of its folders is in it: a stand-in, a custom server that is named after it, another
    // version of the agent. What cannot be looked at is left alone, so the screen is asked for the session, as it was.
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 46, &place, Form::Chat);
    let opening = press(cx, handle, &workspace, 46);
    cx.run_until_parked();

    let command = workspace.read_with(cx, |ws, cx| ws.panes[&opening].terminal.read(cx).initial_command().unwrap_or_default().to_string());
    assert_eq!(command, format!("cursor-agent --resume {ID}\r"), "the session is gone back to, as before");
    assert!(kept.releases().is_empty(), "no job ran: {:?}", kept.releases());
    assert!(!place.base.join("chats").exists(), "nothing was made in the screen's store");
    let said = workspace.read_with(cx, |ws, _| ws.panes[&opening].switching.as_ref().and_then(|switching| switching.then_says.clone()));
    assert_eq!(said, None, "and nothing is said about a bridge that did not run");
}

#[gpui_kit::test]
fn a_pane_that_is_not_cursor_agents_or_has_no_store_here_or_is_on_another_computer_carries_no_bridge(cx: &mut TestAppContext) {
    let place = place("none");
    thread_store(&place);
    let screen = format!("cursor-agent --resume {ID}\r");
    let (_guard, handle, workspace) = scene(cx, 45, &place, Form::Chat);

    // No store of Cursor Agent is known to this window (a test that names none): nothing is looked for, nothing is held.
    let none = with(cx, handle, &workspace, |ws, _, cx| ws.bridging_for(45, &screen, None, cx).is_none());
    assert!(none, "a window that has no store to look in has no bridge");

    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let way = with(cx, handle, &workspace, |ws, _, cx| ws.bridging_for(45, &screen, None, cx).map(|bridging| bridging.way));
    assert_eq!(way, Some(crate::cursor_store::Way::ToScreen), "the Thread goes to the screen over the bridge");

    // To the form the pane is in already there is nothing to take over.
    let thread = format!("{}\r", crate::agents::with_chat_tools(&stand_in(), crate::config::ChatTools::None));
    let same = with(cx, handle, &workspace, |ws, _, cx| ws.bridging_for(45, &thread, None, cx).is_none());
    assert!(same, "a pane that does not change its form has nothing to carry");

    // A Computer over ssh has other files than these.
    let far = with(cx, handle, &workspace, |ws, _, cx| {
        ws.machine = Some("far".to_string());
        ws.bridging_for(45, &screen, None, cx).is_none()
    });
    assert!(far, "the files of another computer are not looked at from here");
}

#[gpui_kit::test]
fn a_thread_pane_that_does_not_know_its_folder_goes_to_its_screen_in_the_folder_the_agent_said(cx: &mut TestAppContext) {
    let place = place("no-folder");
    thread_store(&place);
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 47, &place, Form::Chat);
    // A pane that was started with no folder has not been told one since (its shell was never looked at); the Thread's agent said where it works.
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&47].terminal.update(cx, |terminal, _| terminal.cwd = None));
    let opening = press(cx, handle, &workspace, 47);

    let cwd = workspace.read_with(cx, |ws, cx| ws.panes[&opening].terminal.read(cx).cwd.clone());
    assert_eq!(cwd, Some(place.root.clone()), "the screen runs in the folder the Thread's agent works in, which is where its chat is filed");
    cx.run_until_parked();
    assert_eq!(kept.releases().len(), 1, "{:?}", kept.releases());
    assert_eq!(fs::read_to_string(chat_dir(&place).join("store.db")).unwrap(), MARKER, "the Thread's store is where the screen looks");
}

#[gpui_kit::test]
fn a_screen_pane_that_does_not_know_its_folder_comes_back_to_its_thread_by_the_id_of_its_session(cx: &mut TestAppContext) {
    let place = place("screen-no-folder");
    screen_store(&place);
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 48, &place, Form::Terminal);
    // A look at the pane's program that could not tell where it works leaves the pane with no folder (it does, under load).
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&48].terminal.update(cx, |terminal, _| terminal.cwd = None));
    let opening = press(cx, handle, &workspace, 48);

    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&opening].terminal.read(cx);
        assert!(terminal.is_held_for_stagger(), "the Thread is not started before the conversation is where it looks");
    });
    cx.run_until_parked();
    assert_eq!(kept.releases().len(), 1, "{:?}", kept.releases());
    assert_eq!(fs::read_to_string(thread_dir(&place).join("store.db")).unwrap(), MARKER, "the screen's store is where the Thread looks");
}

#[gpui_kit::test]
fn a_screen_that_is_pressed_back_before_the_window_has_learned_its_program_brings_what_was_typed_on_it_to_the_thread(cx: &mut TestAppContext) {
    let place = place("early-back");
    thread_store(&place);
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 49, &place, Form::Chat);
    let opening = press(cx, handle, &workspace, 49);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(chat_dir(&place).join("store.db")).unwrap(), MARKER, "the screen was given the Thread's conversation");

    // A line is typed on the screen: its store holds what the Thread's does not (the Thread's own is taken away, so that the screen's is the one that brings).
    let typed = "the second word is BLUE-9";
    fs::write(chat_dir(&place).join("store.db"), typed).unwrap();
    fs::remove_dir_all(thread_dir(&place)).unwrap();

    // The pane runs no program that the window has learned the name of: what a loaded machine does for seconds with a real screen, which is the
    // moment in which a press goes back. Its card, which is still up, says what it is (`switch_on_its_way`).
    let unknown = with(cx, handle, &workspace, |ws, _, cx| ws.switch_of(opening, cx).is_none());
    assert!(unknown, "the window has not learned what runs in the screen");
    let thread = format!("{}\r", crate::agents::with_chat_tools(&stand_in(), crate::config::ChatTools::None));
    let way = with(cx, handle, &workspace, |ws, _, cx| ws.bridging_for(opening, &thread, None, cx).map(|bridging| bridging.way));
    assert_eq!(way, Some(crate::cursor_store::Way::ToThread), "a screen on its way is still Cursor Agent's, by its card");

    let back = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_back(opening, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(back, opening, "the pane that goes back to the Thread takes the screen's place");
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&back].terminal.read(cx);
        assert!(terminal.is_held_for_stagger(), "the Thread is not started before what was typed on the screen is where it looks");
    });
    cx.run_until_parked();
    assert_eq!(kept.releases().len(), 2, "one release for each way: {:?}", kept.releases());
    assert_eq!(fs::read_to_string(thread_dir(&place).join("store.db")).unwrap(), typed, "the Thread has the line that was typed on the screen");
}

#[gpui_kit::test]
fn a_pane_that_is_not_switched_and_whose_program_is_not_known_carries_no_bridge(cx: &mut TestAppContext) {
    let place = place("no-card");
    screen_store(&place);
    let _bases = crate::testkit::sessions::cursor_live::bases_for_test(Bases::one(&place.base));
    let (_guard, handle, workspace) = scene(cx, 50, &place, Form::Terminal);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&50].terminal.update(cx, |terminal, _| terminal.process = None));
    let thread = format!("{}\r", crate::agents::with_chat_tools(&stand_in(), crate::config::ChatTools::None));
    let none = with(cx, handle, &workspace, |ws, _, cx| ws.switch_of(50, cx).is_none() && ws.bridging_for(50, &thread, None, cx).is_none());
    assert!(none, "with no card to say the agent and no program that says it, nothing is known of the pane, as before");
}

#[gpui_kit::test]
fn what_the_bridge_says_to_a_pane_that_has_no_card_is_a_note_with_no_mark(cx: &mut TestAppContext) {
    let place = place("says-plain");
    let _kept = keep_releases();
    let (_guard, handle, workspace) = scene(cx, 44, &place, Form::Chat);
    with(cx, handle, &workspace, |ws, _window, cx| {
        assert!(ws.panes[&44].switching.is_none(), "the pane has no card to say it");
        let bridging = Bridging { way: BridgeWay::ToScreen, folder: None, old_pid: None, fresh: None, who: "Cursor Agent".to_string(), said: true };
        ws.release_after_bridge(44, &Outcome::NothingToCopy, &bridging, None, None, cx);
        let note = ws.panes[&44].note.as_ref().expect("the pane says it in its corner");
        assert_eq!(note.text, Workspace::begins_anew_words("Cursor Agent", true));
        assert!(!note.bad, "{}: it is no fault, so no triangle", note.text);
        assert!(note.plain, "{}: and it is no success, so no tick", note.text);
    });
}
