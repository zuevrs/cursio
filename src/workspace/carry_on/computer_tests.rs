//! The agents of a Computer whose server is new. A Computer that restarted has lost its session server and every pane it held, so its window
//! makes each pane again as a shell in the folder the layout names (`Workspace::restore`); the agent that was in a pane comes back by itself, in
//! that shell, when the Computer has it, with the line of its own card that goes back to its session.
//! No agent runs: the panes are stand-ins whose session is closed, and the Computer is a far end in the same process (`Far::over` joined to
//! `far::serve_in` by two pipes) that says which of the programs of its chat list it has, as a Computer does. This Mac has `claude`, `codex` and
//! `omp` in every test, so that what the Computer says is what decides, whichever way the two differ. Most of the tests give the window the
//! Computer's answer by hand (`told`), which is what the window does when the answer comes; two of them go the whole way, question and answer.

use super::*;
use crate::config::{AxisState, NodeState};
use crate::far::{Far, Line};
use crate::wire::{AgentState, PaneInfo, PaneStatus};
use crate::workspace::door_tests::quiet_workspace;
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A Computer whose server is replaced while its window stays open (`Workspace::carry_on_lost`).
mod live;

/// A pane that does not know its folder, and the record of the agent that was in it.
mod no_folder;

/// An agent comes back under the rule that the person chose for it.
mod restart_rule;

/// Where the keyboard is when the panes of a Computer are made again.
mod keyboard;

/// The words half written in the Threads of a Computer whose server was replaced are in the Threads that take their places.
mod words_on_return;

/// The words half written in the prompt bars of its shells are in the bars of the panes that take their places.
mod bar_on_return;

/// Hermes Agent comes back to its session on a Computer whose server is new (its hooks run apart from its pane).
mod hermes_return;

/// A far end in this process for the Computer `name`, which says that these are the programs on it.
fn computer_that_has(name: &str, programs: &[String]) -> Arc<Far> {
    let found: HashSet<String> = programs.iter().cloned().collect();
    let place: Arc<dyn Fn() -> crate::asked::Place + std::marker::Send + Sync> = Arc::new(move || crate::asked::Place { candidates: Vec::new(), found: found.clone(), exe: PathBuf::new() });
    Far::over(
        name.to_string(),
        Duration::from_millis(50),
        Arc::new(move || {
            let (far_reads, window_writes) = std::io::pipe()?;
            let (window_reads, far_writes) = std::io::pipe()?;
            let place = place.clone();
            std::thread::spawn(move || {
                let _ = crate::far::serve_in(far_reads, far_writes, place);
            });
            Ok(Line { input: Box::new(window_writes), output: Box::new(window_reads), said: Arc::default(), hang_up: Box::new(|| {}) })
        }),
    )
}

/// The record that the layout of a Computer kept of an agent that was in a pane when its server went down.
fn saved(product: Product, name: &str, session: Option<&str>, chat: bool) -> SavedAgent {
    SavedAgent { product: Some(product), agent: name.to_string(), session: session.map(str::to_string), chat, seen_at: 1_760_000_000, ..SavedAgent::default() }
}

/// The line that goes back to `session` in the agent's own screen, as its card words it, typed into a pane.
fn screen_line(product: Product, session: &str) -> String {
    format!("{}\r", product.resume_with_args::<&str>(session, &[]).expect("the card has a line that goes back to a session"))
}

/// The line that goes back to `session` in a Thread of the agent, typed into a pane: the window gives every line that starts a Thread the tools of its
/// settings (`Panes` unless they say otherwise), and one that goes back to a session is no exception.
fn thread_line(product: Product, session: &str) -> String {
    let line = product.chat_with_args::<&str>(Some(session), &[]).expect("the agent has a Thread");
    format!("{}\r", crate::agents::with_chat_tools(&line, crate::config::ChatTools::Panes))
}

/// `thread_line` for a Thread that nothing was said in (one that only said hello): its line says so (`--unspoken`), for an agent that goes back to a session tells nothing of what was said in
/// it (`carry_on::with_unspoken`).
fn unspoken_thread_line(product: Product, session: &str) -> String {
    let line = with_unspoken(&product.chat_with_args::<&str>(Some(session), &[]).expect("the agent has a Thread"));
    format!("{}\r", crate::agents::with_chat_tools(&line, crate::config::ChatTools::Panes))
}

