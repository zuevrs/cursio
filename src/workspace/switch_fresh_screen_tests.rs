//! The screen of an agent that sent no line, switched to a Thread, begins a plain new Thread and says nothing of an earlier session
//! (`fix231_fresh_screen_to_thread_says_nothing`, A619; a key is not a message, `fix238_terminal_sent`).
//!
//! The owner opened OpenCode in a Terminal pane, typed nothing and pressed the Thread icon: the Thread came up under "OpenCode could not find the
//! earlier session, so this Thread starts a new one." There was no earlier session, so nothing was lost and nothing is to be said. The line stays
//! where something may have been: a line sent on the screen after the agent was in front (a Return: the agent may have filed a session that its files
//! do not show), a pane that another agent started with a prompt (`cursio agent start --prompt`), and a screen that was started to go back to a session.
//! Words typed into the box and not sent are no conversation (`switch_states_tests`, cell 2: the agent writes its file with the first message), so they are
//! silent too, as the line that started the agent is, which is typed into the shell before the agent is in front.
//!
//! Each of the six agents that have two forms goes through the same press, on a window of GPUI's test platform whose pane is a stand-in (a closed
//! session, nothing is spawned). The two that are asked what they have (Cursor Agent and OpenCode) are asked `session/list` for the folder, and
//! their stand-in says there is none; the other four look into homes made for the test (`sessions::homes_for_test`), never the person's own.

#[cfg(unix)]
use super::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use super::popover_kit::window;
#[cfg(unix)]
use super::switch_unwritten_tests::{Scene, screen_is_up};
#[cfg(unix)]
use super::switch_unwritten_tests::{command_of, folder, homes_in, note_of, with};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::chat;
#[cfg(unix)]
use crate::chat_states::{self, State};
#[cfg(unix)]
use crate::sessions::Product;
#[cfg(unix)]
use crate::sessions;
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::path::Path;

/// The agents that have two forms and a screen the window can switch: the four that keep a file for each session, and the two that are asked what
/// they have (the owner's picture was OpenCode).
#[cfg(unix)]
const AGENTS: [Product; 6] = [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode];

/// The agent that is asked `session/list` for the folder and says it has no session in it, as the stand-in of `forms.rs` says for its empty folder.
#[cfg(unix)]
pub(super) const NO_SESSIONS: &str = "#!/bin/sh\n\
while IFS= read -r line; do\n\
  case \"$line\" in\n\
    *'\"method\":\"initialize\"'*)\n\
      printf '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{\"loadSession\":true,\"sessionCapabilities\":{\"list\":{},\"resume\":{}}}}}\\n'\n\
      ;;\n\
    *'\"method\":\"session/list\"'*)\n\
      printf '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessions\":[]}}\\n'\n\
      ;;\n\
  esac\n\
done\n";

/// What was done on the screen before the press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(unix)]
enum Done {
    /// Nothing: the agent began and is where it opened.
    Nothing,
    /// A line that went into the shell a minute before the agent was in front: the line that started it. It is not a key of the agent's.
    TheLineThatStartedIt,
    /// Words typed into the agent's box after it was in front, and no Return: nothing was sent.
    Typed,
    /// A line typed into the agent after it was in front and sent with a Return.
    Sent,
    /// Nothing typed, and another agent started the pane (`cursio agent start --prompt`): its prompt did not come from this window's keys.
    StartedByAnother,
}

#[cfg(unix)]
impl Done {
    /// Whether the Thread that comes up says that it began anew: it does where something may have been lost.
    fn says(self) -> bool {
        matches!(self, Done::Sent | Done::StartedByAnother)
    }
}

