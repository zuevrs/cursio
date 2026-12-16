//! What a turn did in git, as a row of the Thread (`b2072`, N17): the commits that the branch got while the turn went on, what they changed, and the
//! pull request of the branch once it has one. The window makes it (`workspace/git_bar/turn_card.rs`: from what HEAD's log says, never from the words of the
//! agent's own commands, so it is the same whoever committed and however the agent worded it) and keeps it up to date; it is no part of the agent's
//! own session, so a Thread that is loaded from the agent's file has none and a Thread that is kept for later keeps none (`chat_kept`).
//!
//! The row is `Item::Git` and holds a `GitRow`, so that the next line of git that the Thread learns (when the checks of the pull request end) is one more
//! kind of it and not one more kind of item.

use super::*;
use crate::gitops::turn::{Made, Turn};

/// How a pull request stands, as the card says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PullState {
    Open,
    Draft,
    Merged,
    Closed,
}

impl PullState {
    /// The word of the dump that scripts read (not the window's: that one is translated, `chat_ui::git_turn_card::pull_word`).
    pub fn key(self) -> &'static str {
        match self {
            PullState::Open => "open",
            PullState::Draft => "draft",
            PullState::Merged => "merged",
            PullState::Closed => "closed",
        }
    }
}

/// The pull request of the branch, as GitHub last said (the window's poll of the folder, `ship`, is where it is read).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub state: PullState,
    pub url: String,
}

/// What a turn did in git: the folder, the branch it ended on, the commits it made (newest first, with what each changed and what they changed together),
/// and what the window knows since of what became of them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GitCard {
    /// The folder of the project, as the window knows it: where the commits were made.
    pub root: String,
    /// The branch HEAD was on when the turn ended; none where it was on no branch.
    pub branch: Option<String>,
    pub turn: Turn,
    /// The pull request of the branch, while its head is a commit of this card.
    pub pull: Option<Pull>,
    /// A push of the window's own (the line over the field) is going on for the branch.
    pub pushing: bool,
    /// The push of the window's own that was refused, in the first line of what it said.
    pub rejected: Option<String>,
}

/// How the checks of a pull request ended, as one quiet line of the Thread (`b2073`, N18): the pull request, the commit its checks ran at, how many checks it has
/// and how many of them failed. The window makes it when the poll of the folder says that the checks of a pull request whose head is a commit of a card of
/// this Thread are done (`workspace/git_bar/turn_card.rs`), once for each (pull request, commit, outcome).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CiLine {
    /// The folder of the project, as the window knows it.
    pub root: String,
    pub number: u64,
    /// The commit that the pull request stood at when its checks ended, in the seven letters that a hash is said in.
    pub sha: String,
    /// How many checks it has, and how many of them failed or were cancelled (none where all passed).
    pub total: usize,
    pub failed: usize,
    /// When the window saw them end, in milliseconds since 1970: the time at the right of the line.
    pub at: u64,
    /// The setting that hides these lines is off (`ChatLog::hide_ci`): the line stays where it is, as a row of no height.
    pub hidden: bool,
}

impl CiLine {
    /// Whether all the checks passed.
    pub fn passed(&self) -> bool {
        self.failed == 0
    }

    /// The line says the same of the same checks: the same pull request at the same commit, and the same outcome. The time is no part of it.
    pub fn same_as(&self, other: &CiLine) -> bool {
        self.root == other.root && self.number == other.number && self.sha == other.sha && self.passed() == other.passed()
    }
}

/// Another agent was at work in the folder while the turn went on: the window sees which panes are at work and in which folder (`workspace/git_bar/company.rs`), and puts this under the end of the turn.
/// The turn is whatever changed in the folder meanwhile, so the files of that other agent are among its files; an undo of the turn asks before it puts back a file that this agent did not edit
/// itself (`chat_ui/undo.rs`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Company {
    /// What the other agents are called, as their panes said it.
    pub others: Vec<String>,
}

