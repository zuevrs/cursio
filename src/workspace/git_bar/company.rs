//! Another agent at work in the folder of a turn. A turn is whatever changed in its folder while it went (`checkpoint.rs`), so two agents that work in one folder at the same time each have the
//! other's files in their turn, and an undo of one would write the other's work back to what it was. Git cannot tell whose a file is, and the edit calls of an agent tell only what it edited with
//! a tool. The window knows every pane and the folder that it works in, so it is the one that can say that another agent was there: with every frame it looks at which panes are at work, and a
//! turn that ended while another agent was at work in the same folder says so, in a quiet line under its end (`GitRow::Company`), and the undo of that turn asks before it writes back a file
//! that the agent did not edit itself (`chat_ui/undo.rs`).
//!
//! Nothing here reads a file or asks git: it is what the panes say of themselves. What it does not see: an agent that is in no pane of this window (a program in another window, another
//! computer), a turn that began and ended between two frames, and a pane in a sub-folder of a project that has no project of its own (it is not taken for one in the project's folder). The line is a
//! row of the Thread and is kept as long as the rows are; a Thread that is kept for later keeps none, as for the card of what a turn did in git.

use super::*;
use crate::chat::{Company, GitRow, Item};
use std::collections::{BTreeSet, HashMap};

/// How long the line of a turn that ended with company waits for the checkpoint of the turn to stand under its footer: a turn that made none (nothing was kept) has no undo to ask about.
const WAIT: Duration = Duration::from_secs(60);

/// One pane as the follow reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Presence {
    pub(super) id: PaneId,
    /// The folder that it works in: its project's where it has one, else the one its terminal says.
    pub(super) folder: PathBuf,
    /// A turn of it is under way (a Thread's turn is under way while it waits for an answer too).
    pub(super) working: bool,
    /// What it is called.
    pub(super) name: String,
    /// How many rows its Thread has now; a pane that is a Terminal has none.
    pub(super) rows: usize,
}

/// A turn that was seen to end with another agent at work in its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ended {
    pub(super) id: PaneId,
    /// What the other agents are called.
    pub(super) others: Vec<String>,
    /// How many rows the Thread had when the turn was first seen at work: the footer of the turn is at this row or after it.
    pub(super) began: usize,
}

/// A turn of one pane under way: its folder, who else was at work in it at the same time, and where its Thread stood when it began.
struct Turning {
    folder: PathBuf,
    others: BTreeSet<String>,
    rows: usize,
}

/// A turn that ended with company, whose line waits for what stands under its footer.
pub(super) struct Owed {
    id: PaneId,
    footer: usize,
    others: Vec<String>,
    since: Instant,
}

/// The turns that are under way and what is owed to the ones that ended.
#[derive(Default)]
pub(in crate::workspace) struct Tracker {
    turns: HashMap<PaneId, Turning>,
    owed: Vec<Owed>,
}

impl Tracker {
    /// Looks at the panes as they are now. A turn is followed from the frame that sees its pane at work to the one that sees it at rest; the agents that were at work in the same folder at a
    /// frame in between are the company of the turn, whenever each of them began and ended. Returns the turns that ended since the last look with company.
    pub(super) fn follow(&mut self, panes: &[Presence]) -> Vec<Ended> {
        let mut ended = Vec::new();
        self.turns.retain(|id, turning| {
            if panes.iter().any(|pane| pane.id == *id && pane.working) {
                return true;
            }
            if !turning.others.is_empty() {
                ended.push(Ended { id: *id, others: turning.others.iter().cloned().collect(), began: turning.rows });
            }
            false
        });
        let working: Vec<&Presence> = panes.iter().filter(|pane| pane.working).collect();
        for pane in &working {
            let turning = self.turns.entry(pane.id).or_insert_with(|| Turning { folder: pane.folder.clone(), others: BTreeSet::new(), rows: pane.rows });
            if turning.folder != pane.folder {
                // It went to another folder in the middle of its turn: who was at work in the other one is not the company of this one.
                *turning = Turning { folder: pane.folder.clone(), others: BTreeSet::new(), rows: pane.rows };
            }
            for other in working.iter().filter(|other| other.id != pane.id && other.folder == pane.folder) {
                turning.others.insert(other.name.clone());
            }
        }
        ended.sort_by_key(|ended| ended.id);
        ended
    }

    /// Nothing is followed and nothing is owed: a frame of a window with one pane has nothing to look at.
    pub(super) fn is_idle(&self) -> bool {
        self.turns.is_empty() && self.owed.is_empty()
    }
}

