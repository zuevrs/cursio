//! The panes that a command line or a tool arranges (`Request::Arrange`: `cursio pane split|focus|zoom|move|swap|resize|equalize|park|float`, `cursio tab rename|move|pin|unpin|reopen`), as the server
//! carries it between the caller and the windows.
//!
//! The arrangement of panes (tabs, splits, which pane is zoomed) is the window's: it is in the window's layout file, and the server knows panes and not tabs. So the server judges only what it
//! can (the panes are there; whether the caller may arrange them, which is the agent's own family, `may_arrange`; what a typed command may start, `Server::check_power`) and then OFFERS the work to
//! the windows that said they can carry it out (`Request::Arranges`), one at a time and oldest first, with a ticket. A window answers (`Request::ArrangeDone`) that it did it, would not and why, or
//! that the pane is in none of its tabs, and the first window that has the pane decides. The caller is told what that window said, or that no window is open that can.
//!
//! A split is made in two steps, so that a command that a person typed (`--run claude`) never runs for a pane that has nowhere to go: the window is first asked only whether its tab has room, and the
//! pane is started when it said yes. Then that window is given the new pane where it goes (`Reply::Arrange` with `new`), and every other window hears of it as of any pane (`Reply::Appeared`).
//!
//! No lock of the server is held while a window is waited for: a window that is busy is waited for by this one connection and by nothing else.

use super::*;
use crate::wire::{Arrange, Outcome, REFUSED};

/// How long one window is waited for to answer a piece of work: a window that is busy with a drag or a long frame still answers in a moment, and one that does not is given up on, and the next is asked.
const ARRANGE_WITHIN: Duration = Duration::from_secs(3);

/// How long the windows are waited for all together: the command line gives up on the server after fifteen seconds (`Line`), so the server answers it before that, whatever the windows do.
const ARRANGE_ALL_WITHIN: Duration = Duration::from_secs(10);

/// What the server keeps of the arranging that it offers to windows.
#[derive(Default)]
pub(super) struct ArrangeBook {
    /// The windows (by `Client::id`) that said `Request::Arranges` on the connection that they have now.
    readers: std::collections::HashSet<u64>,
    /// Those of them that also said `Request::ArrangesMore`: a window that was opened by a build before the verbs that came after the first seven is never in this set, and is offered none of them.
    readers_more: std::collections::HashSet<u64>,
    /// The number of the last piece of work that was offered: the next one is the one after.
    last: u64,
    /// The work that a window was offered and has not answered: the window it was offered to, and where its answer goes (the tests of the server look in it for the number of the work that a window waits on).
    pub(super) waiting: std::collections::HashMap<u64, (u64, std::sync::mpsc::SyncSender<Outcome>)>,
}

/// What came of offering a piece of work to one window.
enum Offered {
    Answered(Outcome),
    /// The window took no frame, or did not answer in time.
    Silent,
}

/// Who arranges, as the server reads it from where the command runs (`Request::Arrange::from` and `agent`).
pub(super) struct Arranger {
    /// An agent arranges: the command runs in the pane of one, or in a shell that an agent typed it in, or the MCP server says it runs for one, or it names a pane that is not there (which counts for an agent's, as everywhere).
    pub(super) by_agent: bool,
    /// The pane of that agent, whose family it may arrange; none when it has none that the server knows.
    pub(super) root: Option<u32>,
    /// The server knows `root` for an agent (`Pane::is_agent`), so what it may start is read from that pane; else it is an agent whose power is not known.
    pub(super) known: bool,
}

impl Arranger {
    /// The pane whose power a command that the arranger types is judged by (`Server::check_power`): none for a person, the pane for an agent that the server knows, and a pane that is not there for any
    /// other agent, which asks for the least that anything is allowed.
    pub(super) fn manager(&self) -> Option<u32> {
        match (self.by_agent, self.known) {
            (false, _) => None,
            (true, true) => self.root,
            (true, false) => Some(crate::control::UNNAMED_AGENT),
        }
    }
}

/// The words of a refusal for a pane that the caller may not arrange.
fn not_yours(pane: u32) -> String {
    format!("{REFUSED}pane {pane} is not yours to arrange: an agent arranges its own pane and the workers that it started, and a pane that a person started stays as they put it")
}

/// The words that name the command of `what`, as a person types it: `cursio pane park`, `cursio tab pin`.
fn command_of(what: &Arrange) -> String {
    let verb = what.verb();
    if verb.starts_with("tab ") { format!("cursio {verb}") } else { format!("cursio pane {verb}") }
}

