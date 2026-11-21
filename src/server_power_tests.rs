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
//! What the person's own hands do, and the whole way from the tool to a real process tree, is `helper_power_gui.sh` on a Mac mini.

use super::power_cap::set_test_words;
use super::*;

/// The Manager (an agent's pane) and the plain shell where a person typed. The numbers are unusual: a pane's number is the key of stores that
/// every test of the binary shares.
const MANAGER: u32 = 3010;
const SHELL: u32 = 3011;

// Mended to the NEW fact (build224): the Manager at the floor was a plain `claude`. That one begins in `auto` now (the adapter 0.101.0) and is `Edits`
// (`PowerTable::bare`), so the Manager that only asks is the one that was started in `plan`.
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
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
    // The panes that fill the tab ask for nothing (mended to the NEW fact, build224: a plain `claude` asks for `Edits` now, which a Manager that only asks is refused).
    let plain = (0..(most + 1).saturating_sub(panes.len())).map(|_| pane_of("claude --permission-mode plan", Some(MANAGER)));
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

#[cfg(unix)]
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
    // One that asks for each permission, or reads only, has less than Full (it was `Safe`; a Thread that was told no mode is `Edits` since build224).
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
    // now, a plain start of them is Safe (as Claude's was until build224, whose plain start is `Edits` now and whose Safe Manager is the one in `plan`), and the
    // lines below say what is refused them. `cursor-agent --force` is Full by a word of its own help and stays: now because it is Full, and no more because its
    // card said nothing.
    // Mended to the NEW fact (pack_grok_real_look_card_m): a plain `grok` was in this list, for a card that said nothing. Its card has the words of its real help now (1.0.89, run once on 2026-11-21) and a plain start of it is Safe,
    // as omp's is, so it moved to the next list; started with `--always-approve` it is Full, and it stands here.
    for manager in [&["cursor-agent", "--force"][..], &["omp", "--auto-approve"], &["opencode", "--auto"], &["grok", "--always-approve"], &["dsh"]] {
        set_test_words(MANAGER, manager);
        assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Ok(()), "{manager:?}");
        assert_eq!(server.check_power(&tab(&[(EDITS_LINE, Some(MANAGER))])), Ok(()), "{manager:?}");
    }
    for manager in [&["omp"][..], &["opencode"], &["cursor-agent"], &["grok"]] {
        set_test_words(MANAGER, manager);
        assert_eq!(server.check_power(&launch(FULL_LINE, Some(MANAGER))), Err(refusal("for full access")), "{manager:?}");
        assert_eq!(server.check_power(&tab(&[(EDITS_LINE, Some(MANAGER))])), Err(refusal("to change files without asking")), "{manager:?}");
    }
    // A helper of an agent whose card says nothing (or that has no card), or that names a flag that no card of it has, asks for nothing that
    // is known, whatever its Manager is. `cursor-agent --force` was in this list too and is not any more: it is Full (b191).
    set_test_words(MANAGER, SAFE);
    // Mended to the NEW fact (pack_grok_real_look_card_m): `grok --yolo` was in this list; `--yolo` is the page's word of Grok for `--always-approve` (Full) now and is refused below. Claude Code's flag is no word of Grok's.
    for line in ["omp --dangerously-skip-permissions", "opencode --yolo", "grok --dangerously-skip-permissions", "dsh --yolo", "aider --yes-always", "ls"] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Ok(()), "{line}");
    }
    for (line, asked) in [
        ("cursor-agent --force", "for full access"),
        ("omp --auto-approve", "for full access"),
        ("opencode --auto", "for full access"),
        ("omp --plan-yolo", "to change files without asking"),
        ("grok --yolo", "for full access"),
        ("grok --permission-mode acceptEdits", "to change files without asking"),
    ] {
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
        program: None,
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
    // What it asks nothing of is never refused. Mended to the NEW fact (build224): a plain `claude` was in this line; it asks for `Edits` now, so it is refused here
    // (the words are in `server_power_bare_tests.rs`), and the one that names `plan` is what asks nothing.
    assert_eq!(server.check_power(&launch("claude --permission-mode plan", Some(MANAGER))), Ok(()));
    assert!(server.check_power(&launch("claude", Some(MANAGER))).is_err());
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
    // A tab of plain starts goes on to the number of panes (any answer but the cap's), and an empty tab is nobody's start. (A plain start that asks for nothing:
    // mended to the NEW fact, build224, a bare `claude` asks for `Edits` now.)
    if let Some(request) = crowded(&[("claude --permission-mode plan", Some(MANAGER))]) {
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
        // (A start that asks for nothing: mended to the NEW fact, build224, a bare `claude` asks for `Edits` now and is refused under a Manager that only asks.)
        let (_, told) = door(&seat, launch("claude --permission-mode plan", Some(MANAGER)));
        assert_eq!(told, Vec::new());
    }
}

