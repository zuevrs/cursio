//! `Export Thread\u{2026}` (`chat::thread_file::to_json`, `workspace::thread_export` and a line of the head menu and one of the palette): the line is in the head menu of a Thread that has had
//! something said in it, beside `Copy Thread as markdown`, and in no other pane's; the palette lists it for the Thread in front; a press asks the system for a place and what the person chose is
//! written whole or not at all, with a line that says where; a dialog that is cancelled and a pane that has no document write nothing; and what was written opens again as the same Thread.
//! The windows are GPUI's test platform whose session is closed: nothing is spawned.

use super::first_thread_tests::opened;
use super::*;
use crate::chat::thread_file;
use crate::chat::{Event, Item, How};
use crate::config::NewTabOpens;
use crate::palette::{Choice, Command};
use crate::testkit::PROGRAM_HERE;
use crate::workspace::menus::{PaneMenuKind, pane_menu_lines};
use crate::workspace::pane_view::HeaderMenuDo;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

const LINE: &str = "export-thread";
const MARKDOWN: &str = "copy-thread-markdown";

/// What the window said to nobody in particular (`Tell`) while a test ran.
type Told = Rc<RefCell<Vec<String>>>;

/// A window whose first tab is a Terminal and which has a Thread of Beta in a second tab.
struct Stage {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    terminal: PaneId,
    thread: PaneId,
    told: Told,
}

fn stage(cx: &mut TestAppContext) -> Stage {
    let (guard, handle, workspace) = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let terminal = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    });
    let thread = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let entry = crate::catalogue::merged(&ws.config).entries.iter().find(|entry| entry.name == "Beta").cloned().expect("Beta is in the catalogue");
                let line = entry.start_line();
                ws.start_thread_tab(Some(std::env::temp_dir()), &entry, line, window, cx)
            })
        })
        .expect("the window is open")
        .expect("a Thread of Beta opens");
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
        .detach();
    });
    Stage { _guard: guard, handle, workspace, terminal, thread, told }
}

/// What the agent of the pane says to the window: the way the Thread of a pane has a conversation in it.
fn hears(cx: &mut TestAppContext, stage: &Stage, pane: PaneId, events: Vec<Event>) {
    cx.update(|cx| {
        let terminal = stage.workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

fn hello() -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }
}

/// A turn: a question, a call that went well, a plan, an answer, and the turn's end.
fn conversation() -> Vec<Event> {
    vec![
        Event::Reset,
        hello(),
        Event::User { text: "how do I build it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "cargo build".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t1".into(), title: "cargo build".into(), ok: true, details: Vec::new(), stopped: false },
        Event::Said { text: "Run `cargo build`.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "Worked for 4 s".into(), secs: 4 },
    ]
}

/// The tab at `ix` in front and two frames drawn: the lines of a head menu are made for a pane that a frame has laid out, and the pane of a tab that is behind has no place.
fn show(cx: &mut TestAppContext, stage: &Stage, ix: usize) {
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn rows(cx: &mut TestAppContext, stage: &Stage, pane: PaneId) -> Vec<(String, String, HeaderMenuDo, bool)> {
    cx.update(|cx| stage.workspace.read(cx).header_menu_rows(pane, cx))
}

fn keys_of(cx: &mut TestAppContext, stage: &Stage, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = stage.workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().map(|line| line.key).collect()
    })
}

fn press(cx: &mut TestAppContext, stage: &Stage, pane: PaneId) {
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(HeaderMenuDo::ExportThread, pane, window, cx))).expect("the window is open");
}

fn run(cx: &mut TestAppContext, stage: &Stage, command: Command) {
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
}

