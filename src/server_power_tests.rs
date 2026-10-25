//! The cap on a helper's power at the server's door (the owner's `orch_power` A of 2026-10-24: "a helper never starts with more power than
//! its Manager"; `server_power.rs`). What is tried is `Server::handle` with the very requests that the command line and the MCP tools send
//! (`Request::Launch` for `agent start`, `spawn --run` and `worktree new --agent`, `Request::OpenTab` for `tab new`), so a refusal here is the
//! one that the door gives, before any pane is made.
//!
//! The panes are the server's test panes (no program, no terminal), and what the Manager was started with is said by `set_test_words`: the real
//! reader of a process tree is not asked here (a test pane's number could be a real process's).
//!
//! NO request that is given to `handle` here can open a terminal, whatever the cap says or whether the cap is there at all: a launch names a
//! pane that is there already (`launch` stops at the name), and a tab has more panes than may open (`open_tab_with` stops at the number). A
//! start that went through would otherwise open a shell and type a line like `claude --dangerously-skip-permissions` into it, where a real
//! agent could start; `door` refuses any other request. A start that is LET THROUGH shows itself by an answer that is not the cap's, and a
//! small tab, which cannot be handed to `handle` for that reason, is judged by `check_power`, which reads the whole request as `handle` does.
//! What the person's own hands do, and the whole way from the tool to a real process tree, is `helper_power_gui.sh` on the mini.

use super::power_cap::set_test_words;
use super::*;

/// The Manager (an agent's pane) and the plain shell where a person typed. The numbers are unusual: a pane's number is the key of stores that
/// every test of the binary shares.
const MANAGER: u32 = 3010;
const SHELL: u32 = 3011;

const SAFE: &[&str] = &["claude"];
const EDITS: &[&str] = &["codex", "--full-auto"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];
const FULL_LINE: &str = "claude --dangerously-skip-permissions";
const EDITS_LINE: &str = "codex --full-auto";

type Seat = (Arc<Server>, Arc<Client>, mpsc::Receiver<Frame>);

fn refusal(asked: &str) -> String {
    format!("refused: a helper does not get more power than its Manager: it asked {asked} and pane-{MANAGER} has less; ask the user to start it")
}

/// A server with the Manager's pane (started with `words`, or with words that cannot be read), a person's shell and a window that hears the server.
fn seat(words: Option<&[&str]>) -> Seat {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _shell = server.add_test_shell(SHELL);
    if let Some(words) = words {
        set_test_words(MANAGER, words);
    }
    let (window, heard) = light_tests::window(1);
    lock(&server.clients).push(window.clone());
    (server, window, heard)
}

/// What a start of one line from `parent` is, as the command line sends it: the line, and the Return that runs it. It names a pane that is
/// there, so that it ends at the name if the cap lets it through.
fn launch(line: &str, parent: Option<u32>) -> Request {
    Request::Launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{line}\r")), parent_pane: parent, idem: None })
}

fn pane_of(line: &str, parent: Option<u32>) -> Launch {
    Launch { cwd: None, name: None, input: Some(format!("{line}\r")), parent_pane: parent, idem: None }
}

/// A tab with a pane for each line (and the parent that pane names). It is a small one: `check_power` may judge it, `handle` may not be given it.
fn tab(panes: &[(&str, Option<u32>)]) -> Request {
    Request::OpenTab(wire::TabSpec { panes: panes.iter().map(|(line, parent)| pane_of(line, *parent)).collect(), ..wire::TabSpec::default() })
}

/// How many panes a tab may have on this computer.
fn most() -> usize {
    config::Config::load().0.orchestration.max_tab_panes as usize
}

