//! `Import Thread...` (`chat::thread_file` and `workspace::thread_import`): the palette asks for one file, and a file that was saved from a Thread opens in a tab of its own as a Thread with no
//! agent in it, its rows under the agents that said them and its name the Thread's; a file that is not a Thread opens nothing and says why in one line; and the agent that is chosen goes on with it
//! as it does with any Thread that has said something, naming in its brief the agent that said the rows last. The windows are GPUI's test platform whose session is closed: nothing is spawned.

use super::first_thread_tests::{Scene, opened};
use super::*;
use crate::chat::Item;
use crate::config::NewTabOpens;
use crate::palette::{Choice, Command};
use crate::testkit::PROGRAM_HERE;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

/// What the window said to nobody in particular (`Tell`) while a test ran.
type Told = Rc<RefCell<Vec<String>>>;

/// A window with a Terminal in its first tab and two agents of its own, and the lines it tells the shell.
fn scene(cx: &mut TestAppContext) -> (Scene, Told) {
    let scene = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&scene.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    (scene, told)
}

/// A Thread as the layout writes it: two agents (their names are nobody's, so that what a hand-off saves under them is found by them), a call, and two turns that ended well.
fn thread_json(folder: &str) -> Value {
    json!({
        "kind": "cursio-thread", "version": 1, "agent": "Zeta Agent", "title": "Fix the build", "folder": folder,
        "entries": [
            {"type": "you", "text": "how do I build it"},
            {"type": "said", "text": "Run `cargo build`."},
            {"type": "did", "title": "cargo build", "kind": "execute", "state": "done"},
            {"type": "end", "how": "fine", "words": "Worked for 4 s", "secs": 4},
            {"by": "Eta Agent", "type": "you", "text": "and the tests?"},
            {"by": "Eta Agent", "type": "said", "text": "Run `cargo test`."},
            {"by": "Eta Agent", "type": "end", "how": "fine", "words": "Worked for 2 s", "secs": 2}
        ]
    })
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("a file");
    path
}

