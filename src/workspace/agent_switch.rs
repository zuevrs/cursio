//! The Thread comes first (`build77_thread_first`). A new tab is a Thread unless the config says `new_tab = "terminal"`, and the agent is
//! chosen in the Thread, not typed in a shell before it.
//!
//! This file has what a new tab opens and which agent a new Thread takes (the first item): the agent that was used last in the project, else
//! the one the config names, else the first that is ready. The Thread is a Thread from its first frame: the pane is given its conversation
//! (`Terminal::seed_chat_meta`) in the same turn that makes it, so that the window never shows the pane's shell, or the start line typed in
//! it, for a frame. Where no agent is found the Thread opens with no agent (`ChatLog::agentless`) and its room says so.

use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::config::NewTabOpens;
use crate::controls::{no_agent_found_line, AgentKind, Host};

/// How many projects the memory of the last agent keeps.
const MOST: usize = 40;

/// The agent that a Thread was last started or switched to in each project, the latest first: a new Thread in a project takes it. A project
/// is its root folder as the window knows it (`Found::root`), an agent is its id in the catalogue (`catalogue::Entry::id`). It is kept in
/// the saved layout (`State::project_agents`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct LastAgents {
    list: Vec<(String, String)>,
}

impl LastAgents {
    /// What was kept: each project once (the latest of its rows), a row that names no project or no agent left out, and no more than are kept.
    pub(super) fn from_saved(saved: &[(String, String)]) -> LastAgents {
        let mut list: Vec<(String, String)> = Vec::new();
        for (project, agent) in saved {
            let (project, agent) = (project.trim(), agent.trim());
            if project.is_empty() || agent.is_empty() || list.iter().any(|(kept, _)| kept == project) {
                continue;
            }
            list.push((project.to_string(), agent.to_string()));
        }
        list.truncate(MOST);
        LastAgents { list }
    }

    /// What is saved: the rows as they stand.
    pub(super) fn saved(&self) -> Vec<(String, String)> {
        self.list.clone()
    }

    /// The agent that was used last in a project, by its id.
    pub(super) fn of(&self, project: &Path) -> Option<&str> {
        let key = project.to_string_lossy();
        self.list.iter().find(|(kept, _)| *kept == key).map(|(_, agent)| agent.as_str())
    }

    /// Notes that `agent` is the one used last in `project`. Whether anything changed is the answer: the same agent said again is no change.
    pub(super) fn note(&mut self, project: &Path, agent: &str) -> bool {
        let (key, agent) = (project.to_string_lossy().into_owned(), agent.trim());
        if key.is_empty() || agent.is_empty() {
            return false;
        }
        if self.list.first().is_some_and(|(kept, was)| *kept == key && was == agent) {
            return false;
        }
        self.list.retain(|(kept, _)| *kept != key);
        self.list.insert(0, (key, agent.to_string()));
        self.list.truncate(MOST);
        true
    }
}

/// The agent that a new Thread takes: the one used last in the project, when it is in the catalogue, speaks ACP and can still be started;
/// else the one the config names (`default_chat_agent`); else the first that is ready, and else the first that is found
/// (`catalogue::default_of`). None where no agent can be started.
pub(super) fn agent_for_new_thread<'a>(
    entries: &'a [catalogue::Entry],
    config: &Config,
    last: Option<&str>,
    state_of: &dyn Fn(&catalogue::Entry) -> catalogue::State,
) -> Option<&'a catalogue::Entry> {
    let usable = |entry: &&catalogue::Entry| entry.kind == EntryKind::Acp && state_of(entry).can_start();
    last.map(str::trim)
        .filter(|id| !id.is_empty())
        .and_then(|id| entries.iter().filter(usable).find(|entry| entry.id == id))
        .or_else(|| catalogue::default_of(entries, config, state_of))
}

