//! The server's side of `lineage.json` (`lineage`, build62): what it writes when a helper starts, speaks or ends, how the windows of a Manager
//! are told the helpers that are over, and how a Manager is known again when its agent comes back in a pane with a new number.
//!
//! Only the standalone server keeps the file (`remember_in`, which `run_daemon` calls): one inside a window is private to it and nothing of it
//! outlives the window, so it keeps the same list in memory and writes none. The file is written by the one-second tick of the saving thread and
//! as the server ends, never under a pane (the disk is waited for). A pane is known across a restart by its agent's OWN session id and by
//! nothing else: a pane number means something to the run that held it, and a name or a folder is never enough to say that two panes are one.
//!
//! Lock order: a pane's own lock first, and `Memory::kept` inside it, never the other way. A helper's lock is taken before its Manager's (as
//! `propagate_to_parent_with` does), and no code here holds `kept` while it takes a pane's.

use super::*;
use crate::lineage::{self, End, Lead, Lineage, Who};

/// The most helpers that are over that are told for one Manager: the Board shows six and says how many more.
pub(super) const TOLD_MOST: usize = 50;

/// The longest line that is read for an agent and a session: what a person typed to start a pane, not a page that was pasted into it.
const LINE_READ: usize = 2000;

/// What the server keeps of who started whom: the memory, and the file it is written to when there is one.
#[derive(Default)]
pub(super) struct Memory {
    kept: Mutex<Kept>,
    /// Held while the file is written, so that two writes are never in flight and the one that ends last is the newest.
    writing: Mutex<()>,
}

#[derive(Default)]
struct Kept {
    lineage: Lineage,
    /// Where it is written: none for a server that keeps no file (inside a window, a test with no folder of its own).
    path: Option<PathBuf>,
    /// Changed since the last write.
    dirty: bool,
    /// The file was there and could not be read when the memory began (`lineage::Read::Unreadable`): what is in it is not known, so nothing is written over it. The memory is kept here until
    /// a read finds the file free, and is put after what it has (`Lineage::adopt`).
    unread: bool,
}

/// What a pane says of itself that the memory keeps: its agent, its session and its folder, and how its turn stands.
#[derive(Default)]
struct Told {
    agent: Option<String>,
    session: Option<String>,
    folder: Option<String>,
    state: Option<AgentState>,
    said: Option<String>,
}

/// What the line that starts a pane says of its agent: which one, and the session it goes back to.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Start {
    pub(super) agent: Option<String>,
    pub(super) session: Option<String>,
}

/// The words of a line as a shell would split them, with double and single quotes held together and no escapes (the lines read here are
/// the ones Cursio and its tasks type: `claude --resume ID`, `"$CURSIO_BIN" acp --name "Claude Code" -- adapter`).
fn words_of(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut some = false;
    for ch in crate::graphemes::head(line.trim(), LINE_READ).chars() {
        match (quote, ch) {
            (Some(open), close) if close == open => quote = None,
            (Some(_), any) => word.push(any),
            (None, '"' | '\'') => {
                quote = Some(ch);
                some = true;
            }
            (None, space) if space.is_whitespace() => {
                if some {
                    words.push(std::mem::take(&mut word));
                    some = false;
                }
            }
            (None, any) => {
                word.push(any);
                some = true;
            }
        }
    }
    if some {
        words.push(word);
    }
    words
}

/// The word that follows `flag` in `words`.
fn value_after<'a>(words: &'a [String], flag: &str) -> Option<&'a str> {
    let at = words.iter().position(|word| word == flag)?;
    words.get(at + 1).map(String::as_str)
}

