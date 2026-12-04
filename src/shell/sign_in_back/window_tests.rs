//! The sign-in that the first screen opens in a tab comes back to it, in a window of GPUI's test platform: the shell over a workspace that
//! starts nothing (its session is closed), a card over the agents that a test gives it (nothing of this Mac is looked at, no program is
//! asked), and the programs of the tabs played by what their terminals say is in front, as the server tells it. The card's other way to a
//! tab, an install line that is typed and not run (build31, ob2), has the same window and is answered here too.

use super::*;
use crate::config::{Config, State};
use crate::firstrun::{Probe, Row};
use crate::session::Session;
use crate::terminal::{Terminal, TerminalEvent};
use crate::theme::Appearance;
use crate::welcome::Standing;
use crate::welcome_ui::WelcomeEvent;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// An agent that is here and says it is signed out, with no program to ask.
fn signed_out(agent: Agent) -> Row {
    Row {
        agent,
        here: true,
        program: None,
        probe: Probe::Answered { version: Some("1.0".into()), signed_in: Some(false) },
        hooks: Standing::Open,
        place: String::new(),
    }
}

/// An agent whose program is not on this computer.
fn not_here(agent: Agent) -> Row {
    Row { agent, here: false, program: None, probe: Probe::Pending, hooks: Standing::Absent, place: String::new() }
}

/// An agent that is here and that nothing says anything of: it is found.
fn found(agent: Agent) -> Row {
    Row { agent, here: true, program: None, probe: Probe::Answered { version: Some("1.0".into()), signed_in: None }, hooks: Standing::Open, place: String::new() }
}

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, with two agents signed out for the cards it opens.
fn opened(cx: &mut TestAppContext) -> Opened {
    opened_with(cx, vec![signed_out(Agent::Codex), signed_out(Agent::Claude)])
}

/// The window's shell, with these agents for the cards it opens.
fn opened_with(cx: &mut TestAppContext, rows: Vec<Row>) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(rows);
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The card is opened, as Set Up Agents (or the first run) does.
fn open_card(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_welcome(window, cx))).expect("the window is open");
}

fn card(cx: &mut TestAppContext, o: &Opened) -> Option<Entity<crate::welcome_ui::WelcomeView>> {
    o.shell.read_with(cx, |shell, _| shell.welcome.clone())
}

fn waited_for(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.sign_ins.len())
}

/// What the card says of itself.
fn said(cx: &mut TestAppContext, o: &Opened) -> String {
    let card = card(cx, o).expect("the card is open");
    cx.update(|cx| card.read(cx).describe())
}

/// Sign in is pressed on the open card for `agent`: the window hears it, opens the sign-in in a tab and listens to that tab. The pane
/// that was opened, and its terminal, are given back.
fn press_sign_in(cx: &mut TestAppContext, o: &Opened, agent: Agent) -> (PaneId, Entity<Terminal>) {
    let card = card(cx, o).expect("the card is open to press Sign in on");
    let before = waited_for(cx, o);
    o.handle.update(cx, |_, _, cx| card.update(cx, |_, cx| cx.emit(WelcomeEvent::SignIn(agent)))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(waited_for(cx, o), before + 1, "the tab of the sign-in is waited for");
    assert!(card_is_gone(cx, o), "the card goes away for the sign-in");
    let pane = o.shell.read_with(cx, |shell, _| shell.sign_ins.last().map(|watch| watch.pane)).expect("a sign-in is waited for");
    let terminal = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).terminal_of(pane)).expect("the tab has its terminal");
    (pane, terminal)
}

/// `Install in a terminal` is pressed on the open card for `agent`, whose line is `line`: the window hears it, types the line into a new tab and listens to that tab. The pane that was
/// opened, and its terminal, are given back.
fn press_install(cx: &mut TestAppContext, o: &Opened, agent: Agent, line: &str) -> (PaneId, Entity<Terminal>) {
    let card = card(cx, o).expect("the card is open to press Install in a terminal on");
    let before = waited_for(cx, o);
    o.handle.update(cx, |_, _, cx| card.update(cx, |_, cx| cx.emit(WelcomeEvent::Install(agent, line.to_string())))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(waited_for(cx, o), before + 1, "the tab of the install is waited for");
    assert!(card_is_gone(cx, o), "the card goes away for the install, as it covers the window");
    let pane = o.shell.read_with(cx, |shell, _| shell.sign_ins.last().map(|watch| watch.pane)).expect("an install is waited for");
    let terminal = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).terminal_of(pane)).expect("the tab has its terminal");
    (pane, terminal)
}

