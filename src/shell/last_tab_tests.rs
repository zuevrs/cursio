//! The tab that a window puts back when its last tab is closed and it stays up (`fix178`, b694). A window that is always at hand (the summon
//! key), and the window of this Mac while another computer is open, do not rest empty: they keep a tab for the next time. That tab was a plain
//! shell whatever the setting said, so a person who closed the last Thread found a prompt where the New Tab key gives a Thread. It is the same
//! door as the New Tab key now (`Workspace::open_first_tab`): an empty Thread with the agent that a new Thread takes, the Terminal where
//! `new_tab = "terminal"` says so, and the program of `terminal_command` for that Terminal. The shell is GPUI's test platform over a session
//! that is closed, so nothing is started: the agent is the config's own program that every machine has (`sh`, and `cmd` on Windows), and what is asked of
//! the pane is read.

use super::*;
use crate::config::{AcpAgentConfig, Config, NewTabOpens, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell for a person who has one agent that can be started (`Alpha`, which is `sh`, or `cmd` on Windows, which has no `sh`); `new_tab` and
/// `terminal_command` are what the config says. A person's window that says nothing about `new_tab` opens a Thread, and a test's window a Terminal
/// (`NewTabOpens::unsaid`), so the tests of the Thread say `thread` as such a person's window means it.
fn opened(cx: &mut TestAppContext, new_tab: Option<NewTabOpens>, terminal_command: &str) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let config = Config {
        builtin_agents: Some(false),
        own_acp: vec![AcpAgentConfig { name: "Alpha".to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() }],
        default_chat_agent: Some("Alpha".to_string()),
        new_tab,
        terminal_command: terminal_command.to_string(),
        ..Config::default()
    };
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The pane in front of this Mac's window is closed, as a person closes it, and the shell answers what that leaves.
fn close_the_last_tab(cx: &mut TestAppContext, o: &Opened) {
    let workspace = o.shell.read_with(cx, |shell, _| shell.local());
    let pane = workspace.read_with(cx, |workspace, _| workspace.active_pane_of_test()).expect("the window opens with a tab to close");
    o.handle.update(cx, |_, window, cx| workspace.update(cx, |workspace, cx| workspace.close_pane_of_test(pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the pane in front is, as the pane says it: the agent of its Thread (none for a shell), whether that Thread has no agent, the line
/// that was typed into its shell, and the program that the Terminal was asked to run.
struct Standing {
    agent: Option<String>,
    agentless: bool,
    line: Option<String>,
    program: Option<Vec<String>>,
}

/// What stands in this Mac's window: none where it has no tab.
fn standing(cx: &mut TestAppContext, o: &Opened) -> Option<Standing> {
    let workspace = o.shell.read_with(cx, |shell, _| shell.local());
    workspace.read_with(cx, |workspace, cx| {
        let terminal = workspace.active_terminal()?;
        let terminal = terminal.read(cx);
        let log = terminal.chat();
        Some(Standing {
            agent: log.map(|log| log.who.clone()),
            agentless: log.is_some_and(|log| log.agentless),
            line: terminal.initial_command().map(str::to_string),
            program: terminal.program.clone(),
        })
    })
}

fn is_a_thread_of_alpha(now: &Standing) {
    assert_eq!(now.agent.as_deref(), Some("Alpha"), "a Thread with the agent that a new Thread takes, and not a shell prompt (line typed: {:?})", now.line);
    assert!(!now.agentless, "it has its agent");
    assert!(now.line.as_deref().is_some_and(|line| line.contains("acp --name \"Alpha\"")), "its agent is started as the plus starts it: {:?}", now.line);
}

#[gpui_kit::test]
fn the_last_tab_of_a_window_that_is_always_at_hand_is_put_back_as_the_thread_that_the_new_tab_key_makes(cx: &mut TestAppContext) {
    let o = opened(cx, Some(NewTabOpens::Thread), "");
    o.shell.update(cx, |shell, _| shell.resident = true);
    close_the_last_tab(cx, &o);
    let now = standing(cx, &o).expect("the window keeps a tab for the next time");
    is_a_thread_of_alpha(&now);
    assert!(!o.shell.read_with(cx, |shell, _| shell.visible), "and the window goes away, as it did");
}

#[gpui_kit::test]
fn the_last_tab_of_this_mac_closed_while_another_computer_is_open_is_put_back_as_that_thread_too(cx: &mut TestAppContext) {
    let o = opened(cx, Some(NewTabOpens::Thread), "");
    o.shell.update(cx, |shell, _| shell.list.push(Machine { name: "elsewhere".to_string(), spec: None, slot: Slot::Failed("down".to_string()) }));
    close_the_last_tab(cx, &o);
    let now = standing(cx, &o).expect("this Mac keeps a tab to come back to");
    is_a_thread_of_alpha(&now);
}

/// A program with a word, as `terminal_command` says it, and what a pane is asked to run for it: `/bin/sh -l` on a Unix, and on Windows, which has no such
/// file, the program that runs the test by its whole path in double quotes (a place with a blank in it is one word) and `-l`.
fn the_terminal_command() -> (String, Vec<String>) {
    if cfg!(windows) {
        let program = std::env::current_exe().expect("the program that runs the test is somewhere").display().to_string();
        (format!("\"{program}\" -l"), vec![program, "-l".to_string()])
    } else {
        ("/bin/sh -l".to_string(), vec!["/bin/sh".to_string(), "-l".to_string()])
    }
}

/// The window whose `new_tab` says `terminal` and whose `terminal_command` is a shell with a word, its last tab closed.
fn terminal_put_back(cx: &mut TestAppContext, resident: bool) -> Standing {
    let o = opened(cx, Some(NewTabOpens::Terminal), &the_terminal_command().0);
    o.shell.update(cx, |shell, _| {
        if resident {
            shell.resident = true;
        } else {
            shell.list.push(Machine { name: "elsewhere".to_string(), spec: None, slot: Slot::Failed("down".to_string()) });
        }
    });
    close_the_last_tab(cx, &o);
    standing(cx, &o).expect("the window keeps a tab")
}

#[gpui_kit::test]
fn where_a_new_tab_is_the_terminal_the_tab_put_back_in_a_window_at_hand_runs_the_program_of_its_setting(cx: &mut TestAppContext) {
    let now = terminal_put_back(cx, true);
    assert_eq!(now.agent, None, "a Terminal, as the setting says");
    assert_eq!(now.line, None, "nothing is typed into it");
    assert_eq!(now.program, Some(the_terminal_command().1), "it runs what `terminal_command` says, as New Tab does");
}

#[gpui_kit::test]
fn where_a_new_tab_is_the_terminal_the_tab_put_back_while_another_computer_is_open_runs_the_program_of_its_setting(cx: &mut TestAppContext) {
    let now = terminal_put_back(cx, false);
    assert_eq!(now.agent, None, "a Terminal, as the setting says");
    assert_eq!(now.line, None, "nothing is typed into it");
    assert_eq!(now.program, Some(the_terminal_command().1), "it runs what `terminal_command` says, as New Tab does");
}

#[gpui_kit::test]
fn a_window_that_is_not_kept_at_hand_rests_empty_with_its_one_button_and_puts_nothing_back(cx: &mut TestAppContext) {
    let o = opened(cx, None, "");
    close_the_last_tab(cx, &o);
    assert!(standing(cx, &o).is_none(), "no tab stands in its place");
    assert!(o.shell.read_with(cx, |shell, cx| shell.local().read(cx).is_empty_window()), "the window says so");
}