/// The same tab with plain panes before the ones it has, so that it has more panes than may open: `open_tab_with` stops at the number, and a
/// tab the cap lets through opens nothing. None where this computer lets a tab have so many panes that this would be a crowd.
fn crowded(panes: &[(&str, Option<u32>)]) -> Option<Request> {
    let most = most();
    if most > 32 {
        println!("SKIPPED: this computer lets a tab open {most} panes, which a test that opens none counts on");
        return None;
    }
    let plain = (0..(most + 1).saturating_sub(panes.len())).map(|_| pane_of("claude", Some(MANAGER)));
    let all = plain.chain(panes.iter().map(|(line, parent)| pane_of(line, *parent))).collect();
    Some(Request::OpenTab(wire::TabSpec { panes: all, ..wire::TabSpec::default() }))
}

/// Everything the window has been told since it was last asked.
fn heard(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    queue
        .try_iter()
        .filter_map(|frame| {
            let mut bytes = &frame[..];
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

/// Whether a request ends before a terminal is opened for it, whatever the cap says: the name it asks for is a pane's that is there, or the
/// tab has more panes than may open.
fn opens_nothing(request: &Request) -> bool {
    match request {
        Request::Launch(launch) => launch.name.as_deref() == Some(format!("pane-{MANAGER}").as_str()),
        Request::OpenTab(spec) => spec.panes.len() > most(),
        _ => false,
    }
}

/// What `handle` answers the one who asked, and what the window is told, for `request`.
fn door(seat: &Seat, request: Request) -> (Vec<Reply>, Vec<Reply>) {
    let (server, client, queue) = seat;
    assert!(opens_nothing(&request), "this request could open a terminal if the cap did not stop it: {request:?}");
    let _ = heard(queue);
    // The asker is the connection `client`; it hears the same frames as the window does, since both are this one test client.
    assert!(server.handle(client, request), "the connection goes on after a refusal");
    let (told, answered): (Vec<Reply>, Vec<Reply>) = heard(queue).into_iter().partition(|reply| matches!(reply, Reply::Refused { .. }));
    (answered, told)
}

fn error_of(answered: &[Reply]) -> Option<String> {
    answered.iter().find_map(|reply| match reply {
        Reply::Error { pane: None, message } => Some(message.clone()),
        _ => None,
    })
}

fn panes_now(server: &Server) -> usize {
    lock(&server.panes).len()
}

/// The cap's words, when the cap is what stopped `request` at the door; none when something else answered (the name, the number of panes).
fn capped(seat: &Seat, request: Request) -> Option<String> {
    let (answered, _) = door(seat, request);
    error_of(&answered).filter(|message| message.starts_with("refused: a helper does not get more power"))
}

#[test]
fn a_safe_manager_is_refused_a_full_helper_at_each_door() {
    let seat = seat(Some(SAFE));
    let before = panes_now(&seat.0);
    // `agent start`, `spawn --run` and `worktree new --agent` are Launch; `tab new` is OpenTab. The MCP tools are the same requests.
    let full_lines = [
        FULL_LINE,
        "codex --dangerously-bypass-approvals-and-sandbox",
        "codex -s danger-full-access",
        "codex --sandbox=danger-full-access exec 'fix it'",
        "gemini --yolo",
        "\"$CURSIO_BIN\" acp --approve all --name 'Claude Code' -- npx -y @agentclientprotocol/claude-agent-acp",
        "cd src && npx -y @anthropic-ai/claude-code@latest --dangerously-skip-permissions",
        "sh -c 'claude --dangerously-skip-permissions'",
    ];
    for line in full_lines {
        assert_eq!(capped(&seat, launch(line, Some(MANAGER))), Some(refusal("for full access")), "launch of {line}");
        if let Some(tabbed) = crowded(&[("claude", Some(MANAGER)), (line, Some(MANAGER))]) {
            assert_eq!(capped(&seat, tabbed), Some(refusal("for full access")), "tab of {line}");
        }
        // A small tab is judged by the same function, whole.
        assert_eq!(seat.0.check_power(&tab(&[("claude", Some(MANAGER)), (line, Some(MANAGER))])), Err(refusal("for full access")), "{line}");
    }
    assert_eq!(panes_now(&seat.0), before, "a refused start makes no pane");
    // The words after the `--` are the agent's own: `--approve all` there is not Cursio's, and the start asks for nothing.
    let own = "\"$CURSIO_BIN\" acp --name Gemini -- gemini --approve all";
    assert_eq!(seat.0.check_power(&launch(own, Some(MANAGER))), Ok(()));
    // A start that asks only to change files is above Safe too, and its words say so.
    assert_eq!(capped(&seat, launch(EDITS_LINE, Some(MANAGER))), Some(refusal("to change files without asking")));
    assert_eq!(seat.0.check_power(&tab(&[(EDITS_LINE, Some(MANAGER))])), Err(refusal("to change files without asking")));
}

#[test]
fn an_edits_manager_may_start_an_edits_helper_and_is_refused_a_full_one() {
    let seat = seat(Some(EDITS));
    let (server, ..) = &seat;
    assert_eq!(server.check_power(&launch(EDITS_LINE, Some(MANAGER))), Ok(()));
    assert_eq!(server.check_power(&tab(&[(EDITS_LINE, Some(MANAGER)), ("codex", Some(MANAGER))])), Ok(()));
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Err(refusal("for full access")));
    assert_eq!(server.check_power(&tab(&[(EDITS_LINE, Some(MANAGER)), (FULL_LINE, Some(MANAGER))])), Err(refusal("for full access")));
    // At the door: the Edits start goes on to the name (any answer but the cap's), the Full one is the cap's.
    assert_eq!(capped(&seat, launch(EDITS_LINE, Some(MANAGER))), None);
    assert_eq!(capped(&seat, launch(FULL_LINE, Some(MANAGER))), Some(refusal("for full access")));
    if let (Some(edits_tab), Some(full_tab)) = (crowded(&[(EDITS_LINE, Some(MANAGER))]), crowded(&[(FULL_LINE, Some(MANAGER))])) {
        assert_eq!(capped(&seat, edits_tab), None);
        assert_eq!(capped(&seat, full_tab), Some(refusal("for full access")));
    }
}

#[test]
fn a_full_manager_may_start_a_full_helper() {
    let seat = seat(Some(FULL));
    let (server, ..) = &seat;
    for line in [FULL_LINE, EDITS_LINE, "codex -s danger-full-access", "gemini --yolo", "claude"] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Ok(()), "{line}");
        assert_eq!(server.check_power(&tab(&[(line, Some(MANAGER)), (FULL_LINE, Some(MANAGER))])), Ok(()), "{line}");
    }
    // At the door, and the answer it does get is not the cap's.
    let answered = door(&seat, launch(FULL_LINE, Some(MANAGER))).0;
    let message = error_of(&answered).expect("a start with the name of a pane that is there is stopped at the name or at the caps");
    assert!(!message.contains("more power"), "{message}");
    // A Thread of the Manager that runs with Cursio's own `--approve all` is Full as well.
    set_test_words(MANAGER, &["/Users/me/cursio", "acp", "--approve", "all", "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp"]);
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Ok(()));
    // One that asks for each permission, or reads only, is Safe.
    for approve in ["ask", "read"] {
        set_test_words(MANAGER, &["/Users/me/cursio", "acp", "--approve", approve, "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp"]);
        assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Err(refusal("for full access")), "--approve {approve}");
    }
}

