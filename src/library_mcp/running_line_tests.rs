//! The quiet line that follows a write of a server into an agent's own list when that agent is running (b4281): an agent reads its list when it starts, so what was just
//! written counts from its next session and not in the one that is open. It names the agent and says the word the agent has for its list; it comes after the write and
//! not in a dry run, once for the agent, and not at all where the agent is not running or where nothing was written. Stand-in homes, no real agent, and the session
//! server of the person who runs the tests is never asked (`as_running`).

use super::*;
use crate::library_cmd::{Said, run_with};
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;
use crate::wire::{AgentState, PaneInfo, PaneStatus, pane_info_for_test};

/// The agents that the Library writes a list of servers for.
fn written_to() -> Vec<Agent> {
    Agent::all().iter().copied().filter(|agent| shape_of(agent.spec()).is_ok()).collect()
}

/// A pane of the server's list that runs `process`, whose agent called itself `name` in its words, and that has ended when `exited` says so.
fn pane(id: u32, process: &str, name: Option<&str>, exited: Option<i32>) -> PaneInfo {
    let status = name.map(|name| PaneStatus {
        state: AgentState::Done,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some(name.to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    });
    PaneInfo { process: process.into(), status, exited, ..pane_info_for_test(id) }
}

#[test]
fn every_agent_that_the_library_writes_to_gets_a_line_with_its_name_and_its_own_word_for_the_list() {
    let agents = written_to();
    assert!(agents.len() >= 6, "the Library writes to most of the agents: {agents:?}");
    let mut seen: Vec<String> = Vec::new();
    for agent in agents {
        let line = start_line(agent);
        assert!(!line.bad, "a quiet line is not a failure");
        assert!(line.text.contains(agent.title()), "{} is named: {}", agent.word(), line.text);
        assert!(line.text.contains(&format!("`{}`", list_key(agent))), "the word that {} has for its list: {}", agent.word(), line.text);
        assert!(line.text.contains("when it starts") && line.text.contains("next session"), "it says when the list is read: {}", line.text);
        assert!(!line.text.contains('\n'), "ONE line: {}", line.text);
        assert!(!seen.contains(&line.text), "two agents are told in the same words: {}", line.text);
        seen.push(line.text);
    }
    // The words of two agents that read their lists under different names differ in that name.
    let claude = start_line(Agent::try_from(VendorId::Claude).unwrap()).text;
    let codex = start_line(Agent::try_from(VendorId::Codex).unwrap()).text;
    assert!(claude.contains("`mcpServers`") && codex.contains("`mcp_servers`"), "{claude} / {codex}");
}

#[test]
fn a_pane_says_an_agent_runs_by_what_the_agent_called_itself_or_by_the_program_and_an_ended_pane_says_nothing() {
    let claude = Agent::try_from(VendorId::Claude).unwrap();
    let codex = Agent::try_from(VendorId::Codex).unwrap();
    let panes = [
        // The program in the pane is only the one that talks to the agent, and the agent says who it is.
        pane(1, "node", Some("Claude Code"), None),
        pane(2, "codex", None, None),
        pane(3, "zsh", None, None),
        // A second pane of the same agent is one agent.
        pane(4, "claude", None, None),
        // A pane whose agent has ended is no agent that runs.
        pane(5, "gemini", Some("Gemini CLI"), Some(0)),
    ];
    assert_eq!(running_in(&panes), vec![claude, codex]);
    assert!(running_in(&[]).is_empty());
}

fn fixture(name: &str) -> (Scratch, Folders, Library) {
    let place = Scratch::new(name);
    let home = crate::os_fs::canonical(place.create()).unwrap().join("home");
    for folder in [".claude", ".codex", ".cursor"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    let library = Library::at(home.join("lib"));
    library.add_server(Server::stdio("docs", "npx", &["-y", "docs-server"]), false).unwrap();
    (place, Folders::under(&home), library)
}

/// What `cursio library LINE` says on its standard output.
fn run(library: &Library, folders: &Folders, line: &str) -> (i32, String) {
    let mut said = Said::default();
    let code = run_with(library, folders, &crate::library::split_words(line).unwrap(), &mut said);
    (code, said.out)
}

#[test]
fn the_line_follows_the_write_once_for_an_agent_that_runs_and_is_not_said_in_a_dry_run_or_for_one_that_does_not() {
    let (_place, folders, library) = fixture("library-running-line");
    let claude = Agent::try_from(VendorId::Claude).unwrap();
    let codex = Agent::try_from(VendorId::Codex).unwrap();
    let words = start_line(claude).text;

    // A dry run writes nothing, so there is nothing yet that a running agent has missed.
    let (code, out) = as_running(&[claude, codex], || run(&library, &folders, "install server docs --agent claude --agent codex --dry-run"));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("would put") && !out.contains("when it starts"), "before the write: {out}");

    // The write: Claude Code runs and Codex does not.
    let (code, out) = as_running(&[claude], || run(&library, &folders, "install server docs --agent claude --agent codex"));
    assert_eq!(code, 0, "{out}");
    let put = out.find("put \"docs\"").expect("the write is told");
    let said_at = out.find(&words).unwrap_or_else(|| panic!("a running agent is told that it reads its list when it starts: {out}"));
    assert!(said_at > put, "the line follows the write: {out}");
    assert!(!out.contains(&start_line(codex).text), "Codex does not run: {out}");
    assert_eq!(out.matches("when it starts").count(), 1, "ONE line: {out}");

    // The same server again changes nothing: nothing was written, and nothing is said.
    let (_, out) = as_running(&[claude], || run(&library, &folders, "install server docs --agent claude"));
    assert!(!out.contains("when it starts"), "nothing was written: {out}");

    // An agent that does not run is not told, however much is written.
    let cursor = Agent::try_from(VendorId::Cursor).unwrap();
    let (code, out) = run(&library, &folders, "install server docs --agent cursor");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("put \"docs\"") && !out.contains(&start_line(cursor).text), "no agent runs: {out}");

    // Taking a server out is not the write that this line is for.
    let (_, out) = as_running(&[claude], || run(&library, &folders, "uninstall server docs --agent claude"));
    assert!(out.contains("took \"docs\"") && !out.contains("when it starts"), "{out}");
}