#[test]
fn what_a_start_asks_for_is_looked_up_before_a_process_is_read() {
    let (server, ..) = &seat(Some(SAFE));
    let reads = || super::power_cap::reads();
    let before = reads();
    // A plain start, a start of an agent with no card, and a start with nothing to read ask nothing of the Manager's process. (Mended to the NEW fact, build224: a
    // plain `claude` is not one of them any more, it asks for `Edits`; the one that names `plan` is.)
    for line in ["claude --permission-mode plan", "codex exec 'fix it'", "omp", "aider --yes-always", "ls -la"] {
        assert_eq!(server.check_power(&launch(line, Some(MANAGER))), Ok(()));
    }
    assert_eq!(reads(), before, "a start that asks for nothing known does not read the Manager");
    assert!(server.check_power(&launch(FULL_LINE, Some(MANAGER))).is_err());
    assert_eq!(reads(), before + 1, "a start that asks for more reads it once");
    assert!(server.check_power(&launch("claude", Some(MANAGER))).is_err(), "a plain `claude` asks for edits, so it reads the Manager too");
    assert_eq!(reads(), before + 2);
}

#[test]
fn the_start_of_a_schedule_does_not_pass_the_cap() {
    // A schedule calls `Server::launch` itself, in the server's own process: not a request of a client, and it has no Manager. It stops at the
    // name here, where a start that is let through would open a terminal. Whatever it says, the cap is not what answers. (A plugin's start is no
    // longer one of these: `handle_plugin_call` asks `check_plugin_power` before `launch`; `server_plugin_doors_tests.rs` says what it refuses.)
    let (server, ..) = &seat(Some(SAFE));
    let started = server.launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{FULL_LINE}\r")), parent_pane: Some(MANAGER), idem: None });
    let said = started.unwrap_err();
    assert!(!said.contains("more power"), "{said}");
}

// ---- One question, one answer (b192): is an agent in this pane? ----
//
// The server (`Pane::is_agent`) and the command line (`control::power_verdict_among` for the power cap, `control::is_agent_info` for depth) ask
// ONE function, `is_agent_pane`, each with the facts it has. A pane is made here in a real server with every combination of the facts that
// decide, and each asker is asked about it as it asks in life: the server by its door (`check_power`) and by its count of depth, the command
// line about the list that the server gives it (`infos`) by its two functions. The places where the answers differ are the facts that only one
// asker has, and each is a test named `agent_pane_*`. The table of all of them is `agent_pane_the_three_rules_are_what_they_were_...`, which
// spells each rule out as it was before they were one: making them one moved no answer.

/// What was said in a pane: nothing, an agent (a hook), or a helper's report, which gives a person's shell a status of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    Nothing,
    Agent,
    HelperNote,
}