/// What a line that starts a pane says of its agent. A Thread's line names it (`acp --name "Claude Code"`); another line's first word is the
/// agent's program (not a word with an `=`: that is a variable put before it). The session is what follows `--resume`, `--session`,
/// `--conversation` (Antigravity) or the word `resume` (Codex), and only an id that can be typed there (`sessions::valid_session_id`): anything else is not one. A line that is
/// no agent's says nothing.
pub(super) fn start_of(line: &str) -> Start {
    let words = words_of(line);
    // What follows `--` is the adapter's own line, not the start of the session.
    let own = words.iter().position(|word| word == "--").unwrap_or(words.len());
    let own = &words[..own];
    let agent = match own.iter().position(|word| word == "acp") {
        Some(at) => value_after(&own[at..], "--name").map(str::to_string),
        None => own
            .iter()
            .find(|word| !word.contains('='))
            .and_then(|word| crate::vendors::by_binary(word))
            .map(|vendor| vendor.spec().key.to_string()),
    };
    let session = ["--resume", "--session", "--conversation", "resume"]
        .iter()
        .find_map(|flag| value_after(own, flag))
        .filter(|id| crate::lineage::keeps_session(id))
        .map(str::to_string);
    Start { agent, session }
}

/// The helpers of `lead` that are over, in the shape the windows are told (`Reply::Info::closed`), told at `now`.
fn closed_rows(lineage: &Lineage, lead: u32, session: Option<&str>, now: u64) -> Vec<wire::Closed> {
    lineage
        .closed_of(lead, session, TOLD_MOST)
        .into_iter()
        .filter_map(|kin| {
            let ended = kin.ended?;
            let way = kin.way_back();
            Some(wire::Closed {
                id: kin.id,
                name: kin.name.clone(),
                agent: kin.agent_name(),
                how: ended.how,
                at: ended.at,
                told_at: now,
                said: kin.said.clone(),
                folder: kin.folder.clone(),
                way: way.clone().ok(),
                no_way: way.err(),
            })
        })
        .collect()
}

/// Whether two lists say the same of the same helpers: the time they were told at is not a difference, or every look would be news.
fn same_rows(a: &[wire::Closed], b: &[wire::Closed]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(one, other)| wire::Closed { told_at: other.told_at, ..one.clone() } == *other)
}

impl Server {
    /// Starts keeping the memory in `dir`: reads the file there (one that is damaged or newer is read as empty and kept beside as
    /// `lineage.json.bad`), turns every helper that was still open into Lost, for the server that held it is gone, and writes at once. A file that another
    /// program holds open is read when it lets go; one that is held for good is not read and not written over, and what this server learns is kept
    /// until the file can be read (`lineage_flush`). What the reading found.
    pub(super) fn remember_in(&self, dir: &std::path::Path) -> lineage::Read {
        self.remember_from(dir, |path| Lineage::load(path, scrollsave::now()))
    }

    /// `remember_in` for a server that takes the place of another build of itself with the panes still running: the helpers that were open stay open (`Lineage::load_carrying`).
    #[cfg(unix)]
    pub(super) fn remember_carrying(&self, dir: &std::path::Path) -> lineage::Read {
        self.remember_from(dir, Lineage::load_carrying)
    }

    fn remember_from(&self, dir: &std::path::Path, load: impl FnOnce(&std::path::Path) -> (Lineage, lineage::Read)) -> lineage::Read {
        let path = dir.join(lineage::FILE);
        let (lineage, read) = load(&path);
        let unread = read == lineage::Read::Unreadable;
        if unread {
            eprintln!("cursio: {} cannot be read now (another program has it open), so it is left as it is and what is learned is kept in memory until it can be read", path.display());
        }
        *lock(&self.memory.kept) = Kept { lineage, path: Some(path), dirty: true, unread };
        let _ = self.lineage_flush();
        read
    }

    /// The folder that the file is kept in (`remember_in`), none for a server that keeps none: what else this server writes for a person's Projects
    /// goes beside it (`server_manager_notes`), and a server that keeps no file writes none of it.
    pub(super) fn kept_in(&self) -> Option<std::path::PathBuf> {
        lock(&self.memory.kept).path.as_deref().and_then(std::path::Path::parent).map(std::path::Path::to_path_buf)
    }

