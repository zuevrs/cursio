//! Where the Thread works, `folder > branch`, and how the pull request of the branch stands: the facts that the pane's head says in its quiet line, and the door to the Branch view that
//! the words are (`ChatView::where_door_of`, read by the window where it draws the head).
//!
//! What it says is the window's to know (it reads git and GitHub for the folder of the pane), so the window hands the Thread two sources to ask, as it does for the door of the head
//! (`set_door_source`): the one that says where the folder stands NOW (`set_where_source`: the branch it is on, and whether it is a linked Worktree) and the one that says how the
//! branch's pull request stands (`set_branch_source`).

use super::*;
use std::rc::Rc;

/// How a branch stands, as the colour of a dot: waiting for something (amber), done (green), failing (red), or nothing worth a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchTone {
    Waiting,
    Done,
    Danger,
    Quiet,
}

/// What the pull request of the branch says: its words, and the dot it has (the offer to make a pull request has none: it is not a state yet).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchChip {
    pub words: String,
    pub tone: Option<BranchTone>,
}

/// How the window answers for the pull request of one pane's branch: what it says now, or none where there is nothing to say (no repository, no `gh`, no
/// remote, nothing asked of GitHub yet).
pub type BranchSource = Rc<dyn Fn(&App) -> Option<BranchChip>>;

/// Where the folder of a pane stands now, as the window last read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WhereNow {
    /// The branch the folder is on, or the first letters of the commit where it is on none; none where the folder is no repository.
    pub branch: Option<String>,
    /// The folder is a linked worktree of its project.
    pub worktree: bool,
}

/// How the window answers where the folder of one pane stands now: none where it does not know the pane.
pub type WhereSource = Rc<dyn Fn(&App) -> Option<WhereNow>>;

/// How the window says that a switch of branch stopped halfway in the folder of this pane (b381): the words that say why a commit does nothing, or none. The
/// pill that offers a commit over the field is off while there are some.
pub type HalfwaySource = Rc<dyn Fn(&App) -> Option<String>>;

/// How the window says that a switch of branch is running in the folder of this pane now (b3413): the chip that says the branch pulses while it does.
pub type SwitchingSource = Rc<dyn Fn(&App) -> bool>;

/// How the window says which branch a person picked as the base of the branch of this Thread's folder in the branch view: none where nothing was picked, and the usual base stands.
pub type BaseSource = Rc<dyn Fn(&App) -> Option<String>>;

/// What the pills keep for the chain: where to ask, and where to ask whether a switch stopped halfway.
#[derive(Default)]
pub(super) struct BranchHold {
    source: Option<BranchSource>,
    halfway: Option<HalfwaySource>,
    place: Option<WhereSource>,
    switching: Option<SwitchingSource>,
    base: Option<BaseSource>,
}

/// What the pane's head says of where its Thread works, for the words of its quiet line to be a door to the Branch view.
#[derive(Clone, Debug)]
pub struct WhereDoor {
    /// The whole path of the folder, the first line of the tip.
    pub path: String,
    /// The rest of the tip: where it runs, the branch, how its pull request stands, and the folders that were given besides.
    pub more: String,
    /// The dot of the pull request, where it has one.
    pub tone: Option<BranchTone>,
    /// Whether there is a branch or a Worktree to look at: only then a press shows the Branch view.
    pub opens: bool,
    /// A switch of branch is running in the folder now.
    pub busy: bool,
    /// The lines that this Thread put in and took out and that no commit was asked for: the numbers of the offer to commit, said beside the branch. None while it changed none.
    pub lines: Option<(usize, usize)>,
}

/// The colour of the dot for a tone. `waiting` and `done` are the tokens for dots; a failing check is the red that the chip in the head
/// of the panel has always had.
pub fn branch_dot(tone: BranchTone, theme: Theme) -> gpui_kit::Hsla {
    match tone {
        BranchTone::Waiting => theme.waiting,
        BranchTone::Done => theme.done,
        BranchTone::Danger => theme.danger,
        BranchTone::Quiet => theme.text_faint,
    }
}

// ---- the chain as data

/// The most letters of each part that the chain keeps: a longer name is cut between whole clusters with an ellipsis (`graphemes::head`), and the tip has all of it.
const COMPUTER_MOST: usize = 16;
const FOLDER_MOST: usize = 24;
const BRANCH_MOST: usize = 32;

/// What the chain is made from, as the window and the Thread told it.
pub(super) struct ChainFacts<'a> {
    /// The folder the Thread works in as the head says it (`~/work/alpha`); empty where the Thread has none.
    pub path: &'a str,
    /// The name of the Computer the Thread runs on, or none for this Mac.
    pub computer: Option<&'a str>,
    /// What this Mac is called, for the tip of a Thread that runs here.
    pub this_mac: &'a str,
    pub now: Option<&'a WhereNow>,
    /// How the pull request of the branch stands.
    pub pull_request: Option<&'a BranchChip>,
    /// The agent of the Thread worked on another branch of the folder and has not worked on this one (`Record::unworked`): the tip says so.
    pub unworked: bool,
}

