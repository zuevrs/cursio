//! The window's side of the warm adapter (`warm_watch.rs`, build226): the words that a holder is started with and that a Thread is told to take one with, what the
//! look starts and lets go of for the screens of a window, which Thread is given a holder and which is not, and how a holder that a Thread took ends the agent's
//! cooling. The rule that says WHEN is `workspace::warm_tests` (data in, actions out); what a holder and a taker do on the socket is `acp::tests::warm`. Time is
//! the window's own clock (`widgets::advance_clock`), so no test waits for the two seconds of the rule; what a test cannot move is how long a screen has been quiet (a
//! real time of the terminal), and it makes the pane older instead. No holder is started here: a test's start of one is a slot that has no process.
//! The tests that end a holder with a program of the shell (`sh`) or read a Unix path are for unix; a holder is held on Windows too (the loopback socket of `os_socket` is the
//! Unix socket there), and the tests after `a_window_that_has_none_switched_off_gives_the_line_as_it_was` say what a window does there.
use crate::acp::warm as hold;
#[cfg(unix)]
use crate::chat::Event;
use crate::config::ChatTools;
use crate::screen::attended_host::relay::{self, Kin, Kind};
use crate::sessions::Product;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::warm_watch::{holder_args, plain_words, stamp_of, thread_line, with_warm_take};
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The line that starts a Thread of Claude Code, as a pane's shell is typed it.
const CLAUDE: &str = r#""$CURSIO_BIN" acp --name "Claude Code" -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;

fn words(of: &[&str]) -> Vec<String> {
    of.iter().map(|word| word.to_string()).collect()
}

/// The window is the one in front for as long as this lives.
struct Front;

impl Front {
    fn is_here() -> Front {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

// ---- the words

#[test]
fn a_word_is_told_as_it_is_only_where_a_shell_would_read_it_the_same_way() {
    assert_eq!(plain_words(r#"--name "Claude Code" -- npx -y @a/b@1.0.0"#), Some(words(&["--name", "Claude Code", "--", "npx", "-y", "@a/b@1.0.0"])));
    assert_eq!(plain_words(""), Some(Vec::new()));
    assert_eq!(plain_words("\"\""), Some(words(&[""])), "an empty word that was quoted is a word");
    for not_plain in ["a $HOME", "a `b`", "a \"$X\"", "a 'b c'", "a && b", "a | b", "a > b", "a \\ b", "\"open", "a ~ b", "a *"] {
        assert_eq!(plain_words(not_plain), None, "{not_plain}");
    }
}

#[test]
fn a_holder_is_started_with_the_words_of_the_threads_own_line_after_its_acp() {
    assert_eq!(
        holder_args(CLAUDE, Path::new("/w/one")),
        Some(words(&["acp", "--warm", "--cwd", "/w/one", "--name", "Claude Code", "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"]))
    );
    // A tool level is among Cursio's words, and the holder has it as a Thread would.
    let tools = r#""$CURSIO_BIN" acp --name "Claude Code" --tools read -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;
    let args = holder_args(tools, Path::new("/w/one")).expect("plain words");
    assert_eq!(&args[4..8], ["--name", "Claude Code", "--tools", "read"]);
    // What a shell would read in another way than word by word is never held for.
    assert_eq!(holder_args(r#""$CURSIO_BIN" acp --name "$AGENT" -- npx -y x"#, Path::new("/w")), None);
    assert_eq!(holder_args(r#""$CURSIO_BIN" acp -- npx -y x && rm -rf y"#, Path::new("/w")), None);
    assert_eq!(holder_args("claude --resume s1", Path::new("/w")), None, "no acp in it");
}

#[test]
fn the_word_that_takes_a_holder_goes_among_cursios_own_words_before_the_dashes_and_only_where_it_can() {
    // Mended to the NEW fact: a holder is held on a PC too, and its word there is the file name of the socket alone (`the_word_that_takes_a_holder_on_windows_...` below), so the path in
    // single quotes, and the quote that it cannot have, are the line of a Unix.
    #[cfg(unix)]
    {
        let socket = Path::new("/tmp/cursio-warm-501/claude-4242.sock");
        assert_eq!(
            with_warm_take(CLAUDE, socket),
            r#""$CURSIO_BIN" acp --name "Claude Code" --warm-take '/tmp/cursio-warm-501/claude-4242.sock' -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#
        );
        assert_eq!(with_warm_take(CLAUDE, Path::new("/tmp/it's/claude-1.sock")), CLAUDE, "a quote in the name could not be quoted again: the line is as it was");
    }
    #[cfg(unix)]
    let socket = PathBuf::from("/tmp/cursio-warm-501/claude-4242.sock");
    #[cfg(windows)]
    let socket = hold::socket_for("claude", 4242);
    let socket = socket.as_path();
    assert_eq!(with_warm_take("claude --resume s1", socket), "claude --resume s1", "there is no place for it");
    // A Thread that goes back to a session takes one as well (the holder was asked `initialize` and nothing else), and the line that the Thread would be typed
    // again from, later, has no trace of it (`fresh_chat_command`).
    let resumes = CLAUDE.replacen(" -- ", " --resume s1 -- ", 1);
    let taken = with_warm_take(&resumes, socket);
    assert!(taken.contains("--resume s1") && taken.contains("--warm-take"), "{taken}");
    assert_eq!(crate::agents::fresh_chat_command(&taken), Some(CLAUDE.to_string()));
}

#[test]
fn the_line_a_holder_was_started_for_has_no_session_no_old_taking_and_the_tools_as_the_settings_give_them() {
    let typed = r#""$CURSIO_BIN" acp --name "Claude Code" --resume s1 --warm-take '/tmp/x.sock' -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;
    assert_eq!(thread_line(typed, ChatTools::None), Some(CLAUDE.to_string()));
    let read = thread_line(CLAUDE, ChatTools::Read).expect("a Thread's line");
    assert!(read.contains(" --tools read -- "), "{read}");
    assert_eq!(thread_line("claude --resume s1", ChatTools::None), None, "not a Thread's line");
}

#[test]
fn what_an_adapter_was_started_against_changes_with_the_tools_and_the_agent_and_with_nothing_that_is_read_of_a_session() {
    let agent = words(&["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"]);
    let here = std::env::temp_dir();
    let base = stamp_of(Product::Claude, &agent, "none", &here);
    assert_eq!(base, stamp_of(Product::Claude, &agent, "none", &here), "the same facts, the same number");
    assert_ne!(base, stamp_of(Product::Claude, &agent, "read", &here), "the tools a Thread is given");
    assert_ne!(base, stamp_of(Product::OpenCode, &words(&["opencode", "acp"]), "none", &here), "another agent");
}

// ---- the look

/// A window of one tab with the panes `panes` (number, program, folder), each a stand-in that the program's name makes an agent's screen of.
fn screens(cx: &mut TestAppContext, panes: &[(PaneId, &'static str, &'static str)]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let ids: Vec<PaneId> = panes.iter().map(|(id, _, _)| *id).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "warm-watch", window, cx);
        ws.focus_current(window, cx);
        ws.in_front = true;
        ws.ask_for_warm_adapters(true);
        // These tests are about the screens and the Threads of a window: the first Thread of one (b2408, `warm_first_watch_tests`) is left out of them, for the agent that a
        // press of New Thread would take is whichever agent this computer has.
        ws.warm.settle_first_thread();
        ws
    });
    for (id, program, folder) in panes {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.process = Some(program.to_string());
                terminal.cwd = Some(PathBuf::from(folder));
            });
        });
    }
    (guard, handle, workspace)
}

/// The Thread of a Claude pane: what its agent says when it is ready.
#[cfg(unix)]
fn a_thread(pane: PaneId) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("warm-{pane}")) }]
}