impl Workspace {
    /// What each pane that could be an agent is doing and where, as the follow reads it. A Thread is at work for as long as its turn goes on; an agent in a terminal is at work as its hooks
    /// say, or as its screen does where it says nothing (the rail's own reading, `read_agents`).
    fn company_presence(&self, cx: &gpui_kit::App) -> Vec<Presence> {
        let mut out = Vec::new();
        for (id, pane) in &self.panes {
            if pane.page {
                continue;
            }
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                continue;
            }
            let folder = pane
                .project
                .as_ref()
                .map(|found| found.worktree().to_path_buf())
                .or_else(|| terminal.folder().filter(|folder| !folder.trim().is_empty()).map(PathBuf::from));
            let Some(folder) = folder else { continue };
            let status = terminal.status.as_ref();
            let (working, name, rows) = match terminal.chat() {
                Some(log) => (log.working.is_some() && !log.over, log.who.clone(), log.items.len()),
                None => {
                    let working = match status {
                        Some(status) => status.state == AgentState::Working,
                        None => terminal.tsp().is_running() || pane.seen == Some(Seen::Working),
                    };
                    let name = status.and_then(|status| tabs::non_empty(status.agent.as_deref())).or(terminal.process.as_deref()).unwrap_or("agent");
                    (working, name.to_string(), 0)
                }
            };
            out.push(Presence { id: *id, folder, working, name, rows });
        }
        out
    }

    /// Called with every frame (by `branch_follow`): sees which panes are at work and where, and puts the line of the turns that ended with company under their ends.
    pub(in crate::workspace) fn company_follow(&mut self, cx: &mut Context<Self>) {
        // A window test says that the follows are wanted (as for the polls of `git_bar_follow`): the panes of the others are as they were.
        #[cfg(test)]
        if !self.files.card.ship.branches_on {
            return;
        }
        // What is on another computer is another computer's folders.
        if self.machine.is_some() {
            return;
        }
        if self.panes.len() < 2 && self.files.card.ship.bars.company.is_idle() {
            return;
        }
        let present = self.company_presence(cx);
        for ended in self.files.card.ship.bars.company.follow(&present) {
            // Only a Thread has a line to put it under: the end of its turn is the last footer, which this turn's own rows begin at or before.
            let footer = self
                .panes
                .get(&ended.id)
                .and_then(|pane| pane.terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))))
                .filter(|footer| *footer >= ended.began);
            if let Some(footer) = footer {
                self.files.card.ship.bars.company.owed.push(Owed { id: ended.id, footer, others: ended.others, since: Instant::now() });
            }
        }
        self.company_put(cx);
    }

    /// The lines that are owed go under the end of their turns once the checkpoint of the turn stands there, and only for a turn that changed files: a turn that changed none has no undo.
    fn company_put(&mut self, cx: &mut Context<Self>) {
        let owed = std::mem::take(&mut self.files.card.ship.bars.company.owed);
        let mut waiting = Vec::new();
        for owing in owed {
            let Some(terminal) = self.panes.get(&owing.id).map(|pane| pane.terminal.clone()) else { continue };
            let when = terminal.read(cx).chat().map_or(Due::Never, |log| due(&log.items, owing.footer));
            match when {
                Due::Now => {
                    let row = GitRow::Company(Company { others: owing.others.clone() });
                    terminal.update(cx, |terminal, cx| terminal.chat_put_under_turn(owing.footer, row, cx));
                }
                Due::Later if owing.since.elapsed() < WAIT => waiting.push(owing),
                Due::Later | Due::Never => {}
            }
        }
        self.files.card.ship.bars.company.owed.extend(waiting);
    }
}

/// Whether the line of a turn that ended with company can be put under it now.
#[derive(Debug, PartialEq, Eq)]
enum Due {
    /// The checkpoint of the turn stands under its footer, and the turn changed files.
    Now,
    /// The footer stands and the checkpoint has not come yet.
    Later,
    /// There is no footer there (the Thread was told again), or the turn changed no file and has no undo to ask about.
    Never,
}