/// What the tip says of a branch that the agent has not worked on (Cursor's status bar says it in the segment of the branch): one part more, the last of the tip.
pub(super) const UNWORKED: &str = tr_const!("The agent hasn't worked on this branch yet");

/// The third part of the chain: where the Thread's work is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Third {
    Branch(String),
    /// A linked worktree says `Worktree` where the branch would be: its branch is its own, and the tip has it.
    Worktree,
}

/// What the chain says: `Computer > folder > branch`, each part cut to what it may be, and what the tip says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chain {
    pub computer: Option<String>,
    pub folder: String,
    pub third: Option<Third>,
    /// The dot of the pull request, where there is one.
    pub tone: Option<BranchTone>,
    /// The tip: the whole path first, then the computer, when the folder was made (a folder made for a Thread with no project), the branch as it is called, how the pull request stands and,
    /// where the agent has not worked on the branch, `UNWORKED`.
    pub path: String,
    pub more: String,
    /// A press has a repository to show (the Branch view): a folder that is no repository is a label.
    pub opens: bool,
}

impl Chain {
    /// The parts as the words that a person reads, with `>` between them.
    #[cfg(test)]
    pub(super) fn words(&self) -> String {
        let third = self.third.as_ref().map(|third| match third {
            Third::Branch(branch) => branch.clone(),
            Third::Worktree => "Worktree".to_string(),
        });
        self.computer.iter().cloned().chain(Some(self.folder.clone())).chain(third).collect::<Vec<_>>().join(" > ")
    }
}

/// `words` cut to `most` letters between whole clusters, with an ellipsis where it was cut.
fn cut(words: &str, most: usize) -> String {
    chat_options::short(words, most)
}

/// The chain for what is known of the Thread, or none where it works in no folder.
pub(super) fn chain(facts: &ChainFacts) -> Option<Chain> {
    let path = facts.path.trim();
    let folder = newroom::folder_of(path);
    if path.is_empty() || folder.is_empty() {
        return None;
    }
    let computer = facts.computer.map(str::trim).filter(|name| !name.is_empty());
    let now = facts.now.cloned().unwrap_or_default();
    let named = now.branch.as_deref().map(str::trim).filter(|branch| !branch.is_empty());
    let third = if now.worktree {
        Some(Third::Worktree)
    } else {
        named.map(|branch| Third::Branch(cut(branch, BRANCH_MOST)))
    };
    let mut more = Vec::new();
    more.push(crate::this_computer::on(computer.unwrap_or(facts.this_mac)));
    // The chip says two words for the folder that was made for a Thread with no project, and its name on the disk is a date and an id: the tip says the date (`thread_scratch::display_name`).
    if let Some(made) = crate::thread_scratch::made_words_of_shown(path) {
        more.push(tr_f!("Folder made {when}", when = made));
    }
    if let Some(branch) = named {
        more.push(if now.worktree { tr_f!("Worktree on {branch}", branch = branch) } else { tr_f!("Branch {branch}", branch = branch) });
    } else if now.worktree {
        more.push(tr!("Worktree").to_string());
    }
    if let Some(pull_request) = facts.pull_request {
        more.push(pull_request.words.clone());
    }
    // A branch is what it is said of: a folder that stands on none, and a Worktree whose branch is its own, have nothing to add it to.
    if facts.unworked && named.is_some() && !now.worktree {
        more.push(tr!(UNWORKED).to_string());
    }
    Some(Chain {
        computer: computer.map(|name| cut(name, COMPUTER_MOST)),
        folder: cut(&folder, FOLDER_MOST),
        third,
        tone: facts.pull_request.and_then(|chip| chip.tone),
        path: path.to_string(),
        more: more.join(" \u{b7} "),
        opens: named.is_some() || now.worktree,
    })
}

impl ChatView {
    /// The window tells how to ask where the folder of this Thread stands now. A Thread that was never told has no chain, as the chip over the field never stood with no source to ask.
    pub fn set_where_source(&mut self, source: WhereSource) {
        self.pills.branch.place = Some(source);
    }

    /// Where the folder stands now, for the places that look at it without drawing it (the chain, the notice, a script, a test).
    pub fn where_now(&self, cx: &App) -> Option<WhereNow> {
        self.pills.branch.place.as_ref().and_then(|source| source(cx))
    }

    /// The window tells how to ask for the pull request of this Thread's branch. Without it the chain has no dot.
    pub fn set_branch_source(&mut self, source: BranchSource) {
        self.pills.branch.source = Some(source);
    }

    /// The window tells how to ask whether a switch of branch stopped halfway in this Thread's folder. Without it nothing is.
    pub fn set_halfway_source(&mut self, source: HalfwaySource) {
        self.pills.branch.halfway = Some(source);
    }

    /// The window tells how to ask whether a switch of branch is running in this Thread's folder. Without it the chip never pulses.
    pub fn set_switching_source(&mut self, source: SwitchingSource) {
        self.pills.branch.switching = Some(source);
    }