fn import(cx: &mut TestAppContext, scene: &Scene, path: &Path) {
    let (handle, workspace) = (scene.1, scene.2.clone());
    let path = path.to_path_buf();
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.import_thread_chosen(path, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn tabs(cx: &mut TestAppContext, scene: &Scene) -> usize {
    cx.update(|cx| scene.2.read(cx).tabs.len())
}

/// The pane in front.
fn front(cx: &mut TestAppContext, scene: &Scene) -> PaneId {
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The rows of the Thread in `pane`, and who said each.
fn rows_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Vec<(Item, String)> {
    cx.update(|cx| {
        let log = scene.2.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
        log.items.iter().enumerate().map(|(ix, item)| (item.clone(), log.author_of(ix).to_string())).collect()
    })
}

fn note_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| scene.2.read(cx).panes[&pane].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

fn settle(cx: &mut TestAppContext, scene: &Scene) {
    let time = std::time::Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(scene.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn a_file_that_was_chosen_opens_as_a_thread_with_no_agent_and_its_rows_under_the_agents_that_said_them(cx: &mut TestAppContext) {
    let (scene, told) = scene(cx);
    let folder = crate::testkit::scratch::fresh("thread-import-opens");
    let path = write(&folder, "build.json", &thread_json(&folder.to_string_lossy()).to_string());
    import(cx, &scene, &path);
    assert_eq!(tabs(cx, &scene), 2, "a new tab opens, and the one that was there stays");
    let pane = front(cx, &scene);
    cx.update(|cx| {
        let ws = scene.2.read(cx);
        assert_eq!(ws.active, 1, "the tab is the one in front");
        let terminal = ws.panes[&pane].terminal.read(cx);
        let log = terminal.chat().expect("the tab is a Thread");
        assert!(log.agentless && log.who.is_empty(), "no agent runs in it and none is named: it is the Thread that a new tab is where none was found");
        assert_eq!(terminal.cwd.as_deref(), Some(folder.as_path()), "the folder that it worked in is the tab's, where it is here");
        assert_eq!(terminal.title_now(), Some("Fix the build"), "the Thread's name is the tab's");
    });
    let rows = rows_of(cx, &scene, pane);
    let said: Vec<(String, &str)> = rows
        .iter()
        .map(|(item, by)| {
            let line = match item {
                Item::User { text, .. } => format!("asked: {text}"),
                Item::Said(text) => format!("said: {text}"),
                Item::Tool(tool) => format!("did: {} {:?}", tool.title, tool.state),
                Item::Footer { words, secs, .. } => format!("end: {words} {secs}"),
                Item::Note { text, bad: false } => format!("note: {}", text.contains("build.json")),
                other => format!("{other:?}"),
            };
            (line, by.as_str())
        })
        .collect();
    assert_eq!(
        said,
        [
            ("asked: how do I build it".to_string(), "Zeta Agent"),
            ("said: Run `cargo build`.".to_string(), "Zeta Agent"),
            ("did: cargo build Done".to_string(), "Zeta Agent"),
            ("end: Worked for 4 s 4".to_string(), "Zeta Agent"),
            ("asked: and the tests?".to_string(), "Eta Agent"),
            ("said: Run `cargo test`.".to_string(), "Eta Agent"),
            ("end: Worked for 2 s 2".to_string(), "Eta Agent"),
            ("note: true".to_string(), "Eta Agent"),
        ],
        "the rows are the file's, each under the agent that said it, and the last line is the window's: it names the file and is no voice of its own"
    );
    assert!(told.borrow().is_empty(), "a file that opens says nothing to the shell: {:?}", told.borrow());
}

#[gpui_kit::test]
fn a_thread_that_worked_in_a_folder_that_is_not_here_opens_in_the_folder_of_the_pane_in_front(cx: &mut TestAppContext) {
    let (scene, _told) = scene(cx);
    let folder = crate::testkit::scratch::fresh("thread-import-away");
    let path = write(&folder, "away.json", &thread_json("/nowhere/this/computer/has").to_string());
    let before = cx.update(|cx| scene.2.read(cx).current_directory(cx));
    assert!(before.is_some(), "the pane in front has a folder");
    import(cx, &scene, &path);
    let pane = front(cx, &scene);
    assert_eq!(tabs(cx, &scene), 2);
    assert_eq!(cx.update(|cx| scene.2.read(cx).panes[&pane].terminal.read(cx).cwd.clone()), before, "a folder of another computer is no place for a tab");
    // A file that names no folder at all is the same.
    let mut bare = thread_json("");
    bare.as_object_mut().expect("an object").remove("folder");
    import(cx, &scene, &write(&folder, "bare.json", &bare.to_string()));
    assert_eq!(tabs(cx, &scene), 3);
}

#[gpui_kit::test]
fn a_file_that_is_no_thread_opens_nothing_and_says_why_in_one_line_to_the_pane_and_to_the_shell(cx: &mut TestAppContext) {
    let (scene, told) = scene(cx);
    let folder = crate::testkit::scratch::fresh("thread-import-refused");
    let cases = [
        ("not-json.json", "hello there".to_string(), None),
        ("settings.json", r#"{"theme":"dark"}"#.to_string(), None),
        ("newer.json", r#"{"kind":"cursio-thread","version":7,"entries":[]}"#.to_string(), Some("7")),
        ("empty.json", r#"{"kind":"cursio-thread","version":1,"entries":[]}"#.to_string(), None),
    ];
    let pane = front(cx, &scene);
    for (name, text, says) in cases {
        let path = write(&folder, name, &text);
        import(cx, &scene, &path);
        assert_eq!(tabs(cx, &scene), 1, "{name}: nothing opens");
        let (line, bad) = note_of(cx, &scene, pane).unwrap_or_else(|| panic!("{name}: the pane in front says why"));
        assert!(bad && line.contains(name), "{name}: a line of trouble that names the file: {line:?}");
        if let Some(number) = says {
            assert!(line.contains(number), "{name}: the layout it is of is said: {line:?}");
        }
        assert_eq!(told.borrow().last(), Some(&line), "{name}: and the shell is told the same line");
    }
    assert_eq!(told.borrow().len(), 4, "one line for each file, and no more");
    // A file that is not there and a folder, which the dialog may not give but a script may.
    import(cx, &scene, &folder.join("gone.json"));
    import(cx, &scene, &folder);
    assert_eq!(tabs(cx, &scene), 1);
    assert_eq!(told.borrow().len(), 6, "{:?}", told.borrow());
}

#[gpui_kit::test]
fn the_palette_line_asks_for_one_file_and_what_is_chosen_opens_and_a_cancel_opens_nothing(cx: &mut TestAppContext) {
    let (scene, told) = scene(cx);
    let folder = crate::testkit::scratch::fresh("thread-import-dialog");
    let path = write(&folder, "build.json", &thread_json(&folder.to_string_lossy()).to_string());
    let (handle, workspace) = (scene.1, scene.2.clone());
    let run = |cx: &mut TestAppContext| handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ImportThread, window, cx))).expect("the window is open");
    assert!(!cx.did_prompt_for_paths());
    run(cx);
    assert!(cx.did_prompt_for_paths(), "the system's own dialog is asked");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple, "one file, and no folder: {options:?}");
        None
    });
    cx.run_until_parked();
    assert_eq!(tabs(cx, &scene), 1, "a dialog that is cancelled opens nothing");
    run(cx);
    let chosen = path.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    cx.run_until_parked();
    assert_eq!(tabs(cx, &scene), 2, "the file that was chosen is a tab");
    assert!(told.borrow().is_empty(), "{:?}", told.borrow());
}

#[gpui_kit::test]
fn the_palette_lists_the_line_on_this_mac_and_quiet_with_its_reason_in_the_window_of_a_computer(cx: &mut TestAppContext) {
    let (scene, _told) = scene(cx);
    let (handle, workspace) = (scene.1, scene.2.clone());
    let row = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open").into_iter().find(|entry| entry.choice == Choice::Command(Command::ImportThread))
    };
    assert!(row(cx).is_some_and(|row| row.show != crate::palette::Show::Off), "the palette has it");
    // The dialog is this Mac's and so is the agent that goes on with the Thread: a window of another computer has none to offer, and the command does nothing there.
    // MENDED to the new fact: the row was left out there; it stays, quiet, with its reason, and the press says the same words and asks for no dialog.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string())));
    let there = row(cx).expect("the row stays in the window of a computer");
    assert_eq!(there.show, crate::palette::Show::Off);
    assert_eq!(there.detail.as_deref(), Some(crate::reasons::Reason::ThisMacOnly.at(crate::reasons::Spot::Row)));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ImportThread, window, cx))).expect("the window is open");
    assert!(!cx.did_prompt_for_paths(), "no dialog is asked there");
}