/// The line of the pane's corner, and whether it is one of trouble.
fn note_of(cx: &mut TestAppContext, stage: &Stage, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| stage.workspace.read(cx).panes[&pane].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// The dialog is answered with `path`, and the folder that it opened in is given back.
fn choose(cx: &mut TestAppContext, path: Option<PathBuf>) -> Option<PathBuf> {
    let opened_in: Rc<RefCell<Option<PathBuf>>> = Rc::default();
    let seen = opened_in.clone();
    cx.simulate_new_path_selection(move |dir| {
        *seen.borrow_mut() = Some(dir.to_path_buf());
        path
    });
    cx.run_until_parked();
    opened_in.borrow().clone()
}

/// A row as one line, with the agent that said it.
fn brief(item: &Item, by: &str) -> String {
    let what = match item {
        Item::User { text, .. } => format!("asked: {text}"),
        Item::Said(text) => format!("said: {text}"),
        Item::Tool(tool) => format!("did: {} {:?}", tool.title, tool.state),
        Item::Footer { words, secs, .. } => format!("end: {words} {secs}"),
        Item::Note { text, bad } => format!("note: {} {bad}", text.contains(".json")),
        other => format!("{other:?}"),
    };
    format!("{by} | {what}")
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).map(|dir| dir.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

#[gpui_kit::test]
fn the_head_menu_of_a_thread_that_has_said_something_has_the_export_line_after_the_markdown_one_and_no_other_pane_has_it(cx: &mut TestAppContext) {
    let stage = stage(cx);
    show(cx, &stage, 1);
    assert!(!rows(cx, &stage, stage.thread).is_empty(), "the pane has a place, so its menu has lines to read");
    assert!(!rows(cx, &stage, stage.thread).iter().any(|(_, key, _, _)| key == LINE), "a Thread with nothing said has no document to keep");
    hears(cx, &stage, stage.thread, conversation());
    show(cx, &stage, 1);
    let line = rows(cx, &stage, stage.thread).into_iter().find(|(_, key, _, _)| key == LINE).expect("the line is in the head menu of the Thread");
    assert_eq!((line.2, line.3), (HeaderMenuDo::ExportThread, true));
    // The lines that carry a session on stand together: the line of the file is in their group, right after the line of the document that is copied.
    let keys = keys_of(cx, &stage, stage.thread);
    let (markdown, export) = (keys.iter().position(|key| key == MARKDOWN), keys.iter().position(|key| key == LINE));
    assert!(export.is_some() && markdown.is_some_and(|at| Some(at + 1) == export), "{keys:?}");
    // A Terminal in front has its own menu and no Thread to keep.
    show(cx, &stage, 0);
    assert!(!keys_of(cx, &stage, stage.terminal).is_empty(), "the Terminal has a place too, so its menu has lines to read");
    assert!(!keys_of(cx, &stage, stage.terminal).iter().any(|key| key == LINE));
    assert!(!rows(cx, &stage, stage.terminal).iter().any(|(_, key, _, _)| key == LINE));
}

#[gpui_kit::test]
fn a_press_asks_for_a_place_and_writes_the_thread_there_whole_and_says_where(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    let folder = crate::testkit::scratch::fresh("thread-export-writes");
    let target = folder.join("kept.json");
    assert!(!cx.did_prompt_for_new_path());
    press(cx, &stage, stage.thread);
    assert!(cx.did_prompt_for_new_path(), "the system's own dialog is asked");
    assert!(names_in(&folder).is_empty(), "nothing is written before the person has chosen");
    // The agent goes on while the dialog is open: the file is the Thread as it was when the line was pressed.
    hears(cx, &stage, stage.thread, vec![Event::Said { text: "And more.".into(), fresh: true }]);
    let opened_in = choose(cx, Some(target.clone()));
    assert!(opened_in.as_ref().is_some_and(|dir| dir.is_dir()), "the dialog opens in a folder that is there: {opened_in:?}");
    let thread = thread_file::read_file(&target).expect("what is written is a Thread that this build reads");
    assert_eq!(thread.agent, "Claude");
    let said: Vec<String> = thread.rows.iter().map(|(item, by)| brief(item, by)).collect();
    assert_eq!(said, ["Claude | asked: how do I build it", "Claude | did: cargo build Done", "Claude | said: Run `cargo build`.", "Claude | end: Worked for 4 s 4"], "{said:?}");
    let (line, bad) = note_of(cx, &stage, stage.thread).expect("the pane says where the file went");
    assert!(!bad && line.contains("kept.json"), "{line:?}");
    assert_eq!(stage.told.borrow().as_slice(), [line], "and the shell is told the same line");
    assert_eq!(names_in(&folder), ["kept.json"], "no half-written file stays beside it");
}

#[gpui_kit::test]
fn a_file_that_was_in_the_place_is_replaced_whole(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    let folder = crate::testkit::scratch::fresh("thread-export-replaces");
    let target = folder.join("kept.json");
    std::fs::write(&target, "x".repeat(100_000)).expect("an old file");
    press(cx, &stage, stage.thread);
    choose(cx, Some(target.clone()));
    assert!(thread_file::read_file(&target).is_ok(), "the old file is gone and the Thread is there, not the end of the old one");
    assert_eq!(names_in(&folder), ["kept.json"]);
}

#[gpui_kit::test]
fn a_dialog_that_is_cancelled_writes_nothing_and_says_nothing(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    press(cx, &stage, stage.thread);
    choose(cx, None);
    assert_eq!(note_of(cx, &stage, stage.thread), None);
    assert!(stage.told.borrow().is_empty(), "{:?}", stage.told.borrow());
}

#[gpui_kit::test]
fn a_place_that_cannot_be_written_to_is_said_in_one_line_of_trouble_and_leaves_nothing_behind(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    // The dialog would not give a folder for a file, but a script or a link that was made since may: the folder stays as it is, and nothing is made in it or beside it.
    let folder = crate::testkit::scratch::fresh("thread-export-fails");
    let target = folder.join("taken");
    std::fs::create_dir(&target).expect("a folder where the file should be");
    press(cx, &stage, stage.thread);
    choose(cx, Some(target.clone()));
    let (line, bad) = note_of(cx, &stage, stage.thread).expect("the pane says that it did not go");
    assert!(bad && !line.is_empty() && !line.contains("os error"), "a line of trouble, in the words of the window: {line:?}");
    assert_eq!(stage.told.borrow().as_slice(), [line], "and the shell is told the same line");
    assert_eq!(names_in(&folder), ["taken"], "nothing was made beside it");
    assert!(names_in(&target).is_empty(), "and nothing in it: {:?}", names_in(&target));
}

#[gpui_kit::test]
fn nothing_is_asked_where_the_pane_is_gone_shows_no_thread_or_has_had_nothing_said(cx: &mut TestAppContext) {
    let stage = stage(cx);
    // A menu that was open when its pane closed, a pane that shows no Thread, and a Thread with nothing said (only the agent's hello, and its thoughts).
    press(cx, &stage, 9_999);
    press(cx, &stage, stage.terminal);
    hears(cx, &stage, stage.thread, vec![Event::Reset, hello(), Event::Thought { text: "hm".into() }]);
    press(cx, &stage, stage.thread);
    assert!(!cx.did_prompt_for_new_path(), "there is no document, so there is no place to ask for");
    assert_eq!(note_of(cx, &stage, stage.thread), None);
    assert!(stage.told.borrow().is_empty());
}

#[gpui_kit::test]
fn the_palette_lists_the_line_for_the_thread_in_front_and_it_asks_the_same_way(cx: &mut TestAppContext) {
    let stage = stage(cx);
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    let listed = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open").iter().any(|entry| entry.choice == Choice::Command(Command::ExportThread))
    };
    // The Terminal in front has no Thread to keep, and a Thread with nothing said has no document.
    assert!(!listed(cx), "a Terminal is in front");
    hears(cx, &stage, stage.thread, vec![Event::Reset, hello()]);
    show(cx, &stage, 1);
    assert!(!listed(cx), "a Thread with nothing said is in front");
    run(cx, &stage, Command::ExportThread);
    assert!(!cx.did_prompt_for_new_path(), "and the command does nothing there");
    hears(cx, &stage, stage.thread, conversation());
    assert!(listed(cx), "a Thread that has had something said in it is in front");
    run(cx, &stage, Command::ExportThread);
    assert!(cx.did_prompt_for_new_path(), "the system's own dialog is asked");
    choose(cx, None);
    show(cx, &stage, 0);
    assert!(!listed(cx), "the Terminal is in front again");
}

#[gpui_kit::test]
fn what_was_exported_opens_again_as_the_same_thread_with_the_agent_still_to_choose(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    let folder = crate::testkit::scratch::fresh("thread-export-round");
    let target = folder.join("kept.json");
    press(cx, &stage, stage.thread);
    choose(cx, Some(target.clone()));
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    let path = target.clone();
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.import_thread_chosen(path, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let (tabs, front) = cx.update(|cx| {
        let ws = stage.workspace.read(cx);
        (ws.tabs.len(), ws.tabs[ws.active].focused)
    });
    assert_eq!(tabs, 3, "the Thread opens in a tab of its own");
    let rows_of = |cx: &mut TestAppContext, pane: PaneId| -> Vec<String> {
        cx.update(|cx| {
            let log = stage.workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
            log.items.iter().enumerate().map(|(ix, item)| brief(item, log.author_of(ix))).collect()
        })
    };
    let opened = rows_of(cx, front);
    let first: Vec<String> = rows_of(cx, stage.thread).into_iter().filter(|line| !line.contains("| other")).collect();
    // The rows of the Thread are all there, said by the same agent; the last is the line that says where the file came from.
    assert_eq!(&opened[..opened.len() - 1], first.as_slice());
    assert!(opened.last().is_some_and(|line| line.starts_with("Claude | note: true")), "{opened:?}");
}

// ---- `Export Thread as markdown...` (b3636) ---------------------------------------------------------------------------------------------------------------

const MARKDOWN_FILE: &str = "export-thread-markdown";

/// The line of the head menu that writes the Markdown document, found by its key as a hand finds it in the menu: its press goes where the menu's goes.
fn press_markdown_file(cx: &mut TestAppContext, stage: &Stage, pane: PaneId) {
    let line = rows(cx, stage, pane).into_iter().find(|(_, key, _, _)| key == MARKDOWN_FILE).expect("the Thread's head menu has the line that writes the document");
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(line.2, pane, window, cx))).expect("the window is open");
}