/// A line of git in the Thread.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GitRow {
    /// What a turn did.
    Turn(GitCard),
    /// How the checks of a pull request ended.
    Ci(CiLine),
    /// Another agent worked in the folder during the turn.
    Company(Company),
}

impl GitRow {
    /// One line for the dump that a script reads of the Thread (`ChatLog::describe`): what the row says, in plain words.
    pub fn dump(&self) -> String {
        match self {
            GitRow::Turn(card) => {
                let total = card.turn.commits.len() + card.turn.more;
                let head = match (total, card.newest()) {
                    (1, Some(made)) => format!("{} {}", made.short, made.subject),
                    _ => format!("{total} commits"),
                };
                let files = card.turn.files;
                let mut out = format!("git commit: {head} ({files} file{} +{} -{})", if files == 1 { "" } else { "s" }, card.turn.added, card.turn.removed);
                if let Some(pull) = &card.pull {
                    out.push_str(&format!(" [pull #{} {}]", pull.number, pull.state.key()));
                }
                if card.pushing {
                    out.push_str(" [pushing]");
                }
                if let Some(why) = &card.rejected {
                    out.push_str(&format!(" [push rejected: {why}]"));
                }
                out
            }
            GitRow::Ci(line) => format!(
                "git ci: #{} {} at {}, {} of {} checks failed{}",
                line.number,
                if line.passed() { "green" } else { "failing" },
                line.sha,
                line.failed,
                line.total,
                if line.hidden { " [hidden]" } else { "" }
            ),
            GitRow::Company(company) => format!("git shared folder: {}", company.others.join(", ")),
        }
    }
}

impl GitCard {
    /// The newest commit of the card, which the pull request's head and a push are held against.
    pub fn newest(&self) -> Option<&Made> {
        self.turn.commits.first()
    }

    /// The card has this commit among those it lists.
    pub fn has(&self, oid: &str) -> bool {
        self.turn.commits.iter().any(|made| made.oid == oid)
    }
}

impl ChatLog {
    /// Puts the row under the end of the turn whose footer is at `footer`, after what already stands under that footer (the checkpoint, an undo, an
    /// earlier line of git), so that it is under its own turn even where the next turn has begun already (a message that waited). False where there is no
    /// footer at that place (the Thread was told again from its beginning) or where the row is there already.
    pub fn put_under_turn(&mut self, footer: usize, row: GitRow) -> bool {
        if footer < self.history || !matches!(self.items.get(footer), Some(Item::Footer { .. })) {
            return false;
        }
        let mut at = footer + 1;
        while matches!(self.items.get(at), Some(Item::Checkpoint { .. } | Item::Undone { .. } | Item::Git(_))) {
            at += 1;
        }
        if self.items[footer + 1..at].iter().any(|item| matches!(item, Item::Git(found) if **found == row)) {
            return false;
        }
        // Too late where a turn after this one has ended as well: the places that rows are kept by would all move. (A turn that has only begun, a
        // message that waited and was taken up, is the usual case, and it is fine.)
        if self.items[at..].iter().any(|item| matches!(item, Item::Footer { .. })) {
            return false;
        }
        // A row put in among older ones moves the ones after it: where the end of an earlier agent's words is at or after it, that run is one longer,
        // and a message that was steered into the turn that goes on stands one place further down.
        for (end, _) in &mut self.voices {
            if *end >= at {
                *end += 1;
            }
        }
        for (row, _) in &mut self.steered {
            if *row >= at {
                *row += 1;
            }
        }
        self.told += 1;
        self.touch(at);
        self.items.insert(at, Item::Git(Box::new(row)));
        true
    }