/// The layout that a window saved, with one tab of the panes in a row (each in `/tmp`) and the record of the agent that was in each pane that had one,
/// written by a server whose number is not that of the one that is there now.
fn layout(panes: &[(u32, Option<SavedAgent>)]) -> State {
    fn row(ids: &[u32]) -> NodeState {
        match ids {
            [only] => NodeState::Leaf { pane: *only, cwd: Some("/tmp".to_string()) },
            [first, rest @ ..] => NodeState::Split {
                axis: AxisState::Columns,
                ratio: 0.5,
                first: Box::new(NodeState::Leaf { pane: *first, cwd: Some("/tmp".to_string()) }),
                second: Box::new(row(rest)),
            },
            [] => unreachable!("a tab has a pane"),
        }
    }
    let ids: Vec<u32> = panes.iter().map(|(id, _)| *id).collect();
    let agents: BTreeMap<u32, SavedAgent> = panes.iter().filter_map(|(id, saved)| saved.clone().map(|saved| (*id, saved))).collect();
    State {
        server_id: 999_999,
        active: 0,
        tabs: vec![TabState {
            root: row(&ids),
            focused: ids[0],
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

/// A pane that the Computer's server runs already, in which an agent says it is in `session`: another window's, or the same one's from before.
fn running_in(id: u32, session: &str) -> PaneInfo {
    PaneInfo {
        process: "claude".into(),
        cwd: Some("/tmp".into()),
        status: Some(PaneStatus {
            state: AgentState::Waiting,
            message: None,
            serial: 1,
            task: None,
            activity: None,
            agent: Some("Claude Code".into()),
            subagents: Vec::new(),
            session: Some(session.into()),
            doing: None,
        }),
        ..crate::testkit::wire::pane_info_for_test(id)
    }
}

/// What the window of the Computer is given besides its layout.
struct Given<'a> {
    /// The programs that its far end says it has; none for a window that has no way to ask.
    far: Option<&'a [&'a str]>,
    /// The panes that the Computer's server runs already (another window's).
    live: Vec<PaneInfo>,
    /// The setting that brings agents back by themselves.
    resume_agents: bool,
}

impl Default for Given<'_> {
    fn default() -> Self {
        Given { far: None, live: Vec::new(), resume_agents: true }
    }
}

/// The window of the Computer `build-box` that restores `state` as a window does when it is opened after the Computer has restarted.
fn restored(cx: &mut TestAppContext, state: State, given: Given) -> Scene {
    let far: Option<Vec<String>> = given.far.map(|programs| programs.iter().map(|word| word.to_string()).collect());
    let (live, resume_agents) = (given.live, given.resume_agents);
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if !live.is_empty() {
            ws.session = Session::from_panes_for_test(4_242, live);
        }
        ws.machine = Some("build-box".to_string());
        ws.far = far.map(|programs| computer_that_has("build-box", &programs));
        ws.config.resume_agents = resume_agents;
        ws.found = ["claude", "codex", "omp"].into_iter().map(str::to_string).collect();
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    })
}

/// What each pane of the first tab was started with, in the order they stand: the line typed into it, or none for a shell that nothing was typed into.
fn started_with(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Option<String>> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.tabs[0].root.leaves().iter().map(|id| ws.panes[id].terminal.read(cx).initial_command().map(str::to_string)).collect()
    })
}

/// What the panes were started with once `done` says so. The Computer answers on a thread of its own, so what comes of its answer is waited for in
/// real time: until `done` holds, or two seconds have passed (more on a machine that is busy).
fn started_when(cx: &mut TestAppContext, ws: &Entity<Workspace>, done: impl Fn(&[Option<String>]) -> bool) -> Vec<Option<String>> {
    cx.run_until_parked();
    for _ in 0..200 * crate::testkit::slack() {
        if done(&started_with(cx, ws)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
    started_with(cx, ws)
}

/// What each pane of the first tab shows on its screen, in the order they stand, each on one line (a line that the pane wrapped reads as it was said).
fn screens(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.tabs[0].root.leaves().iter().map(|id| ws.panes[id].terminal.read(cx).screen_text().split_whitespace().collect::<Vec<_>>().join(" ")).collect()
    })
}

/// The terminal of the pane that stands `place`th in the first tab.
fn terminal_at(cx: &mut TestAppContext, ws: &Entity<Workspace>, place: usize) -> Entity<Terminal> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        ws.panes[&ws.tabs[0].root.leaves()[place]].terminal.clone()
    })
}