/// The Markdown document that `Copy Thread as markdown` puts on the clipboard for the Thread of `pane` as it stands now.
fn document_of(cx: &mut TestAppContext, stage: &Stage, pane: PaneId) -> String {
    cx.update(|cx| {
        let log = stage.workspace.read(cx).panes[&pane].terminal.read(cx).chat().expect("a Thread");
        crate::chat::export::thread_markdown(&log.who, &log.items)
    })
}

#[gpui_kit::test]
fn the_head_menu_of_a_thread_that_has_said_something_has_the_markdown_file_line_after_the_json_one_and_no_other_pane_has_it(cx: &mut TestAppContext) {
    let stage = stage(cx);
    show(cx, &stage, 1);
    assert!(!keys_of(cx, &stage, stage.thread).is_empty(), "the pane has a place, so its menu has lines to read");
    assert!(!keys_of(cx, &stage, stage.thread).iter().any(|key| key == MARKDOWN_FILE), "a Thread with nothing said has no document to keep");
    hears(cx, &stage, stage.thread, conversation());
    show(cx, &stage, 1);
    let keys = keys_of(cx, &stage, stage.thread);
    let (json, markdown) = (keys.iter().position(|key| key == LINE), keys.iter().position(|key| key == MARKDOWN_FILE));
    assert!(markdown.is_some() && json.is_some_and(|at| Some(at + 1) == markdown), "the line stands right after `Export Thread\u{2026}`: {keys:?}");
    let line = rows(cx, &stage, stage.thread).into_iter().find(|(_, key, _, _)| key == MARKDOWN_FILE).expect("the line is a row of the menu");
    assert!(line.3, "and it is a line that can be pressed");
    show(cx, &stage, 0);
    assert!(!keys_of(cx, &stage, stage.terminal).is_empty(), "the Terminal has a place too, so its menu has lines to read");
    assert!(!keys_of(cx, &stage, stage.terminal).iter().any(|key| key == MARKDOWN_FILE), "a Terminal has no Thread to keep");
}