fn due(items: &[Item], footer: usize) -> Due {
    if !matches!(items.get(footer), Some(Item::Footer { .. })) {
        return Due::Never;
    }
    match items.get(footer + 1) {
        Some(Item::Checkpoint { files, .. }) if *files > 0 => Due::Now,
        Some(Item::Checkpoint { .. }) => Due::Never,
        _ => Due::Later,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(id: PaneId, folder: &str, working: bool, name: &str) -> Presence {
        Presence { id, folder: PathBuf::from(folder), working, name: name.to_string(), rows: 4 }
    }

    fn footer() -> Item {
        Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }
    }

    fn checkpoint(files: usize) -> Item {
        Item::Checkpoint { turn: 1, scope: "s".into(), root: "/r".into(), files }
    }

    #[test]
    fn the_line_waits_for_the_checkpoint_of_its_turn_and_is_dropped_where_the_turn_has_no_undo() {
        assert_eq!(due(&[checkpoint(1), footer(), checkpoint(2)], 1), Due::Now);
        assert_eq!(due(&[checkpoint(1), footer()], 1), Due::Later, "the checkpoint is made after the end, and has not come");
        assert_eq!(due(&[checkpoint(1), footer(), checkpoint(0)], 1), Due::Never, "a turn that changed no file has nothing to undo");
        assert_eq!(due(&[checkpoint(1), footer(), checkpoint(2)], 0), Due::Never, "a row that is no footer is no end of a turn");
        assert_eq!(due(&[footer()], 5), Due::Never, "nor is a place that is not there");
    }

    #[test]
    fn two_agents_at_work_in_one_folder_at_once_are_each_the_company_of_the_other() {
        let mut tracker = Tracker::default();
        assert!(tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/p", false, "Claude Code")]).is_empty());
        // The second begins its turn while the first is still at work.
        assert!(tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/p", true, "Claude Code")]).is_empty());
        // The first ends: it had company, and the second still goes on.
        let ended = tracker.follow(&[pane(1, "/p", false, "Codex"), pane(2, "/p", true, "Claude Code")]);
        assert_eq!(ended, [Ended { id: 1, others: vec!["Claude Code".to_string()], began: 4 }]);
        // The second ends: the first was at work for a part of its turn, and that is company too.
        let ended = tracker.follow(&[pane(1, "/p", false, "Codex"), pane(2, "/p", false, "Claude Code")]);
        assert_eq!(ended, [Ended { id: 2, others: vec!["Codex".to_string()], began: 4 }]);
        assert!(tracker.is_idle(), "nothing is followed once both are at rest");
    }

    #[test]
    fn turns_that_follow_each_other_in_a_folder_or_go_on_in_two_folders_have_no_company() {
        let mut tracker = Tracker::default();
        // In one folder, one after the other.
        assert!(tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/p", false, "Claude Code")]).is_empty());
        assert!(tracker.follow(&[pane(1, "/p", false, "Codex"), pane(2, "/p", false, "Claude Code")]).is_empty());
        assert!(tracker.follow(&[pane(1, "/p", false, "Codex"), pane(2, "/p", true, "Claude Code")]).is_empty());
        assert!(tracker.follow(&[pane(1, "/p", false, "Codex"), pane(2, "/p", false, "Claude Code")]).is_empty());
        // At once, in two folders.
        assert!(tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/q", true, "Claude Code")]).is_empty());
        assert!(tracker.follow(&[pane(1, "/p", false, "Codex"), pane(2, "/q", false, "Claude Code")]).is_empty());
        assert!(tracker.is_idle());
    }

    #[test]
    fn a_pane_that_goes_to_another_folder_in_its_turn_keeps_only_the_company_of_the_folder_it_is_in() {
        let mut tracker = Tracker::default();
        tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/p", true, "Claude Code")]);
        // The first moves to another folder, where nobody else is, and ends there.
        tracker.follow(&[pane(1, "/q", true, "Codex"), pane(2, "/p", true, "Claude Code")]);
        let ended = tracker.follow(&[pane(1, "/q", false, "Codex"), pane(2, "/p", true, "Claude Code")]);
        assert!(ended.is_empty(), "who it met in the folder it left is not the company of the one it ended in: {ended:?}");
    }

    #[test]
    fn a_pane_that_is_gone_ends_its_turn_and_three_in_a_folder_are_all_named() {
        let mut tracker = Tracker::default();
        tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/p", true, "Claude Code"), pane(3, "/p", true, "Cursor")]);
        // The pane of the third is closed: its turn is over, with the other two as its company.
        let ended = tracker.follow(&[pane(1, "/p", true, "Codex"), pane(2, "/p", true, "Claude Code")]);
        assert_eq!(ended, [Ended { id: 3, others: vec!["Claude Code".to_string(), "Codex".to_string()], began: 4 }]);
    }
}