/// The line said in the corner of the pane that has the keyboard, with whether it is a bad one.
fn said_in_front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| {
        let ws = ws.read(cx);
        let front = ws.tabs.get(ws.active)?.focused;
        ws.panes.get(&front)?.note.as_ref().map(|note| (note.text.clone(), note.bad))
    })
}

/// How many agents of the last session still wait to be brought back.
fn waiting(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).pending_carry_on.len())
}

/// The Computer's answer, given to the window as it comes: the programs it says it has, or none for an answer that is not there.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, programs: Option<&[&str]>) {
    let there: Option<HashSet<String>> = programs.map(|words| words.iter().map(|word| word.to_string()).collect());
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.resume_there(there.as_ref(), window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_computer_whose_server_is_new_brings_back_the_agent_that_has_a_resume_line(cx: &mut TestAppContext) {
    // The Computer restarted: the layout it saved had Claude Code in its own screen, in a session it had reported, and a shell beside it. Nothing here
    // tells the window to bring the agent back: it asks the Computer, as it does when it opens, and the Computer says that it has `claude`.
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))), (11, None)]);
    let (_guard, _handle, ws) = restored(cx, state, Given { far: Some(&["claude"]), ..Given::default() });
    let started = started_when(cx, &ws, |started| started.iter().any(Option::is_some));
    assert_eq!(
        started,
        [Some(screen_line(Product::Claude, "sess-screen-1")), None],
        "the agent goes back to its session in the pane it was in, and the shell beside it is left as it is"
    );
}

#[gpui_kit::test]
fn one_quiet_line_says_which_agents_were_resumed_and_on_which_computer(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-quiet-line");
    // Claude Code in two screens, Codex as a Thread, and a shell that never held an agent.
    let state = layout(&[
        (10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))),
        (11, Some(saved(Product::Codex, "Codex", Some("sess-chat-2"), true))),
        (12, None),
        (13, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-3"), false))),
    ]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["claude", "codex"]));
    assert_eq!(
        started_with(cx, &ws),
        [
            Some(screen_line(Product::Claude, "sess-screen-1")),
            Some(thread_line(Product::Codex, "sess-chat-2")),
            None,
            Some(screen_line(Product::Claude, "sess-screen-3"))
        ],
        "each agent goes back to its own session in its own pane, and the shell is left as it is"
    );
    assert_eq!(
        said_in_front(cx, &ws),
        Some(("Resumed Claude Code and Codex on build-box".to_string(), false)),
        "one quiet line says what came back, each agent named once, and it is not a bad line"
    );
    assert_eq!(waiting(cx, &ws), 0, "nothing is left to be brought back");
}

#[gpui_kit::test]
fn what_the_computer_has_decides_and_what_this_mac_has_does_not(cx: &mut TestAppContext) {
    // This Mac has `claude` and not `opencode`; the Computer is the other way round.
    let state = layout(&[
        (10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))),
        (11, Some(saved(Product::OpenCode, "OpenCode", Some("sess-oc-1"), false))),
    ]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["opencode"]));
    assert_eq!(
        started_with(cx, &ws),
        [None, Some(screen_line(Product::OpenCode, "sess-oc-1"))],
        "the agent that the Computer has comes back, and the one that only this Mac has does not"
    );
    let screens = screens(cx, &ws);
    assert!(screens[0].contains("was not found on PATH"), "the pane of the agent that the Computer lacks says that its program is not there: {:?}", screens[0]);
    assert_eq!(said_in_front(cx, &ws).map(|(line, _)| line), Some("Resumed OpenCode on build-box".to_string()), "and the one line names only what came back");
}