#[gpui_kit::test]
fn a_press_asks_for_a_place_and_writes_the_thread_there_as_the_markdown_document_whole_and_says_where(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    show(cx, &stage, 1);
    let folder = crate::testkit::scratch::fresh("thread-export-markdown-writes");
    let target = folder.join("kept.md");
    let document = document_of(cx, &stage, stage.thread);
    assert!(document.starts_with("# ") && document.contains("how do I build it") && document.contains("Run `cargo build`."), "the Thread has a document: {document:?}");
    assert!(!cx.did_prompt_for_new_path());
    press_markdown_file(cx, &stage, stage.thread);
    assert!(cx.did_prompt_for_new_path(), "the system's own dialog is asked");
    assert!(names_in(&folder).is_empty(), "nothing is written before the person has chosen");
    let opened_in = choose(cx, Some(target.clone()));
    assert!(opened_in.as_ref().is_some_and(|dir| dir.is_dir()), "the dialog opens in a folder that is there: {opened_in:?}");
    assert_eq!(std::fs::read_to_string(&target).expect("the file is there"), document, "the file is the document that `Copy Thread as markdown` gives, and nothing else");
    let (line, bad) = note_of(cx, &stage, stage.thread).expect("the pane says where the file went");
    assert!(!bad && line.contains("kept.md"), "{line:?}");
    assert_eq!(stage.told.borrow().as_slice(), [line], "and the shell is told the same line");
    assert_eq!(names_in(&folder), ["kept.md"], "no half-written file stays beside it");
}