/// What a caller is told when the windows that are open arrange panes but were opened by a build before the verb that is asked (`older` of them): they were not offered it, because a window that is sent a
/// frame it cannot read ends its link. They are not broken, they are old, and the way out is the one for an older server (`control::arrange_verb`), except that the panes are not to be ended: a quit
/// that leaves them running, and the window that opens again is of the build of the server.
fn older_windows(what: &Arrange, older: usize) -> String {
    let who = if older == 1 {
        "the open window was started by an older Cursio than the session server and does not know"
    } else {
        "the open windows were started by an older Cursio than the session server and do not know"
    };
    format!("{who} `{}`: quit Cursio (\u{201c}Quit\u{201d}, not \u{201c}Quit and End All Panes\u{201d}: the panes keep running) and open it again", command_of(what))
}

/// What a caller is told when a window that is new enough was asked and did not have the pane, while `older` windows that are not were passed by: the pane may be in one of those.
fn and_older_windows(message: String, what: &Arrange, older: usize) -> String {
    let who = if older == 1 { "one open window was".to_string() } else { format!("{older} open windows were") };
    format!("{message}; {who} started by an older Cursio than the session server and not asked, for it does not know `{}`: quit Cursio and open it again", command_of(what))
}

/// What a caller is told when no window that was asked has the pane in a tab, or none answered.
fn not_arranged(what: &Arrange, silent: bool) -> String {
    // A tab that was closed is no pane that a window shows, so no pane is named for it.
    if matches!(what, Arrange::ReopenTab) {
        return if silent {
            format!("no window answered within {} seconds, so it is not known whether a tab was brought back", ARRANGE_WITHIN.as_secs())
        } else {
            "no open window has a tab that was closed lately to bring back".to_string()
        };
    }
    let pane = what.panes().first().copied().unwrap_or_default();
    if silent {
        format!("no window answered within {} seconds, so it is not known whether pane {pane} was arranged", ARRANGE_WITHIN.as_secs())
    } else {
        format!("no open window shows pane {pane} in a tab (a pane that is parked or in a window of its own has no tab to arrange)")
    }
}

impl Server {
    /// Who arranges, from the pane the command runs in (`from`) and whether the MCP server says it runs for an agent (`agent`).
    pub(super) fn arranger(&self, from: Option<u32>, agent: bool) -> Arranger {
        // The agent whose hands a plain shell's pane is, while no person has typed there since: the shell is that agent's.
        if let Some(hands) = from.and_then(|pane| self.hands_of(pane)) {
            return Arranger { by_agent: true, root: Some(hands), known: true };
        }
        let pane = from.and_then(|from| self.pane(from));
        let config = config::Config::load().0;
        let recognised = pane.as_ref().is_some_and(|pane| pane.is_agent(&lock(&pane.inner), &config));
        match (from, pane.is_some()) {
            (Some(_), true) if recognised => Arranger { by_agent: true, root: from, known: true },
            (Some(_), true) if agent => Arranger { by_agent: true, root: from, known: false },
            // A pane that is not there is an agent's (`gate_input` takes it for one), with no family.
            (Some(_), false) => Arranger { by_agent: true, root: None, known: false },
            (None, _) if agent => Arranger { by_agent: true, root: None, known: false },
            _ => Arranger { by_agent: false, root: None, known: false },
        }
    }

    /// Whether the caller may arrange all of `panes`. A person's command may arrange any pane. An agent's may arrange its own pane and the panes that it started, and those that they started in their turn (`subtree_ids`), never a pane that a
    /// person started and never the pane of its Manager or its sibling: a helper cannot rearrange what a person put as it is. The refusal begins `refused:`, which the command line ends 5 for.
    pub(super) fn may_arrange(&self, from: Option<u32>, agent: bool, panes: &[u32]) -> Result<(), String> {
        let who = self.arranger(from, agent);
        if !who.by_agent {
            return Ok(());
        }
        let family = who.root.map(|root| self.subtree_ids(root)).unwrap_or_default();
        match panes.iter().find(|pane| !family.contains(pane)) {
            None => Ok(()),
            Some(pane) => Err(not_yours(*pane)),
        }
    }

    /// A window said it can carry out arrangements (`Request::Arranges`): from now on it is offered the work. It may say it again, on a connection that it mended; it is the same window.
    pub(super) fn arranges_declared(&self, client: &Arc<Client>) {
        lock(&self.arrange_book).readers.insert(client.id);
    }