#[cfg(unix)]
fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

/// The screen of `pane` has been quiet for `by` more than it has.
fn age(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, by: Duration) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.age(by));
    });
}

/// One look, as the timer makes it.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.look_after_warm_adapters(window, cx))).expect("the window is open");
}

/// What the window holds and what Threads were told to take.
fn held(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Vec<(Product, bool)>, Vec<Product>) {
    cx.update(|cx| workspace.read(cx).warm.held_and_lent())
}

#[cfg(unix)]
fn cool(cx: &mut TestAppContext, workspace: &Entity<Workspace>, product: Product) -> bool {
    cx.update(|cx| workspace.read(cx).warm.is_cool(product))
}

const SOCKET: &str = "/tmp/cursio-warm-test/claude-77.sock";

/// What the line of a switch to a Thread is, given where it goes: the window rewrites it where a holder of that agent in that folder stands ready.
fn typed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, input: &str, folder: Option<&str>) -> String {
    let folder = folder.map(PathBuf::from);
    workspace.update(cx, |ws, _| ws.warm_take(input.to_string(), folder.as_deref()))
}

/// The line that a holder of Claude Code is started for: the Thread's line with the tools that the settings give a new Thread (what the window works out from a pane).
fn held_line() -> String {
    thread_line(CLAUDE, crate::config::Config::default().chat_tools()).expect("a Thread's line")
}

fn seed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, product: Product, folder: &str, ready: bool) {
    seed_at(cx, workspace, product, folder, Path::new(SOCKET), ready);
}

/// `seed`, with the socket that the holder listens at.
fn seed_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>, product: Product, folder: &str, socket: &Path, ready: bool) {
    workspace.update(cx, |ws, _| {
        let now = widgets::clock_elapsed();
        ws.warm.seed(product, Path::new(folder), &held_line(), socket, now, ready.then_some(now));
    });
}


#[cfg(unix)]
#[gpui_kit::test]
fn a_screen_that_has_been_quiet_for_two_seconds_has_one_adapter_held_for_it_and_one_that_has_not_has_none(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a screen that has only just come is not quiet");
    age(cx, &workspace, 91, Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "started, and not yet answered");
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 1, "one for each agent, however often it is looked at");
}

#[gpui_kit::test]
fn an_agent_whose_card_gives_no_slow_start_is_never_held_for(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "omp", "/w/one"), (92, "codex", "/w/two")]);
    for pane in [91, 92] {
        age(cx, &workspace, pane, Duration::from_secs(3));
    }
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "omp answers at once, and Codex's adapter is never held");
}

#[gpui_kit::test]
fn a_window_that_asked_for_none_or_that_is_not_in_front_starts_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    age(cx, &workspace, 91, Duration::from_secs(3));
    // The setting that takes them all away.
    {
        let _front = Front::is_here();
        workspace.update(cx, |ws, _| ws.config.warm_adapters = Some(false));
        look(cx, handle, &workspace);
        assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "warm_adapters = false");
        workspace.update(cx, |ws, _| ws.config.warm_adapters = None);
    }
    // A window at the back is not where a person is about to switch.
    crate::notify::pretend_active(Some(false));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "not in front");
    crate::notify::pretend_active(None);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_run_that_a_script_or_a_test_drives_has_none_unless_it_says_so(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    age(cx, &workspace, 91, Duration::from_secs(3));
    workspace.update(cx, |ws, _| ws.ask_for_warm_adapters(false));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "no `warm yes`");
    workspace.update(cx, |ws, _| ws.ask_for_warm_adapters(true));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "`warm yes`");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_of_the_agent_in_the_window_lets_go_of_its_holder_and_keeps_another_from_being_held(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one"), (92, "claude", "/w/two")]);
    age(cx, &workspace, 91, Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)]);
    // The agent is a Thread in pane 92 now: it has an adapter of its own, and a second one is not held. Nothing went wrong, so the agent is not cooled.
    hear(cx, &workspace, 92, &a_thread(92));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()));
    assert!(!cool(cx, &workspace, Product::Claude));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a Thread of the agent runs: none is held for its screen");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_holder_is_let_go_of_when_no_screen_of_the_agent_is_left_and_the_agent_is_not_cooled_for_it(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    age(cx, &workspace, 91, Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 1);
    // The program has ended: the pane is a shell again.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&91].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()));
    });
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()));
    assert!(!cool(cx, &workspace, Product::Claude));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_holder_is_let_go_of_a_minute_after_the_window_left_the_front_and_not_before(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    age(cx, &workspace, 91, Duration::from_secs(3));
    // A holder that has answered (a test has no process to answer): the rule is about the window's time away, not about the adapter's own start.
    seed(cx, &workspace, Product::Claude, "/w/one", true);
    crate::notify::pretend_active(Some(false));
    look(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_secs(50));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, true)], "a person who looks at another program for a moment comes back to it");
    widgets::advance_clock(Duration::from_secs(20));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "over a minute away");
    assert!(!cool(cx, &workspace, Product::Claude), "the person went away, the adapter did nothing wrong");
    crate::notify::pretend_active(None);
}

