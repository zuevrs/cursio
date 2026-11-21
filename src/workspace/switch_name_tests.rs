//! A session wears ONE name through both forms (build225 item 3, his hand check C123): its tab and its sidebar row read `π > zuevrs` on the agent's own screen
//! (omp's own title: its mark, the folder's name) and `omp` in the Thread, and the name changed at every switch, both ways. The name that the person last saw
//! stays until the program or the agent says a name that is not what every session of the agent says (`tabs::is_default_title`), and the head of the pane and
//! the tab of the window say the same of it. The pane's side of it, and the title shapes of each agent that was recorded, are in `terminal_worn_name_tests` and
//! `tabs/default_title_tests`. A window of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned); what the
//! program or the agent says is told to the pane that takes the place of the old one, as the window's own pump would.
//!
//! The one place where the name does not go through: a title that the program set on its screen and that is not what every session of the agent says
//! (`✳ PONG reply test`, `◇ Ready (proj)`, `devin: first words`) is the program's, and the Thread that takes the screen's place is called by its own name
//! from the press on (`switch_back_tab_chips_tests`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::switch_back_tests::{Scene, with};
use super::*;
use crate::chat;
use gpui_kit::TestAppContext;

/// What an agent's Thread is configured to be in these tests: a stand-in, never the real agent.
fn stand_in(agent: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{agent}\" -- /tmp/standin-{}-acp", agent.to_lowercase().replace(' ', "-"))
}

/// A window with one tab and one pane, `pane`: `agent` at `session`, in `folder`, in its own screen (the program `binary` in front, which says the title
/// `title`) or in a Thread. Nothing of it is started.
#[allow(clippy::too_many_arguments)]
pub(super) fn scene_of(cx: &mut TestAppContext, pane: PaneId, agent: &'static str, binary: &'static str, folder: &'static str, session: &'static str, form: Form, title: Option<&'static str>) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: agent.to_string(), command: stand_in(agent) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        // The tab is named by what runs in it, as a tab is where nobody named it.
        ws.tabs[0].name = None;
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| match form {
            Form::Chat => thread_comes_up(terminal, agent, folder, session, None, cx),
            Form::Terminal => screen_comes_up(terminal, binary, folder, title, Some(session), cx),
        });
        ws
    })
}

/// The Thread of `agent` is up at `session` in this pane: the agent says who it is and which session, and the name of the session when it has named it.
pub(super) fn thread_comes_up(terminal: &mut Terminal, agent: &str, folder: &str, session: &str, named: Option<&str>, cx: &mut Context<Terminal>) {
    let mut told = vec![chat::Event::Reset, chat::Event::Hello { who: agent.into(), cwd: format!("/tmp/{folder}"), ready: true, session: Some(session.into()) }];
    told.extend(named.map(|title| chat::Event::Titled { title: Some(title.into()) }));
    terminal.hears(&told, cx);
}

/// The agent's own screen is up in this pane: the program is in front, in `folder`, and says its title.
pub(super) fn screen_comes_up(terminal: &mut Terminal, binary: &str, folder: &str, title: Option<&str>, resumes: Option<&str>, cx: &mut Context<Terminal>) {
    terminal.info_is(binary, Some(&format!("/tmp/{folder}")), None, cx);
    if let Some(session) = resumes {
        terminal.resumes(session.to_string());
    }
    if let Some(title) = title {
        terminal.title_is(title, cx);
    }
}

/// What the head of the pane and the tab of the window call it.
pub(super) fn names(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> (String, String) {
    (ws.head_name(pane, cx), ws.tab_label(0, cx).0)
}

/// The switch is over: the pane has let go of what it wore while the other form opened (`switch_cover`), and the program says for itself what it is.
pub(super) fn let_go(ws: &mut Workspace, pane: PaneId) {
    if let Some(pane) = ws.panes.get_mut(&pane) {
        pane.switching = None;
    }
}

/// A press of the switch of the pane `pane`, with nothing on its way: the pane that takes its place, which wears the name the old one had.
pub(super) fn press(ws: &mut Workspace, pane: PaneId, window: &mut Window, cx: &mut Context<Workspace>) -> PaneId {
    ws.switch_form_with(pane, None, false, window, cx);
    let new = ws.tabs[0].focused;
    assert_ne!(new, pane, "the press made a new pane");
    new
}

pub(super) fn said(name: &str) -> (String, String) {
    (name.to_string(), name.to_string())
}

#[gpui_kit::test]
fn an_omp_session_is_called_by_one_name_on_its_screen_in_its_thread_and_on_its_screen_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene_of(cx, 90, "omp", "omp", "zuevrs", "one-name-omp", Form::Terminal, Some("π > zuevrs"));
    with(cx, handle, &workspace, |ws, window, cx| {
        assert_eq!(names(ws, 90, cx), said("π > zuevrs"), "the screen is called by the title omp says: its mark and the folder");

        // To the Thread: it wears the name while it opens, and the same name once the pane has let go of it, whatever the agent says of itself and its session.
        let thread = press(ws, 90, window, cx);
        assert_eq!(names(ws, thread, cx), said("π > zuevrs"), "while the Thread opens");
        let_go(ws, thread);
        ws.panes[&thread].terminal.update(cx, |terminal, cx| thread_comes_up(terminal, "omp", "zuevrs", "one-name-omp", Some("Printed: OAK-79"), cx));
        assert_eq!(names(ws, thread, cx), said("π > zuevrs"), "the Thread said `omp` where the screen said `π > zuevrs`");

        // And back to the screen: the program says its mark and the folder again, and then a spinner while it works, and that is not a new name.
        let screen = press(ws, thread, window, cx);
        assert_eq!(names(ws, screen, cx), said("π > zuevrs"), "while the screen opens");
        let_go(ws, screen);
        ws.panes[&screen].terminal.update(cx, |terminal, cx| screen_comes_up(terminal, "omp", "zuevrs", Some("π > zuevrs"), None, cx));
        assert_eq!(names(ws, screen, cx), said("π > zuevrs"));
        ws.panes[&screen].terminal.update(cx, |terminal, cx| terminal.title_is("π ⠋ zuevrs", cx));
        assert_eq!(names(ws, screen, cx), said("π > zuevrs"), "the spinner of the screen is not a name");

        // The program says a name of its own for the session: it is the name on the screen from then on. The Thread that comes back is called by its own name,
        // not by the program's title (mended to the new fact: it used to wear `π > Printed: OAK-79`, the program's mark in front of the name, in the Thread too).
        ws.panes[&screen].terminal.update(cx, |terminal, cx| terminal.title_is("π > Printed: OAK-79", cx));
        assert_eq!(names(ws, screen, cx), said("π > Printed: OAK-79"), "a title that is a name is taken");
        let again = press(ws, screen, window, cx);
        let_go(ws, again);
        ws.panes[&again].terminal.update(cx, |terminal, cx| thread_comes_up(terminal, "omp", "zuevrs", "one-name-omp", None, cx));
        assert_eq!(names(ws, again, cx), said("omp"), "the Thread has said no name of its own, so it is called by its agent and not by the program's title");
    });
}

