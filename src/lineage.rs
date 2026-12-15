//! Who started whom, kept in a small file, so that a restart does not forget the family (`lineage.json` in Cursio's data folder).
//!
//! A Manager starts helpers; the Board shows the ones that work and, with this file, the ones that are over, each with a way back when the
//! agent can be resumed. Nothing here reads a clock, a socket or a pane: the server (`server_lineage.rs`) says what happened and WHEN, so
//! every rule is a plain function that a test runs on a list.
//!
//! What an entry keeps is what survives a restart: the agent's own session id (never a pane number, which a new server hands out again),
//! the folder, the helper's name, how it ended, and its last words cut to 160 letters. A pane number is kept next to the `run` of the
//! server that held it, so that it means something only to that run and to no later one. Bounded: 200 entries, 30 days, the oldest out
//! first. The file is Cursio's own and is written whole or not at all (`atomic_file`). A file that is no list, or that a newer Cursio
//! wrote, is read as EMPTY and kept beside as `lineage.json.bad`. One that another program holds open is read when it lets go; while it
//! does not it is read as empty too, left as it is and not written over (`Read::Unreadable`): the memory is never a reason for a server not
//! to start.

use crate::graphemes;
use crate::sessions::Product;
use crate::vendors;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};

/// The file's name, in the folder of Cursio's own data (`config::data_dir`).
pub const FILE: &str = "lineage.json";

/// The shape of the file. A file with a higher number was written by a newer Cursio, whose shape this one does not guess at.
pub const VERSION: u32 = 1;

/// The most entries kept. When there are more, the oldest that are over go first, and only then the oldest that still work.
pub const MOST: usize = 200;

/// How long an entry is kept after the last thing that happened to it, in seconds: 30 days.
pub const KEPT_FOR: u64 = 30 * 24 * 60 * 60;

/// The most Managers whose mark is kept: the oldest go first, and after `KEPT_FOR` as the entries do.
pub const MOST_MARKS: usize = 64;

/// The most letters of a helper's last words: what the Board shows of how it ended.
pub const MOST_SAID: usize = crate::wire::MAX_MESSAGE;

/// The most letters of a helper's name.
pub const MOST_NAME: usize = crate::wire::MAX_NAME;

/// The longest folder that is kept. A path is never cut (half of a path is another folder); one that no system gives is not kept.
const MOST_FOLDER: usize = 4096;

/// The longest session id that is kept: the ones that agents write are a few dozen letters.
const MOST_SESSION: usize = 200;

/// How long a read of the file is asked again while another program holds it open: far longer than a scan or a backup tool holds a file, as long as a rename that puts a file over another
/// waits for the same (`os_fs::rename_over`), and short enough for a file that is held for good to be told while the person still waits for the start.
const HELD_FOR: Duration = Duration::from_secs(1);
/// How long between two asks.
const HELD_STEP: Duration = Duration::from_millis(10);

/// Whether a refusal to read is one that a moment mends: another program holds the file (`ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`, 32 and 33). Only a Windows holds a file so: a
/// Unix reads what is there, and what it says is what it says.
fn held_for_a_moment(error: &std::io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}

/// The bytes of the text in the file (`os_fs::read_text`: the mark that a Windows editor puts in front of the text is taken off), asked for again while another program
/// holds it and `patience` lasts (none: once). The answer of the last ask is the answer. A file that is there and is not text (bytes that are no UTF-8, or the UTF-16 that PowerShell
/// saves) gives its raw bytes, which `Lineage::parse` tells damaged: it is a file whose words are not ours, set aside as it was before the file was read as text, and it is not
/// the file that another program holds (`Read::Unreadable`). The squash of the two packs that met in this function (2026-11-22) had dropped that arm, and
/// `files_that_are_not_ours_are_read_as_empty_and_never_stop_a_start` said so in the tail of f399.
pub(crate) fn read_bytes(path: &Path, patience: Duration) -> std::io::Result<Vec<u8>> {
    let began = Instant::now();
    loop {
        match crate::os_fs::read_text(path) {
            Err(error) if held_for_a_moment(&error) && began.elapsed() < patience => std::thread::sleep(HELD_STEP),
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => return std::fs::read(path),
            done => return done.map(String::into_bytes),
        }
    }
}