/// No adapter is held for the screen of an agent that a person may lend a window to (window control is offered to it and the strip is joined), however long the screen has been quiet:
/// the Thread that the screen switches to would not take it (`a_thread_that_may_be_lent_a_window_is_not_told_to_take_a_holder_and_is_where_none_can_be_lent`). The screen of an agent
/// that no window is offered to is held for as it was, and so is Claude Code's where the strip is not joined (a script's window, a second copy of the app).
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn no_adapter_is_held_for_the_screen_of_an_agent_that_may_be_lent_a_window_and_one_is_for_another_agents(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one"), (92, "opencode", "/w/two")]);
    workspace.update(cx, |ws, _| ws.warm.join_strip(true));
    for pane in [91, 92] {
        age(cx, &workspace, pane, Duration::from_secs(3));
    }
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (vec![(Product::OpenCode, false)], Vec::new()), "OpenCode's screen has its adapter started, and Claude Code's, quiet for as long, has none");
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 1, "and none is started at a later look");
    // No door stands for the tool's calls any more (the controller is gone): nothing can be lent, and Claude Code's screen is held for as it was.
    workspace.update(cx, |ws, _| ws.warm.join_strip(false));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 2, "the next look holds one for it as well");
}

// ---- the Thread that takes one

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_to_a_thread_of_the_agent_in_the_folder_where_a_holder_stands_ready_takes_it_once(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    seed(cx, &workspace, Product::Claude, "/w/one", true);
    let resumes = r#""$CURSIO_BIN" acp --name "Claude Code" --resume s1 -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;
    let said = typed(cx, &workspace, resumes, Some("/w/one"));
    assert_eq!(
        said,
        r#""$CURSIO_BIN" acp --name "Claude Code" --resume s1 --warm-take '/tmp/cursio-warm-test/claude-77.sock' -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#,
        "a session is no part of what the adapter is held for: the Thread goes back to its own"
    );
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::Claude]), "the holder is the Thread's now");
    assert_eq!(typed(cx, &workspace, resumes, Some("/w/one")), resumes, "a second switch finds none, and starts cold");
}

/// A new Thread (a tab, a split, a key) is typed with the line that `spawn_pane` makes of it, which is where a holder that stands ready is taken for it.
#[cfg(unix)]
#[gpui_kit::test]
fn the_line_of_a_new_thread_takes_the_holder_that_stands_ready_for_its_agent_and_folder_and_no_other(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    let new_pane_line = |cx: &mut TestAppContext, input: &str, folder: &str| {
        let folder = PathBuf::from(folder);
        workspace.update(cx, |ws, _| ws.line_for_new_pane(input.to_string(), Some(folder.as_path())))
    };
    let forget_holders = |cx: &mut TestAppContext| {
        workspace.update(cx, |ws, _| {
            ws.warm = Default::default();
            ws.ask_for_warm_adapters(true);
        })
    };
    // None stands: the line is the Thread's own with the tools that the settings give it, which is the very line that a holder is started for.
    let cold = new_pane_line(cx, CLAUDE, "/w/one");
    assert_eq!(cold, held_line());
    assert!(!cold.contains("--warm-take"), "{cold}");
    // One that has not answered, and one that stands ready for another folder, are not taken.
    seed(cx, &workspace, Product::Claude, "/w/one", false);
    assert_eq!(new_pane_line(cx, CLAUDE, "/w/one"), cold, "the adapter has not answered");
    forget_holders(cx);
    seed(cx, &workspace, Product::Claude, "/w/two", true);
    assert_eq!(new_pane_line(cx, CLAUDE, "/w/one"), cold, "a holder of another folder");
    assert_eq!(held(cx, &workspace), (vec![(Product::Claude, true)], Vec::new()), "and nothing of it was lent");
    forget_holders(cx);
    // One that stands ready for this agent in this folder is taken: the word is on the line among Cursio's own (the tools come after it, as they do for a switch, which
    // takes before `spawn_pane` adds them), the tools are on it once, and without the word it is the line that the holder was started for.
    seed(cx, &workspace, Product::Claude, "/w/one", true);
    let taken = new_pane_line(cx, CLAUDE, "/w/one");
    let (before_dashes, _) = taken.split_once(" -- ").expect("the agent's own command is after the dashes");
    assert!(before_dashes.contains(&format!(" --warm-take '{SOCKET}'")), "{taken}");
    assert_eq!(taken.matches("--tools").count(), cold.matches("--tools").count(), "{taken}");
    assert_eq!(crate::agents::fresh_chat_command(&taken), Some(held_line()), "{taken}");
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::Claude]), "the holder is the Thread's now");
    assert_eq!(new_pane_line(cx, CLAUDE, "/w/one"), cold, "a second new Thread finds none, and starts cold");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_switch_that_is_not_to_the_same_agent_in_the_same_folder_with_the_same_line_takes_none(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    // Not answered yet.
    seed(cx, &workspace, Product::Claude, "/w/one", false);
    assert_eq!(typed(cx, &workspace, CLAUDE, Some("/w/one")), CLAUDE, "the adapter has not answered");
    workspace.update(cx, |ws, _| {
        ws.warm = Default::default();
        ws.ask_for_warm_adapters(true);
    });
    seed(cx, &workspace, Product::Claude, "/w/one", true);
    assert_eq!(typed(cx, &workspace, CLAUDE, Some("/w/two")), CLAUDE, "another folder");
    assert_eq!(typed(cx, &workspace, CLAUDE, None), CLAUDE, "no folder");
    let other = r#""$CURSIO_BIN" acp --name "Claude Code" -- npx -y @agentclientprotocol/claude-agent-acp@0.99.1"#;
    assert_eq!(typed(cx, &workspace, other, Some("/w/one")), other, "another adapter");
    let tools = r#""$CURSIO_BIN" acp --name "Claude Code" --tools all -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;
    assert_eq!(typed(cx, &workspace, tools, Some("/w/one")), tools, "another set of Cursio's tools");
    assert_eq!(typed(cx, &workspace, "claude --resume s1", Some("/w/one")), "claude --resume s1", "the agent's own screen is no Thread");
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, true)], "nothing of it was lent");
    // The holder is still there for the line it was held for.
    assert!(typed(cx, &workspace, CLAUDE, Some("/w/one")).contains("--warm-take"));
}