#[gpui_kit::test]
fn a_claude_code_session_that_began_as_a_thread_is_called_by_one_name_on_its_screen_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene_of(cx, 91, "Claude Code", "claude", "zuevrs", "one-name-claude", Form::Chat, None);
    with(cx, handle, &workspace, |ws, window, cx| {
        assert_eq!(names(ws, 91, cx), said("Claude Code"), "the Thread is called by its agent");

        // On its screen Claude Code says its mark and its own name, and a spinner at work: the name the person saw stays, in the head and in the tab.
        let screen = press(ws, 91, window, cx);
        let_go(ws, screen);
        ws.panes[&screen].terminal.update(cx, |terminal, cx| screen_comes_up(terminal, "claude", "zuevrs", Some("✳ Claude Code"), None, cx));
        assert_eq!(names(ws, screen, cx), said("Claude Code"), "it said `✳ Claude Code` before build225, and the Thread said `Claude Code`");
        ws.panes[&screen].terminal.update(cx, |terminal, cx| terminal.title_is("◐ Claude Code", cx));
        assert_eq!(names(ws, screen, cx), said("Claude Code"));

        // The session gets a name on the screen: that is the name on the screen. The Thread that comes back is called by its own name (mended to the new fact:
        // it used to wear `✳ PONG reply test`, the program's mark in front of the name, in the Thread too).
        ws.panes[&screen].terminal.update(cx, |terminal, cx| terminal.title_is("✳ PONG reply test", cx));
        assert_eq!(names(ws, screen, cx), said("✳ PONG reply test"));
        let thread = press(ws, screen, window, cx);
        let_go(ws, thread);
        ws.panes[&thread].terminal.update(cx, |terminal, cx| thread_comes_up(terminal, "Claude Code", "zuevrs", "one-name-claude", None, cx));
        assert_eq!(names(ws, thread, cx), said("Claude Code"), "the Thread has said no name of its own, so it is called by its agent and not by the program's title");
    });
}

#[gpui_kit::test]
fn a_tab_that_a_person_named_keeps_that_name_and_a_shell_in_front_again_goes_by_its_own_word(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene_of(cx, 92, "omp", "omp", "zuevrs", "one-name-typed", Form::Terminal, Some("π > zuevrs"));
    with(cx, handle, &workspace, |ws, window, cx| {
        // The name that a person gave the tab is the tab's own, in both forms, as it always was.
        ws.tabs[0].name = Some("my work".to_string());
        let thread = press(ws, 92, window, cx);
        let_go(ws, thread);
        ws.panes[&thread].terminal.update(cx, |terminal, cx| thread_comes_up(terminal, "omp", "zuevrs", "one-name-typed", None, cx));
        assert_eq!(ws.tab_label(0, cx).0, "my work");
        ws.tabs[0].name = None;
        assert_eq!(ws.tab_label(0, cx).0, "π > zuevrs", "and with no name of the person's the tab says the one name of the session");

        // The agent ends on its screen and the shell is in front. The pane keeps the conversation that it came from, read-only (`thread_ended`), so it is
        // still called by the one name of its session; what the shell says of itself, a `cd` for one, is a title that is a name, and the program's word wins.
        // (A pane that has no conversation at all and a shell in front is called by its folder: `terminal_worn_name_tests`.)
        let screen = press(ws, thread, window, cx);
        let_go(ws, screen);
        ws.panes[&screen].terminal.update(cx, |terminal, cx| screen_comes_up(terminal, "omp", "zuevrs", Some("π > zuevrs"), None, cx));
        assert_eq!(names(ws, screen, cx), said("π > zuevrs"));
        ws.panes[&screen].terminal.update(cx, |terminal, cx| {
            terminal.info_is("zsh", Some("/tmp/zuevrs/src"), None, cx);
            terminal.title_is("", cx);
        });
        assert_eq!(names(ws, screen, cx), said("π > zuevrs"), "the ended conversation of the pane is still the session, with the name that it had");
        ws.panes[&screen].terminal.update(cx, |terminal, cx| terminal.title_is("zuevrs@mac: ~/src", cx));
        assert_eq!(names(ws, screen, cx), said("zuevrs@mac: ~/src"), "a shell's `cd` is the program's word, and it stays");
    });
}