    /// The window tells how to ask which branch the person picked as the base in the branch view of this Thread's folder. Without it the changes of the branch are read against the usual base.
    pub fn set_base_source(&mut self, source: BaseSource) {
        self.pills.branch.base = Some(source);
    }

    /// The branch that the person picked as the base in the branch view, where one was picked: what the changes of the branch are read against, as that view reads them.
    pub(super) fn picked_base(&self, cx: &App) -> Option<String> {
        self.pills.branch.base.as_ref().and_then(|source| source(cx))
    }

    /// Whether a switch of branch is running in this Thread's folder now.
    #[cfg(test)]
    fn switching_now(&self, cx: &App) -> bool {
        self.pills.branch.switching.as_ref().is_some_and(|source| source(cx))
    }

    /// Why a commit does nothing now, in the words of a tooltip, while a switch of branch stands halfway in the folder; none when none does.
    pub fn halfway_now(&self, cx: &App) -> Option<String> {
        self.pills.branch.halfway.as_ref().and_then(|source| source(cx))
    }

    /// What the pull request of the branch says now, for the places that look at it without drawing it (a test).
    #[cfg(test)]
    pub fn branch_chip_now(&self, cx: &App) -> Option<BranchChip> {
        self.pills.branch.source.as_ref().and_then(|source| source(cx))
    }

    /// The folder of this Thread as the head says it, empty where it has none.
    pub(super) fn where_path(&self, cx: &App) -> String {
        let terminal = self.terminal.read(cx);
        let said = terminal.chat().map(|log| log.cwd.clone()).unwrap_or_default();
        let full = if said.is_empty() { self.agent_root(cx).map(|root| root.to_string_lossy().into_owned()).unwrap_or_default() } else { said };
        let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok());
        newroom::shown_path(&full, home.as_deref())
    }

    /// The chain for this Thread now, or none where it has none: the Thread works in no folder, or the window says nothing of where it works.
    #[cfg(test)]
    pub(super) fn where_chain(&self, cx: &App) -> Option<Chain> {
        self.pills.branch.place.as_ref()?;
        self.where_chain_of(self.where_now(cx), self.branch_chip_now(cx), cx)
    }

    /// The same chain for facts that the caller holds already: the window is not asked from inside its own draw.
    fn where_chain_of(&self, now: Option<WhereNow>, pull_request: Option<BranchChip>, cx: &App) -> Option<Chain> {
        self.pills.branch.place.as_ref()?;
        let path = self.where_path(cx);
        let unworked = self.memory.branch.unworked(now.as_ref());
        let mut found = chain(&ChainFacts { path: &path, computer: self.machine.as_deref(), this_mac: &self.this_mac, now: now.as_ref(), pull_request: pull_request.as_ref(), unworked })?;
        // The folders that the Thread was started with besides its own (`Add folder…`) are named in the tip, after the rest of it: they belong to this Thread and go with it (`given_folders.rs`).
        if let Some(also) = crate::given_folders::tip_words(&self.terminal.read(cx).given_folders) {
            found.more = format!("{} \u{b7} {also}", found.more);
        }
        // The folders of its Project that the agent has, or was held back from and why, as its engine told them (`project_folders::words`): never what a setting says.
        for sentence in self.terminal.read(cx).project_folder_words() {
            found.more = format!("{} \u{b7} {sentence}", found.more);
        }
        Some(found)
    }

    /// What the head of the pane says of where this Thread works now, or none where it has nothing to say (`where_chain`).
    #[cfg(test)]
    pub fn where_door(&self, cx: &App) -> Option<WhereDoor> {
        self.where_door_of(self.where_now(cx), self.branch_chip_now(cx), self.switching_now(cx), cx)
    }

    /// The same, for the window while it draws the head: it holds these facts itself (`Workspace::where_of`, `branch_chip_of`, `switching_in`) and cannot be read from the sources of the
    /// Thread while it is being drawn.
    pub fn where_door_of(&self, now: Option<WhereNow>, pull_request: Option<BranchChip>, switching: bool, cx: &App) -> Option<WhereDoor> {
        let chain = self.where_chain_of(now, pull_request, cx)?;
        Some(WhereDoor { path: chain.path, more: chain.more, tone: chain.tone, opens: chain.opens, busy: switching, lines: self.pills.lines() })
    }

    /// The tip of the chain as the Thread has it now: what it says of where the work runs (`On Studio` for a Thread on this Mac that the settings gave a name). A tip is no box, so a window test of
    /// the workspace reads it here.
    #[cfg(test)]
    pub(crate) fn where_tip(&self, cx: &App) -> Option<String> {
        self.where_chain(cx).map(|chain| chain.more)
    }

    /// What the chip of the chain calls the folder of this Thread now, read where a window test of the workspace has no box to look at.
    #[cfg(test)]
    pub(crate) fn where_folder(&self, cx: &App) -> Option<String> {
        self.where_chain(cx).map(|chain| chain.folder)
    }
}