/// A Thread that a person may lend a window to (window control is offered to its agent and the strip is joined) is not told to take a holder: the programs of a taken adapter run under the
/// holder, which no pane started, and window control refuses every call that they make (`the_programs_of_an_adapter_that_a_thread_took_have_no_thread_above_them_and_those_of_one_it_started_have`).
/// Its line is its own and so is its adapter. Where no door stands for the calls (the strip is not joined: a script's window, a second copy of the app) nothing can be lent, and the holder is
/// taken as it was.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_thread_that_may_be_lent_a_window_is_not_told_to_take_a_holder_and_is_where_none_can_be_lent(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    seed(cx, &workspace, Product::Claude, "/w/one", true);
    workspace.update(cx, |ws, _| ws.warm.join_strip(true));
    let resumes = r#""$CURSIO_BIN" acp --name "Claude Code" --resume s1 -- npx -y @agentclientprotocol/claude-agent-acp@0.99.0"#;
    assert_eq!(typed(cx, &workspace, resumes, Some("/w/one")), resumes, "a switch to a Thread goes back to its session with an adapter of its own");
    assert_eq!(new_thread(cx, &workspace, CLAUDE, "/w/one"), held_line(), "and a new Thread has the line that no holder was started for, and no word that takes one");
    assert_eq!(held(cx, &workspace), (vec![(Product::Claude, true)], Vec::new()), "nothing was lent: the holder that stands is let go of as any that nobody takes");
    workspace.update(cx, |ws, _| ws.warm.join_strip(false));
    assert!(typed(cx, &workspace, CLAUDE, Some("/w/one")).contains("--warm-take"), "no door stands for the tool's calls: nothing can be lent, and the holder is taken");
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::Claude]), "and it is the Thread's");
}

/// An agent that window control is not offered to takes its holder though the strip is joined: nothing is lent to its Thread, so no call of it is refused.
#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_of_an_agent_that_no_window_is_offered_to_takes_a_holder_though_the_strip_is_joined(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "opencode", "/w/one")]);
    workspace.update(cx, |ws, _| {
        ws.warm.join_strip(true);
        let now = widgets::clock_elapsed();
        let line = thread_line(OPENCODE, crate::config::Config::default().chat_tools()).expect("a Thread's line");
        ws.warm.seed(Product::OpenCode, Path::new("/w/one"), &line, Path::new(SOCKET), now, Some(now));
    });
    let said = typed(cx, &workspace, OPENCODE, Some("/w/one"));
    assert!(said.contains("--warm-take"), "{said}");
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::OpenCode]), "the holder is the Thread's now");
}

#[gpui_kit::test]
fn a_window_that_has_none_switched_off_gives_the_line_as_it_was(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    seed(cx, &workspace, Product::Claude, "/w/one", true);
    workspace.update(cx, |ws, _| ws.config.warm_adapters = Some(false));
    assert_eq!(typed(cx, &workspace, CLAUDE, Some("/w/one")), CLAUDE);
    workspace.update(cx, |ws, _| ws.ask_for_warm_adapters(false));
    workspace.update(cx, |ws, _| ws.config.warm_adapters = None);
    assert_eq!(typed(cx, &workspace, CLAUDE, Some("/w/one")), CLAUDE, "a run that does not say `warm yes`");
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, true)]);
}

/// What a window does on Windows, where a holder is kept too (it was held none there before the loopback socket of `os_socket` was the Unix socket's twin, and this stood in the
/// place of the test that now says the opposite): the twin of the tests above that are for unix. It is asked for holders (`screens` says `warm yes`), and a screen of Claude that
/// has been quiet has one started for it (a test starts no program, so the slot has none), and the key file that appears at its name says that it answered.
#[cfg(windows)]
#[gpui_kit::test]
fn a_window_that_is_asked_for_holders_holds_one_for_a_quiet_screen_on_windows_and_sees_it_answer_by_its_key_file(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a screen that has only just come is not quiet");
    age(cx, &workspace, 91, Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "started, and not yet answered");
    // A holder that has no process has no pid either: its socket is the one that the number 0 names, which the test makes as the holder does when it has answered.
    let socket = hold::socket_for("claude", 0);
    std::fs::write(&socket, b"{}").expect("the folder of the holders is made, and is the test's own");
    look(cx, handle, &workspace);
    let _ = std::fs::remove_file(&socket);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, true)], "its key file is there: it has answered");
}