/// How a helper's life ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// Its last turn was done when it went, or the program ended without a fault.
    Done,
    /// It said it had failed, or the program ended with a fault.
    Failed,
    /// The pane was closed while it still had something to do.
    Closed,
    /// Cursio itself was gone while it ran (the server was stopped or died): nothing says how it would have ended.
    Lost,
}

/// When and how an entry ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    pub how: End,
    /// When, in seconds as the caller counts them (`scrollsave::now`).
    pub at: u64,
}

/// Why a helper has no way back. The window says each in four words (`workspace/overview`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoWay {
    /// It was not an agent that Cursio knows by name.
    Agent,
    /// The agent never said which session it was in.
    Session,
    /// The agent has no way to go back to a session, or the session's id is not one that can be typed.
    Resume,
}

/// The pane that started a helper: the Manager's own agent, so that the helper is found again under it when its pane is a new one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lead {
    /// Its pane in the run that held it: it means nothing to a later run.
    #[serde(default)]
    pub pane: u32,
    /// Its agent, by the key of its card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The agent's own session id: the one thing that tells the same Manager in a new pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// What a caller says of a helper that starts, or of what it learns later. Every text is as the pane has it and is made safe here.
#[derive(Clone, Copy, Debug, Default)]
pub struct Who<'a> {
    pub name: &'a str,
    /// What the agent calls itself (`Claude Code`, `codex`): the card is found by it.
    pub agent: Option<&'a str>,
    pub session: Option<&'a str>,
    pub folder: Option<&'a str>,
    /// Whether the helper is a Thread (an agent run by `cursio acp`) and not the agent's own screen: it goes back as the same.
    pub thread: bool,
}

/// One helper that a pane started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kin {
    /// The entry's own number, never used again in the file: what the Board's row is known by.
    pub id: u64,
    /// The run of the server that started it (`Lineage::run`) and its pane there. A later run does not know the pane.
    #[serde(default)]
    pub run: u64,
    #[serde(default)]
    pub pane: u32,
    /// What it was called: empty when it had no name.
    #[serde(default)]
    pub name: String,
    /// Its agent, by the key of its card (`vendors::VendorSpec::key`), or what it called itself when no card knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The agent's own session id, when the agent said it. Without it there is no way back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Whether it was a Thread (run by `cursio acp`): it goes back as one.
    #[serde(default, skip_serializing_if = "is_false")]
    pub thread: bool,
    pub lead: Lead,
    pub began: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
    /// Its last words, in one line, with the secrets taken out, at most `MOST_SAID` letters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// What its last turn said of itself, while it works: it decides how the end is worded. Not kept in the file: a helper that is
    /// still open when a server starts again is `Lost`, whatever its turn said.
    #[serde(skip)]
    turn: Option<End>,
    /// Whether it was at work (it worked, or asked) when it was last heard. Kept in the file: a server that is gone says nothing, so this is
    /// what tells a helper that was lost in the middle of its turn, which its Manager still waits for, from one that had said it was done.
    #[serde(default, skip_serializing_if = "is_false")]
    pub busy: bool,
    /// Whether its Manager's agent was told that it is over. Only a helper that was lost is told this way, when its Manager comes back
    /// (`Lineage::lost_unheard`); the others are told as they end, by the pane's own word.
    #[serde(default, skip_serializing_if = "is_false")]
    pub told: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Kin {
    /// The last time something happened to it: its end, or its start while it works.
    pub fn at(&self) -> u64 {
        self.ended.map_or(self.began, |ended| ended.at)
    }

    /// The card of its agent, when one knows it.
    pub fn vendor(&self) -> Option<vendors::VendorId> {
        self.agent.as_deref().and_then(vendors::by_key)
    }

    /// What the agent is called, as the rail calls it: its card's name, or what it called itself.
    pub fn agent_name(&self) -> Option<String> {
        let agent = self.agent.as_deref()?;
        Some(vendors::by_key(agent).map_or_else(|| agent.to_string(), |vendor| vendor.spec().display_name.to_string()))
    }

    /// What is typed in a shell to start the same agent again in the session it was in, with the Return that runs it, as the Sessions
    /// panel types it (`Product::resume_pane`): the agent's own screen, or a Thread when it was one. This computer is the one that runs
    /// it, for the server that holds the file is where the helper goes back. An entry that has no way says why.
    pub fn way_back(&self) -> Result<String, NoWay> {
        let vendor = self.vendor().ok_or(NoWay::Agent)?;
        let session = self.session.as_deref().ok_or(NoWay::Session)?;
        let product = Product::try_from(vendor).map_err(|()| NoWay::Resume)?;
        let (command, _) = product.resume_pane(session, self.thread, true).ok_or(NoWay::Resume)?;
        Ok(format!("{command}\r"))
    }
}