#[test]
fn unknown_on_either_side_is_not_refused() {
    let (server, ..) = &seat(Some(&["omp"]));
    // A Manager of an agent whose card says nothing is not known to have less: nothing is refused it.
    // Mended to the NEW fact (b191): a plain omp and a plain opencode were in this list, for cards that said nothing. Their cards have words
    // now, a plain start of them is Safe like Claude's, and the lines below say what is refused them. `cursor-agent --force` is Full by a word of
    // its own help and stays: now because it is Full, and no more because its card said nothing.
    for manager in [&["cursor-agent", "--force"][..], &["omp", "--auto-approve"], &["opencode", "--auto"], &["grok"], &["dsh"]] {
        set_test_words(MANAGER, manager);
        assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Ok(()), "{manager:?}");
        assert_eq!(server.check_power(&tab(&[(EDITS_LINE, Some(MANAGER))])), Ok(()), "{manager:?}");
    }
    for manager in [&["omp"][..], &["opencode"], &["cursor-agent"]] {
        set_test_words(MANAGER, manager);
        assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Err(refusal("for full access")), "{manager:?}");
        assert_eq!(server.check_power(&tab(&[(EDITS_LINE, Some(MANAGER))])), Err(refusal("to change files without asking")), "{manager:?}");
    }
    // A helper of an agent whose card says nothing (or that has no card), or that names a flag that no card of it has, asks for nothing that
    // is known, whatever its Manager is. `cursor-agent --force` was in this list too and is not any more: it is Full (b191).
    set_test_words(MANAGER, SAFE);
    for line in ["omp --dangerously-skip-permissions", "opencode --yolo", "grok --yolo", "dsh --yolo", "aider --yes-always", "ls"] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Ok(()), "{line}");
    }
    for (line, asked) in [("cursor-agent --force", "for full access"), ("omp --auto-approve", "for full access"), ("opencode --auto", "for full access"), ("omp --plan-yolo", "to change files without asking")] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Err(refusal(asked)), "{line}");
    }
}