/// A pane by the facts that decide: its foreground program, how it was started, what was said in it, and, for the command line's power cap,
/// whether an agent is found running under its shell (the reading of the process tree).
#[derive(Clone, Copy, Debug)]
struct Case {
    process: &'static str,
    started: bool,
    thread: bool,
    said: Said,
    found: bool,
}

const NOTHING: Case = Case { process: "zsh", started: false, thread: false, said: Said::Nothing, found: false };

/// A pane of `server` that is `case`, made as the server makes one: what was said in it goes through the real paths (a helper's report through
/// `apply_helper`, which gives a shell with no status the status of a helper's note).
fn made(server: &Server, id: u32, case: Case, kept: &mut Vec<mpsc::Receiver<Vec<u8>>>) {
    kept.push(server.add_test_pane_as(id, None, case.process, case.thread.then_some("claude"), case.started));
    let pane = server.pane(id).expect("the pane was just made");
    assert_eq!(pane.chat.is_some(), case.thread, "a Thread's pane holds the key of one: {case:?}");
    let mut inner = lock(&pane.inner);
    match case.said {
        Said::Nothing => {}
        Said::Agent => {
            inner.status = Some(crate::wire::PaneStatus {
                state: AgentState::Working,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("claude".into()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            });
            inner.last_status_source = Some("hook");
        }
        Said::HelperNote => {
            let note = SubagentNote { id: "helper-1".into(), name: None, task: None, activity: None, done: false };
            server.apply_helper(&pane, &mut inner, &note);
            assert_eq!(inner.last_status_source, Some("subagent"), "a helper's report gives a pane with no status the status of a note");
        }
    }
}

/// What the three askers say of pane `id` (made as `case`): the server, the command line's power cap, the command line's depth.
fn askers(server: &Server, id: u32, case: Case) -> (bool, bool, bool) {
    let config = config::Config::load().0;
    // The server: a Full start of a helper whose Manager is this pane (and cannot be read, which is Safe) is refused when the pane is an
    // agent's and let through when it is a person's. Its count of depth and its typing guard ask the same method, so they say the same.
    let at_the_door = server.check_power(&launch(FULL_LINE, Some(id))).is_err();
    let counted = server.relations(&config).into_iter().find(|relation| relation.id == id).map(|relation| relation.is_agent);
    assert_eq!(counted, Some(at_the_door), "the server's count of depth and its door are one answer: {case:?}");
    // The command line: the list that the server gives it, and its two readings of a pane in it.
    let panes = server.infos();
    let words = case.found.then(|| vec!["claude".to_string()]);
    let power = crate::control::power_verdict_among(&panes, &config, id, crate::vendors::power::Level::Full, |_| words.clone()).is_err();
    let depth = crate::control::is_agent_info(panes.iter().find(|pane| pane.id == id).expect("the pane is listed"), &config);
    (at_the_door, power, depth)
}

/// The three askers' answers for one pane that is `case`, in a server of its own.
fn asked_of(case: Case) -> (bool, bool, bool) {
    let server = Server::new_test_server();
    let mut kept = Vec::new();
    made(&server, 3100, case, &mut kept);
    askers(&server, 3100, case)
}

#[test]
fn agent_pane_the_askers_agree_on_a_plain_shell_a_known_agent_and_an_agent_that_spoke() {
    // (server, power cap of the command line, depth of the command line)
    assert_eq!(asked_of(NOTHING), (false, false, false), "a person's plain shell is no agent to anyone");
    assert_eq!(asked_of(Case { process: "claude", ..NOTHING }), (true, true, true), "a known agent's program is");
    assert_eq!(asked_of(Case { said: Said::Agent, ..NOTHING }), (true, true, true), "so is a shell that an agent has said something in");
    assert_eq!(asked_of(Case { process: "claude", said: Said::Agent, ..NOTHING }), (true, true, true));
    assert_eq!(asked_of(Case { process: "tmux", ..NOTHING }), (false, false, false), "tmux is an ordinary program in a pane");
}

#[test]
fn agent_pane_a_helpers_note_makes_a_persons_shell_no_agent_to_the_server_and_one_to_the_command_line() {
    // A person's plain shell that started a helper is given a status when the helper reports (`apply_helper`, source "subagent"), and keeps it
    // when the helper is done. The server knows where that status came from and does not take the shell for an agent (it is pinned by
    // `orchestration_caps_enforce_depth_and_plain_shell_root_is_depth_zero`); `PaneInfo` does not carry the source, so the command line sees a
    // status and does. The consequence is the real difference of this file: the server's door lets a person's own start from that shell through,
    // and the command line's look before `worktree new --agent` and `--machine` would cap it as a Safe Manager. It is not mended here: the one
    // way is a field of `PaneInfo` (`wire.rs`) that says the status is a helper's note, read as `AgentFacts::helper_note`. When that comes,
    // this test is the one to change, from `(false, true, true)` to `(false, false, false)`.
    let shell_with_a_helper = Case { said: Said::HelperNote, ..NOTHING };
    assert_eq!(asked_of(shell_with_a_helper), (false, true, true));
    // An agent that spoke in the same shell is an agent to all, whatever else was said there.
    assert_eq!(asked_of(Case { process: "claude", said: Said::HelperNote, ..NOTHING }), (true, true, true));
    assert!(asked_of(Case { started: true, said: Said::HelperNote, ..NOTHING }).0);
}

#[test]
fn agent_pane_a_command_or_a_thread_makes_an_agent_to_the_server_alone() {
    // A pane that was started with a command (`agent start`) or that runs a Thread is an agent to the server, which started it and holds its
    // key. The command line has neither: `PaneInfo` does not say how a pane was started, and the key goes to the windows alone. It sees such a
    // pane as an agent only when something else shows it: its program (a Thread's is `cursio`, which the depth reading counts as any program),
    // or an agent found under it (a real Thread has one: `cursio acp -- npx ...` is read as a card's agent, which is how its words are had).
    assert_eq!(asked_of(Case { started: true, ..NOTHING }), (true, false, false));
    assert_eq!(asked_of(Case { thread: true, ..NOTHING }), (true, false, false));
    assert_eq!(asked_of(Case { process: "cursio", thread: true, ..NOTHING }), (true, false, true));
    assert_eq!(asked_of(Case { started: true, found: true, ..NOTHING }), (true, true, false));
    assert_eq!(asked_of(Case { process: "cursio", thread: true, found: true, ..NOTHING }), (true, true, true));
}

#[test]
fn agent_pane_the_command_line_finds_an_agent_under_a_shell_that_the_server_does_not_look_for() {
    // The command line has no `started_as_agent` to ask, so for the power cap it reads the process tree under the pane's shell and takes an
    // agent that it finds for the pane's. The server asks `started` and reads the tree only to read a Manager's level, after the pane is known
    // to be an agent's (`what_a_start_asks_for_is_looked_up_before_a_process_is_read`): a plain shell that a person runs an agent in as a
    // background job, which no fact of the server's names, is a person's to the server and an agent's to the command line. Depth does not
    // read the tree.
    assert_eq!(asked_of(Case { found: true, ..NOTHING }), (false, true, false));
    // One that is not found is not looked for: the server does not read the tree of a plain shell.
    let (server, ..) = &seat(Some(SAFE));
    let before = super::power_cap::reads();
    assert_eq!(server.check_power(&launch(FULL_LINE, Some(SHELL))), Ok(()));
    assert_eq!(super::power_cap::reads(), before, "a plain shell's tree is not read by the server");
}

#[test]
fn agent_pane_only_the_command_lines_depth_counts_any_program_as_an_agent() {
    // The command line's count of depth takes every program in the foreground that is not a shell (or tmux) for an agent's, as it did before
    // the server knew more. The server does not, and the power cap of the command line must not: while a person's own `cursio` command runs,
    // that is what a plain shell's foreground is, and a person's start is never capped.
    for process in ["node", "cursio", "vim"] {
        assert_eq!(asked_of(Case { process, ..NOTHING }), (false, false, true), "{process}");
    }
    for process in ["zsh", "bash", "tmux"] {
        assert_eq!(asked_of(Case { process, ..NOTHING }), (false, false, false), "{process}");
    }
}

#[test]
fn agent_pane_the_one_rule_is_each_fact_alone_and_a_helpers_note_is_none() {
    let config = config::Config::default();
    let none = AgentFacts::default();
    let rule = |facts: AgentFacts, process: &str| is_agent_pane(facts, process, &config);
    // Nothing known of a plain shell, another program or tmux is no agent.
    for process in ["zsh", "node", "tmux", "cursio"] {
        assert!(!rule(none, process), "{process}");
    }
    // Each fact alone makes an agent, and so does a known agent's program (by its name, whatever the path).
    for facts in [AgentFacts { said: true, ..none }, AgentFacts { started: true, ..none }, AgentFacts { thread: true, ..none }, AgentFacts { found: true, ..none }] {
        assert!(rule(facts, "zsh"), "{facts:?}");
    }
    assert!(rule(none, "claude") && rule(none, "/usr/local/bin/claude"));
    // A status that is only a helper's note says nothing of an agent in the pane, and takes nothing away from what another fact says.
    let note = AgentFacts { said: true, helper_note: true, ..none };
    assert!(!rule(note, "zsh"));
    assert!(rule(AgentFacts { started: true, ..note }, "zsh") && rule(AgentFacts { thread: true, ..note }, "zsh") && rule(note, "claude"));
    // Any program counts only for the asker that says so, and never a shell or tmux.
    let wide = AgentFacts { any_program: true, ..none };
    for process in ["node", "cursio", "vim"] {
        assert!(rule(wide, process) && !rule(none, process), "{process}");
    }
    for process in ["zsh", "bash", "tmux"] {
        assert!(!rule(wide, process), "{process}");
    }
}

#[test]
fn agent_pane_the_three_rules_are_what_they_were_before_they_were_one() {
    // Every combination of the facts, as a real pane in one server: 5 programs, 3 things said, 8 ways of started / Thread / found.
    let server = Server::new_test_server();
    let mut kept = Vec::new();
    let mut id = 3200;
    let mut differing = 0;
    for process in ["zsh", "claude", "node", "tmux", "cursio"] {
        for said in [Said::Nothing, Said::Agent, Said::HelperNote] {
            for bits in 0..8_u8 {
                let case = Case { process, said, started: bits & 1 != 0, thread: bits & 2 != 0, found: bits & 4 != 0 };
                id += 1;
                made(&server, id, case, &mut kept);
                // The three rules as they were before they were one, spelled out here on purpose and not through `is_agent_pane`.
                let known = process == "claude";
                let any_program = !matches!(process, "zsh" | "tmux");
                let said_any = said != Said::Nothing;
                let before_server = (said_any && said != Said::HelperNote) || case.started || case.thread || known;
                let before_power = said_any || known || case.found;
                let before_depth = said_any || known || any_program;
                let now = askers(&server, id, case);
                assert_eq!(now, (before_server, before_power, before_depth), "{case:?}");
                // The answers differ only through a fact that one asker has and the other has not.
                let server_only = said == Said::HelperNote || case.started || case.thread;
                if !(server_only || case.found) {
                    assert_eq!(now.0, now.1, "the server and the power cap of the command line differ with no fact to differ by: {case:?}");
                }
                if !(server_only || (any_program && !known)) {
                    assert_eq!(now.0, now.2, "the server and the depth of the command line differ with no fact to differ by: {case:?}");
                }
                differing += usize::from(now.0 != now.1 || now.0 != now.2);
            }
        }
    }
    assert!(differing > 0, "the table has the places where they differ in it");
}