    /// A window said it carries out the verbs that came after the first seven too (`Request::ArrangesMore`). It is a window that arranges, so saying this says `Arranges` as well.
    pub(super) fn arranges_more_declared(&self, client: &Arc<Client>) {
        let mut book = lock(&self.arrange_book);
        book.readers.insert(client.id);
        book.readers_more.insert(client.id);
    }

    /// A window's connection ended: it is offered no more work, and what it was offered and had not answered is given up (the caller that waits for it is let go at once).
    pub(super) fn forget_arranger(&self, client: u64) {
        let mut book = lock(&self.arrange_book);
        book.readers.remove(&client);
        book.readers_more.remove(&client);
        book.waiting.retain(|_, (owner, _)| *owner != client);
    }

    /// A window's answer to the work `ticket` that it was offered (`Request::ArrangeDone`). The first answer counts; one for work that was offered to another window, or that was given up on, is dropped.
    pub(super) fn arrange_done(&self, client: &Arc<Client>, ticket: u64, outcome: Outcome) {
        let mut book = lock(&self.arrange_book);
        if book.waiting.get(&ticket).is_some_and(|(owner, _)| *owner == client.id)
            && let Some((_, answer)) = book.waiting.remove(&ticket)
        {
            let _ = answer.try_send(outcome);
        }
    }

    /// The windows that can carry out arrangements now, the oldest first.
    fn arranging_windows(&self) -> Vec<Arc<Client>> {
        let readers = lock(&self.arrange_book).readers.clone();
        lock(&self.clients).iter().filter(|client| readers.contains(&client.id)).cloned().collect()
    }

    /// Of `windows`, the ones that can carry out the verbs that came after the first seven (they said `Request::ArrangesMore`), and how many were left out for not having said it.
    fn able_for_more(&self, windows: Vec<Arc<Client>>) -> (Vec<Arc<Client>>, usize) {
        let able = lock(&self.arrange_book).readers_more.clone();
        let asked = windows.len();
        let windows: Vec<Arc<Client>> = windows.into_iter().filter(|window| able.contains(&window.id)).collect();
        let older = asked - windows.len();
        (windows, older)
    }

    /// Offers `what` to one window and waits up to `within` for its answer. No lock is held while it waits.
    fn offer(&self, window: &Arc<Client>, what: &Arrange, within: Duration) -> Offered {
        let (answer, answered) = std::sync::mpsc::sync_channel::<Outcome>(1);
        let ticket = {
            let mut book = lock(&self.arrange_book);
            book.last += 1;
            let ticket = book.last;
            book.waiting.insert(ticket, (window.id, answer));
            ticket
        };
        let told = window.send(Arc::new(wire::control(&Reply::Arrange { ticket, what: what.clone(), new: None })));
        let outcome = if told { answered.recv_timeout(within).ok() } else { None };
        lock(&self.arrange_book).waiting.remove(&ticket);
        outcome.map_or(Offered::Silent, Offered::Answered)
    }