#[gpui_kit::test]
fn the_agent_that_is_chosen_goes_on_with_the_rows_above_a_note_and_its_brief_names_the_agent_that_said_them_last(cx: &mut TestAppContext) {
    let (scene, _told) = scene(cx);
    let folder = crate::testkit::scratch::fresh("thread-import-goes-on");
    let path = write(&folder, "build.json", &thread_json(&folder.to_string_lossy()).to_string());
    import(cx, &scene, &path);
    let imported = front(cx, &scene);
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.pick_agent(imported, "beta", false, window, cx))).expect("the window is open");
    // The brief is made away from the window, and the pane is given the new agent when it is there.
    settle(cx, &scene);
    settle(cx, &scene);
    assert_eq!(tabs(cx, &scene), 2, "it went on in its own tab");
    let pane = front(cx, &scene);
    let (who, agentless) = cx.update(|cx| scene.2.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| (log.who.clone(), log.agentless)).expect("a Thread"));
    assert_eq!((who.as_str(), agentless), ("Beta", false), "the Thread is with the agent that was chosen");
    let rows = rows_of(cx, &scene, pane);
    let kept: Vec<(&str, &str)> = rows
        .iter()
        .take_while(|(item, _)| !matches!(item, Item::Note { text, .. } if text.starts_with(crate::handoff::CONTINUED)))
        .map(|(item, by)| (match item { Item::User { .. } => "asked", Item::Said(_) => "said", Item::Footer { .. } => "end", _ => "other" }, by.as_str()))
        .collect();
    assert_eq!(
        kept,
        [("asked", "Zeta Agent"), ("said", "Zeta Agent"), ("end", "Zeta Agent"), ("asked", "Eta Agent"), ("said", "Eta Agent"), ("end", "Eta Agent")],
        "what stays above the note of the switch is what a Thread keeps when it goes on, each row under the agent that said it: {rows:?}"
    );
    assert!(rows.iter().any(|(item, _)| matches!(item, Item::Note { text, bad: false } if text.starts_with(crate::handoff::CONTINUED) && text.contains("Beta"))), "the note of the switch is there: {rows:?}");
    assert!(!rows.iter().any(|(item, _)| matches!(item, Item::Note { text, .. } if text.contains("build.json"))), "the line that said where it came from has done its work");
    // The brief was saved under the agent that said the rows last: its name is in the file's.
    let saved: Vec<String> = std::fs::read_dir(crate::config::data_dir().join("handoffs"))
        .map(|dir| dir.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    assert!(saved.iter().any(|name| name.ends_with("eta-agent-to-beta.md")), "the brief names the agent of the file and not `This agent`: {saved:?}");
}