    /// Changes the cards of what turns did in git, in place, from the newest on: `change` is given each card and whether it is the newest of its folder, and
    /// says whether it changed it. True where one was changed.
    pub fn git_cards_edit(&mut self, mut change: impl FnMut(&mut GitCard, bool) -> bool) -> bool {
        let mut changed = false;
        let mut seen: Vec<String> = Vec::new();
        for at in (0..self.items.len()).rev() {
            // A card is given to `change` as a copy and put back where it differs. The rows remember each place that they hand out to be changed, and the window asks every card for news
            // at each frame while a turn goes on under a pull request: handing out the rows themselves would tell every reader of them (the find that is reading, the list) that the
            // whole Thread changed, each time, though no row did.
            let (edited, did) = {
                let Item::Git(row) = &self.items[at] else { continue };
                let GitRow::Turn(card) = &**row else { continue };
                let newest = !seen.contains(&card.root);
                seen.push(card.root.clone());
                let mut edited = card.clone();
                let did = change(&mut edited, newest);
                ((edited != *card).then_some(edited), did)
            };
            if let Some(edited) = edited
                && let Item::Git(row) = &mut self.items[at]
                && let GitRow::Turn(card) = &mut **row
            {
                *card = edited;
            }
            if did {
                self.touch(at);
                changed = true;
            }
        }
        if changed {
            self.told += 1;
        }
        changed
    }

    /// The cards of what turns did in git, oldest first.
    pub fn git_cards(&self) -> impl Iterator<Item = &GitCard> {
        self.items.iter().filter_map(|item| match item {
            Item::Git(row) => match &**row {
                GitRow::Turn(card) => Some(card),
                GitRow::Ci(_) | GitRow::Company(_) => None,
            },
            _ => None,
        })
    }

    /// Whether another agent worked in the folder during the turn whose checkpoint row is at `checkpoint`: the line that the window put under the end of that turn says so. The rows that stand
    /// there are the turn's own (the checkpoint, an undo, the lines of git), so the walk ends at the first that is not.
    pub fn company_of(&self, checkpoint: usize) -> Option<&Company> {
        let mut at = checkpoint + 1;
        while let Some(item) = self.items.get(at) {
            match item {
                Item::Git(row) => {
                    if let GitRow::Company(company) = &**row {
                        return Some(company);
                    }
                }
                Item::Undone { .. } | Item::Checkpoint { .. } => {}
                _ => break,
            }
            at += 1;
        }
        None
    }

    /// Puts the line of how the checks of a pull request ended where what is new goes. False where the Thread has a line that says the same already (the
    /// same pull request at the same commit with the same outcome).
    pub fn put_ci(&mut self, line: CiLine) -> bool {
        let said = self.items.iter().any(|item| matches!(item, Item::Git(found) if matches!(&**found, GitRow::Ci(have) if have.same_as(&line))));
        if said {
            return false;
        }
        self.put(Item::Git(Box::new(GitRow::Ci(line))));
        true
    }

    /// Hides the lines of how checks ended, or shows them again (the setting `thread_ci_lines`): a hidden line stays where it is, as a row of no height, so that no place of
    /// the log moves. True where a line changed.
    pub fn hide_ci(&mut self, hidden: bool) -> bool {
        // The lines that are not as the setting wants them are found first, without handing the rows out to be changed: the window asks at each frame while a turn goes on under a pull
        // request, and rows that are handed out are told to every reader of them as changed from the first one, whether a line changed or not.
        let wrong: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                Item::Git(row) => matches!(&**row, GitRow::Ci(line) if line.hidden != hidden).then_some(at),
                _ => None,
            })
            .collect();
        for &at in &wrong {
            if let Item::Git(row) = &mut self.items[at]
                && let GitRow::Ci(line) = &mut **row
            {
                line.hidden = hidden;
            }
        }
        let Some(&at) = wrong.first() else { return false };
        self.told += 1;
        self.touch(at);
        true
    }

    /// Where the checkpoint of a turn goes: under its footer, before a card of what the turn made in git that was put there first (the card is made from git's
    /// own log and can be quicker than the snapshot of the files, and `Item::Checkpoint` is what stands right under a footer for every reader of the rows).
    pub(super) fn add_under_footer(&mut self, item: Item) {
        let mut at = self.tail();
        while at > 0 && matches!(self.items[at - 1], Item::Git(_)) {
            at -= 1;
        }
        self.touch(at);
        self.items.insert(at, item);
    }
}