#[gpui_kit::test]
fn an_agent_that_never_said_its_session_is_not_started_and_says_so_in_its_pane(cx: &mut TestAppContext) {
    // omp that never reported a session, and a session that is no id a person could type (a word that would be taken for a flag).
    let state = layout(&[(10, Some(saved(Product::Omp, "omp", None, false))), (11, Some(saved(Product::Claude, "Claude Code", Some("--help"), false)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["omp", "claude"]));
    assert_eq!(started_with(cx, &ws), [None, None], "a new session of an agent is never begun for a person who did not ask for one");
    for screen in screens(cx, &ws) {
        assert!(screen.contains("No session ID was reported."), "each pane says that the agent was here and which way to its sessions is open: {screen:?}");
    }
    assert_eq!(said_in_front(cx, &ws), None, "nothing came back, so nothing is said of it in the corner");
    assert_eq!(waiting(cx, &ws), 0);
}

#[gpui_kit::test]
fn a_session_that_is_gone_is_told_by_the_agents_refusal_in_the_pane_it_was_started_in(cx: &mut TestAppContext) {
    // The Computer's disk cannot be read from here: the line that goes back is typed, and the agent says that the session is not there.
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-gone-1"), false)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [Some(screen_line(Product::Claude, "sess-gone-1"))]);
    let terminal = terminal_at(cx, &ws, 0);
    assert_eq!(cx.update(|cx| terminal.read(cx).resumed_from().map(str::to_string)), Some("sess-gone-1".to_string()), "the pane knows the session that it was started to go back to");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.command_over(Some(1), cx)));
    let screen = screens(cx, &ws).remove(0);
    // The note says what happened and the one thing to do, and which session is gone on a line of its own (mended to the new words of `session_gone_note`).
    assert!(screen.contains("could not resume that session."), "the pane says that the session cannot be resumed, as a restart of this Mac says it: {screen:?}");
    assert!(screen.contains("The session sess-gone-1 is gone."), "the pane says which session is gone: {screen:?}");
}

#[gpui_kit::test]
fn an_agent_that_is_up_on_the_computer_already_is_not_started_a_second_time(cx: &mut TestAppContext) {
    // Another window of the Computer brought Claude Code back a moment ago, and the agent has said its session: its pane is on the Computer's server.
    let state = layout(&[
        (10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))),
        (11, Some(saved(Product::Codex, "Codex", Some("sess-codex-1"), false))),
    ]);
    let (_guard, handle, ws) = restored(cx, state, Given { live: vec![running_in(900, "sess-screen-1")], ..Given::default() });
    told(cx, handle, &ws, Some(&["claude", "codex"]));
    assert_eq!(
        started_with(cx, &ws),
        [None, Some(screen_line(Product::Codex, "sess-codex-1"))],
        "the agent that is alive is not begun again in a pane of this window, and the one that is not comes back"
    );
    assert!(!screens(cx, &ws)[0].contains("could not"), "and the pane that was left says nothing of a fault: nothing went wrong");
    assert_eq!(said_in_front(cx, &ws).map(|(line, _)| line), Some("Resumed Codex on build-box".to_string()));
    assert_eq!(waiting(cx, &ws), 0, "the record of the agent that is alive is let go of");
}

#[gpui_kit::test]
fn one_session_that_two_records_name_is_started_once(cx: &mut TestAppContext) {
    let state = layout(&[
        (10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))),
        (11, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false))),
    ]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [Some(screen_line(Product::Claude, "sess-screen-1")), None], "the first pane has the session, and the second is left a shell");
    assert_eq!(waiting(cx, &ws), 0);
    // The record of the second pane is put back, as the palette's command finds the ones that an earlier answer left: the session is up in the first pane now,
    // started a moment ago and not yet said by the agent, and it is not begun in the second.
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            let second = ws.tabs[0].root.leaves()[1];
            ws.pending_carry_on.insert(second, saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false));
        })
    });
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [Some(screen_line(Product::Claude, "sess-screen-1")), None], "a pane that was started back to a session is up in it");
    assert_eq!(waiting(cx, &ws), 0);
}

#[gpui_kit::test]
fn a_computer_that_has_said_nothing_is_not_guessed_about_and_its_agents_wait(cx: &mut TestAppContext) {
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    // It does not answer, or its Cursio is older and does not know the question.
    told(cx, handle, &ws, None);
    assert_eq!(started_with(cx, &ws), [None], "nothing is started on a guess about what the Computer has");
    assert_eq!(waiting(cx, &ws), 1, "the record is kept for the palette's `Resume agents of the last session`, which asks again");
    // It answers the next time.
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [Some(screen_line(Product::Claude, "sess-screen-1"))]);
    assert_eq!(waiting(cx, &ws), 0);
}