impl Workspace {
    /// What the plus of the bar, the New Tab key and the first button of the window with no tab do: a tab of the kind that `new_tab` says.
    pub(super) fn open_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.config.new_tab() {
            NewTabOpens::Thread => self.new_thread_tab(window, cx),
            NewTabOpens::Terminal => self.new_terminal_tab(window, cx),
        }
    }

    /// A tab with a plain shell, in the folder of the pane in front: New Terminal, and what New Tab is where `new_tab` says `terminal`.
    pub(super) fn new_terminal_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cwd = self.current_directory(cx);
        self.open_tab(cwd, None, window, cx);
    }

    /// A tab that is a Thread, with the agent that a new Thread takes (`agent_for_new_thread`). Where no agent can be started the Thread
    /// still opens, with no agent, and says so.
    pub(super) fn new_thread_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_thread_tab(true, window, cx);
    }

    /// The root of the project that a folder is in, as it is kept in the memory of the last agent: none on another computer (its folders are
    /// not looked into from here) or where the folder is in no project.
    fn project_root_of(&self, dir: Option<&Path>) -> Option<PathBuf> {
        let dir = dir.filter(|_| self.machine.is_none())?;
        self.find_project(dir, crate::procinfo::home().as_deref()).map(|found| found.root)
    }

    /// Opens a tab that is a Thread from its first frame, in the folder of the pane in front. `agentless_ok` is whether a Thread with no
    /// agent may open where none is found (the plus and the New Tab key: the person asked for a Thread and has to be told why it has none);
    /// without it nothing opens and the window says so in a line (New Thread, and a Thread that a quick entry starts for words that are
    /// to be said in it). The pane that was opened is the answer.
    pub(super) fn open_thread_tab(&mut self, agentless_ok: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let cwd = self.current_directory(cx);
        self.open_thread_tab_in(cwd, agentless_ok, window, cx)
    }

    /// The same in the folder that is given (the menu bar's New Tab has the start folder, as its shell has).
    pub(super) fn open_thread_tab_in(&mut self, cwd: Option<PathBuf>, agentless_ok: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let root = self.project_root_of(cwd.as_deref());
        let merged = catalogue::merged(&self.config);
        let dirs = agents::search_dirs();
        let state_of = |entry: &catalogue::Entry| catalogue::standing(entry, &dirs, &self.found);
        let last = root.as_deref().and_then(|root| self.projects.agents.of(root));
        let chosen = agent_for_new_thread(&merged.entries, &self.config, last, &state_of).cloned();
        let Some(entry) = chosen else {
            if !agentless_ok {
                let on = self.machine.as_deref().map_or(Host::ThisMac, Host::Computer);
                self.say_here(no_agent_found_line(AgentKind::Thread, on), true, cx);
                return None;
            }
            return Some(self.open_agentless_thread(cwd, window, cx));
        };
        let line = entry.start_line();
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        self.open_tab(cwd, Some(format!("{line}\r")), window, cx);
        let pane = self.tabs.get(self.active).map(|tab| tab.focused)?;
        // The conversation is there before the first frame: the pane shows a Thread that is starting its agent (the row over the field, the
        // line of the start), and not the shell that the line is typed into.
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.seed_chat_meta(entry.name.clone(), folder, cx));
        }
        self.chat_changed(pane, window, cx);
        if let Some(root) = root
            && self.projects.agents.note(&root, &entry.id)
        {
            self.touch(cx);
        }
        Some(pane)
    }

    /// A tab that is a Thread with no agent in it: its room says that none was found (`ChatLog::agentless`).
    fn open_agentless_thread(&mut self, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        self.open_tab(cwd, None, window, cx);
        let pane = self.tabs.get(self.active).map(|tab| tab.focused).unwrap_or_default();
        if let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.seed_agentless(folder, cx));
        }
        self.chat_changed(pane, window, cx);
        pane
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::State as Standing;

    fn entry(id: &str, kind: EntryKind) -> catalogue::Entry {
        catalogue::Entry {
            id: id.to_string(),
            name: id.to_string(),
            kind,
            command: vec![id.to_string()],
            how_to_install: Vec::new(),
            homepage: String::new(),
            auth: Vec::new(),
            notes: String::new(),
            cwd: None,
            needs: id.to_string(),
            own: false,
        }
    }

    fn saved(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter().map(|(project, agent)| (project.to_string(), agent.to_string())).collect()
    }

    #[test]
    fn the_last_agent_of_a_project_is_the_one_noted_there_and_the_latest_is_first() {
        let mut last = LastAgents::default();
        assert_eq!(last.of(Path::new("/work/a")), None);
        assert!(last.note(Path::new("/work/a"), "codex"));
        assert!(last.note(Path::new("/work/b"), "gemini-cli"));
        assert_eq!(last.of(Path::new("/work/a")), Some("codex"));
        assert_eq!(last.of(Path::new("/work/b")), Some("gemini-cli"));
        assert_eq!(last.saved(), saved(&[("/work/b", "gemini-cli"), ("/work/a", "codex")]), "the latest is first");
        // The same word again is no change; another agent in the same project takes the place, and the project moves to the front.
        assert!(!last.note(Path::new("/work/b"), "gemini-cli"));
        assert!(last.note(Path::new("/work/a"), "claude-code"));
        assert_eq!(last.saved(), saved(&[("/work/a", "claude-code"), ("/work/b", "gemini-cli")]));
        assert_eq!(last.of(Path::new("/work/c")), None, "a project that was never noted has none");
    }

    #[test]
    fn what_is_kept_is_read_back_whole_and_a_hand_written_file_is_taken_as_it_is_read_elsewhere() {
        let kept = saved(&[("/work/a", "codex"), ("/work/b", "claude-code"), ("/work/a", "gemini-cli"), ("", "codex"), ("/work/c", "  ")]);
        let last = LastAgents::from_saved(&kept);
        assert_eq!(last.saved(), saved(&[("/work/a", "codex"), ("/work/b", "claude-code")]), "the first row of a project, none with no project or no agent");
        assert_eq!(LastAgents::from_saved(&last.saved()), last, "and saving it and reading it again changes nothing");
        let many: Vec<(String, String)> = (0..MOST + 25).map(|n| (format!("/p/{n}"), "codex".to_string())).collect();
        assert_eq!(LastAgents::from_saved(&many).saved().len(), MOST, "no more are kept than the memory holds");
    }

    #[test]
    fn a_project_with_a_hostile_name_is_kept_and_found_as_it_is() {
        let mut last = LastAgents::default();
        for name in ["", " ", "/", "/a b/\u{1f600}", "/\u{202e}evil/\u{0}x", "\u{2764}\u{fe0f}"] {
            let project = Path::new(name);
            let changed = last.note(project, "codex");
            assert_eq!(changed, !name.is_empty(), "{name:?}");
            if changed {
                assert_eq!(last.of(project), Some("codex"), "{name:?}");
            }
        }
        assert!(!last.note(Path::new("/work"), ""), "an agent with no name is not noted");
        assert!(!last.note(Path::new("/work"), "   "), "nor one of spaces");
        assert_eq!(last.of(Path::new("/work")), None);
    }

    fn standing_of<'a>(states: &'a [(&'a str, Standing)]) -> impl Fn(&catalogue::Entry) -> Standing + 'a {
        move |entry| states.iter().find(|(id, _)| *id == entry.id).map(|(_, state)| state.clone()).unwrap_or(Standing::NotFound)
    }

    #[test]
    fn a_new_thread_takes_the_last_agent_of_the_project_else_the_default_else_the_first_that_is_ready() {
        let entries = [entry("claude-code", EntryKind::Acp), entry("codex", EntryKind::Acp), entry("gemini-cli", EntryKind::Acp)];
        let states = [("claude-code", Standing::Found), ("codex", Standing::Ready), ("gemini-cli", Standing::Found)];
        let state_of = standing_of(&states);
        let plain = Config::default();
        let named = Config { default_chat_agent: Some("Gemini-CLI".into()), ..Config::default() };
        let id = |chosen: Option<&catalogue::Entry>| chosen.map(|entry| entry.id.clone());
        // Nothing noted: the config's agent, else the one that is ready.
        assert_eq!(id(agent_for_new_thread(&entries, &named, None, &state_of)), Some("gemini-cli".to_string()));
        assert_eq!(id(agent_for_new_thread(&entries, &plain, None, &state_of)), Some("codex".to_string()), "the first that is ready");
        // Noted in this project: it wins over the config's, and over the ready one.
        assert_eq!(id(agent_for_new_thread(&entries, &named, Some("claude-code"), &state_of)), Some("claude-code".to_string()));
        assert_eq!(id(agent_for_new_thread(&entries, &plain, Some("claude-code"), &state_of)), Some("claude-code".to_string()));
        // Noted, and gone since (not in the catalogue, or its program is not found any more): the rule goes on as if nothing was noted.
        assert_eq!(id(agent_for_new_thread(&entries, &named, Some("aider"), &state_of)), Some("gemini-cli".to_string()));
        let gone = [("claude-code", Standing::NotFound), ("codex", Standing::Ready), ("gemini-cli", Standing::Found)];
        assert_eq!(id(agent_for_new_thread(&entries, &plain, Some("claude-code"), &standing_of(&gone))), Some("codex".to_string()));
        // An empty word is no word.
        assert_eq!(id(agent_for_new_thread(&entries, &plain, Some("  "), &state_of)), Some("codex".to_string()));
    }

    #[test]
    fn an_agent_with_only_its_own_screen_is_never_the_one_for_a_thread_and_with_none_found_there_is_none() {
        let entries = [entry("aider", EntryKind::TerminalOnly), entry("codex", EntryKind::Acp)];
        let all = [("aider", Standing::Ready), ("codex", Standing::NotFound)];
        let state_of = standing_of(&all);
        let config = Config::default();
        assert!(agent_for_new_thread(&entries, &config, Some("aider"), &state_of).is_none(), "a screen-only agent is no Thread's, even if it was noted");
        assert!(agent_for_new_thread(&entries, &config, None, &state_of).is_none(), "and with none that can be started there is none");
        assert!(agent_for_new_thread(&[], &config, Some("codex"), &state_of).is_none(), "an empty catalogue has none");
    }
}
