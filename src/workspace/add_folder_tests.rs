//! `Add folder…` in the head menu of a Thread (b4764, `add_folder.rs`): the line is there for a Thread of an agent that lists `additionalDirectories` and for no other pane; a folder that is
//! chosen goes on the line of the NEXT Thread that begins for that agent, as Cursio's own word `--add-dir`, once, and for no other agent and no older session. The windows are GPUI's test
//! platform whose session is closed: nothing is spawned, and the system's dialog is its stand-in.

use super::thread_export_tests::{a_terminal_and_a_thread, hears, rows, show};
use super::*;
use crate::chat::Event;
use crate::workspace::menus::{MenuLine, PaneMenuKind, pane_menu_lines};
use crate::workspace::pane_view::HeaderMenuDo;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const LINE: &str = "add-folder";

/// The line that starts a Thread of `agent` as the catalogue writes it.
fn start_line(agent: &str) -> String {
    let command = crate::agents::chat_command_of(agent).unwrap_or_else(|| panic!("{agent} has a chat"));
    format!("\"$CURSIO_BIN\" acp --name \"{agent}\" -- {command}")
}

/// The Thread of the pane, as it is when its agent says it is `who`.
fn said_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str) {
    hears(cx, workspace, pane, vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }]);
}

fn line_in_menu(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<MenuLine> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().find(|line| line.key == LINE)
    })
}

fn has_row(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    rows(cx, workspace, pane).iter().any(|(_, key, _, _)| key == LINE)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(HeaderMenuDo::AddFolder, pane, window, cx))).expect("the window is open");
}

/// What a window starts a Thread with, from the line of the catalogue.
fn begun(cx: &mut TestAppContext, workspace: &Entity<Workspace>, line: &str) -> String {
    workspace.update(cx, |ws, _| ws.line_for_new_pane(line.to_string(), Some(std::env::temp_dir().as_path())))
}

fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

#[gpui_kit::test]
fn the_menu_of_a_thread_of_an_agent_that_takes_folders_has_the_line_and_says_it_is_for_the_next_thread(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    said_by(cx, &workspace, thread, "Claude Code");
    show(cx, handle, &workspace, 1);
    let row = rows(cx, &workspace, thread).into_iter().find(|(_, key, _, _)| key == LINE).expect("the line is in the head menu of a Claude Code Thread");
    assert_eq!((row.2, row.3), (HeaderMenuDo::AddFolder, true));
    let line = line_in_menu(cx, &workspace, thread).expect("and in the menu as it is drawn");
    assert_eq!(line.note, tr!(super::add_folder::NEXT_THREAD), "it says what it does: the Thread that is open is not given the folder");
    assert_eq!(line.icon, Some(assets::FOLDER_PLUS));
    // Every agent that lists the field has it, and omp, which has the flag on its own start line (mended to the new fact: its card names `--add-dir`); one that has neither has not, and says nothing of it.
    for (who, takes) in [("Codex", true), ("Devin", true), ("Antigravity", true), ("omp", true), ("Gemini CLI", false), ("pi", false)] {
        said_by(cx, &workspace, thread, who);
        show(cx, handle, &workspace, 1);
        assert_eq!(has_row(cx, &workspace, thread), takes, "{who}");
    }
    // A Terminal has no Thread to give a folder to.
    show(cx, handle, &workspace, 0);
    assert!(!has_row(cx, &workspace, terminal));
}

#[gpui_kit::test]
fn a_thread_of_a_computer_and_a_thread_that_no_agent_is_in_have_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    // The Thread of Beta is no agent of Cursio's cards, and a Thread with nothing said has none either.
    assert!(!has_row(cx, &workspace, thread));
    said_by(cx, &workspace, thread, "Claude Code");
    show(cx, handle, &workspace, 1);
    assert!(has_row(cx, &workspace, thread));
    // A window of another computer: the folder would be one of this Mac, and the agent is not here.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string())));
    assert!(!has_row(cx, &workspace, thread));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.header_menu_do(HeaderMenuDo::AddFolder, thread, window, cx))).expect("the window is open");
    assert!(!cx.did_prompt_for_paths(), "no dialog is asked there");
}