/// A Manager that the person marked, as the agent's own session id knows it: when its tab is resumed after a restart and the agent comes
/// back in a pane with a new number, this is what says that the pane is the Manager.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub at: u64,
}

/// What reading the file found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// There was no file, or nothing in it: the first start.
    Missing,
    /// It was read.
    Whole,
    /// It could not be read as a list (cut in the middle, not JSON, not ours): it is empty now and the file is kept as `.bad`.
    Damaged,
    /// A newer Cursio wrote it, with this version: it is empty now and the file is kept as `.bad`, for the newer one is not here to be
    /// told what it held.
    Newer(u32),
    /// The file is there and could not be read, though it was asked for again for a while: another program holds it open (a scan, a backup
    /// tool). That says nothing of what is in it, so it is not damaged and is not set aside, and the memory is empty only until the file
    /// can be read: it is not written over before then (`Lineage::adopt` puts what was learned meanwhile after what the file has).
    Unreadable,
}

/// The whole memory: the entries, the marks and the number of the run that holds them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lineage {
    version: u32,
    /// How many times a server has started over this file: what tells a pane number of this server from one of an earlier one.
    #[serde(default)]
    run: u64,
    /// The number the next entry gets.
    #[serde(default)]
    next: u64,
    /// Oldest first.
    #[serde(default)]
    kin: Vec<Kin>,
    #[serde(default)]
    marks: Vec<Mark>,
}

impl Default for Lineage {
    fn default() -> Self {
        Lineage { version: VERSION, run: 0, next: 1, kin: Vec::new(), marks: Vec::new() }
    }
}

impl Lineage {
    /// The memory of a server that starts over the file at `path`: what the file says (empty when it cannot be read), a new run, and
    /// every helper that was still open then turned into `Lost`, for the server that held it is gone. A file that cannot be read is
    /// kept beside itself first (`atomic_file::set_aside`), so that the write that comes next takes nothing away that a person could
    /// still get. A file that another program holds open for a moment is read when it lets go (`HELD_FOR`); one that is held for longer
    /// is `Read::Unreadable`: nothing is known of it, and it is not set aside. It never fails: a memory that cannot be read is an empty one.
    /// The file is read as text (`os_fs::read_text`): the mark that a Windows editor puts in front of a file it saved is no part of what the
    /// file says, and a memory that was whole is not one that is damaged.
    pub fn load(path: &Path, now: u64) -> (Lineage, Read) {
        Lineage::load_within(path, now, HELD_FOR)
    }

    /// `load`, asking again for no longer than `patience` while another program holds the file (none: it is asked once).
    pub fn load_within(path: &Path, now: u64, patience: Duration) -> (Lineage, Read) {
        let (mut lineage, read) = Lineage::read_file(path, patience);
        lineage.start(now);
        (lineage, read)
    }

    /// The memory of a server that takes the place of another build of itself with every pane still running (`server_swap`): what the file says, as it says it, with the run and the helpers that are open left
    /// as they are, for the panes that they are of did not end and the numbers are the same. Nothing is turned into `Lost`, and the run is not counted up.
    #[cfg(unix)]
    pub fn load_carrying(path: &Path) -> (Lineage, Read) {
        Lineage::read_file(path, HELD_FOR)
    }

