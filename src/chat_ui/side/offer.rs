//! Whether a Thread may be asked something on the side now, and what would start the side. The doors (the palette's command, the pane menu's row,
//! the key) ask here, so that all of them are shown, hidden and refused for the same reasons.

use super::line;
use crate::chat::{ChatLog, Item};
use crate::vendors::side::SideWay;
use crate::vendors::{self, VendorSpec};
use std::path::{Path, PathBuf};

/// What the window knows of a Thread that a side is asked of.
#[derive(Clone, Copy, Default)]
pub(crate) struct Thread<'a> {
    /// What the program of the pane has told: none for a Terminal pane, or a pane that never ran a chat.
    pub log: Option<&'a ChatLog>,
    /// The line the Thread was started with (`Terminal::chat_command`).
    pub command: Option<&'a str>,
    /// The session of the agent that the Thread is in, as the agent knows it by (`Terminal::session`).
    pub session: Option<&'a str>,
    /// The folder the Thread works in, as a path of this computer's disk and only where it is there (`ChatLog::folder` that is a directory, which the window
    /// looks at: this is data and asks no disk): the side's program runs in it. None says there is none to start in (b713).
    pub folder: Option<&'a Path>,
    /// Whether the agent is on this computer: a side over a Computer is not built.
    pub local: bool,
    /// Whether the window has a way to start the pane that the side's program runs in.
    pub pane: bool,
}

/// Why a Thread has no side to offer; the command is hidden for each of these, and a script can ask which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The pane is a Terminal, or no chat has spoken in it.
    NoThread,
    /// The Thread is starting, or the session it goes back to is being told again.
    Loading,
    /// The program of the Thread ended.
    Ended,
    /// The Thread did not open (the card of a failed start is in its place).
    DidNotOpen,
    /// Nothing has been said in it: a fork of a session with no turn is a fork of nothing, and some agents refuse it.
    NothingSaid,
    /// The agent did not say it can fork a session (`Event::Forkable`), and its card does not say that a side of it may begin in a session of its own with a brief (`SideWay::seeded`). Only an
    /// agent whose card has a side is told so: asked after the card (`offer`).
    CannotFork,
    /// The agent's card names no mode in which it only reads, or the agent is not one of the cards. Asked before the fork, so that an agent that can never have a
    /// side is not told to wait for a word that it may say.
    NoWay,
    /// The Thread has no session of the agent's to fork, or it is not an id that can be typed into a line.
    NoSession,
    /// The line the Thread was started with cannot be turned into the line of a side.
    NoLine,
    /// The agent is on another computer, where a side is not built.
    Far,
    /// The window gave this Thread no way to start the side's pane.
    NoPane,
    /// The folder the Thread works in is not there (or its agent did not say one): a side that is started with none of its own is started where the server is,
    /// which is no place of the Thread's, and omp answered `cancelled` there (b713).
    NoFolder,
}

impl Why {
    /// What is said of it, for a note or a line of a script: plain, lower case, no full stop. `who` is the agent's name.
    pub(crate) fn words(self, who: &str) -> String {
        let who = if who.trim().is_empty() { tr!("this agent") } else { who.trim() };
        match self {
            Why::NoThread => tr!("there is no Thread here").to_string(),
            Why::Loading => tr!("the Thread is still opening").to_string(),
            Why::Ended => tr!("the Thread has ended").to_string(),
            Why::DidNotOpen => tr!("the Thread did not open").to_string(),
            Why::NothingSaid => tr!("nothing has been said in this Thread yet").to_string(),
            Why::CannotFork => tr_f!("{who} did not say it can fork a session", who = who),
            // The words of the tip of the agent's row in the list of agents say the same fact (`agent_list::lack_sentence`), so that a person who is refused
            // here has been told it there: what the side needs, a mode in which the agent only reads, is the card's, not a thing for a person to know.
            Why::NoWay => tr_f!("{who} has no side questions", who = who),
            Why::NoSession => tr!("this Thread has no session of the agent's to ask beside").to_string(),
            Why::NoLine => tr!("this Thread was started in a way that a side cannot follow").to_string(),
            Why::Far => tr!("a side is not built for an agent on another computer").to_string(),
            Why::NoPane => tr!("this window cannot start a side here").to_string(),
            Why::NoFolder => folder_missing_words(),
        }
    }
}

/// The words of a Thread whose folder is gone, for a side and for a review: the fact and the way on (the Thread's own note says the same in the
/// engine's `removed_note`). Plain, with no full stop at the end, as the other `Why` words are, because they follow a colon in a note.
pub(crate) fn folder_missing_words() -> String {
    crate::io_words::with_next(tr!("the folder this Thread works in is not there"), tr!("Start a new Thread in the project to go on"))
}

/// What a side of a Thread is made of, when one may be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub card: &'static VendorSpec,
    pub way: SideWay,
    /// The line that starts the side's program (see `line::start_line`).
    pub line: String,
    /// The session that is forked, which is the Thread's own and stays as it is. Empty for a seeded side, which forks nothing.
    pub session: String,
    /// Whether the agent cannot fork its session and the card says that its side may begin in a session of its own instead (`SideWay::seeded`): the line has no `--fork`, and the window gives the
    /// first question a brief of the Thread to go with (`slot`, `chat_restart::side_prelude`).
    pub seeded: bool,
    /// The folder the side's program runs in: the Thread's own, as a path that is there (`Thread::folder`).
    pub folder: PathBuf,
    /// The agent's own name for itself, as the Thread says it.
    pub who: String,
}

/// The words of the agent that a line of a chat holds, which is where an adapter such as `npx -y @zed-industries/claude-code-acp` names it.
fn agent_words(command: &str) -> Vec<String> {
    command.split_once(" -- ").map(|(_, agent)| line::tokens(agent)).unwrap_or_default()
}

