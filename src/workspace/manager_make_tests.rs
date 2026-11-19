//! Making an agent a Manager, and what the menu of its pane offers after: the palette's `Make this agent a manager` marks the pane in front and says so in
//! ONE note, and puts nothing on the agent's line (the brief is `Brief this Manager`'s, and `New Manager`'s); the menu of a pane has no line that makes a
//! Manager, and has `Brief this Manager` and `Unmark this Manager` for one. The windows are GPUI's test platform whose session is closed: no pane runs, a
//! Thread is a pane that has a chat view, and an agent in a terminal is a pane whose program is named.

use super::door_tests::{quiet_workspace, tab_of};
use super::managers::ManagerLine;
use super::popover_kit;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A Thread that was started with the `panes` tools, one that was started with `--tools read` (its agent cannot start panes, so the brief says how to
/// reach the same by the command line), and an agent in a terminal.
const THREAD: PaneId = 4691;
const READ_ONLY: PaneId = 4692;
const TERMINAL: PaneId = 4693;

/// What the corner of the pane says after the palette's mark: the mark, and nothing of a brief.
const MARKED: &str = "Marked as a Manager";

/// What the corner of the pane says after `Brief this Manager`.
const BRIEFED: &str = "The brief is on its line: read it, then send";

/// A window with the three panes in one tab, none of them a Manager.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[THREAD, READ_ONLY, TERMINAL], "agents", window, cx);
        for (id, tools) in [(THREAD, "panes"), (READ_ONLY, "read")] {
            let terminal = ws.panes[&id].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        crate::chat::Event::Reset,
                        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None },
                    ],
                    cx,
                );
                terminal.remember_chat_command(Some(format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools {tools} -- claude-agent-acp")));
            });
            let chat = cx.new(|cx| ChatView::new(terminal.clone(), ws.theme, "Menlo".into(), true, window, cx));
            ws.panes.get_mut(&id).unwrap().chat = Some(chat);
        }
        ws.panes[&TERMINAL].terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        ws.active = 0;
        ws
    })
}

/// The line of the menu of `pane` that `key` names, as the menu offers it.
fn line_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, key: &str) -> Option<ManagerLine> {
    cx.update(|cx| workspace.read(cx).manager_lines(pane, cx).into_iter().find(|line| line.key == key))
}

/// The names that every line of the menu of `pane` about managers is called by, in the order of the menu.
fn keys_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<&'static str> {
    cx.update(|cx| workspace.read(cx).manager_lines(pane, cx).into_iter().map(|line| line.key).collect())
}

/// A press on the line `key` of the menu of `pane`: what the menu does with the line it was given.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, key: &str) {
    let line = line_of(cx, workspace, pane, key).unwrap_or_else(|| panic!("the menu of pane {pane} offers {key}"));
    assert!(line.why_not.is_none(), "{key} can be pressed: {:?}", line.why_not);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.manager_do(line.what, pane, window, cx))).expect("the window is open");
}

/// The palette's `Make this agent a manager` for the agent in `pane`: the command marks the pane that has the keyboard, so `pane` is given the keyboard first.
fn from_the_palette(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let front = ws.active;
                ws.tabs[front].focused = pane;
                ws.run_command(Command::MakeManager, window, cx)
            })
        })
        .expect("the window is open");
}

/// What the corner of the pane says, and whether it is a trouble.
fn note_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes[&pane].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// What is written in the field of the Thread in `pane`.
fn field_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().expect("a Thread").read(cx).draft(cx))
}

/// How many items the conversation of the pane holds: a message that was sent is one.
fn said_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

fn is_manager(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).session.is_manager(pane))
}

#[gpui_kit::test]
fn the_menu_of_an_agent_that_is_no_manager_has_no_line_to_make_it_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    // Mended to the new fact: the menu of an agent's pane offered `Make this agent a Manager` (`manager-make`); it does not now, for a Thread that can
    // start panes, for one that cannot, or for an agent in a terminal. With no Manager to join there is no line about managers at all.
    for pane in [THREAD, READ_ONLY, TERMINAL] {
        assert_eq!(keys_of(cx, &workspace, pane), Vec::<&str>::new(), "pane {pane}: no line that makes it a Manager, and nothing else to say of managers");
    }
    // A Manager is offered the brief and the taking away of the mark, and still no mark to make.
    from_the_palette(cx, handle, &workspace, THREAD);
    assert_eq!(keys_of(cx, &workspace, THREAD), ["manager-brief", "manager-unmark"]);
    assert!(!keys_of(cx, &workspace, READ_ONLY).contains(&"manager-make"), "nor is another agent offered the line when there is a Manager");
}