    /// What the file at `path` says, with none of what a start over it does (`start`), and what that is.
    fn read_file(path: &Path, patience: Duration) -> (Lineage, Read) {
        match read_bytes(path, patience) {
            Ok(bytes) if bytes.iter().all(u8::is_ascii_whitespace) => (Lineage::default(), Read::Missing),
            Ok(bytes) => match Lineage::parse(&bytes) {
                Ok(lineage) => (lineage, Read::Whole),
                Err(read) => {
                    let _ = crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Copy);
                    (Lineage::default(), read)
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Lineage::default(), Read::Missing),
            // A folder where the file should be cannot be read at all, whatever is waited for.
            Err(_) if path.is_dir() => {
                let _ = crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Copy);
                (Lineage::default(), Read::Damaged)
            }
            // The file is there and nothing is known of what it holds: it is not taken for a damaged one, which a write would put over.
            Err(_) => (Lineage::default(), Read::Unreadable),
        }
    }

    /// What a server that began over a file that it could not read (`Read::Unreadable`) has learned since, put after what the file has now
    /// that it can be read: `self` is the memory of the file as a start over it makes it (`load`: a new run, and what was open then is lost).
    /// The entries of `mine` began from nothing, so their numbers and their run are theirs alone: they are numbered after those of the file
    /// and are of the run that this memory has begun, which is what finds a pane by its number. A helper of `mine` that works in a session
    /// that the file has an entry of the same agent over in takes that row away, as it does when it begins (`supersede`). A Manager that
    /// either marked is marked; where both did, the later mark stands.
    pub fn adopt(&mut self, mine: &Lineage, now: u64) {
        let mut working = Vec::new();
        for kin in &mine.kin {
            let mut kin = kin.clone();
            kin.id = self.next;
            self.next = self.next.saturating_add(1);
            kin.run = self.run;
            if kin.ended.is_none() {
                working.push(kin.pane);
            }
            self.kin.push(kin);
        }
        for pane in working {
            self.supersede(pane);
        }
        for mark in &mine.marks {
            match self.marks.iter_mut().find(|known| known.session == mark.session) {
                Some(known) if known.at >= mark.at => {}
                Some(known) => known.clone_from(mark),
                None => self.marks.push(mark.clone()),
            }
        }
        self.prune(now);
    }

    /// What `bytes` say, or why they say nothing. The version is read first and alone, so that a file of a newer shape is known for
    /// what it is and not taken for a damaged one.
    fn parse(bytes: &[u8]) -> Result<Lineage, Read> {
        #[derive(Deserialize)]
        struct Head {
            #[serde(default)]
            version: u32,
        }
        let head: Head = serde_json::from_slice(bytes).map_err(|_| Read::Damaged)?;
        if head.version > VERSION {
            return Err(Read::Newer(head.version));
        }
        if head.version == 0 {
            return Err(Read::Damaged);
        }
        let mut lineage: Lineage = serde_json::from_slice(bytes).map_err(|_| Read::Damaged)?;
        lineage.sanitize();
        Ok(lineage)
    }

    /// Makes what was read as safe as what is added: a file that a person edited, or that another build wrote, is not trusted to have
    /// kept the cuts (a name of a megabyte, a session id that is a command).
    fn sanitize(&mut self) {
        self.version = VERSION;
        let mut next = self.next.max(1);
        for kin in &mut self.kin {
            kin.name = name_of(&kin.name);
            kin.agent = kin.agent.take().and_then(|agent| agent_of(&agent));
            kin.session = kin.session.take().and_then(|session| session_of(&session));
            kin.folder = kin.folder.take().and_then(|folder| folder_of(&folder));
            kin.said = kin.said.take().map(|said| one_line(&said)).filter(|said| !said.is_empty());
            kin.lead.agent = kin.lead.agent.take().and_then(|agent| agent_of(&agent));
            kin.lead.session = kin.lead.session.take().and_then(|session| session_of(&session));
            kin.lead.folder = kin.lead.folder.take().and_then(|folder| folder_of(&folder));
            next = next.max(kin.id.saturating_add(1));
        }
        self.next = next;
        self.marks.retain_mut(|mark| match session_of(&mark.session) {
            Some(session) => {
                mark.session = session;
                mark.agent = mark.agent.take().and_then(|agent| agent_of(&agent));
                mark.folder = mark.folder.take().and_then(|folder| folder_of(&folder));
                true
            }
            None => false,
        });
    }

    /// A server starts over this memory: a new run, and what was open is lost.
    pub fn start(&mut self, now: u64) -> usize {
        self.run = self.run.saturating_add(1);
        let lost = self.end_open(End::Lost, now);
        self.prune(now);
        lost
    }

    /// The number of this run.
    pub fn run(&self) -> u64 {
        self.run
    }

    /// What is kept, oldest first.
    pub fn kin(&self) -> &[Kin] {
        &self.kin
    }

    /// The Managers that are marked, for a test to read (the server asks `is_marked`).
    #[cfg(test)]
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Writes the file: whole or not at all, and the person's alone (`atomic_file::write`, which waits for the disk).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::atomic_file::write(path, &self.to_bytes(), crate::atomic_file::PRIVATE)
    }

    // ---- what happens to helpers -----------------------------------------------------------------------------------------

    fn find_mut(&mut self, pane: u32) -> Option<&mut Kin> {
        let run = self.run;
        self.kin.iter_mut().find(|kin| kin.run == run && kin.pane == pane)
    }

    /// Whether this run has an entry for the pane, open or over.
    pub fn knows(&self, pane: u32) -> bool {
        self.kin.iter().any(|kin| kin.run == self.run && kin.pane == pane)
    }

    /// A helper starts under `lead`. A pane that has an entry already is told again, not added twice. Gives the entry's number.
    pub fn begin(&mut self, pane: u32, lead: Lead, who: Who<'_>, now: u64) -> u64 {
        if self.knows(pane) {
            self.learn(pane, who);
            return self.find_mut(pane).map_or(0, |kin| kin.id);
        }
        let id = self.next;
        self.next = self.next.saturating_add(1);
        self.kin.push(Kin {
            id,
            run: self.run,
            pane,
            name: name_of(who.name),
            agent: who.agent.and_then(agent_of),
            session: who.session.and_then(session_of),
            folder: who.folder.and_then(folder_of),
            thread: who.thread,
            lead: Lead {
                pane: lead.pane,
                agent: lead.agent.and_then(|agent| agent_of(&agent)),
                session: lead.session.and_then(|session| session_of(&session)),
                folder: lead.folder.and_then(|folder| folder_of(&folder)),
            },
            began: now,
            ended: None,
            said: None,
            turn: None,
            busy: false,
            told: false,
        });
        self.prune(now);
        id
    }

    /// What a pane's helper is found to be, said again or for the first time: what is known is filled in, and what was known is
    /// replaced by what is said now (an agent that began a new session is in that one). Whether anything changed.
    pub fn learn(&mut self, pane: u32, who: Who<'_>) -> bool {
        let Some(kin) = self.find_mut(pane) else { return false };
        let before = (kin.agent.clone(), kin.session.clone(), kin.folder.clone(), kin.thread, kin.name.clone());
        if let Some(agent) = who.agent.and_then(agent_of) {
            kin.agent = Some(agent);
        }
        if let Some(session) = who.session.and_then(session_of) {
            kin.session = Some(session);
        }
        if let Some(folder) = who.folder.and_then(folder_of) {
            kin.folder = Some(folder);
        }
        if who.thread {
            kin.thread = true;
        }
        let name = name_of(who.name);
        if !name.is_empty() {
            kin.name = name;
        }
        before != (kin.agent.clone(), kin.session.clone(), kin.folder.clone(), kin.thread, kin.name.clone())
    }

    /// What a Manager's pane is found to be: the entries of the helpers it started in this run say it too, so that they are found
    /// under it by its session when its pane is a new one. Whether anything changed.
    pub fn learn_lead(&mut self, lead_pane: u32, agent: Option<&str>, session: Option<&str>, folder: Option<&str>) -> bool {
        let run = self.run;
        let (agent, session, folder) = (agent.and_then(agent_of), session.and_then(session_of), folder.and_then(folder_of));
        let mut changed = false;
        for kin in self.kin.iter_mut().filter(|kin| kin.run == run && kin.lead.pane == lead_pane) {
            for (slot, said) in [(&mut kin.lead.agent, &agent), (&mut kin.lead.session, &session), (&mut kin.lead.folder, &folder)] {
                if said.is_some() && slot != said {
                    slot.clone_from(said);
                    changed = true;
                }
            }
        }
        changed
    }

    /// A helper says how its turn ended (`Some`), or that it works again (`None`): what its end is worded by when the pane goes.
    pub fn turn(&mut self, pane: u32, turn: Option<End>) {
        if let Some(kin) = self.find_mut(pane).filter(|kin| kin.ended.is_none()) {
            kin.turn = turn.filter(|how| matches!(how, End::Done | End::Failed));
        }
    }

    /// A helper is at work (`true`: it works or it asks) or has stopped (`false`: its turn is done or failed). What is kept for the server
    /// that is gone: only a helper that was at work is one whose Manager is owed word of its loss. Whether anything changed.
    pub fn at_work(&mut self, pane: u32, busy: bool) -> bool {
        match self.find_mut(pane).filter(|kin| kin.ended.is_none()) {
            Some(kin) if kin.busy != busy => {
                kin.busy = busy;
                true
            }
            _ => false,
        }
    }

    /// What a helper said last, kept in one line with the secrets taken out. Words that say nothing leave what was there.
    pub fn said(&mut self, pane: u32, said: &str) {
        let line = one_line(said);
        if line.is_empty() {
            return;
        }
        if let Some(kin) = self.find_mut(pane) {
            kin.said = Some(line);
        }
    }

    /// A helper that works in a session that an entry of the same agent ended in is that helper back, whoever brought it (the Bring back
    /// button, a restored tab that a window resumed, a line typed by hand): the entry that is over is no longer a row to bring back, and a
    /// row that stayed would show one helper twice. Gives how many entries it took out.
    pub fn supersede(&mut self, pane: u32) -> usize {
        let run = self.run;
        let Some((agent, session)) = self
            .kin
            .iter()
            .find(|kin| kin.run == run && kin.pane == pane && kin.ended.is_none())
            .and_then(|kin| Some((kin.agent.clone()?, kin.session.clone()?)))
        else {
            return 0;
        };
        self.supersede_session(&agent, &session)
    }

    /// The same for an agent in a pane that has no entry: a tab that a window resumed on a new server may not be under its Manager when it says
    /// who it is, and a line typed by hand never is. Whoever works in the session of entries that are over, of the same agent, is that helper
    /// back, and a row that stayed would start it a second time on the same session. Gives how many entries it took out.
    pub fn supersede_session(&mut self, agent: &str, session: &str) -> usize {
        let (Some(agent), Some(session)) = (agent_of(agent), session_of(session)) else { return 0 };
        let before = self.kin.len();
        self.kin.retain(|other| other.ended.is_none() || other.agent.as_ref() != Some(&agent) || other.session.as_ref() != Some(&session));
        before - self.kin.len()
    }

    /// A helper's pane is gone. `closed` is whether somebody asked for it to go (a person, its Manager); `code` how the program
    /// ended, when it did by itself. Its last turn decides first (a helper that was done when it was closed is done), then the way
    /// the pane went. Whether the entry was open and is over now.
    pub fn end(&mut self, pane: u32, closed: bool, code: Option<i32>, now: u64) -> bool {
        let Some(kin) = self.find_mut(pane).filter(|kin| kin.ended.is_none()) else { return false };
        let how = match (kin.turn, closed, code) {
            (Some(turn), _, _) => turn,
            (None, true, _) => End::Closed,
            (None, false, Some(0)) => End::Done,
            (None, false, Some(_)) => End::Failed,
            (None, false, None) => End::Closed,
        };
        kin.ended = Some(Ended { how, at: now });
        kin.turn = None;
        self.prune(now);
        true
    }

    /// Every helper that still works is over, in one way: what the server does when it ends, and when it starts over a file that a
    /// server that was killed left. How many.
    pub fn end_open(&mut self, how: End, now: u64) -> usize {
        let mut count = 0;
        for kin in self.kin.iter_mut().filter(|kin| kin.ended.is_none()) {
            kin.ended = Some(Ended { how, at: now });
            kin.turn = None;
            count += 1;
        }
        count
    }

    /// A pane was put in the place of another (the agent in it was switched to its other form): what was of the old one is of the new
    /// one, and what the old one started is started by it. Nothing is ended.
    pub fn moved(&mut self, from: u32, to: u32) {
        let run = self.run;
        for kin in &mut self.kin {
            if kin.run == run && kin.pane == from {
                kin.pane = to;
            }
            if kin.run == run && kin.lead.pane == from {
                kin.lead.pane = to;
            }
        }
    }

    /// A pane that was a helper of one lead has another now (the person put it under another Manager): what is kept of it follows.
    pub fn moved_under(&mut self, pane: u32, lead: Lead) {
        let run = self.run;
        if let Some(kin) = self.kin.iter_mut().find(|kin| kin.run == run && kin.pane == pane) {
            kin.lead = Lead {
                pane: lead.pane,
                agent: lead.agent.and_then(|agent| agent_of(&agent)),
                session: lead.session.and_then(|session| session_of(&session)),
                folder: lead.folder.and_then(|folder| folder_of(&folder)),
            };
        }
    }

    // ---- what is asked of it ---------------------------------------------------------------------------------------------

    /// Whether `kin` is of the lead that is the pane `lead_pane` of this run, or the agent session `lead_session` whatever pane holds it
    /// now. The pane number counts only in the run that held it. A name or a folder never counts.
    fn belongs(&self, kin: &Kin, lead_pane: u32, lead_session: Option<&str>) -> bool {
        (kin.run == self.run && kin.lead.pane == lead_pane)
            || lead_session.is_some_and(|session| kin.lead.session.as_deref() == Some(session))
    }

    /// The helpers of one lead that are over, the newest end first, at most `most`.
    pub fn closed_of(&self, lead_pane: u32, lead_session: Option<&str>, most: usize) -> Vec<&Kin> {
        let mut found: Vec<&Kin> = self
            .kin
            .iter()
            .filter(|kin| kin.ended.is_some() && self.belongs(kin, lead_pane, lead_session))
            .collect();
        found.sort_by_key(|kin| std::cmp::Reverse((kin.at(), kin.id)));
        found.truncate(most);
        found
    }

    /// The helpers of one lead that the server lost while they were at work and whose lead's agent has not been told yet, the oldest first.
    /// A helper that had said it was done, or had never been heard, is not one: it was told when it ended, or there is nothing to tell.
    pub fn lost_unheard(&self, lead_pane: u32, lead_session: Option<&str>) -> Vec<&Kin> {
        let mut found: Vec<&Kin> = self
            .kin
            .iter()
            .filter(|kin| kin.busy && !kin.told && kin.ended.is_some_and(|ended| ended.how == End::Lost) && self.belongs(kin, lead_pane, lead_session))
            .collect();
        found.sort_by_key(|kin| (kin.at(), kin.id));
        found
    }

    /// The lead's agent was told that these helpers are over: each is told once. Whether anything changed.
    pub fn heard_ending(&mut self, ids: &[u64]) -> bool {
        let mut changed = false;
        for kin in self.kin.iter_mut().filter(|kin| !kin.told && ids.contains(&kin.id)) {
            kin.told = true;
            changed = true;
        }
        changed
    }

    /// Takes the entry of a helper that is over out of the memory when `line` is exactly what starts it again (`Kin::way_back`) under
    /// this lead: the helper is back, and a row that stayed would show it twice. Gives the entry, so that the one that is back is
    /// the same helper in what it is called and where it works.
    pub fn take_way(&mut self, lead_pane: u32, lead_session: Option<&str>, line: &str) -> Option<Kin> {
        let at = self
            .kin
            .iter()
            .position(|kin| kin.ended.is_some() && self.belongs(kin, lead_pane, lead_session) && kin.way_back().is_ok_and(|way| way == line))?;
        Some(self.kin.remove(at))
    }

    // ---- the Managers ----------------------------------------------------------------------------------------------------

    /// A Manager is marked, and is known by its agent's session id. Whether anything changed.
    pub fn mark(&mut self, session: &str, agent: Option<&str>, folder: Option<&str>, now: u64) -> bool {
        let Some(session) = session_of(session) else { return false };
        let (agent, folder) = (agent.and_then(agent_of), folder.and_then(folder_of));
        if let Some(mark) = self.marks.iter_mut().find(|mark| mark.session == session) {
            let was = mark.clone();
            mark.agent = agent.or(mark.agent.take());
            mark.folder = folder.or(mark.folder.take());
            mark.at = now;
            return was.agent != mark.agent || was.folder != mark.folder;
        }
        self.marks.push(Mark { session, agent, folder, at: now });
        self.prune(now);
        true
    }

    /// A Manager is not one any more: its mark goes. Whether there was one.
    pub fn unmark(&mut self, session: &str) -> bool {
        let before = self.marks.len();
        self.marks.retain(|mark| mark.session != session);
        self.marks.len() != before
    }

    /// Whether the agent session is a Manager that the person marked.
    pub fn is_marked(&self, session: &str) -> bool {
        self.marks.iter().any(|mark| mark.session == session)
    }

    // ---- the bounds ------------------------------------------------------------------------------------------------------

    /// Lets go of what is older than `KEPT_FOR`, and of the oldest while there are more than `MOST` (entries that are over first: a
    /// helper that works is the last to be forgotten) or `MOST_MARKS`.
    pub fn prune(&mut self, now: u64) {
        let floor = now.saturating_sub(KEPT_FOR);
        self.kin.retain(|kin| kin.at() >= floor);
        self.marks.retain(|mark| mark.at >= floor);
        if self.kin.len() > MOST {
            let mut order: Vec<(bool, u64, u64)> = self.kin.iter().map(|kin| (kin.ended.is_none(), kin.at(), kin.id)).collect();
            order.sort_unstable();
            let go: std::collections::HashSet<u64> = order.iter().take(self.kin.len() - MOST).map(|&(_, _, id)| id).collect();
            self.kin.retain(|kin| !go.contains(&kin.id));
        }
        if self.marks.len() > MOST_MARKS {
            self.marks.sort_by_key(|mark| mark.at);
            let extra = self.marks.len() - MOST_MARKS;
            self.marks.drain(..extra);
        }
    }
}