    /// Writes the file when something changed since the last write, whole or not at all (`atomic_file`). Called with no pane's lock held. A file that could not be read when the
    /// memory began is read again first: while it cannot be, nothing is written and the memory stays here for the next try; once it can, what it has and what this
    /// server learned are one memory (`Lineage::adopt`), and that is what is written. A memory that knows nothing of the file is never put over it.
    pub(super) fn lineage_flush(&self) -> std::io::Result<()> {
        let _one_write = lock(&self.memory.writing);
        let (path, unread) = {
            let kept = lock(&self.memory.kept);
            let Some(path) = kept.path.clone().filter(|_| kept.dirty) else { return Ok(()) };
            (path, kept.unread)
        };
        // The file is read outside the lock: the disk is waited for, and no pane waits for the disk. It is asked once, for the next tick asks again.
        let earlier = if unread {
            let now = scrollsave::now();
            match Lineage::load_within(&path, now, std::time::Duration::ZERO) {
                (_, lineage::Read::Unreadable) => return Ok(()),
                (earlier, _) => Some((earlier, now)),
            }
        } else {
            None
        };
        // A copy is taken under the lock and written outside it, for the same reason.
        let lineage = {
            let mut kept = lock(&self.memory.kept);
            if let Some((mut earlier, now)) = earlier {
                earlier.adopt(&kept.lineage, now);
                kept.lineage = earlier;
                kept.unread = false;
            }
            kept.dirty = false;
            kept.lineage.clone()
        };
        let written = lineage.save(&path);
        if written.is_err() {
            lock(&self.memory.kept).dirty = true;
        }
        written
    }

    /// What a pane that is the lead of others is, as the helpers it starts remember it.
    pub(super) fn lead_of(&self, parent: u32) -> Lead {
        let Some(pane) = self.pane(parent) else { return Lead { pane: parent, ..Lead::default() } };
        let inner = lock(&pane.inner);
        let status = inner.status.as_ref();
        Lead {
            pane: parent,
            agent: status.and_then(|status| status.agent.clone()),
            session: status.and_then(|status| status.session.clone()),
            folder: inner.cwd.clone(),
        }
    }

    /// A pane started under `parent`. It is kept when the line that started it names an agent or it is a Thread; any other pane that turns
    /// out to be an agent is kept when it first says so (`lineage_heard`), and a shell that a Manager started is not a helper to bring back.
    pub(super) fn lineage_began(&self, pane: &Pane, parent: u32, line: Option<&str>) {
        let start = line.map(start_of).unwrap_or_default();
        let thread = pane.chat.is_some();
        if start.agent.is_none() && !thread {
            return;
        }
        let lead = self.lead_of(parent);
        let (name, folder) = {
            let inner = lock(&pane.inner);
            (inner.name.clone().unwrap_or_default(), inner.cwd.clone())
        };
        let who = Who { name: &name, agent: start.agent.as_deref(), session: start.session.as_deref(), folder: folder.as_deref(), thread };
        let back = {
            let mut kept = lock(&self.memory.kept);
            kept.lineage.begin(pane.id, lead, who, scrollsave::now());
            kept.dirty = true;
            kept.lineage.supersede(pane.id)
        };
        // A helper that is back in the session of one that was over takes its row away.
        if back > 0 {
            self.tell_closed(None);
        }
    }

    /// What an agent said of itself (`apply_said`, with the pane locked): its agent and session are learned, a turn that is done or has
    /// failed is what its end is worded by, and what it said last is kept. For a Manager the helpers that are over are what the windows
    /// are told next (the caller broadcasts the pane's reply, which carries them).
    pub(super) fn lineage_heard(&self, pane: &Pane, inner: &mut PaneInner) {
        let Some(status) = inner.status.as_ref() else { return };
        let told = Told {
            agent: status.agent.clone(),
            session: status.session.clone(),
            folder: inner.cwd.clone(),
            state: Some(status.state),
            said: status.message.clone(),
        };
        self.lineage_learned(pane, inner, told);
    }