#[test]
fn a_persons_start_is_never_capped() {
    let seat = seat(Some(SAFE));
    let (server, ..) = &seat;
    // No parent: nobody set `CURSIO_PANE`, which is a person's own `cursio agent start`; the palette, the Board and a schedule have none either.
    assert_eq!(server.check_power(&launch(FULL_LINE, None)), Ok(()));
    assert_eq!(server.check_power(&tab(&[(FULL_LINE, None), ("codex --full-auto", None)])), Ok(()));
    // The plain shell where a person typed it: `CURSIO_PANE` is the number of that shell, which is no agent.
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(SHELL))), Ok(()));
    assert_eq!(server.check_power(&tab(&[(FULL_LINE, Some(SHELL))])), Ok(()));
    // A start that has no line is a plain shell, for whoever asks.
    let spawn = Request::Launch(Launch { cwd: None, name: None, input: None, parent_pane: Some(MANAGER), idem: None });
    assert_eq!(server.check_power(&spawn), Ok(()));
    // The window's own start is another request, and is never looked at.
    let window = Request::Spawn(Spawn {
        pane: 1,
        cols: 80,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
        cwd: None,
        input: Some(format!("{FULL_LINE}\r")),
        scrollback: 100,
        history_at_once: true,
        shell_integration: true,
        tsp: false,
        revive: None,
        parent_pane: Some(MANAGER),
    });
    assert_eq!(server.check_power(&window), Ok(()));
    // And at the door, a person's start is not the cap's.
    assert_eq!(capped(&seat, launch(FULL_LINE, None)), None);
    assert_eq!(capped(&seat, launch(FULL_LINE, Some(SHELL))), None);
}

#[test]
fn a_manager_that_cannot_be_read_is_safe_and_a_pane_that_is_gone_is_an_agent() {
    // An agent pane with no program of a known agent under it, or one that was not readable.
    let (server, ..) = &seat(None);
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Err(refusal("for full access")));
    set_test_words(MANAGER, &["zsh"]);
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Err(refusal("for full access")));
    // What it asks nothing of is never refused.
    assert_eq!(server.check_power(&launch("claude", Some(MANAGER))), Ok(()));
    // The claim of a pane that is not there is taken for an agent whose words are unknown, as `gate_input` takes it.
    let refused = server.check_power(&launch(FULL_LINE, Some(99))).unwrap_err();
    assert_eq!(refused, "refused: a helper does not get more power than its Manager: it asked for full access and pane 99 has less; ask the user to start it");
    assert_eq!(server.check_power(&launch("codex", Some(99))), Ok(()));
}