/// A switch to a Thread of the agent in the folder where a holder stands ready takes it on Windows too, and the line says which by the file name of its socket alone: a path of a
/// PC holds a blank where the person's name does, and `cmd`, PowerShell and a Git Bash read the quotes round it three ways.
#[cfg(windows)]
#[gpui_kit::test]
fn a_switch_to_a_thread_where_a_holder_stands_ready_takes_it_on_windows_by_the_file_name_of_its_socket_alone(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    let socket = hold::socket_for("claude", 77);
    seed_at(cx, &workspace, Product::Claude, "/w/one", &socket, true);
    let said = typed(cx, &workspace, CLAUDE, Some("/w/one"));
    assert_eq!(said, CLAUDE.replacen(" -- ", " --warm-take claude-77.sock -- ", 1), "the word is among Cursio's own, with no quote round it");
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::Claude]), "the holder is the Thread's now");
    assert_eq!(typed(cx, &workspace, CLAUDE, Some("/w/one")), CLAUDE, "a second switch finds none, and starts cold");
    // A holder whose socket stands where the Thread would not look for it (another folder than the one of the holders) is not told of: the line is as it was, and it is not lent.
    let elsewhere = std::env::temp_dir().join("claude-78.sock");
    workspace.update(cx, |ws, _| {
        ws.warm = Default::default();
        ws.ask_for_warm_adapters(true);
    });
    seed_at(cx, &workspace, Product::Claude, "/w/one", &elsewhere, true);
    assert_eq!(typed(cx, &workspace, CLAUDE, Some("/w/one")), CLAUDE, "a socket that a file name alone cannot name is not taken");
    assert_eq!(held(cx, &workspace), (vec![(Product::Claude, true)], Vec::new()), "and none of it was lent");
}

/// The word of the take on Windows is read alike by every shell of a PC and by the Thread: a plain file name that the Thread resolves against the folder of the holders, and a
/// path is still the path it says. A name with a blank, a quote, a `%` or an `&` in it, or a letter that the shells read differently, is never put on a line.
#[cfg(windows)]
#[test]
fn the_word_that_takes_a_holder_on_windows_is_the_file_name_alone_and_every_shell_of_a_pc_reads_it_the_same() {
    let socket = hold::socket_for("claude", 4242);
    assert_eq!(hold::take_word(&socket).as_deref(), Some("claude-4242.sock"));
    assert_eq!(hold::socket_named(Path::new("claude-4242.sock")), socket, "the Thread finds it in the folder of the holders");
    assert_eq!(hold::socket_named(Path::new(r"C:\x\y.sock")), PathBuf::from(r"C:\x\y.sock"), "a word with a place in it is that place");
    assert_eq!(hold::take_word(Path::new(r"C:\elsewhere\claude-4242.sock")), None, "not in the folder of the holders");
    let folder = socket.parent().expect("a folder").to_path_buf();
    for odd in ["a b.sock", "it's.sock", "100%.sock", "a&b.sock", "caf\u{e9}.sock"] {
        assert_eq!(hold::take_word(&folder.join(odd)), None, "{odd}");
    }
    let line = with_warm_take(CLAUDE, &socket);
    assert_eq!(line, CLAUDE.replacen(" -- ", " --warm-take claude-4242.sock -- ", 1));
    for shell in ["pwsh.exe", "powershell.exe", "cmd.exe", "bash.exe"] {
        let typed = crate::os_shell::with_bin_for(Path::new(shell), &line);
        assert!(typed.contains(" acp --name \"Claude Code\" --warm-take claude-4242.sock -- npx "), "{shell}: {typed}");
    }
}

// ---- the Thread opened last

/// The line that starts a Thread of OpenCode, as a pane's shell is typed it.
#[cfg(unix)]
const OPENCODE: &str = r#""$CURSIO_BIN" acp --name "OpenCode" -- opencode acp"#;

/// A new Thread (a tab, a split, a key) of `input` in `folder`, as the window types it: where a holder that stands ready is taken for it, and where it is noted as
/// the Thread opened last.
#[cfg(unix)]
fn new_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>, input: &str, folder: &str) -> String {
    let folder = PathBuf::from(folder);
    workspace.update(cx, |ws, _| ws.line_for_new_pane(input.to_string(), Some(folder.as_path())))
}

/// The agent and the folder of the Thread opened last, as the window remembers them.
#[cfg(unix)]
fn last_thread(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(Product, PathBuf)> {
    cx.update(|cx| workspace.read(cx).warm.last_agent())
}

/// The second Thread that a person opens in a row finds the adapter that was held for it while the first one ran, and a third is held for in its turn: the wait that
/// the second paid before (the adapter's start and its `initialize`) is not paid.
#[cfg(unix)]
#[gpui_kit::test]
fn the_second_thread_in_a_row_takes_the_adapter_that_was_held_for_it_while_the_first_one_ran(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    // A shell and a Thread of Claude Code in the same folder, and no screen of an agent: the only reason to hold an adapter is the Thread that was opened.
    let (_guard, handle, workspace) = screens(cx, &[(91, "zsh", "/w/one"), (92, "claude", "/w/one")]);
    hear(cx, &workspace, 92, &a_thread(92));
    let first = new_thread(cx, &workspace, CLAUDE, "/w/one");
    assert!(!first.contains("--warm-take"), "none stood ready for the first: {first}");
    assert_eq!(last_thread(cx, &workspace), Some((Product::Claude, PathBuf::from("/w/one"))));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "a Thread that has only just opened is starting its own adapter: none beside it yet");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "one is held for the next Thread, though this one runs; it has not answered yet");
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 1, "one for the agent, however often it is looked at");
    // It has answered `initialize`, and the second Thread is typed.
    workspace.update(cx, |ws, _| ws.warm.answered(Product::Claude));
    let second = new_thread(cx, &workspace, CLAUDE, "/w/one");
    assert!(second.contains("--warm-take"), "the second Thread takes the holder: {second}");
    assert_eq!(crate::agents::fresh_chat_command(&second), Some(held_line()), "and it is the very line that the holder was started for: {second}");
    assert_eq!(held(cx, &workspace), (Vec::new(), vec![Product::Claude]), "the holder is the second Thread's now");
    // Nothing is held beside the second Thread in its first moments, and one is held for the third after them.
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, Vec::new());
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "a new one is held for the Thread after it");
}