    /// What a Thread's agent said when it came up (`Event::Hello`, heard in what the pane printed): who it is, where it works and, once it
    /// has begun a session or gone back to one, the session. This is the one place a Thread's session is known to the server: `cursio acp`
    /// does not say it in a status.
    pub(super) fn lineage_hello(&self, pane: &Pane, inner: &mut PaneInner, json: &str) {
        let Ok(crate::chat::Event::Hello { who, cwd, session: Some(session), .. }) = serde_json::from_str::<crate::chat::Event>(json) else {
            return;
        };
        let told = Told { agent: Some(who), session: Some(session), folder: Some(cwd), ..Told::default() };
        self.lineage_learned(pane, inner, told);
        if pane.is_manager() {
            let reply = pane.info_reply(inner);
            inner.broadcast_reply(&reply);
        }
    }

    /// The part of the two that is the same: `told` is what is new of the pane, which is locked by the caller.
    fn lineage_learned(&self, pane: &Pane, inner: &mut PaneInner, told: Told) {
        let now = scrollsave::now();
        let thread = pane.chat.is_some();
        let manager = pane.is_manager();
        // A pane that has a Manager and says what agent it is, but was not kept when it started, is a helper that is first heard of here.
        let known = lock(&self.memory.kept).lineage.knows(pane.id);
        let lead = pane.parent().filter(|_| !known && told.agent.is_some()).map(|parent| self.lead_of(parent));
        let (agent, session, folder) = (told.agent.as_deref(), told.session.as_deref(), told.folder.as_deref());
        let mut restored = false;
        let mut back = 0;
        let rows = {
            let mut kept = lock(&self.memory.kept);
            let kept = &mut *kept;
            let lineage = &mut kept.lineage;
            let mut changed = false;
            if !lineage.knows(pane.id)
                && let Some(lead) = lead
            {
                let name = inner.name.as_deref().unwrap_or_default();
                lineage.begin(pane.id, lead, Who { name, agent, session, folder, thread }, now);
                changed = true;
            }
            if lineage.knows(pane.id) {
                let learned = lineage.learn(pane.id, Who { name: "", agent, session, folder, thread });
                changed |= learned;
                match told.state {
                    Some(AgentState::Done) => lineage.turn(pane.id, Some(End::Done)),
                    Some(AgentState::Error) => lineage.turn(pane.id, Some(End::Failed)),
                    Some(AgentState::Working) => lineage.turn(pane.id, None),
                    Some(AgentState::Waiting) | None => {}
                }
                // Whether it is at work is what a server that is gone cannot say: it is kept, for the Manager that comes back to be told of a
                // helper that was lost in the middle of its turn (`Lineage::lost_unheard`).
                if let Some(state) = told.state {
                    changed |= lineage.at_work(pane.id, matches!(state, AgentState::Working | AgentState::Waiting));
                }
                if let Some(words) = told.said.as_deref() {
                    lineage.said(pane.id, words);
                    // What it says while it works is not written every time: the end is, and carries the last of it.
                    changed |= told.state != Some(AgentState::Working);
                }
            }
            if changed {
                back = lineage.supersede(pane.id);
            }
            // An agent in a pane with no entry (a tab that a window resumed on a new server, a line typed by hand) that works in the session
            // of helpers that are over is one of them back, all the same.
            if !lineage.knows(pane.id)
                && let (Some(agent), Some(session)) = (agent, session)
            {
                let gone = lineage.supersede_session(agent, session);
                back += gone;
                changed |= gone > 0;
            }
            changed |= lineage.learn_lead(pane.id, agent, session, folder);
            if let Some(session) = session {
                if manager {
                    changed |= lineage.mark(session, agent, folder, now);
                } else if lineage.is_marked(session) {
                    restored = true;
                }
            }
            kept.dirty |= changed;
            (manager || restored).then(|| closed_rows(&kept.lineage, pane.id, session, now))
        };
        // The agent that came back in a pane with a new number is the Manager that the person marked: its session says so, and only that.
        if restored && !pane.manager.swap(true, Ordering::AcqRel) {
            self.tell_everyone(&Reply::Manager { pane: pane.id, on: true });
            self.tell_event(crate::wire::EventKind::Manager, pane, inner);
        }
        match rows {
            Some(rows) if !same_rows(&rows, &inner.closed) => inner.closed = rows,
            None if !inner.closed.is_empty() => inner.closed.clear(),
            _ => {}
        }
        // A helper that is heard of in the session of one that was over takes its row away from the windows of its Manager. This pane is
        // locked by the caller and has its own list above.
        if back > 0 {
            self.tell_closed(Some(pane.id));
        }
    }