fn card_is_gone(cx: &mut TestAppContext, o: &Opened) -> bool {
    card(cx, o).is_none()
}

/// What the server tells of a pane: `process` is what is in front of it now. A name that is not a shell is a program.
fn in_front(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str) {
    terminal.update(cx, |terminal, cx| {
        terminal.process = Some(process.to_string());
        cx.emit(TerminalEvent::Title);
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_card_comes_back_when_the_program_of_the_sign_in_tab_ends_and_not_before(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_card(cx, &o);
    let (_, terminal) = press_sign_in(cx, &o, Agent::Codex);
    // The tab was opened with the agent's own sign-in typed into it, to be run.
    let typed = terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string));
    assert_eq!(typed.as_deref(), Some("codex login\r"));

    // The shell starts, the program is in front (its cwd or title changes meanwhile), the shell is back: only the last is the end.
    for (process, comes_back) in [("zsh", false), ("codex", false), ("codex", false), ("zsh", true)] {
        in_front(cx, &terminal, process);
        assert_eq!(!card_is_gone(cx, &o), comes_back, "with {process} in front");
    }
    assert_eq!(waited_for(cx, &o), 0, "a sign-in that is over is not waited for any more");
    // It is the card, asking the agents again: the stand-ins say what they said, and they say it is signed out still.
    assert!(said(cx, &o).contains("  Codex: needs sign-in [Sign in]\n"), "{}", said(cx, &o));
}

#[gpui_kit::test]
fn the_end_of_the_pane_itself_brings_it_back_too(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_card(cx, &o);
    let (_, terminal) = press_sign_in(cx, &o, Agent::Claude);
    // A shell that is only starting is not an end; the pane ending is, whatever was in front of it.
    in_front(cx, &terminal, "zsh");
    assert!(card_is_gone(cx, &o));
    terminal.update(cx, |terminal, cx| {
        terminal.exited = Some(0);
        cx.emit(TerminalEvent::Exited(0));
    });
    cx.run_until_parked();
    assert!(!card_is_gone(cx, &o), "the pane ended");
    assert_eq!(waited_for(cx, &o), 0);
}

#[gpui_kit::test]
fn a_sign_in_comes_back_once_and_two_that_end_come_back_as_one_card(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_card(cx, &o);
    let (_, first) = press_sign_in(cx, &o, Agent::Codex);
    // The person opens the card again from the palette and goes to the other agent's sign-in as well.
    open_card(cx, &o);
    let (_, second) = press_sign_in(cx, &o, Agent::Claude);
    assert_eq!(waited_for(cx, &o), 2);
    for terminal in [&first, &second] {
        in_front(cx, terminal, "zsh");
        in_front(cx, terminal, "node");
    }
    assert!(card_is_gone(cx, &o), "both are still going on");

    in_front(cx, &first, "zsh");
    let one = card(cx, &o).expect("the first sign-in is over: the card is back");
    assert_eq!(waited_for(cx, &o), 1);
    // The second ends while the card is showing: that card is asked again and is not opened a second time or replaced.
    in_front(cx, &second, "zsh");
    let still = card(cx, &o).expect("the card is showing");
    assert_eq!(one.entity_id(), still.entity_id(), "one card, not a second one in its place");
    assert_eq!(waited_for(cx, &o), 0);

    // Each came back once: the person puts the card away, and nothing that the two tabs go on to do brings it back.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_welcome(window, cx))).expect("the window is open");
    for terminal in [&first, &second] {
        in_front(cx, terminal, "node");
        in_front(cx, terminal, "zsh");
    }
    assert!(card_is_gone(cx, &o), "a sign-in comes back once");
}

#[gpui_kit::test]
fn a_tab_that_was_closed_before_its_program_ended_brings_nothing_back(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_card(cx, &o);
    let (pane, terminal) = press_sign_in(cx, &o, Agent::Codex);
    in_front(cx, &terminal, "zsh");
    in_front(cx, &terminal, "codex");
    // The person closes the tab while the program is still going on.
    let workspace = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| workspace.update(cx, |workspace, cx| workspace.close_pane_of_test(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |workspace, _| workspace.has_pane(pane)), "the tab is closed");
    // Whatever is still said by its terminal (something may be holding it) is not the end of a sign-in that nobody is waiting for.
    in_front(cx, &terminal, "zsh");
    assert!(card_is_gone(cx, &o), "nothing is shown for a tab that was closed");
    assert_eq!(waited_for(cx, &o), 0, "and nothing is waited for any more");
}

#[gpui_kit::test]
fn a_card_that_is_showing_when_the_program_ends_is_not_opened_again(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_card(cx, &o);
    let (_, terminal) = press_sign_in(cx, &o, Agent::Codex);
    // The person opened Set Up Agents while the sign-in went on.
    open_card(cx, &o);
    let before = card(cx, &o).expect("the card is open").entity_id();
    in_front(cx, &terminal, "zsh");
    in_front(cx, &terminal, "codex");
    in_front(cx, &terminal, "zsh");
    assert_eq!(card(cx, &o).map(|card| card.entity_id()), Some(before), "the card that was showing is the card");
    assert_eq!(waited_for(cx, &o), 0);
}

const CODEX_LINE: &str = "npm install -g @openai/codex";

/// Mended to the new fact (b4741): the test said "An install is not a sign-in: nothing waits for it, and the card does not come back", and an installed agent was left with a first screen that was
/// closed for good and a Continue that was never pressed. The line is still typed and not run, and the tab is waited for now, as a sign-in's is: the card comes back when the program that
/// the person runs in it ends, and the agent is looked for again.
#[gpui_kit::test]
fn the_install_line_of_the_card_is_typed_into_a_new_tab_and_not_run_and_the_card_comes_back_when_the_program_that_the_person_runs_there_ends(cx: &mut TestAppContext) {
    let o = opened_with(cx, vec![not_here(Agent::Codex), found(Agent::Claude)]);
    open_card(cx, &o);
    let workspace = o.shell.read_with(cx, |shell, _| shell.local());
    let before = workspace.read_with(cx, |workspace, _| workspace.active_terminal().map(|terminal| terminal.entity_id()));
    let (_, terminal) = press_install(cx, &o, Agent::Codex, CODEX_LINE);

    let in_front_now = workspace.read_with(cx, |workspace, _| workspace.active_terminal()).expect("a tab is in front");
    assert_eq!(in_front_now.entity_id(), terminal.entity_id(), "the tab that is waited for is the one in front");
    assert_ne!(Some(terminal.entity_id()), before, "it is a new tab");
    // The line is typed into its shell with nothing after it: the Return that runs it is the person's. The sign-in's, which the person
    // asked to be run, has one (the first test of this file).
    let typed = terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string));
    assert_eq!(typed.as_deref(), Some(CODEX_LINE));

    // The shell is at its prompt, as long as the person has not pressed Return: nothing has run, so nothing has ended. Then npm is in front, and then the shell is back: the end.
    // Codex is on the computer by then.
    for (process, comes_back) in [("zsh", false), ("zsh", false), ("npm", false), ("zsh", true)] {
        if comes_back {
            crate::welcome_ui::stand_in_agents(vec![found(Agent::Codex), found(Agent::Claude)]);
        }
        in_front(cx, &terminal, process);
        assert_eq!(!card_is_gone(cx, &o), comes_back, "with {process} in front");
    }
    assert_eq!(waited_for(cx, &o), 0, "an install that is over is not waited for any more");
    let said = said(cx, &o);
    assert!(said.contains("  Codex: found [Sign in]\n") && !said.contains("  not here:"), "the agent is found now, with its one next step on its row: {said}");

    // It comes back once: the person puts the card away, and nothing that the tab goes on to do brings it back.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_welcome(window, cx))).expect("the window is open");
    in_front(cx, &terminal, "codex");
    in_front(cx, &terminal, "zsh");
    assert!(card_is_gone(cx, &o), "an install comes back once");
}