/// The Thread after one of an agent that a person may lend a window to is not waited for with a held adapter: it would not take it, and starts its own. The Thread opened is the one opened
/// last all the same, and where the strip is not joined the adapter is held for the next Thread as it was.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn no_adapter_is_held_for_the_thread_after_one_of_an_agent_that_may_be_lent_a_window(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "zsh", "/w/one"), (92, "claude", "/w/one")]);
    workspace.update(cx, |ws, _| ws.warm.join_strip(true));
    hear(cx, &workspace, 92, &a_thread(92));
    new_thread(cx, &workspace, CLAUDE, "/w/one");
    assert_eq!(last_thread(cx, &workspace), Some((Product::Claude, PathBuf::from("/w/one"))), "it is still the Thread opened last");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "no adapter is held for the Thread after it, though that Thread is waited for");
    workspace.update(cx, |ws, _| ws.warm.join_strip(false));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "no door stands for the tool's calls: one is held for the next Thread as it was");
}

/// Only a line that starts a Thread is the Thread opened last; one that goes back to a session counts, and the adapter held after it is for a new Thread.
#[cfg(unix)]
#[gpui_kit::test]
fn the_thread_opened_last_is_the_last_line_that_starts_a_thread_in_a_known_folder_and_an_agent_that_can_be_told(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "zsh", "/w/one")]);
    assert_eq!(last_thread(cx, &workspace), None, "none was opened yet");
    new_thread(cx, &workspace, CLAUDE, "/w/one");
    assert_eq!(last_thread(cx, &workspace), Some((Product::Claude, PathBuf::from("/w/one"))));
    // The agent's own screen and a shell command are no Thread: the last stays.
    new_thread(cx, &workspace, "claude --resume s1", "/w/two");
    new_thread(cx, &workspace, "ls -l", "/w/two");
    assert_eq!(last_thread(cx, &workspace), Some((Product::Claude, PathBuf::from("/w/one"))), "a screen and a command are no Thread");
    // Another agent's Thread, going back to a session, in another folder.
    let resumes = OPENCODE.replacen(" -- ", " --resume s1 -- ", 1);
    new_thread(cx, &workspace, &resumes, "/w/two");
    assert_eq!(last_thread(cx, &workspace), Some((Product::OpenCode, PathBuf::from("/w/two"))));
    // A Thread of no known folder, and one of an agent that cannot be told, has nothing an adapter could be held for: it is the last, and none is remembered.
    workspace.update(cx, |ws, _| ws.line_for_new_pane(CLAUDE.to_string(), None));
    assert_eq!(last_thread(cx, &workspace), None, "no folder");
    new_thread(cx, &workspace, CLAUDE, "/w/one");
    new_thread(cx, &workspace, r#""$CURSIO_BIN" acp --name "Mine" -- some-agent-of-his-own --acp"#, "/w/one");
    assert_eq!(last_thread(cx, &workspace), None, "an agent that is none of the nine");
    // A window that holds none notes none: the Thread that was the last stays the last.
    new_thread(cx, &workspace, CLAUDE, "/w/one");
    workspace.update(cx, |ws, _| ws.ask_for_warm_adapters(false));
    new_thread(cx, &workspace, OPENCODE, "/w/two");
    assert_eq!(last_thread(cx, &workspace), Some((Product::Claude, PathBuf::from("/w/one"))), "no `warm yes`: nothing is noted");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_that_goes_back_to_a_session_is_followed_by_an_adapter_for_a_new_one(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "zsh", "/w/one")]);
    let resumes = CLAUDE.replacen(" -- ", " --resume s1 -- ", 1);
    let first = new_thread(cx, &workspace, &resumes, "/w/one");
    assert!(first.contains("--resume s1"), "{first}");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)]);
    workspace.update(cx, |ws, _| ws.warm.answered(Product::Claude));
    let second = new_thread(cx, &workspace, CLAUDE, "/w/one");
    assert!(second.contains("--warm-take"), "the adapter is for a new Thread, whatever session the last one went back to: {second}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_of_another_agent_moves_the_adapter_to_that_agent_and_leaves_the_first_not_cooled(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "zsh", "/w/one")]);
    new_thread(cx, &workspace, CLAUDE, "/w/one");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)]);
    new_thread(cx, &workspace, OPENCODE, "/w/one");
    widgets::advance_clock(Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::OpenCode, false)], "the adapter of Claude Code is let go of, and one is held for the agent used last");
    assert!(!cool(cx, &workspace, Product::Claude), "it did nothing wrong");
    // The last Thread is old: nothing is held for a person who has not opened another in that time.
    widgets::advance_clock(Duration::from_secs(181));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "three minutes on, and none is started again for the same Thread");
}

// ---- how a holder that a Thread took ended