#[gpui_kit::test]
fn the_palette_marks_an_agent_a_manager_with_one_note_and_puts_nothing_on_its_line_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    assert_eq!(field_of(cx, &workspace, THREAD), "", "the field is empty before the press");
    let said = said_in(cx, &workspace, THREAD);
    from_the_palette(cx, handle, &workspace, THREAD);
    assert!(is_manager(cx, &workspace, THREAD), "marked a Manager");
    assert_eq!(note_of(cx, &workspace, THREAD), Some((MARKED.to_string(), false)), "one note says the mark");
    assert_eq!(field_of(cx, &workspace, THREAD), "", "the brief is not put on its line: it is `Brief this Manager`'s and `New Manager`'s");
    assert_eq!(said_in(cx, &workspace, THREAD), said, "nothing was sent: the Thread says what it said before");
    assert!(!is_manager(cx, &workspace, READ_ONLY) && !is_manager(cx, &workspace, TERMINAL), "the other agents are as they were");
    assert_eq!(field_of(cx, &workspace, READ_ONLY), "", "and so are their fields");
    // An agent in a terminal is marked the same way, with the same note.
    from_the_palette(cx, handle, &workspace, TERMINAL);
    assert!(is_manager(cx, &workspace, TERMINAL), "marked a Manager");
    assert_eq!(note_of(cx, &workspace, TERMINAL), Some((MARKED.to_string(), false)));
}

#[gpui_kit::test]
fn a_thread_whose_agent_has_no_panes_tools_is_briefed_with_the_line_that_says_how_to_do_it_by_the_command_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    from_the_palette(cx, handle, &workspace, READ_ONLY);
    press(cx, handle, &workspace, READ_ONLY, "manager-brief");
    assert_eq!(field_of(cx, &workspace, READ_ONLY), format!("{} {} ", crate::manager::brief_words(), crate::hint::ACT_LINE), "the brief of `Brief this Manager`, whole");
    assert_eq!(note_of(cx, &workspace, READ_ONLY), Some((BRIEFED.to_string(), false)));
    // A Thread that can start panes is briefed with the words alone.
    let said = said_in(cx, &workspace, THREAD);
    from_the_palette(cx, handle, &workspace, THREAD);
    press(cx, handle, &workspace, THREAD, "manager-brief");
    assert_eq!(field_of(cx, &workspace, THREAD), format!("{} ", crate::manager::brief_words()), "the words alone, to be read and sent by the person");
    assert_eq!(said_in(cx, &workspace, THREAD), said, "nothing was sent: the Thread says what it said before");
}

#[gpui_kit::test]
fn briefing_an_agent_in_a_terminal_says_the_note_and_leaves_the_typing_to_the_server(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    from_the_palette(cx, handle, &workspace, TERMINAL);
    press(cx, handle, &workspace, TERMINAL, "manager-brief");
    // The words are typed by the server (`typed_brief`, pinned below), which a window with a closed session never hears: what the window can say is that
    // the brief went the way of a terminal's and that the note says it. A terminal has no field of its own to put them in.
    assert_eq!(note_of(cx, &workspace, TERMINAL), Some((BRIEFED.to_string(), false)));
    assert!(cx.update(|cx| workspace.read(cx).panes[&TERMINAL].chat.is_none()), "an agent in a terminal has no conversation to put the words in");
}

#[test]
fn the_brief_of_an_agent_in_a_terminal_is_typed_when_the_agent_is_idle_and_enter_is_never_pressed() {
    // A stand-in session keeps no request to read back, so what is asked of the server is pinned where it is made.
    assert_eq!(
        super::managers::typed_brief(7, "words".to_string()),
        Request::Say { pane: 7, text: "words".to_string(), enter: false, from: None, when_idle: true, force: false }
    );
}

#[gpui_kit::test]
fn the_palette_pressed_for_an_agent_that_is_a_manager_already_does_nothing_and_the_menu_offers_it_the_brief_and_the_unmark(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    cx.update(|cx| workspace.read(cx).session.set_manager(THREAD, true));
    assert!(line_of(cx, &workspace, THREAD, "manager-make").is_none(), "the menu of a Manager has no mark to make");
    assert!(line_of(cx, &workspace, THREAD, "manager-brief").is_some() && line_of(cx, &workspace, THREAD, "manager-unmark").is_some());
    // A press that finds the mark made already (another window made it): as it was, silent, and it puts nothing on the line.
    from_the_palette(cx, handle, &workspace, THREAD);
    assert_eq!(field_of(cx, &workspace, THREAD), "", "no brief for a mark that this press did not make");
    assert_eq!(note_of(cx, &workspace, THREAD), None, "and no word about it");
}

#[gpui_kit::test]
fn brief_this_manager_and_unmark_this_manager_say_what_they_said_after_the_mark_was_made_from_the_palette(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx);
    from_the_palette(cx, handle, &workspace, THREAD);
    // A person may brief: the words go on the line, and the note is the brief's own.
    press(cx, handle, &workspace, THREAD, "manager-brief");
    assert_eq!(note_of(cx, &workspace, THREAD), Some((BRIEFED.to_string(), false)));
    press(cx, handle, &workspace, THREAD, "manager-unmark");
    assert!(!is_manager(cx, &workspace, THREAD), "the mark is taken away");
    assert_eq!(note_of(cx, &workspace, THREAD), Some(("Manager mark taken away".to_string(), false)));
    assert!(field_of(cx, &workspace, THREAD).contains(&crate::manager::brief_words()), "what was put on the line stays there: it is the person's to keep or clear");
}