    /// Offers `what` to the windows, oldest first, until one says what came of it: the first window that has the pane in a tab. `Ok` is that window and what it said; `Err` is the words for the caller (a window's refusal as it
    /// worded it, or that no window had the pane or answered).
    fn first_to_answer(&self, what: &Arrange, windows: &[Arc<Client>]) -> Result<(Arc<Client>, Option<String>), String> {
        let deadline = Instant::now() + ARRANGE_ALL_WITHIN;
        let mut silent = false;
        for window in windows {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                silent = true;
                break;
            }
            match self.offer(window, what, left.min(ARRANGE_WITHIN)) {
                Offered::Answered(Outcome::Done { said }) => return Ok((window.clone(), said)),
                Offered::Answered(Outcome::Refused { why }) => return Err(why),
                Offered::Answered(Outcome::Absent) => {}
                Offered::Silent => silent = true,
            }
        }
        Err(not_arranged(what, silent))
    }

    /// `Request::Arrange`: arranges the panes as `what` says, for a command that runs in the pane `from` (`agent`: the MCP server says it runs for an agent). Answers `Arranged` with how many windows carried it out (none where
    /// no window is open that can, and then nothing was changed), `Error` with the words of a refusal or a fault.
    pub(crate) fn arrange(self: &Arc<Self>, what: Arrange, from: Option<u32>, agent: bool) -> Reply {
        let me = self.clone();
        self.arrange_with(what, from, agent, |spec, name| me.start(None, spec, name))
    }

    /// `arrange`, with the start of the pane of a split given (a test starts a pane that has no terminal).
    pub(crate) fn arrange_with(
        self: &Arc<Self>,
        what: Arrange,
        from: Option<u32>,
        agent: bool,
        starter: impl FnOnce(&Spawn, Option<String>) -> Result<(), String>,
    ) -> Reply {
        let panes = what.panes();
        if let Some(missing) = panes.iter().find(|pane| self.pane(**pane).is_none()) {
            return Reply::Error { pane: Some(*missing), message: format!("there is no pane {missing} (`cursio ps` lists them)") };
        }
        // Two verbs are a person's alone, and one of them names no pane for the family rule below to look at: an agent is told so before any window is asked.
        if let Some(why) = what.persons_only()
            && self.arranger(from, agent).by_agent
        {
            return Reply::Error { pane: None, message: format!("{REFUSED}{why}") };
        }
        if let Err(message) = self.may_arrange(from, agent, &panes) {
            return Reply::Error { pane: None, message };
        }
        let windows = self.arranging_windows();
        if windows.is_empty() {
            return Reply::Arranged { windows: 0, pane: None, said: None };
        }
        // A window that stayed open through an update is older than this server: it arranges, but it does not know the verbs that came after the first seven and would end its link at one, so it is
        // not offered them, and the caller is told that the window is old rather than that nothing answered.
        let (windows, older) = if what.is_more() { self.able_for_more(windows) } else { (windows, 0) };
        if windows.is_empty() {
            return Reply::Error { pane: None, message: older_windows(&what, older) };
        }
        match &what {
            Arrange::Split { pane, input, name, cwd, .. } => {
                // The room is asked for first: the window that has the pane says whether its tab has it, and no pane is started for a split that cannot be placed.
                let (chosen, said) = match self.first_to_answer(&what, &windows) {
                    Ok(answer) => answer,
                    Err(message) => return Reply::Error { pane: None, message },
                };
                // Where none is said the new pane starts in the folder of the pane it is split from, if that folder is still there (a folder that was said and is not there is refused, as for any start).
                let folder = cwd.clone().or_else(|| self.pane(*pane).and_then(|target| target.info().cwd).filter(|dir| std::path::Path::new(dir).is_dir()));
                let parent_pane = from.filter(|parent| self.pane(*parent).is_some());
                let launch = Launch { cwd: folder, name: name.clone(), input: input.clone(), parent_pane, idem: None };
                let made = match self.launch_unannounced(launch, starter) {
                    Ok(made) => made,
                    Err(message) => return Reply::Error { pane: None, message },
                };
                let Some(started) = self.pane(made) else {
                    return Reply::Error { pane: Some(made), message: format!("pane {made} ended before it could be put in its place") };
                };
                self.tell_split(&chosen, &what, started.info());
                // What the window said when it was asked for room (the new pane stands behind a zoom) is what the caller is told of the pane.
                Reply::Arranged { windows: 1, pane: Some(made), said }
            }
            _ => match self.first_to_answer(&what, &windows) {
                Ok((_, said)) => Reply::Arranged { windows: 1, pane: None, said },
                // A refusal is a rule and stands as it was said; what is left is that no window had the pane, and it may be in one that was passed by.
                Err(message) if older > 0 && !message.starts_with(REFUSED) => Reply::Error { pane: None, message: and_older_windows(message, &what, older) },
                Err(message) => Reply::Error { pane: None, message },
            },
        }
    }

    /// The pane that a split made is told to every window: to the one that said yes as the pane of the split, where it goes (`Reply::Arrange` with `new`; it wants no answer), and to the others as any pane is told (`Appeared`).
    /// Where the one that said yes took nothing, the pane is told to all as any pane is, so that it is not lost.
    fn tell_split(&self, chosen: &Arc<Client>, what: &Arrange, info: PaneInfo) {
        let given = Arc::new(wire::control(&Reply::Arrange { ticket: 0, what: what.clone(), new: Some(info.clone()) }));
        let appeared = Arc::new(wire::control(&Reply::Appeared(info)));
        let windows = lock(&self.clients).clone();
        let placed = chosen.send(given);
        for client in windows {
            if client.id != chosen.id || !placed {
                client.send(appeared.clone());
            }
        }
    }
}
