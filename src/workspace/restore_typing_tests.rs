//! What a person types into a pane that was restored a moment ago, before its agent is up (`fix150`, b462; Tern 0.9.6 fixed "keys typed
//! into a forked or restored agent pane wait for the agent"). A restored pane is two things in turn: a pane that has not been started yet
//! (it waits for its turn, `carry_on::RESUME_STAGGER`, and has no Thread, only the word `Resuming`), and then a Thread whose agent is not
//! up (it has a field, and what is said waits in the strip: `chat_ui::window_tests::held_messages`). The first is pinned here as it is, the
//! second as it must stay. The windows are GPUI's test platform and the session is closed: nothing is spawned, no agent runs, and the
//! agent of the Thread is told by the test.

use super::carry_on::RESUME_STAGGER;
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::config::{AxisState, NodeState, SavedAgent};
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

/// A tab of two panes side by side, as a layout of the last start has it: a Claude Code screen in front, which starts at once, and a Thread
/// of Codex that goes back to its session and waits for its turn (the pane in front is the first to start).
fn layout() -> State {
    let agents = BTreeMap::from([
        (10, SavedAgent { product: Some(Product::Claude), agent: "Claude Code".into(), session: Some("sess-screen-1".into()), ..SavedAgent::default() }),
        (11, SavedAgent { product: Some(Product::Codex), agent: "Codex".into(), session: Some("sess-chat-2".into()), chat: true, ..SavedAgent::default() }),
    ]);
    State {
        server_id: 999_999,
        active: 0,
        tabs: vec![TabState {
            root: NodeState::Split {
                axis: AxisState::Columns,
                ratio: 0.5,
                first: Box::new(NodeState::Leaf { pane: 10, cwd: Some("/tmp".to_string()) }),
                second: Box::new(NodeState::Leaf { pane: 11, cwd: Some("/tmp".to_string()) }),
            },
            focused: 10,
            name: Some("work".to_string()),
            kept_with: None,
            pinned: false,
            zoomed: None,
            marks: BTreeMap::new(),
            managers: Vec::new(),
            agents,
            floats: Vec::new(),
            panel: None,
        }],
        ..State::default()
    }
}

/// The window over the restored layout: the panes by their numbers now (the one that starts at once, then the one that waits).
fn restored(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, [PaneId; 2]) {
    let state = layout();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found = ["claude", "codex"].into_iter().map(str::to_string).collect();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let leaves = cx.update(|cx| workspace.read(cx).tabs[0].root.leaves());
    assert_eq!(leaves.len(), 2);
    (guard, handle, workspace, [leaves[0], leaves[1]])
}

/// What a pane of an agent that has not been started is told by a key: nothing is sent, nothing is kept, and the pane says `Resuming`. A key
/// that is typed in the first moments after a restart is lost here, as it is for any pane that is not yet connected (`Terminal::write`
/// answers `false` while the link waits), and it is lost on purpose: his form of 2026-10-31 (`small4`, b510) keeps the keys of a RESTORED
/// SHELL and sends them once when it is up (`keys_typed_into_a_restored_shell_...` below), and says never to a pane whose program is not a
/// shell, so an agent that is resumed is sent no word that was typed before it was up (the Thread of it has its own strip for what is said).
/// What this pin said before b510, that no restored pane keeps a key, is now true of the panes of agents only.
#[gpui_kit::test]
fn bytes_typed_into_a_restored_pane_that_waits_for_its_turn_are_not_sent(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, [first, second]) = restored(cx);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let waiting = ws.panes[&second].terminal.read(cx);
        assert!(waiting.is_held_for_stagger(), "the second pane waits for its turn");
        assert_eq!(waiting.status.as_ref().and_then(|status| status.message.as_deref()), Some("Resuming"));
        assert!(!waiting.write(b"hello".as_slice()), "a pane that has not been started is sent nothing");
        assert!(!waiting.input(b"pasted words".as_slice()), "and nor is it sent a paste");
        assert!(waiting.held_typing().is_empty(), "and none of it is kept: the program of this pane is an agent, not a shell");
        let front = ws.panes[&first].terminal.read(cx);
        assert!(!front.is_held_for_stagger(), "the first pane starts at once");
        assert!(!front.write(b"hello".as_slice()) && front.held_typing().is_empty(), "the screen of an agent keeps nothing either");
    });
    // The turn comes: the pane goes out to the server, and until the server answers it is still a pane that is not connected.
    cx.executor().advance_clock(RESUME_STAGGER);
    cx.run_until_parked();
    cx.update(|cx| {
        let waiting = workspace.read(cx).panes[&second].terminal.read(cx);
        assert!(!waiting.is_held_for_stagger());
        assert!(!waiting.write(b"hello".as_slice()));
        assert!(waiting.held_typing().is_empty() && waiting.handed_on_at_start().is_empty(), "nothing was kept for it, so nothing goes out with its start");
    });
}

/// A tab with one plain shell in it, as a layout of the last start has it: no agent is brought back in it, so what starts there is the login shell.
fn shell_layout() -> State {
    State {
        server_id: 999_999,
        active: 0,
        tabs: vec![TabState {
            root: NodeState::Leaf { pane: 20, cwd: Some("/tmp".to_string()) },
            focused: 20,
            name: Some("shell".to_string()),
            kept_with: None,
            pinned: false,
            zoomed: None,
            marks: BTreeMap::new(),
            managers: Vec::new(),
            agents: BTreeMap::new(),
            floats: Vec::new(),
            panel: None,
        }],
        ..State::default()
    }
}