/// A program that ends with `code` at once: the holder of a Thread, as the window sees its end.
#[cfg(unix)]
fn ending_with(code: i32) -> std::process::Child {
    std::process::Command::new("sh").args(["-c", &format!("exit {code}")]).spawn().expect("sh starts")
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_holder_that_a_thread_took_and_that_did_not_work_leaves_the_agent_cold_and_one_that_did_does_not(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    let table = [
        (hold::code::TAKER_LEFT, false),
        (hold::code::LET_GO, false),
        (hold::code::DIED_TAKEN, false),
        (hold::code::UNUSED, false),
        (hold::code::DIED_AT_ONCE, true),
        (hold::code::LOAD_FAILED, true),
        (hold::code::REFUSED, true),
        (hold::code::NO_START, true),
        (hold::code::STALE, true),
        (hold::code::DIED_HELD, true),
    ];
    for (code, cools) in table {
        workspace.update(cx, |ws, _| {
            ws.warm.uncool();
            ws.warm.lend(Product::Claude, Path::new(SOCKET), widgets::clock_elapsed(), Some(ending_with(code)));
        });
        let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while !held(cx, &workspace).1.is_empty() {
            assert!(std::time::Instant::now() < until, "the holder that ended with {code} was never read");
            std::thread::sleep(Duration::from_millis(10));
            workspace.update(cx, |ws, _| ws.look_at_lent(widgets::clock_elapsed()));
        }
        assert_eq!(cool(cx, &workspace, Product::Claude), cools, "a holder that ended with {code}");
        assert_eq!(hold::code::cools(code), cools, "the window and the holder say the same of {code}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_cooled_agent_is_not_held_for_until_the_cooling_is_over_and_then_it_is(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    age(cx, &workspace, 91, Duration::from_secs(3));
    workspace.update(cx, |ws, _| ws.warm.lend(Product::Claude, Path::new(SOCKET), widgets::clock_elapsed(), Some(ending_with(hold::code::DIED_AT_ONCE))));
    // Wait for the end of the holder to be read, and read it with `look_at_lent` alone: a look that also plans, made while the holder still runs (a busy
    // machine can take long to run `exit`), finds no cooling yet and starts a holder for the quiet screen, which is the plan at work and not what is tried here.
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while cx.update(|cx| workspace.read(cx).warm.held_and_lent().1.len()) > 0 {
        assert!(std::time::Instant::now() < until, "the holder was never read");
        std::thread::sleep(Duration::from_millis(10));
        workspace.update(cx, |ws, _| ws.look_at_lent(widgets::clock_elapsed()));
    }
    assert!(cool(cx, &workspace, Product::Claude));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "cooled: the next switch starts cold, and no new holder is tried");
    widgets::advance_clock(Duration::from_secs(301));
    look(cx, handle, &workspace);
    assert!(!cool(cx, &workspace, Product::Claude), "the cooling is over");
    assert_eq!(held(cx, &workspace).0, [(Product::Claude, false)], "and the agent is tried again");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_holder_that_was_told_to_a_thread_and_that_nobody_took_is_let_go_of_with_its_socket(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = screens(cx, &[(91, "claude", "/w/one")]);
    let socket = std::env::temp_dir().join(format!("cursio-warm-test-{}-lent.sock", std::process::id()));
    std::fs::write(&socket, b"").expect("a file stands for the socket");
    let child = std::process::Command::new("sh").args(["-c", "sleep 30"]).spawn().expect("sh starts");
    let pid = child.id();
    workspace.update(cx, |ws, _| ws.warm.lend(Product::Claude, &socket, widgets::clock_elapsed(), Some(child)));
    workspace.update(cx, |ws, _| ws.look_at_lent(widgets::clock_elapsed()));
    assert_eq!(held(cx, &workspace).1, [Product::Claude], "it is still waited for");
    widgets::advance_clock(Duration::from_secs(31));
    workspace.update(cx, |ws, _| ws.look_at_lent(widgets::clock_elapsed()));
    assert_eq!(held(cx, &workspace).1, Vec::<Product>::new());
    assert!(!socket.exists(), "the socket of a holder that nobody took is taken away");
    // The program that was waiting is ended, and is not left to run for its thirty seconds.
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while crate::os_process::is_alive(pid as crate::os_process::Pid) && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!crate::os_process::is_alive(pid as crate::os_process::Pid), "the holder that nobody took was ended");
}

// ---- the screen of an agent that is held from the moment it is up (fix471, his A986b)

#[cfg(unix)]
#[gpui_kit::test]
fn the_screen_of_opencode_has_its_adapter_started_at_the_first_look_and_claude_codes_waits_for_its_quiet(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "opencode", "/w/one"), (92, "claude", "/w/two")]);
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::OpenCode, false)], "OpenCode's screen has only just come and an adapter is started for it; Claude Code's is not quiet yet and none is");
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 1, "one for each agent, however often it is looked at");
    age(cx, &workspace, 92, Duration::from_secs(3));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0.len(), 2, "Claude Code's, once its screen has been quiet for two seconds");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_adapter_held_for_an_opencode_screen_is_a_process_that_is_gone_when_the_pane_is_closed_and_not_before(cx: &mut TestAppContext) {
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "opencode", "/w/one")]);
    // A holder that has answered, and a program that runs for it: a test starts no holder of its own.
    let child = std::process::Command::new("sh").args(["-c", "sleep 30"]).spawn().expect("sh starts");
    let pid = child.id();
    seed(cx, &workspace, Product::OpenCode, "/w/one", true);
    workspace.update(cx, |ws, _| ws.warm.run_last_as(child));
    look(cx, handle, &workspace);
    // Mended to the new fact: the hold of a screen's adapter is ten minutes (`warm::SCREEN_HOLD`, it was thirty), so the time that this test lets pass at the screen is nine and not twenty-five.
    widgets::advance_clock(Duration::from_secs(9 * 60));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::OpenCode, true)], "nine minutes at the screen: it is still held");
    assert!(crate::os_process::is_alive(pid as crate::os_process::Pid), "and it runs");
    // The pane is closed: the program on it ends, and the pane is a shell again.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&91].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()));
    });
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "nothing is held for a pane that has no screen of the agent");
    assert!(!cool(cx, &workspace, Product::OpenCode), "the pane went, the adapter did nothing wrong");
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while crate::os_process::is_alive(pid as crate::os_process::Pid) && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!crate::os_process::is_alive(pid as crate::os_process::Pid), "the process of the holder was ended with it, and is not left to run");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_adapter_held_for_an_opencode_screen_that_nobody_took_is_let_go_of_after_ten_minutes(cx: &mut TestAppContext) {
    // Mended to the new fact: the hold of a screen's adapter is ten minutes (`warm::SCREEN_HOLD`, it was thirty), so nine are still held and the tenth lets it go.
    let _front = Front::is_here();
    let (_guard, handle, workspace) = screens(cx, &[(91, "opencode", "/w/one")]);
    seed(cx, &workspace, Product::OpenCode, "/w/one", true);
    look(cx, handle, &workspace);
    widgets::advance_clock(Duration::from_secs(9 * 60));
    age(cx, &workspace, 91, Duration::from_secs(9 * 60));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace).0, [(Product::OpenCode, true)], "nine minutes: still held, where an adapter of a quiet screen is let go of after three");
    widgets::advance_clock(Duration::from_secs(61));
    age(cx, &workspace, 91, Duration::from_secs(61));
    look(cx, handle, &workspace);
    assert_eq!(held(cx, &workspace), (Vec::new(), Vec::new()), "nobody took it, and the screen has been quiet for as long: it is let go of, and none is started in its place");
    assert!(!cool(cx, &workspace, Product::OpenCode));
}