#[gpui_kit::test]
fn an_install_that_failed_brings_the_card_back_too_with_the_agent_still_not_here_and_its_way_to_install_on_the_card(cx: &mut TestAppContext) {
    // The program ended, and what it did is not asked: the card is asked again, and says how the agents stand. The agent is not on the computer, and the card says so.
    let o = opened_with(cx, vec![not_here(Agent::Codex), found(Agent::Claude)]);
    open_card(cx, &o);
    let (_, terminal) = press_install(cx, &o, Agent::Codex, CODEX_LINE);
    for process in ["zsh", "npm", "zsh"] {
        in_front(cx, &terminal, process);
    }
    let said = said(cx, &o);
    assert!(said.contains("  Codex: not installed\n"), "{said}");
    assert!(said.lines().any(|line| line.starts_with("  not here: ") && line.contains("Codex") && line.ends_with("[Install…]")), "the way to try again is on the card: {said}");
    // And it says that the install did not finish, with the door to the tab that it ran in (b5344): the card was told which install it was, and the tab is still open.
    let sentence = crate::welcome::plan::install_did_not_finish(Agent::Codex);
    assert!(said.contains(&format!("  line: {sentence} [{}]\n", crate::welcome_ui::SHOW_THE_TERMINAL)), "{said}");
}