#[gpui_kit::test]
fn with_resume_agents_off_nothing_comes_back_by_itself_and_the_palette_command_asks_the_computer(cx: &mut TestAppContext) {
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false)))]);
    let (_guard, handle, ws) = restored(cx, state, Given { far: Some(&["claude"]), resume_agents: false, ..Given::default() });
    // The Computer would answer at once; a question that was asked all the same has the time it needs.
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
    assert_eq!(started_with(cx, &ws), [None], "the setting is off, so no agent comes back by itself");
    assert_eq!(waiting(cx, &ws), 1, "and the record waits for the person");
    // The command of the palette asks the Computer which programs it has, and brings the agent back.
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.resume_last_session_agents(window, cx))).expect("the window is open");
    let started = started_when(cx, &ws, |started| started.iter().any(Option::is_some));
    assert_eq!(started, [Some(screen_line(Product::Claude, "sess-screen-1"))]);
}

#[gpui_kit::test]
fn a_thread_that_cannot_come_back_stands_as_its_card_and_keeps_its_record(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-card");
    let state = layout(&[(10, Some(saved(Product::Codex, "Codex", Some("sess-chat-2"), true)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    // The Computer has Claude Code and not Codex.
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [None], "a program that the Computer does not have is not started");
    let terminal = terminal_at(cx, &ws, 0);
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some()), "the pane stands as the Thread of an agent that did not open, with its card and the ways out of it");
    assert_eq!(waiting(cx, &ws), 1, "and its record stays, as it does on this Mac, until the person answers the card");
    assert_eq!(said_in_front(cx, &ws), None, "nothing came back, so nothing is said of it in the corner");
}

#[gpui_kit::test]
fn an_agent_that_no_card_describes_is_left_as_it_was(cx: &mut TestAppContext) {
    // An agent that the person added by hand, through an adapter that sits at a path of the Computer: this Mac has no say about that path.
    let mine = SavedAgent {
        agent: "Mine".to_string(),
        chat: true,
        command: Some("\"$CURSIO_BIN\" acp --name \"Mine\" -- /home/builder/bin/my-acp --acp".to_string()),
        session: Some("sess-mine-1".to_string()),
        seen_at: 1_760_000_000,
        ..SavedAgent::default()
    };
    let (_guard, handle, ws) = restored(cx, layout(&[(10, Some(mine))]), Given::default());
    told(cx, handle, &ws, Some(&["my-acp"]));
    assert_eq!(started_with(cx, &ws), [None], "no line of a card says how to go back, so nothing is typed");
    let terminal = terminal_at(cx, &ws, 0);
    assert!(cx.update(|cx| terminal.read(cx).chat().is_none()), "and the pane is a shell, with no card of a fault that this Mac made up");
    assert_eq!(waiting(cx, &ws), 0);
}

#[gpui_kit::test]
fn a_pane_with_a_program_of_the_persons_in_front_is_left_alone(cx: &mut TestAppContext) {
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-screen-1"), false)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    // Before the Computer answered, the person began a program of their own in the pane.
    let terminal = terminal_at(cx, &ws, 0);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.process_is("vim", cx)));
    told(cx, handle, &ws, Some(&["claude"]));
    assert_eq!(started_with(cx, &ws), [None], "nothing is typed into a program that is not a shell");
    assert_eq!(said_in_front(cx, &ws), None);
    assert_eq!(waiting(cx, &ws), 0);
}

#[gpui_kit::test]
fn the_words_half_typed_in_a_thread_go_with_it_to_the_pane_that_takes_its_place(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-draft");
    let state = layout(&[(10, Some(saved(Product::Claude, "Claude Code", Some("sess-chat-1"), true)))]);
    let (_guard, handle, ws) = restored(cx, state, Given::default());
    let key = |pane: u32| vec![format!("chat-pane:build-box:{pane}")];
    let pane_now = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).tabs[0].root.leaves()[0]);
    // The window made the pane again, and the person wrote in its field before the Computer answered.
    let before = pane_now(cx);
    let words = crate::scrollsave::ChatDraft { text: "look at the failing build".to_string(), ..Default::default() };
    crate::scrollsave::write_chat_draft_in(drafts.path(), &key(before), &words).expect("the draft is written");
    told(cx, handle, &ws, Some(&["claude"]));
    let after = pane_now(cx);
    assert_ne!(before, after, "the Thread is a pane of its own, which takes the place of the shell");
    assert_eq!(crate::scrollsave::read_chat_draft_in(drafts.path(), &key(after)), Some(words), "the Thread finds the words in its field");
    assert_eq!(crate::scrollsave::read_chat_draft_in(drafts.path(), &key(before)), None, "and the pane that went has them no more");
}