#[gpui_kit::test]
fn the_folder_that_is_chosen_goes_on_the_line_of_the_next_thread_of_that_agent_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    said_by(cx, &workspace, thread, "Claude Code");
    let folder = crate::testkit::scratch::fresh("add-folder-chosen");
    assert!(!cx.did_prompt_for_paths());
    press(cx, handle, &workspace, thread);
    assert!(cx.did_prompt_for_paths(), "the system's dialog is asked");
    // A dialog that is cancelled keeps nothing.
    cx.simulate_path_prompt_response(|options| {
        assert!(!options.files && options.directories && options.multiple, "folders, one or more, and no file: {options:?}");
        None
    });
    cx.run_until_parked();
    assert!(!begun(cx, &workspace, &start_line("Claude Code")).contains("--add-dir"));
    press(cx, handle, &workspace, thread);
    let chosen = folder.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    cx.run_until_parked();
    let said = note_of(cx, &workspace, thread).expect("the pane says what it will do");
    assert!(said.contains("Claude Code") && said.contains(folder.file_name().unwrap().to_string_lossy().as_ref()) && said.contains("next"), "{said}");
    // An older session of the agent is none that begins, and another agent is not given what was added for this one; both leave the folder waiting.
    assert!(!begun(cx, &workspace, &format!("{} --resume abc", start_line("Claude Code"))).contains("--add-dir"));
    assert!(!begun(cx, &workspace, &start_line("Codex")).contains("--add-dir"));
    let first = begun(cx, &workspace, &start_line("Claude Code"));
    let word = crate::agents::quoted(&folder.to_string_lossy());
    let own = first.find(" -- ").map(|at| &first[..at]).unwrap_or(first.as_str());
    assert!(own.contains(&format!(" --add-dir {word}")), "the folder is a word of Cursio's before the agent's own: {first}");
    // It was told to that Thread, and the Thread after it has to be asked again.
    assert!(!begun(cx, &workspace, &start_line("Claude Code")).contains("--add-dir"));
}

#[gpui_kit::test]
fn a_folder_that_is_not_there_one_that_is_kept_and_one_that_is_named_twice_are_kept_once_or_not_at_all(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    said_by(cx, &workspace, thread, "Codex");
    let (one, two) = (crate::testkit::scratch::fresh("add-folder-one"), crate::testkit::scratch::fresh("add-folder-two"));
    let missing = one.join("gone");
    let choose = |cx: &mut TestAppContext, paths: Vec<PathBuf>| {
        cx.update(|cx| workspace.update(cx, |ws, cx| ws.folders_chosen(thread, crate::sessions::Product::Codex, paths, cx)));
    };
    choose(cx, vec![missing, PathBuf::from("relative/folder")]);
    assert!(note_of(cx, &workspace, thread).is_none(), "nothing that is a folder was chosen, so nothing is said");
    choose(cx, vec![one.clone(), one.clone(), two.clone()]);
    choose(cx, vec![one.clone()]);
    let said = note_of(cx, &workspace, thread).expect("it says what it will do");
    assert!(said.contains("2 folders") && said.contains("Codex"), "{said}");
    let line = begun(cx, &workspace, &start_line("Codex"));
    assert_eq!(line.matches("--add-dir").count(), 2, "{line}");
    assert!(line.contains(&crate::agents::quoted(&one.to_string_lossy())) && line.contains(&crate::agents::quoted(&two.to_string_lossy())), "{line}");
}

#[gpui_kit::test]
fn a_thread_that_a_command_of_the_persons_own_starts_is_known_by_the_name_of_its_entry(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    said_by(cx, &workspace, thread, "Claude Code");
    let folder = crate::testkit::scratch::fresh("add-folder-wrapper");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.folders_chosen(thread, crate::sessions::Product::Claude, vec![folder.clone()], cx)));
    // The entry of another agent, and one that has a name of no agent, are not given what was added for Claude Code.
    assert!(!begun(cx, &workspace, "\"$CURSIO_BIN\" acp --name \"Codex (chat)\" -- /opt/me/codex-wrapper").contains("--add-dir"));
    assert!(!begun(cx, &workspace, "\"$CURSIO_BIN\" acp --name \"My helper\" -- /opt/me/helper").contains("--add-dir"));
    // The command is a wrapper the window does not know, and the entry is called what its agent is called, with a suffix.
    let line = begun(cx, &workspace, "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" -- /opt/me/claude-wrapper");
    assert!(line.contains(&format!(" --add-dir {}", crate::agents::quoted(&folder.to_string_lossy()))), "{line}");
    assert!(!begun(cx, &workspace, "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" -- /opt/me/claude-wrapper").contains("--add-dir"), "once");
}