#[gpui_kit::test]
fn the_door_of_an_install_that_did_not_finish_shows_its_tab_and_the_card_goes_away_and_a_sign_in_has_no_such_line(cx: &mut TestAppContext) {
    let o = opened_with(cx, vec![not_here(Agent::Codex), found(Agent::Claude)]);
    open_card(cx, &o);
    let (pane, terminal) = press_install(cx, &o, Agent::Codex, CODEX_LINE);
    for process in ["zsh", "npm", "zsh"] {
        in_front(cx, &terminal, process);
    }
    let card = card(cx, &o).expect("the install is over: the card is back");
    // Another tab has the front by the time the person gets to the door.
    let workspace = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| workspace.update(cx, |workspace, cx| workspace.open_tab_typing("echo another".to_string(), false, window, cx))).expect("the window is open");
    let front = |cx: &mut TestAppContext| workspace.read_with(cx, |workspace, _| workspace.active_terminal().map(|terminal| terminal.entity_id()));
    assert_ne!(front(cx), Some(terminal.entity_id()), "the install's tab is behind another");

    // The card says what its door says (the press is the card's own: it asks the window for the tab).
    o.handle.update(cx, |_, _, cx| card.update(cx, |_, cx| cx.emit(WelcomeEvent::ShowInstallTab(pane)))).expect("the window is open");
    cx.run_until_parked();
    assert!(card_is_gone(cx, &o), "the card goes away, as the cross sends it");
    assert_eq!(front(cx), Some(terminal.entity_id()), "and the tab that the install ran in is in front, with what it said");

    // A sign-in that is over is not an install: its card has no such line, whatever it finds.
    open_card(cx, &o);
    let (_, signing) = press_sign_in(cx, &o, Agent::Claude);
    for process in ["zsh", "claude", "zsh"] {
        in_front(cx, &signing, process);
    }
    let said = said(cx, &o);
    assert!(!said.contains(&crate::welcome::plan::install_did_not_finish(Agent::Codex)) && !said.contains(crate::welcome_ui::SHOW_THE_TERMINAL), "{said}");
}

#[gpui_kit::test]
fn a_tab_that_the_person_closed_before_running_the_install_brings_nothing_back(cx: &mut TestAppContext) {
    let o = opened_with(cx, vec![not_here(Agent::Codex), found(Agent::Claude)]);
    open_card(cx, &o);
    let (pane, terminal) = press_install(cx, &o, Agent::Codex, CODEX_LINE);
    in_front(cx, &terminal, "zsh");
    // The person closes the tab: the line was never run, or it is still going on.
    let workspace = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| workspace.update(cx, |workspace, cx| workspace.close_pane_of_test(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |workspace, _| workspace.has_pane(pane)), "the tab is closed");
    // Whatever its terminal still says (something may be holding it) is not the end of an install that nobody is waiting for.
    in_front(cx, &terminal, "npm");
    in_front(cx, &terminal, "zsh");
    assert!(card_is_gone(cx, &o), "nothing is shown for a tab that was closed");
    assert_eq!(waited_for(cx, &o), 0, "and nothing is waited for any more");
}