/// A window with one tab and one pane in it, `pane`: the own screen of `product` in `root`, up, with `done` done on it. The agent of the
/// config is the stand-in `line`.
#[cfg(unix)]
fn screen(cx: &mut TestAppContext, pane: PaneId, product: Product, done: Done, root: &Path, line: String) -> Scene {
    let root = root.to_path_buf();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: product.name().to_string(), command: line });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, product.key(), &root, cx);
        // After the screen is up, as the keys are: what is typed before the program is in front is the shell's (`Terminal::sent_into_program`).
        ws.panes[&pane].terminal.update(cx, |terminal, _| match done {
            Done::Nothing | Done::StartedByAnother => {}
            Done::TheLineThatStartedIt => terminal.sent_for_test(Duration::from_secs(60)),
            Done::Typed => terminal.typed_for_test(Duration::ZERO),
            Done::Sent => terminal.sent_for_test(Duration::ZERO),
        });
        if done == Done::StartedByAnother {
            ws.session.set_parent_for_test(pane, Some(pane + 1));
        }
        ws
    })
}

/// `Err` with what is wrong where `ok` does not hold.
#[cfg(unix)]
fn want(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// The screen of `product` with `done` done on it, switched to a Thread: the Thread says hello with no session, the lookup of the agents that are
/// asked what they have is run out, and what the Thread is in, and what the pane says, is read.
#[cfg(unix)]
fn press(cx: &mut TestAppContext, product: Product, done: Done, pane: PaneId) -> Result<(), String> {
    let dir = folder(&format!("fresh-{}-{done:?}", product.key()));
    let root = dir.join("project");
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let agent = crate::testkit::stage::executable(&dir.join("standin-acp.sh"), NO_SESSIONS);
    let line = format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", product.name(), agent.display());
    let (_guard, handle, workspace) = screen(cx, pane, product, done, &root, line);
    let (opening, typed) = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        ws.panes[&opening].terminal.update(cx, |terminal, cx| {
            let hello = chat::Event::Hello { who: product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: None };
            terminal.hears(&[chat::Event::Reset, hello], cx);
        });
        (opening, command_of(ws, opening, cx))
    });
    // What the lookup found, for the agents that are asked: nothing, so the Thread stays the new one it was made as.
    cx.run_until_parked();
    let (state, note, card) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let terminal = ws.panes[&opening].terminal.read(cx);
        let state = chat_states::state_of(terminal.chat().expect("the Thread is up"), None, terminal.began_anew());
        (state, note_of(ws, opening), ws.panes[&opening].switching.as_ref().and_then(|held| held.then_says.clone()))
    });
    let _ = std::fs::remove_dir_all(&dir);
    want(opening != pane, || "the press did nothing".to_string())?;
    want(!typed.contains("--resume"), || format!("typed {typed:?}: a session was gone back to where none was found"))?;
    if done.says() {
        return want(state == State::Anew, || format!("{done:?}: the Thread is {state:?}, not the one that says it began anew"));
    }
    want(state != State::Anew, || format!("{done:?}: the Thread says it could not find an earlier session that was never there: {state:?}"))?;
    want(note.is_none() && card.is_none(), || format!("{done:?}: the pane says {note:?} / {card:?} of a beginning that was none"))
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_screen_that_sent_no_line_goes_to_a_plain_new_thread_for_every_agent_and_one_that_sent_one_keeps_its_line(cx: &mut TestAppContext) {
    let mut pane: PaneId = 1700;
    let mut red = Vec::new();
    for product in AGENTS {
        for done in [Done::Nothing, Done::TheLineThatStartedIt, Done::Typed, Done::Sent, Done::StartedByAnother] {
            let found = press(cx, product, done, pane);
            pane += 2;
            let row = format!("| {:<8} | {:<22} | {} |", product.key(), format!("{done:?}"), found.as_ref().map_or_else(|why| format!("STILL RED: {why}"), |()| "ok".to_string()));
            eprintln!("{row}");
            if found.is_err() {
                red.push(row);
            }
        }
    }
    assert!(red.is_empty(), "{} presses are wrong:\n{}", red.len(), red.join("\n"));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_screen_is_untouched_only_while_no_line_nor_another_agent_nor_a_session_has_a_say(cx: &mut TestAppContext) {
    let dir = folder("fresh-untouched");
    let root = dir.join("project");
    let line = crate::testkit::stage::executable(&dir.join("standin-acp.sh"), NO_SESSIONS).display().to_string();
    let (_guard, handle, workspace) = screen(cx, 1800, Product::OpenCode, Done::Nothing, &root, line);
    let untouched = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).screen_is_untouched(1800, cx));
    let typed = |cx: &mut TestAppContext, ago: Duration| {
        with(cx, handle, &workspace, |ws, _, cx| ws.panes[&1800].terminal.update(cx, |terminal, _| terminal.typed_for_test(ago)))
    };
    let sent = |cx: &mut TestAppContext, ago: Duration| {
        with(cx, handle, &workspace, |ws, _, cx| ws.panes[&1800].terminal.update(cx, |terminal, _| terminal.sent_for_test(ago)))
    };
    assert!(untouched(cx), "an agent that was started and not typed into");
    // The way in that a person's keys take: the bytes written to the pane. Words are typed, and the Return after them sends the line.
    let write = |cx: &mut TestAppContext, bytes: &'static [u8]| {
        with(cx, handle, &workspace, |ws, _, cx| {
            ws.panes[&1800].terminal.update(cx, |terminal, _| {
                terminal.write(bytes);
            })
        })
    };
    write(cx, b"look at this");
    assert!(untouched(cx), "words written to the pane with no Return");
    write(cx, b"\x1b[200~one\rtwo\x1b[201~");
    assert!(untouched(cx), "a paste with brackets that holds a new line");
    write(cx, b"\r");
    assert!(!untouched(cx), "the Return that sends the line");
    sent(cx, Duration::from_secs(60));
    assert!(untouched(cx), "the line that started it went into the shell before the agent was in front");
    typed(cx, Duration::from_secs(60));
    typed(cx, Duration::ZERO);
    assert!(untouched(cx), "words typed after the agent was in front, with no Return: nothing was sent");
    sent(cx, Duration::ZERO);
    assert!(!untouched(cx), "a line sent after the agent was in front");
    sent(cx, Duration::from_secs(60));
    with(cx, handle, &workspace, |ws, _, _| ws.session.set_parent_for_test(1800, Some(1801)));
    assert!(!untouched(cx), "another agent started the pane, whatever the keys say");
    with(cx, handle, &workspace, |ws, _, _| ws.session.set_parent_for_test(1800, None));
    assert!(untouched(cx), "and it is untouched again where no other agent started it");
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&1800].terminal.update(cx, |terminal, _| terminal.resumes("an-earlier-session".to_string())));
    assert!(!untouched(cx), "the pane was begun to go back to a session: that is an earlier conversation, typed into or not");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_return_outside_a_paste_with_brackets_sends_a_line() {
    use crate::terminal::sends_a_line;
    // What sends: the legacy Return, a paste with no brackets that has more than one line, and kitty's plain Return, alone or after words. `hello\n` is what a
    // script's `type hello\n` writes into the pane (`Workspace::type_text`: the text as it is, with the new line unchanged): the e2e scripts that need a screen that
    // sent a line (`history3_gui`, `session_pickup_gui`, `omp_back_to_terminal_gui`) say theirs so.
    for bytes in [&b"\r"[..], b"\n", b"hello\r", b"hello\n", b"a\rb", b"\x1b[13u", b"\x1b[13;1u", b"look\x1b[13u", b"\x1b[200~a\x1b[201~\r", b"\x1b\r"] {
        assert!(sends_a_line(bytes), "{bytes:?}");
    }
    // What does not: letters, a key that moves, a click, a Return that is only inside the brackets of a paste (one thing, whatever it holds), kitty's Return with
    // Shift, Alt or Ctrl (a new line of the box) and one that is let go, and a paste whose end has not come yet.
    for bytes in [
        &b""[..],
        b"look at this",
        b"\x1b[A",
        b"\x1b[<0;10;10M",
        b"\x1b[200~one\rtwo\x1b[201~",
        b"\x1b[200~one\ntwo",
        b"\x1b[13;2u",
        b"\x1b[13;3u",
        b"\x1b[13;5u",
        b"\x1b[13;1:3u",
    ] {
        assert!(!sends_a_line(bytes), "{bytes:?}");
    }
}