#[test]
fn a_tab_is_refused_whole_before_any_pane_is_made() {
    let seat = seat(Some(SAFE));
    let (server, ..) = &seat;
    let before = panes_now(server);
    // The last pane asks for the most: the cap reads every pane of the request before any is started, so it is refused though the first ones are plain.
    let last = [("claude", Some(MANAGER)), ("codex", Some(MANAGER)), (FULL_LINE, Some(MANAGER))];
    assert_eq!(server.check_power(&tab(&last)), Err(refusal("for full access")));
    // The first pane has no parent and the second has: the tab belongs to the parent that one of its panes names, as it does for the caps.
    let mixed = [("claude", None), (FULL_LINE, Some(MANAGER))];
    assert_eq!(server.check_power(&tab(&mixed)), Err(refusal("for full access")));
    // The highest of the panes is the one that counts: Edits for one, Full for another.
    let many = [(EDITS_LINE, Some(MANAGER)), (FULL_LINE, Some(MANAGER))];
    assert_eq!(server.check_power(&tab(&many)), Err(refusal("for full access")));
    // At the door, with a tab that has more panes than may open: the cap's answer, and not the number's.
    for panes in [&last[..], &mixed[..], &many[..]] {
        if let Some(request) = crowded(panes) {
            assert_eq!(capped(&seat, request), Some(refusal("for full access")), "{panes:?}");
        }
    }
    assert_eq!(panes_now(server), before, "no pane of a refused tab is made");
    // A tab of plain starts goes on to the number of panes (any answer but the cap's), and an empty tab is nobody's start.
    if let Some(request) = crowded(&[("claude", Some(MANAGER))]) {
        assert_eq!(capped(&seat, request), None);
        assert_eq!(panes_now(server), before, "and opens nothing");
    }
    assert_eq!(server.check_power(&Request::OpenTab(wire::TabSpec::default())), Ok(()));
}

#[test]
fn the_refusal_goes_to_the_agent_and_to_the_windows_with_the_words_of_the_owner() {
    let seat = seat(Some(SAFE));
    let (answered, told) = door(&seat, launch(FULL_LINE, Some(MANAGER)));
    let said = "refused: a helper does not get more power than its Manager: it asked for full access and pane-3010 has less; ask the user to start it";
    assert_eq!(answered, vec![Reply::Error { pane: None, message: said.into() }]);
    assert_eq!(told, vec![Reply::Refused { parent: MANAGER, message: said.into() }], "the row of the Manager says why its helper did not start");
    // The command line ends with the code of a refusal on the word that this starts with (`control::EXIT_REFUSED`).
    assert!(said.starts_with("refused: "));
    // A start that is let through says nothing to the windows, unless the caps of this computer are not the usual ones (they would say so).
    if config::Config::load().0.orchestration == config::OrchestrationConfig::default() {
        let (_, told) = door(&seat, launch("claude", Some(MANAGER)));
        assert_eq!(told, Vec::new());
    }
}

#[test]
fn what_a_start_asks_for_is_looked_up_before_a_process_is_read() {
    let (server, ..) = &seat(Some(SAFE));
    let reads = || super::power_cap::reads();
    let before = reads();
    // A plain start, a start of an agent with no card, and a start with nothing to read ask nothing of the Manager's process.
    for line in ["claude", "codex exec 'fix it'", "omp", "aider --yes-always", "ls -la"] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Ok(()));
    }
    assert_eq!(reads(), before, "a start that asks for nothing known does not read the Manager");
    assert!(server.check_power(&launch(FULL_LINE, Some(MANAGER))).is_err());
    assert_eq!(reads(), before + 1, "a start that asks for more reads it once");
}

#[test]
fn the_start_of_a_plugin_or_a_schedule_does_not_pass_the_cap() {
    // A plugin's `agents.start` and a schedule call `Server::launch` itself, in the server's own process: not a request of a client. They stop
    // at the name here, where a start that is let through would open a terminal. Whatever they say, the cap is not what answers.
    let (server, ..) = &seat(Some(SAFE));
    let started = server.launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{FULL_LINE}\r")), parent_pane: Some(MANAGER), idem: None });
    let said = started.unwrap_err();
    assert!(!said.contains("more power"), "{said}");
}