// ---- why no holder is held for an agent that a person may lend a window to

/// What the system says of the programs of a window, as a table: who started each, when it began, and what it is (`relay::Kin`). A test starts no program.
#[derive(Clone, Default)]
struct Programs(std::collections::HashMap<u32, (u32, relay::Facts)>);

impl Programs {
    fn run(&mut self, pid: u32, parent: u32, began: u64, kind: Kind) {
        self.0.insert(pid, (parent, relay::Facts { began: Some(began), kind }));
    }
}

impl Kin for Programs {
    fn parent(&self, pid: u32) -> Option<u32> {
        self.0.get(&pid).map(|(parent, _)| *parent)
    }

    fn facts(&self, pid: u32) -> Option<relay::Facts> {
        self.0.get(&pid).map(|(_, facts)| facts.clone())
    }

    fn started_by(&self, pid: u32) -> Vec<u32> {
        let mut started: Vec<u32> = self.0.iter().filter(|(_, (parent, _))| *parent == pid).map(|(child, _)| *child).collect();
        started.sort_unstable();
        started
    }
}

/// The one Thread of the window, whose pane is the program that it is made with.
struct PaneOf(u32);

impl relay::Seats for PaneOf {
    fn thread_at(&self, pid: u32) -> Option<String> {
        (pid == self.0).then(|| "thread".to_string())
    }
}

/// The premise of `lends_a_window`, through window control's own rule of who a call comes from (`relay::sender_of`): the tool server of an adapter that the Thread's engine started has the
/// Thread's pane above it, and the tool server of an adapter that the Thread took from a holder does not (the holder is a program of the window, which no pane started), so its call is
/// refused. If this ever says otherwise, the rule is no longer needed, and the adapter of such an agent can be held and taken again.
#[test]
fn the_programs_of_an_adapter_that_a_thread_took_have_no_thread_above_them_and_those_of_one_it_started_have() {
    // The window (3000) and the pane of the Thread, a shell (4001) that it started.
    let mut window = Programs::default();
    window.run(3000, 1, 10, Kind::Plain);
    window.run(4001, 3000, 50, Kind::Plain);
    // A Thread that began cold: its engine (5001) started the adapter (5002) and, beside it, the holder of the adapter's group (5009); the adapter started the tool server (5003).
    let mut cold = window.clone();
    cold.run(5001, 4001, 100, Kind::Engine);
    cold.run(5002, 5001, 101, Kind::Plain);
    cold.run(5009, 5001, 101, Kind::Holder(5002));
    cold.run(5003, 5002, 101, Kind::Plain);
    assert_eq!(relay::sender_of(Some(5003), &cold, &PaneOf(4001)), Ok("thread".to_string()), "a call of the tool server that the Thread's own adapter started is the Thread's");
    // A Thread that took a held adapter: the holder (6001, which is an engine's own words, `cursio acp --warm`) is a program of the window, and started the adapter (6002) and the holder of
    // its group (6009); the Thread's engine (5001) started nothing, and the tool server (6003) is under the holder.
    let mut taken = window;
    taken.run(5001, 4001, 100, Kind::Engine);
    taken.run(6001, 3000, 90, Kind::Engine);
    taken.run(6002, 6001, 90, Kind::Plain);
    taken.run(6009, 6001, 90, Kind::Holder(6002));
    taken.run(6003, 6002, 90, Kind::Plain);
    assert!(relay::sender_of(Some(6003), &taken, &PaneOf(4001)).is_err(), "a call of the tool server of a taken adapter has no Thread above it, and no sender");
}

// ---- the machine

#[test]
fn the_system_is_asked_how_short_of_memory_it_is_once_in_ten_seconds_and_the_last_answer_stands_between() {
    use crate::memory::pressure::Pressure;
    use crate::workspace::warm::Machine;
    use crate::workspace::warm_watch::Warm;
    let asked = std::cell::Cell::new(0u32);
    let mut warm = Warm::default();
    let mut at = |secs: u64, says: Pressure| {
        warm.machine_at(Duration::from_secs(secs), || {
            asked.set(asked.get() + 1);
            Machine { pressure: says, memory: 64 << 30 }
        })
    };
    assert_eq!(at(0, Pressure::Normal), Machine { pressure: Pressure::Normal, memory: 64 << 30 });
    assert_eq!(asked.get(), 1, "the first look asks");
    assert_eq!(at(1, Pressure::Critical).pressure, Pressure::Normal, "a second later what was said stands, and the system is not asked");
    assert_eq!(at(9, Pressure::Critical).pressure, Pressure::Normal, "nor nine seconds later");
    assert_eq!(asked.get(), 1);
    assert_eq!(at(10, Pressure::Warn).pressure, Pressure::Warn, "ten seconds after it was asked it is asked again");
    assert_eq!(asked.get(), 2);
    assert_eq!(at(19, Pressure::Critical).pressure, Pressure::Warn, "and the new answer stands for as long");
    assert_eq!(at(20, Pressure::Critical).pressure, Pressure::Critical);
    assert_eq!(asked.get(), 3);
}