/// The card of the agent of a Thread: by the name it says, or by the program it was started with.
pub(crate) fn card_of(log: &ChatLog, command: Option<&str>) -> Option<&'static VendorSpec> {
    let omp_rpc = command.is_some_and(|command| command.split_whitespace().any(|word| word == "--omp-rpc"));
    vendors::acp_vendor(&command.map(agent_words).unwrap_or_default(), &log.who, omp_rpc)
}

/// A successful read or a live record identifies the active link even if the
/// launcher was a wrapper. Before the first probe use the CLI's adapter choice.
/// Keep this inference local to the panel, away from fork permissions.
fn own_link(log: &ChatLog, command: Option<&str>) -> bool {
    if !log.btw.topics.is_empty() || log.btw.history.as_ref().is_some_and(|list| list.why.is_none() && !list.lasting) {
        return true;
    }
    if let Some((prefix, program)) = command.and_then(|line| line.split_once(" -- ")) {
        let explicit = line::tokens(prefix).iter().any(|word| line::plain(word) == "--omp-rpc");
        let agent: Vec<_> = line::tokens(program).iter().map(|word| line::plain(word)).collect();
        if vendors::pi::is_rpc_line(&agent) {
            return false;
        }
        if crate::acp::omp_rpc::resolve_omp_rpc_command(&agent, explicit).is_some() {
            return true;
        }
        return vendors::acp_vendor(&agent, &log.who, false).and_then(|card| card.side).is_some_and(|way| way.answers_itself);
    }
    card_of(log, command).and_then(|card| card.side).is_some_and(|way| way.answers_itself)
}

/// How a side of a Thread is answered when one may be asked: in a fork of its session that another program reads (`Plan`), or by the agent itself, over the program that holds the
/// Thread (omp's `btw`, `SideWay::answers_itself`), where nothing is forked, started or copied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Boxed: a plan is a few hundred bytes and the other way carries nothing.
    Fork(Box<Plan>),
    Own,
}

/// Whether the Thread may be asked something on the side now, and how it would be answered: the doors ask this, so that all of them are shown, hidden and refused for the same
/// reasons. A Thread of an agent whose card says that it answers itself is asked of the agent (an omp that has no side questions says so when it is asked: the engine's refusal
/// is the sentence in the place of the answer); every other Thread has the fork (`offer`).
pub(crate) fn offer_way(thread: &Thread) -> Result<Way, Why> {
    if let Some(log) = thread.log
        && own_link(log, thread.command)
    {
        return asked_of_itself(log).map(|()| Way::Own);
    }
    offer(thread).map(|plan| Way::Fork(Box::new(plan)))
}

/// A side that the agent answers itself needs a Thread that is open and no more: no folder to start in, no pane, no session to fork, and no word said before (the question goes over
/// the Thread's own link, to a computer that is not this one as well). A Thread at work may be asked, which is what such a side is for: the agent has the reply that it is writing.
fn asked_of_itself(log: &ChatLog) -> Result<(), Why> {
    if log.over {
        return Err(if crate::chat_states::did_not_open(log) { Why::DidNotOpen } else { Why::Ended });
    }
    if !log.ready || log.loading_total.is_some() {
        return Err(Why::Loading);
    }
    Ok(())
}

/// Whether the Thread may be asked something on the side, in the order that a person would meet the reasons: no Thread, not open yet, over,
/// what the agent is (a card with no side never has one), nothing said, and then what the agent says it can do.
pub(crate) fn offer(thread: &Thread) -> Result<Plan, Why> {
    let log = thread.log.ok_or(Why::NoThread)?;
    if !thread.local {
        return Err(Why::Far);
    }
    if log.over {
        return Err(if crate::chat_states::did_not_open(log) { Why::DidNotOpen } else { Why::Ended });
    }
    if !log.ready || log.loading_total.is_some() {
        return Err(Why::Loading);
    }
    // The card first, then what was said, then the fork: an agent whose card has no side (or that no card knows) is refused for that, which is the fact that never changes. Asked
    // after the fork, a Thread of pi or Grok was told that its agent "did not say it can fork a session", as if it might say so another day (b2427); asked after what was said, a
    // Thread of Hermes Agent, Antigravity or Grok that had no word yet was told to say one first, as if a side would come of it.
    let card = card_of(log, thread.command).ok_or(Why::NoWay)?;
    let way = card.side.ok_or(Why::NoWay)?;
    if !log.items.iter().any(|item| matches!(item, Item::User { queued: false, .. })) {
        return Err(Why::NothingSaid);
    }
    // An agent that cannot fork its session is asked in a session of its own only where its card says so: the side then knows the Thread by a brief and forks nothing, so it needs no session of the Thread's.
    let seeded = !log.can_fork;
    if seeded && !way.seeded {
        return Err(Why::CannotFork);
    }
    let (line, session) = if seeded {
        (line::fresh_line(thread.command.ok_or(Why::NoLine)?, &way, card).ok_or(Why::NoLine)?, String::new())
    } else {
        let session = thread.session.map(str::trim).filter(|id| !id.is_empty()).ok_or(Why::NoSession)?;
        if !crate::sessions::valid_session_id(session) {
            return Err(Why::NoSession);
        }
        (line::start_line(thread.command, session, &way, card).ok_or(Why::NoLine)?, session.to_string())
    };
    let folder = thread.folder.ok_or(Why::NoFolder)?;
    if !thread.pane {
        return Err(Why::NoPane);
    }
    Ok(Plan { card, way, line, session, seeded, folder: folder.to_path_buf(), who: log.who.clone() })
}