/// The window over the restored shell: the pane by its number now. Nothing has been drawn yet, so the shell has not been asked for.
fn restored_shell(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PaneId) {
    let state = shell_layout();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let leaves = cx.update(|cx| workspace.read(cx).tabs[0].root.leaves());
    assert_eq!(leaves.len(), 1);
    (guard, handle, workspace, leaves[0])
}

/// b510, his `small4`: keys typed into a RESTORED pane before its shell has started are kept, and sent ONCE when the shell is asked for; none of
/// it is sent again, and what is typed after the start goes as it always did.
#[gpui_kit::test]
fn keys_typed_into_a_restored_shell_before_it_starts_are_held_and_go_out_once_with_its_start(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, shell) = restored_shell(cx);
    let terminal = cx.update(|cx| workspace.read(cx).panes[&shell].terminal.clone());
    cx.update(|cx| {
        let waiting = terminal.read(cx);
        assert!(waiting.handed_on_at_start().is_empty(), "the shell has not been asked for");
        assert!(!waiting.write(b"git st".as_slice()), "a key typed now is not sent now ...");
        assert_eq!(waiting.held_typing(), b"git st", "... it is kept");
        assert!(!waiting.input(b"atus\r".as_slice()), "a paste is kept the same way, behind it");
        assert_eq!(waiting.held_typing(), b"git status\r");
    });
    // The first frame tells the pane its size and the shell is asked for: what was kept goes with the request, once, and none is kept after it.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| {
        let started = terminal.read(cx);
        assert_eq!(started.handed_on_at_start(), vec![b"git status\r".to_vec()], "what was typed went out once, whole and in order, with the start");
        assert!(started.held_typing().is_empty(), "and nothing of it is left to be sent again");
        // After the start a key goes as it always did: it is not kept.
        started.write(b"x".as_slice());
        assert!(started.held_typing().is_empty(), "a key typed after the start is not kept");
    });
    // A start that comes again (the stagger's release, a second ask for the shell) hands on nothing.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.release_stagger(cx)));
    cx.executor().advance_clock(RESUME_STAGGER);
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(terminal.read(cx).handed_on_at_start().len(), 1, "it was handed on once, and not again"));
}

/// b510: a pane whose program is not a shell is never sent what was typed before it started, and keeps none of it: a program that was asked for
/// in its place, and a pane that has a command typed into its shell.
#[gpui_kit::test]
fn what_is_typed_before_a_pane_that_is_not_a_shell_starts_is_not_kept(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, shell) = restored_shell(cx);
    let terminal = cx.update(|cx| workspace.read(cx).panes[&shell].terminal.clone());
    // A program in place of the login shell (`terminal_command`).
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| terminal.program = Some(vec!["htop".to_string()]));
        let waiting = terminal.read(cx);
        assert!(!waiting.write(b"q".as_slice()));
        assert!(waiting.held_typing().is_empty(), "a program that is not the shell is sent nothing");
    });
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.program = None));
    // An agent that was brought back to a session is told by the pane before it speaks (`mark_resuming`).
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.mark_resuming("Claude Code", Some("sess-x".to_string()), false, cx));
        let waiting = terminal.read(cx);
        assert!(!waiting.write(b"hello".as_slice()));
        assert!(waiting.held_typing().is_empty(), "an agent that is resumed is sent nothing that was typed before it was up");
    });
}

/// b510: no more is kept than the pane holds (a paste of a book is not), and a paste that does not fit is dropped whole.
#[gpui_kit::test]
fn what_a_pane_keeps_for_its_start_is_bounded_and_never_cut_in_the_middle(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, shell) = restored_shell(cx);
    let terminal = cx.update(|cx| workspace.read(cx).panes[&shell].terminal.clone());
    cx.update(|cx| {
        let waiting = terminal.read(cx);
        waiting.input(b"first".as_slice());
        waiting.input(vec![b'x'; 20_000]);
        assert_eq!(waiting.held_typing(), b"first", "a paste that does not fit is dropped whole");
        waiting.input(b" and more".as_slice());
        assert_eq!(waiting.held_typing(), b"first and more", "what fits after it is still kept");
    });
}

/// The Thread of the restored pane, once the program of the pane has said that it has begun and its agent is not up: the field is there,
/// takes the words from the first frame, and keeps them through the agent's hello. Nothing is sent in the meantime and nothing is lost.
#[gpui_kit::test]
fn the_field_of_a_restored_thread_takes_words_before_its_agent_is_up_and_keeps_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, [_, thread]) = restored(cx);
    let who = Product::Codex.name().to_string();
    let hears = |cx: &mut TestAppContext, events: Vec<Event>| {
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&thread].terminal.update(cx, |terminal, cx| {
                    terminal.hears(&events, cx);
                    cx.notify();
                });
            });
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    hears(cx, vec![Event::Reset, Event::Hello { who: who.clone(), cwd: "/tmp".into(), ready: false, session: Some("sess-chat-2".into()) }]);
    let chat = cx.update(|cx| workspace.read(cx).panes[&thread].chat.clone()).expect("the restored pane shows a Thread once its program has begun");
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("what I was in the middle of", window, cx))).expect("the window is open");
    cx.update(|cx| assert_eq!(chat.read(cx).draft(cx), "what I was in the middle of", "the field takes the words while the agent is not up"));
    hears(cx, vec![Event::Hello { who, cwd: "/tmp".into(), ready: true, session: Some("sess-chat-2".into()) }]);
    cx.update(|cx| {
        assert_eq!(chat.read(cx).draft(cx), "what I was in the middle of", "the agent's hello takes nothing out of the field");
        assert!(chat.read(cx).held_words().is_empty(), "and nothing was sent for the person");
    });
}