    /// A pane is over: it ended by itself (`closed` false, with its exit `code`) or was closed. The entry it has is over, once, and the
    /// windows of its Manager are told. A pane with no entry, or one that is over already, changes nothing.
    pub(super) fn lineage_ended(&self, id: u32, closed: bool, code: Option<i32>) {
        let lead = {
            let mut kept = lock(&self.memory.kept);
            let run = kept.lineage.run();
            let lead = kept.lineage.kin().iter().find(|kin| kin.run == run && kin.pane == id).map(|kin| kin.lead.pane);
            if !kept.lineage.end(id, closed, code, scrollsave::now()) {
                return;
            }
            kept.dirty = true;
            lead
        };
        if lead.is_some() {
            self.tell_closed(None);
        }
    }

    /// The windows of every Manager are told the helpers that are over, where the list is not the one they were told. A change comes by one
    /// Manager, but an agent that is resumed in a second pane is the Manager in both and has the same helpers in both (they are found by
    /// its session), so the pane that the change came by is not the only one that is told. `held` is a pane that the caller has locked: it
    /// keeps its own list.
    fn tell_closed(&self, held: Option<u32>) {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let now = scrollsave::now();
        for pane in panes.iter().filter(|pane| pane.is_manager() && Some(pane.id) != held) {
            let mut guard = lock(&pane.inner);
            let inner = &mut *guard;
            let session = inner.status.as_ref().and_then(|status| status.session.clone());
            let rows = closed_rows(&lock(&self.memory.kept).lineage, pane.id, session.as_deref(), now);
            if same_rows(&rows, &inner.closed) {
                continue;
            }
            inner.closed = rows;
            let reply = pane.info_reply(inner);
            inner.broadcast_reply(&reply);
        }
    }

    /// The person marked the agent in `pane` as a Manager, or took the mark away: it is kept by the agent's session when that is known (when it
    /// is learned later, `lineage_heard` keeps it then), and the windows are told the helpers that are over.
    pub(super) fn lineage_marked(&self, pane: &Pane, on: bool) {
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        let now = scrollsave::now();
        let (agent, session) = inner.status.as_ref().map(|status| (status.agent.clone(), status.session.clone())).unwrap_or_default();
        let folder = inner.cwd.clone();
        let rows = {
            let mut kept = lock(&self.memory.kept);
            if let Some(session) = session.as_deref() {
                let changed = if on {
                    kept.lineage.mark(session, agent.as_deref(), folder.as_deref(), now)
                } else {
                    kept.lineage.unmark(session)
                };
                kept.dirty |= changed;
            }
            if on { closed_rows(&kept.lineage, pane.id, session.as_deref(), now) } else { Vec::new() }
        };
        if !same_rows(&rows, &inner.closed) {
            inner.closed = rows;
            let reply = pane.info_reply(inner);
            inner.broadcast_reply(&reply);
        }
    }

