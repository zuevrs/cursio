//! The two acts that b2578 added to the `cursio://` links, in the window (`Workspace::link_opened`): `open?folder=PATH` opens a tab in a folder that is there, and `prompt?agent=KEY&text=WORDS`
//! opens a Thread of that agent. Neither sends or makes anything: a path that is not a folder, and an agent that is not here or cannot be started, open nothing and say so in the corner of the pane,
//! in the very sentence that the door gives back to a command line. The window is GPUI's test platform with panes that are stand-ins (nothing is spawned).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::AcpAgentConfig;
use crate::deeplink::{Handed, Link, Refusal};
use crate::open_door::Said;
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The key of the agent that the links of these tests name: the first of those that keep sessions.
fn named() -> &'static str {
    Product::all()[0].key()
}

/// A window with one tab of one stand-in pane, whose Terminal is a shell that was used, in `folder`. Two agents can be started and nothing is: the one a new Thread takes (`Stand In`, the default) and
/// one that bears the name of an agent's program, so that a link can name it by its key. Both are `sh` under made-up names, and the session is closed.
fn scene(cx: &mut TestAppContext, folder: PathBuf) -> Scene {
    let named = named().to_string();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.own_acp = vec![
            AcpAgentConfig { name: "Stand In".into(), command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() },
            AcpAgentConfig { name: named, command: crate::testkit::PROGRAM_HERE.into(), ..Default::default() },
        ];
        ws.config.default_chat_agent = Some("Stand In".into());
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        let terminal = ws.panes[&1].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.process = Some("zsh".to_string());
            terminal.cwd = Some(folder);
            terminal.exited = None;
            terminal.lost = false;
        });
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// A folder of its own in the temp folder, called `Notes`. The folder that holds it is the one to remove (`gone`).
fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let notes = base.join(format!("cursio-link-open-{}-{name}", std::process::id())).join("Notes");
    std::fs::create_dir_all(&notes).expect("a folder");
    notes
}

fn gone(notes: &Path) {
    let _ = std::fs::remove_dir_all(notes.parent().expect("a folder that holds it"));
}

fn give(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, handed: Handed) -> Said {
    let said = cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.link_opened(handed, window, cx))).expect("the window is open");
    settle(cx, handle);
    said
}

/// The folder of the pane in front, and how many tabs there are.
fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Option<PathBuf>, usize) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.panes[&ws.tabs[ws.active].focused].terminal.read(cx).cwd.clone(), ws.tabs.len())
    })
}

/// What the corner of the pane in front says, and whether it is a trouble.
fn note_in_front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.panes[&ws.tabs[ws.active].focused].note.as_ref().map(|note| (note.text.clone(), note.bad))
    })
}

#[gpui_kit::test]
fn a_folder_link_opens_a_tab_in_a_folder_that_is_there_and_a_path_that_is_not_a_folder_opens_nothing(cx: &mut TestAppContext) {
    let notes = a_folder("opens");
    let elsewhere = notes.parent().expect("a folder that holds it").to_path_buf();
    let (_guard, handle, view) = scene(cx, elsewhere);
    assert_eq!(give(cx, handle, &view, Ok(Link::Folder(notes.display().to_string()))), Said::Opened);
    assert_eq!(front(cx, &view), (Some(notes.clone()), 2), "the folder is a new tab, in front; the Terminal that was used stays");
    // A folder that is not there, and a file: nothing is opened or made, a file is not shown, and the corner says why.
    let file = notes.join("todo.md");
    std::fs::write(&file, "# todo\n").expect("a file");
    for path in [notes.join("not-here"), file] {
        let said = give(cx, handle, &view, Ok(Link::Folder(path.display().to_string())));
        assert!(matches!(&said, Said::Refused(words) if !words.is_empty()), "{path:?}: {said:?}");
        assert_eq!(front(cx, &view), (Some(notes.clone()), 2), "{path:?} opened nothing");
        assert!(cx.update(|cx| view.read(cx).preview_subject()).is_none(), "{path:?}: a link shows no file");
        let (text, bad) = note_in_front(cx, &view).unwrap_or_else(|| panic!("{path:?} was not told"));
        assert!(bad && matches!(&said, Said::Refused(words) if *words == text), "the door is told the sentence that the corner says: {text:?} and {said:?}");
    }
    assert!(!notes.join("not-here").exists(), "a link makes no folder");
    gone(&notes);
}

#[gpui_kit::test]
fn a_prompt_link_with_an_agent_opens_a_thread_of_that_agent_and_not_of_the_default_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, std::env::temp_dir());
    let said = give(cx, handle, &view, Ok(Link::AgentPrompt { agent: named().to_string(), text: "fix the build".to_string() }));
    assert_eq!(said, Said::Opened);
    let (active, tabs, typed) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.tabs.len(), ws.focused_pane().and_then(|pane| pane.terminal.read(cx).initial_command().map(str::to_string)))
    });
    assert_eq!((active, tabs), (1, 2), "a Thread of its own opened, in front, and the tab the link came in is still there");
    assert!(typed.as_deref().is_some_and(|line| line.contains(named()) && !line.contains("Stand In")), "the Thread is the named agent's and not the default one's: {typed:?}");
    assert_eq!(cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone())), None, "the tab the link came in is not spoken in");
}

#[gpui_kit::test]
fn a_prompt_link_for_an_agent_that_is_not_here_opens_nothing_and_says_so_in_the_corner(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, std::env::temp_dir());
    // The window has two agents, `Stand In` and the one named; any other agent that Cursio knows is one that it has no Thread for here.
    let other = Product::all().iter().map(|product| product.key()).find(|key| *key != named()).expect("more than one agent keeps sessions");
    let said = give(cx, handle, &view, Ok(Link::AgentPrompt { agent: other.to_string(), text: "fix the build".to_string() }));
    assert!(matches!(&said, Said::Refused(words) if !words.is_empty()), "{said:?}");
    assert_eq!(front(cx, &view).1, 1, "no Thread was opened");
    let (text, bad) = note_in_front(cx, &view).expect("the corner says it");
    assert!(bad && matches!(&said, Said::Refused(words) if *words == text), "{text:?} and {said:?}");
}

#[gpui_kit::test]
fn a_link_that_was_refused_is_answered_to_the_door_with_the_sentence_that_the_corner_says(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, std::env::temp_dir());
    for refusal in [Refusal::NotAFolder, Refusal::NotAnAgent, Refusal::Hidden] {
        let said = give(cx, handle, &view, Err(refusal));
        let (text, bad) = note_in_front(cx, &view).unwrap_or_else(|| panic!("{refusal:?} was not told"));
        assert!(bad && matches!(&said, Said::Refused(words) if *words == text), "{refusal:?}: {text:?} and {said:?}");
        assert_eq!(front(cx, &view).1, 1, "{refusal:?} opened nothing");
    }
}