// ---- what is kept of a text ---------------------------------------------------------------------------------------------------

/// A name: one line, the controls gone, cut at a whole cluster.
fn name_of(name: &str) -> String {
    let spaced: String = name.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let one = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    graphemes::head(&one, MOST_NAME).trim_end().to_string()
}

/// What an agent said last: the first line with something in it, the secrets taken out, the controls gone (a row shows it, and what an
/// agent printed may carry an escape), cut to `MOST_SAID` letters with an ellipsis.
fn one_line(said: &str) -> String {
    let redacted = crate::report::redact(said.trim());
    let line = redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let spaced: String = line.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let line = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    if graphemes::head(&line, MOST_SAID).len() == line.len() {
        return line;
    }
    let mut cut = graphemes::head(&line, MOST_SAID - 1).trim_end().to_string();
    cut.push('\u{2026}');
    cut
}

/// An agent by the key of its card; what no card knows stays as it called itself, in a name's cut.
pub(crate) fn agent_of(word: &str) -> Option<String> {
    match vendors::by_key(word) {
        Some(vendor) => Some(vendor.spec().key.to_string()),
        None => Some(name_of(word)).filter(|name| !name.is_empty()),
    }
}

/// A session id that can be kept, which is one that can be typed after `--resume` (`sessions::valid_session_id`), within a length.
pub(crate) fn session_of(id: &str) -> Option<String> {
    (id.len() <= MOST_SESSION && crate::sessions::valid_session_id(id)).then(|| id.to_string())
}

/// Whether a session id is one that the memory keeps: one that can be typed after `--resume` and is not longer than agents write them.
pub fn keeps_session(id: &str) -> bool {
    session_of(id).is_some()
}

/// A folder as it is: whole, or not at all.
pub(crate) fn folder_of(folder: &str) -> Option<String> {
    (!folder.is_empty() && folder.len() <= MOST_FOLDER && !folder.contains('\0')).then(|| folder.to_string())
}

#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
mod held_tests;
#[cfg(test)]
mod adopt_tests;