    /// A pane was put under `parent` by hand (`Request::Adopt`, which a window also sends to put a restored family back): what is kept of it
    /// follows, and an agent that was no helper before is one now.
    pub(super) fn lineage_adopted(&self, pane: &Pane, parent: u32) {
        let lead = self.lead_of(parent);
        let (name, agent, session, folder) = {
            let inner = lock(&pane.inner);
            let status = inner.status.as_ref();
            (
                inner.name.clone().unwrap_or_default(),
                status.and_then(|status| status.agent.clone()),
                status.and_then(|status| status.session.clone()),
                inner.cwd.clone(),
            )
        };
        let thread = pane.chat.is_some();
        let back = {
            let mut kept = lock(&self.memory.kept);
            if kept.lineage.knows(pane.id) {
                kept.lineage.moved_under(pane.id, lead);
                kept.dirty = true;
            } else if agent.is_some() || thread {
                let who = Who { name: &name, agent: agent.as_deref(), session: session.as_deref(), folder: folder.as_deref(), thread };
                kept.lineage.begin(pane.id, lead, who, scrollsave::now());
                kept.dirty = true;
            }
            kept.lineage.supersede(pane.id)
        };
        if back > 0 {
            self.tell_closed(None);
        }
    }

    /// A helper was started again by the line that `Bring back` sends (`launch`): the entry that line is the way back of, under this Manager,
    /// is taken out of the memory, and the Manager's windows are told, so that the row goes when the helper is back.
    pub(super) fn lineage_took_way(&self, parent: Option<u32>, line: Option<&str>) {
        let (Some(parent), Some(line)) = (parent, line) else { return };
        let session = self.pane(parent).and_then(|pane| lock(&pane.inner).status.as_ref().and_then(|status| status.session.clone()));
        let taken = {
            let mut kept = lock(&self.memory.kept);
            let taken = kept.lineage.take_way(parent, session.as_deref(), line).is_some();
            kept.dirty |= taken;
            taken
        };
        if taken {
            self.tell_closed(None);
        }
    }

    /// A pane takes the place of another (the agent in it is switched to its other form): what was kept of the old one, and of what it started,
    /// is the new one's. Nothing is ended.
    pub(super) fn lineage_moved(&self, from: u32, to: u32) {
        let mut kept = lock(&self.memory.kept);
        kept.lineage.moved(from, to);
        kept.dirty = true;
    }

    /// The server ends: what still works is lost with it, in one word, and the file is written before the programs are hung up (their exits
    /// that come after change nothing, for what is over is over).
    pub(super) fn lineage_shutdown(&self) {
        {
            let mut kept = lock(&self.memory.kept);
            let lost = kept.lineage.end_open(End::Lost, scrollsave::now());
            kept.dirty |= lost > 0;
        }
        let _ = self.lineage_flush();
    }

    /// The helpers that were lost while they were at work under the Manager in `pane`, which its agent has not been told yet (`Lineage::lost_unheard`):
    /// each is given once, and the memory is written with the next write. None until the agent has said its session, which is what finds the
    /// helpers of a Manager that is in a pane with a new number. The pane's own lock is taken and let go first, as the order of locks asks.
    pub(super) fn lineage_lost_for(&self, pane: &Pane) -> Vec<lineage::Kin> {
        let session = lock(&pane.inner).status.as_ref().and_then(|status| status.session.clone());
        let Some(session) = session else { return Vec::new() };
        let mut kept = lock(&self.memory.kept);
        let found: Vec<lineage::Kin> = kept.lineage.lost_unheard(pane.id, Some(&session)).into_iter().cloned().collect();
        if !found.is_empty() {
            let ids: Vec<u64> = found.iter().map(|kin| kin.id).collect();
            let changed = kept.lineage.heard_ending(&ids);
            kept.dirty |= changed;
        }
        found
    }

    /// A copy of what the memory holds, for what reads it away from the panes' locks (`server_workflow`: how the helpers of a run stand).
    pub(super) fn lineage_copy(&self) -> Lineage {
        lock(&self.memory.kept).lineage.clone()
    }

    /// What the memory holds, for a test to read.
    #[cfg(any(test, test_support))]
    pub(super) fn lineage_snapshot(&self) -> Lineage {
        lock(&self.memory.kept).lineage.clone()
    }

    /// What the windows of a pane were last told of its helpers that are over, for a test to read.
    #[cfg(any(test, test_support))]
    pub(super) fn closed_told(&self, pane: u32) -> Vec<wire::Closed> {
        self.pane(pane).map(|pane| lock(&pane.inner).closed.clone()).unwrap_or_default()
    }
}