#[gpui_kit::test]
fn a_markdown_dialog_that_is_cancelled_writes_nothing_and_a_place_that_cannot_be_written_to_is_said_in_one_line(cx: &mut TestAppContext) {
    let stage = stage(cx);
    hears(cx, &stage, stage.thread, conversation());
    show(cx, &stage, 1);
    press_markdown_file(cx, &stage, stage.thread);
    choose(cx, None);
    assert_eq!(note_of(cx, &stage, stage.thread), None);
    assert!(stage.told.borrow().is_empty(), "{:?}", stage.told.borrow());
    // A folder where the file should be: one line of trouble, in the words of the window, and nothing left behind.
    let folder = crate::testkit::scratch::fresh("thread-export-markdown-fails");
    let target = folder.join("taken.md");
    std::fs::create_dir(&target).expect("a folder where the file should be");
    press_markdown_file(cx, &stage, stage.thread);
    choose(cx, Some(target.clone()));
    let (line, bad) = note_of(cx, &stage, stage.thread).expect("the pane says that it did not go");
    assert!(bad && !line.is_empty() && !line.contains("os error"), "a line of trouble, in the words of the window: {line:?}");
    assert_eq!(names_in(&folder), ["taken.md"], "nothing was made beside it");
    assert!(names_in(&target).is_empty(), "and nothing in it: {:?}", names_in(&target));
}

#[gpui_kit::test]
fn the_palette_lists_the_markdown_file_for_the_thread_in_front_and_it_asks_the_same_way(cx: &mut TestAppContext) {
    let stage = stage(cx);
    let (handle, workspace) = (stage.handle, stage.workspace.clone());
    // The entry is told by its words, as a person finds it by typing them: the command is whatever the entry carries.
    let entry = |cx: &mut TestAppContext| {
        // Markdown is a name, so the title spells it with a capital.
        cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open").into_iter().find(|entry| entry.title == "Export Thread as Markdown\u{2026}")
    };
    assert!(entry(cx).is_none(), "a Terminal is in front");
    hears(cx, &stage, stage.thread, vec![Event::Reset, hello()]);
    show(cx, &stage, 1);
    assert!(entry(cx).is_none(), "a Thread with nothing said is in front");
    hears(cx, &stage, stage.thread, conversation());
    let found = entry(cx).expect("a Thread that has had something said in it is in front");
    assert!(found.keywords.contains("markdown") && found.keywords.contains("transcript"), "a person finds it by the words of the document: {}", found.keywords);
    let Choice::Command(command) = found.choice else { panic!("the entry is a command") };
    run(cx, &stage, command);
    assert!(cx.did_prompt_for_new_path(), "the system's own dialog is asked");
    let folder = crate::testkit::scratch::fresh("thread-export-markdown-palette");
    let target = folder.join("from-the-palette.md");
    choose(cx, Some(target.clone()));
    assert!(std::fs::read_to_string(&target).is_ok_and(|text| text.contains("Run `cargo build`.")), "the palette writes the same document");
    show(cx, &stage, 0);
    assert!(entry(cx).is_none(), "the Terminal is in front again");
}