#[gpui_kit::test]
fn an_install_that_nobody_ran_brings_nothing_back_however_long_the_tab_stays(cx: &mut TestAppContext) {
    let o = opened_with(cx, vec![not_here(Agent::Codex), found(Agent::Claude)]);
    open_card(cx, &o);
    let (_, terminal) = press_install(cx, &o, Agent::Codex, CODEX_LINE);
    // The shell's own changes of title, with nothing run: the line stays typed at the prompt.
    for _ in 0..4 {
        in_front(cx, &terminal, "zsh");
    }
    assert!(card_is_gone(cx, &o), "a line that was only typed is not an install that ended");
    assert_eq!(waited_for(cx, &o), 1, "and the tab is waited for still");
}

#[gpui_kit::test]
fn two_installs_at_once_each_come_back_once_and_the_card_that_is_showing_is_asked_again_and_not_opened_twice(cx: &mut TestAppContext) {
    let o = opened_with(cx, vec![not_here(Agent::Codex), not_here(Agent::Claude)]);
    open_card(cx, &o);
    let (_, first) = press_install(cx, &o, Agent::Codex, CODEX_LINE);
    // The person opens the card again from the palette and sends the other agent's install to a tab as well.
    open_card(cx, &o);
    let (_, second) = press_install(cx, &o, Agent::Claude, "npm install -g @anthropic-ai/claude-code");
    assert_eq!(waited_for(cx, &o), 2);
    for terminal in [&first, &second] {
        in_front(cx, terminal, "zsh");
        in_front(cx, terminal, "npm");
    }
    assert!(card_is_gone(cx, &o), "both are still going on");

    // The first ends: its card is back, with Codex found.
    crate::welcome_ui::stand_in_agents(vec![found(Agent::Codex), not_here(Agent::Claude)]);
    in_front(cx, &first, "zsh");
    let one = card(cx, &o).expect("the first install is over: the card is back");
    assert_eq!(waited_for(cx, &o), 1);
    assert!(said(cx, &o).contains("  Codex: found [Sign in]\n"), "{}", said(cx, &o));
    // The second ends while the card is showing: that card is asked again, with what each agent is now, and is not opened a second time or replaced.
    crate::welcome_ui::stand_in_agents(vec![found(Agent::Codex), found(Agent::Claude)]);
    in_front(cx, &second, "zsh");
    let still = card(cx, &o).expect("the card is showing");
    assert_eq!(one.entity_id(), still.entity_id(), "one card, not a second one in its place");
    assert_eq!(waited_for(cx, &o), 0);
    let said = said(cx, &o);
    assert!(said.contains("  Claude Code: found [Sign in]\n") && !said.contains("  not here:"), "the card that was showing found the agent that was installed meanwhile: {said}");
}

/// Claude Code's own line is a pipe (`curl … | bash`): the pane names the first program of it, the curl that ends after a moment while bash goes on, so the front is a program for a
/// look or two and then no name at all, and the shell is not seen back until the very end, if it is seen (a line that ended between two looks is never in front). The shell's own word that
/// its command is over is what ends it.
#[gpui_kit::test]
fn an_install_that_was_never_seen_in_front_comes_back_when_the_shell_says_that_its_command_is_over(cx: &mut TestAppContext) {
    let o = opened_with(cx, vec![not_here(Agent::Claude), found(Agent::Codex)]);
    open_card(cx, &o);
    let (_, terminal) = press_install(cx, &o, Agent::Claude, "curl -fsSL https://claude.ai/install.sh | bash");
    // The shell is at its prompt, as the line waits for Return: nothing ended.
    in_front(cx, &terminal, "zsh");
    assert!(card_is_gone(cx, &o), "a line that was only typed is not over");
    // The line ran, and only the shell's word says that it is over: no program was seen in front, and the shell has not been seen to come back.
    crate::welcome_ui::stand_in_agents(vec![found(Agent::Claude), found(Agent::Codex)]);
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::CommandEnded));
    cx.run_until_parked();
    assert!(!card_is_gone(cx, &o), "the shell said that the line is over: the card is back");
    assert_eq!(waited_for(cx, &o), 0, "an install that is over is not waited for any more");
    assert!(said(cx, &o).contains("  Claude Code: found [Sign in]\n"), "the agent was looked for again: {}", said(cx, &o));
}

mod ask_again;
