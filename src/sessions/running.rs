//! The sessions that run right now, whoever started them: what the group `Running` of the Sessions panel lists.
//!
//! The list of earlier sessions leaves out a session that is going on (`LIVE`), and the rows at the top of the panel are the agents of this window's own
//! panes. An agent that was started in another terminal, by a schedule or by a person in another window is in neither. Each agent leaves a trace of itself
//! that a program which only looks can read, and this is what is made of the traces, without starting an agent and without running a command:
//!
//! - Claude Code leaves a pid file for each program that runs (`<home>/sessions/<pid>.json`): the session is running while the program with that number is
//!   there (`by_pid`, `Known::Pid`);
//! - Codex, omp and pi write their session's file as they go: a file written to less than `LIVE` ago is a session that is going on, which is exactly what
//!   the list of earlier sessions leaves out, so a session is in one list and never in both (`by_write`, `Known::File`);
//! - an agent that keeps its sessions where only it can read them (Cursor Agent, OpenCode, dsh) says what it has when it is asked (`session/list`), and
//!   asking starts it, so this reads only what was asked already and only while it is fresh: dsh's log is looked at again by its time, the others say no
//!   more than when a session was last updated (`by_asked`, `Known::File` or `Known::Acp`).
//!
//! Every function of a source takes what the source holds and no more (the text of a file, a list that was read, a clock, the look at a program), so a test
//! hands it a literal and never the files of whoever runs it. `read` is the one that looks into the files of this computer, for the window; `merge` puts what
//! the sources found together; `Memory` says when the window first saw a session that no source says the start of.

use super::*;
use crate::asked;
use std::collections::HashMap;

/// How long a list that an agent gave when it was asked is believed to say what runs: asking starts the agent, so a list is not asked for again for this,
/// and what an agent said a while ago is what it said then.
pub const ASKED_FRESH: Duration = Duration::from_secs(60);

/// How far ahead of this computer's clock a time may stand and still be read as now: two clocks, or a file that was written a hair ahead.
const SKEW: Duration = Duration::from_secs(5);

/// How long after a pid file was last written a program may have begun and still be the one that wrote it. A number is given to another program when one
/// ends, and a pid file stays when its program was killed or the computer went down: a program that began later than that is another.
const REUSED_AFTER: Duration = Duration::from_secs(120);

/// The most pid files that are looked into: a folder that holds thousands of them is not one that Claude Code made.
const MOST_MARKERS: usize = 256;

/// How long a window may go without reading before it has forgotten what it saw (`Memory`): the panel was shut, and what it saw is not what is there now.
pub const FORGET_AFTER: Duration = Duration::from_secs(30);

/// How a session is known to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Known {
    /// A file of the agent's was written to a moment ago.
    File,
    /// A pid file that the agent left names a program, and that program is there.
    Pid,
    /// The agent said so when it was asked what it has.
    Acp,
    /// A program that only lists, which the agent's own list is made by, says it is there (Cursor Agent's persistent sessions).
    Listed,
}

impl Known {
    /// The word a script and a test read.
    pub fn word(self) -> &'static str {
        match self {
            Known::File => "file",
            Known::Pid => "pid",
            Known::Acp => "acp",
            Known::Listed => "list",
        }
    }

    /// How far a way of knowing is believed when two of them say one session: a program that is there is more than a file that was written, which is more
    /// than an answer that was asked for.
    fn firmness(self) -> u8 {
        match self {
            Known::Pid | Known::Listed => 3,
            Known::File => 2,
            Known::Acp => 1,
        }
    }
}

/// What an agent says one of its sessions is doing right now, where its own list says it (Claude Code's pid file does, Cursor Agent's list of
/// persistent sessions does, the file of a Codex rollout does not): the word the row says in the place of the folder, for it is the one fact of
/// the session that changes while a person watches. An agent that says none leaves the folder there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    /// A turn is going on.
    Working,
    /// The session is held for the person: a permission, a question, a dialog.
    Waiting,
    /// A shell command that the person began is running in it.
    Command,
    /// Between turns, with its screen open.
    Idle,
    /// It runs on with no screen on it (a session begun in the background, Cursor Agent's persistent session that no terminal is attached to).
    Background,
    /// Its screen is open in a terminal somewhere.
    Open,
}

impl Doing {
    /// The word the row says, and a script and a test read: short, for it stands in a chip.
    pub fn word(self) -> &'static str {
        match self {
            Doing::Working => "working",
            Doing::Waiting => "needs you",
            Doing::Command => "command",
            Doing::Idle => "idle",
            Doing::Background => "background",
            Doing::Open => "in a terminal",
        }
    }

    /// Whether the word asks something of the person: it is drawn in the colour that reads as the text of a state that waits (`warn`).
    pub fn asks(self) -> bool {
        self == Doing::Waiting
    }
}

// ---- the readers: one for each agent that has a list to read --------------------------------------------------------------

/// How often an agent's list is worth asking for, which is how it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A few small files of the agent's own: read every few seconds while the Sessions panel is open (`RUNNING_FOR`), and cheap enough that a
    /// reading which is slow is the exception.
    Files,
    /// A program that only lists, which is started to ask: asked once a minute at most while the panel is open, and what it said is believed
    /// for two minutes (`COMMAND_EVERY`, `COMMAND_BELIEVED`).
    Command,
}

/// What a look at one agent's own list found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// The sessions it says run now: there may be none.
    Said(Vec<Running>),
    /// The list could not be read, in a few words of what failed (for a script and the tip; the panel says only that it could not): the agent's
    /// own file or program answered with an error, or did not answer in time.
    Unreadable(String),
    /// There is nothing to read on this computer: the agent, or the program its list is asked of, is not here.
    Absent,
}

/// What a reader is given: the folders to look for, the clock, and what agents said they had when the window asked them (the one thing that is kept
/// by the window). Nothing in it starts an agent.
#[derive(Clone, Debug)]
pub struct Look {
    pub homes: Homes,
    pub roots: Vec<PathBuf>,
    pub now: SystemTime,
    pub caches: Vec<asked::Cache>,
}

/// The reader of one agent, as its card gives it (`VendorSpec::running`): how often it is asked, and the function that reads. A reader never starts
/// an agent, never resumes or stops a session, and never writes into an agent's folder: it reads what the agent keeps, or asks a program that
/// only lists. An agent whose list can be had only by starting something has no reader, and its card says why.
#[derive(Clone, Copy, Debug)]
pub struct Reader {
    pub way: Way,
    pub read: fn(&Look) -> Reading,
}

impl PartialEq for Reader {
    /// Two readers are one when they are asked the same way and are the same function (the cards are compared as a whole: `VendorSpec` is `Eq`).
    fn eq(&self, other: &Self) -> bool {
        self.way == other.way && std::ptr::fn_addr_eq(self.read, other.read)
    }
}

impl Eq for Reader {}

/// A session of an agent that runs now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub product: Product,
    /// The id the agent keeps the session under, which is what going back to it types.
    pub id: String,
    /// The folder it is in: where it is gone back to from.
    pub folder: PathBuf,
    /// What the agent calls it, or nothing where the source does not say (a row then says the agent's name).
    pub title: String,
    /// When it began running, where the source says (the program's own start, for Claude Code). The window counts from the first time it saw it where none does.
    pub since: Option<SystemTime>,
    /// When it was last written to, as far as the source says: what the list is put in order by, with `since`.
    pub at: SystemTime,
    pub known: Known,
    /// The file the agent keeps it in, where it is on this computer.
    pub file: Option<PathBuf>,
    /// What the agent's own list says it is doing, where it says (`Doing`).
    pub doing: Option<Doing>,
}

impl Running {
    /// The session as the row of an earlier one that goes back to it: what a press does is what a press on that row does.
    pub fn past(&self) -> Past {
        Past {
            product: self.product,
            id: self.id.clone(),
            title: self.title.clone(),
            cwd: self.folder.clone(),
            at: self.at,
            file: self.file.clone(),
            archived: false,
            named: false,
        }
    }

    /// When it began, as far as is known: the source's word, else the time of its last write.
    fn began(&self) -> SystemTime {
        self.since.unwrap_or(self.at)
    }

    /// Two sources named one session: it is the firmer one's, with the blanks of it filled from the other, the earlier start and the later write.
    fn join(&mut self, other: Running) {
        let (mut first, second) = if other.known.firmness() > self.known.firmness() { (other, self.clone()) } else { (self.clone(), other) };
        if first.title.trim().is_empty() {
            first.title = second.title;
        }
        if first.folder.as_os_str().is_empty() {
            first.folder = second.folder;
        }
        first.file = first.file.or(second.file);
        first.doing = first.doing.or(second.doing);
        first.since = match (first.since, second.since) {
            (Some(one), Some(two)) => Some(one.min(two)),
            (one, two) => one.or(two),
        };
        first.at = first.at.max(second.at);
        *self = first;
    }
}

// ---- what a program looked at is ------------------------------------------------------------------------------------------

/// What a look at a program's number found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    /// No program has that number, or it is not the person's to ask after.
    Gone,
    /// A program has it, and the system says when it began (none where it does not say).
    There(Option<SystemTime>),
}

impl Program {
    /// The look that the window takes: the number is a program that is there and has not ended (a zombie runs nothing), and when it began, as the system says
    /// (`procinfo::started_secs`), which with the number names the program, since a number is given to another when one ends.
    pub fn look(pid: i64) -> Program {
        let Ok(pid) = i32::try_from(pid) else { return Program::Gone };
        if pid <= 0 || !crate::os_process::exists(pid) || crate::procinfo::is_zombie(pid) {
            return Program::Gone;
        }
        let began = crate::procinfo::started_secs(pid).map(crate::asked::time_of).filter(|at| *at > UNIX_EPOCH);
        Program::There(began)
    }
}

// ---- Claude Code: a pid file for each program that runs -------------------------------------------------------------------

/// What a pid file of Claude Code says, as far as it is believed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marker {
    pub id: String,
    pub pid: i64,
    /// The folder it says the program was started in, when it says one.
    pub folder: Option<PathBuf>,
    /// When it says the program began, when it does.
    pub began: Option<SystemTime>,
    /// When the file was last written, as the file system says.
    pub written: Option<SystemTime>,
    /// What it says the session is doing: its `status`, and a session that was begun in the background says so (`kind`).
    pub doing: Option<Doing>,
    /// The name it says the session has (`name`: what the person called it, or what Claude Code made of the first words), cut to what a row shows.
    pub name: Option<String>,
}

/// A time that a file gives as a number: seconds, or milliseconds from the size of it (a number of seconds would be the year 5138). None for what no clock
/// holds (nothing, a negative number, an infinity) and for what no calendar does.
fn time_at(number: f64) -> Option<SystemTime> {
    if !number.is_finite() || number < 1.0 {
        return None;
    }
    let secs = if number >= 100_000_000_000.0 { number / 1000.0 } else { number };
    let at = crate::asked::time_of(secs as u64);
    (at > UNIX_EPOCH).then_some(at)
}

/// What the text of a pid file says. None for what is not one: not JSON, no number of a program that can be one, no id that can be typed after `--resume`
/// (a file may say anything for one: not one that begins with a dash either).
pub fn marker_of(text: &str, written: Option<SystemTime>) -> Option<Marker> {
    let report: Value = serde_json::from_str(text).ok()?;
    let pid = report.get("pid")?.as_i64().filter(|pid| (1..=i64::from(i32::MAX)).contains(pid))?;
    let id = report.get("sessionId")?.as_str().filter(|id| valid_session_id(id))?;
    let folder = report.get("cwd").and_then(Value::as_str).map(Path::new).filter(|folder| folder.is_absolute()).map(Path::to_path_buf);
    let began = report.get("startedAt").and_then(Value::as_f64).and_then(time_at);
    // The four kinds that Claude Code's own binary names: a session in a terminal (`interactive`), one begun in the background (`bg`), and the two
    // programs that supervise and work for those (`daemon`, `daemon-worker`), which are no session that a person goes back to. A kind that is not
    // one of the four (or one that is not a word) is not known to be a session either, and is left out; a file that says no kind is a session in a terminal.
    let background = match report.get("kind") {
        None => false,
        Some(kind) => match kind.as_str() {
            Some("interactive") => false,
            Some("bg") => true,
            _ => return None,
        },
    };
    let status = match report.get("status").and_then(Value::as_str) {
        Some("busy") => Some(Doing::Working),
        Some("waiting") => Some(Doing::Waiting),
        Some("shell") => Some(Doing::Command),
        Some("idle") => Some(Doing::Idle),
        _ => None,
    };
    // A session in the background that is idle is the one fact its row has to say; one that is busy or held says that instead.
    let doing = match (status, background) {
        (Some(Doing::Idle) | None, true) => Some(Doing::Background),
        (status, _) => status,
    };
    let name = report.get("name").and_then(Value::as_str).map(|name| shorten(&words_of(name), TITLE)).filter(|name| !name.is_empty());
    Some(Marker { id: id.to_string(), pid, folder, began, written, doing, name })
}

/// The sessions of Claude Code that run: each marker whose program is there (`look`). The title and the folder are what its transcript says (`transcript` is
/// asked for the ones that run only, and gives the session of that id, which is looked for in files), and where it has none yet (a session that no one has
/// spoken in) what the marker says of the folder. It began when the program did, where the system says, else where the marker does.
pub fn by_pid(markers: &[Marker], look: impl Fn(i64) -> Program, transcript: impl Fn(&str) -> Option<Past>) -> Vec<Running> {
    let mut found = Vec::new();
    for marker in markers {
        let Program::There(began) = look(marker.pid) else { continue };
        if let (Some(began), Some(written)) = (began, marker.written)
            && began > written + REUSED_AFTER
        {
            continue;
        }
        // The file also says when ITS program began: a program that began later than that is another one that was given the number.
        if let (Some(began), Some(started)) = (began, marker.began)
            && began > started + REUSED_AFTER
        {
            continue;
        }
        let past = transcript(&marker.id).filter(|past| past.id == marker.id);
        let Some(folder) = past.as_ref().map(|past| past.cwd.clone()).or_else(|| marker.folder.clone()) else { continue };
        // The name Claude Code gives the session is what its own list of agents shows, so it is the title; a session with none has its transcript's.
        let title = marker.name.clone().or_else(|| past.as_ref().map(|past| past.title.clone())).unwrap_or_default();
        found.push(Running {
            product: Product::Claude,
            id: marker.id.clone(),
            folder,
            title,
            since: began.or(marker.began),
            at: past.as_ref().map(|past| past.at).or(marker.written).or(began).unwrap_or(UNIX_EPOCH),
            known: Known::Pid,
            file: past.and_then(|past| past.file),
            doing: marker.doing,
        });
    }
    found
}

// ---- Codex, omp and pi: the file that is written as the session goes ------------------------------------------------------

/// Whether a file last written at `at` is of a session that is going on at `now`: written less than `LIVE` ago, the rule that the lists of earlier sessions
/// leave one out by. A time that is ahead of the clock is no write that has been.
fn going(at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(at).is_ok_and(|ago| ago < LIVE)
}

/// The sessions among `pasts` that are going on: those written to less than `LIVE` ago that no one put away.
pub fn by_write(pasts: &[Past], now: SystemTime) -> Vec<Running> {
    pasts
        .iter()
        .filter(|past| going(past.at, now) && !past.archived && valid_session_id(&past.id))
        .map(|past| Running {
            product: past.product,
            id: past.id.clone(),
            folder: past.cwd.clone(),
            title: past.title.clone(),
            since: None,
            at: past.at,
            known: Known::File,
            file: past.file.clone(),
            doing: None,
        })
        .collect()
}

// ---- Cursor Agent, OpenCode and dsh: what they said they had -------------------------------------------------------------

/// The sessions that agents said they had, which run: for an agent that keeps a file that says when a session was last written (`written`: dsh's log, read
/// again now) the file's time, as for the agents above; for the others only what the answer says, which is the time of the last update, and only while the
/// answer is fresh (`ASKED_FRESH`) and the update was just before it was given (`LIVE`). A session with no time is not one that is said to run.
pub fn by_asked(caches: &[asked::Cache], now: SystemTime, written: impl Fn(Product, &asked::Said) -> Option<SystemTime>) -> Vec<Running> {
    let now_secs = now.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (skew, fresh, live) = (SKEW.as_secs(), ASKED_FRESH.as_secs(), LIVE.as_secs());
    let mut found = Vec::new();
    for cache in caches {
        let Some(product) = Product::named(&cache.agent) else { continue };
        let answer_is_fresh = cache.when <= now_secs + skew && now_secs.saturating_sub(cache.when) <= fresh;
        for said in &cache.sessions {
            if !valid_session_id(&said.id) || said.cwd.trim().is_empty() {
                continue;
            }
            let title = said.title.as_deref().map(|title| shorten(&words_of(title), TITLE)).unwrap_or_default();
            let (known, at) = match written(product, said) {
                Some(at) if going(at, now) => (Known::File, at),
                Some(_) => continue,
                None => match said.at {
                    Some(at) if answer_is_fresh && at <= cache.when + skew && cache.when.saturating_sub(at) < live => (Known::Acp, crate::asked::time_of(at)),
                    _ => continue,
                },
            };
            found.push(Running { product, id: said.id.clone(), folder: PathBuf::from(&said.cwd), title, since: None, at, known, file: None, doing: None });
        }
    }
    found
}

// ---- what is put together -----------------------------------------------------------------------------------------------

/// Which folders the group lists: the project's and what is in it, or every folder (the list of All folders).
#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    Folders(&'a [PathBuf]),
    Everywhere,
}

/// What the sources found, as the group lists it: the sessions of a folder that is not the scope's are left out, so are the ones that a pane of this window
/// holds (`held`: the rail and the tab are the row of those), two sources that name one session are one (`Running::join`), and the newest first.
pub fn merge(found: Vec<Running>, held: &[&str], scope: Scope<'_>) -> Vec<Running> {
    let mut list: Vec<Running> = Vec::new();
    for next in found {
        if held.contains(&next.id.as_str()) {
            continue;
        }
        if let Scope::Folders(roots) = scope
            && !within(roots, &next.folder)
        {
            continue;
        }
        match list.iter_mut().find(|have| have.product == next.product && have.id == next.id) {
            Some(have) => have.join(next),
            None => list.push(next),
        }
    }
    list.sort_by(|a, b| b.began().cmp(&a.began()).then_with(|| b.at.cmp(&a.at)).then_with(|| a.product.key().cmp(b.product.key())).then_with(|| a.id.cmp(&b.id)));
    list
}

/// When the window first saw each session that runs, for the ones whose source does not say when they began: it is a count from where the window began to
/// look, and says so (`since`), never more. What was not seen to run on the last read is forgotten, and so is everything when the window did not read for
/// `FORGET_AFTER` (the panel was shut, and what it saw is not what is there).
#[derive(Clone, Debug, Default)]
pub struct Memory {
    seen: HashMap<(Product, String), SystemTime>,
    last: Option<SystemTime>,
}

impl Memory {
    /// Gives each session of `found` the time it began, as far as it is known, and forgets the sessions that are not in it.
    pub fn settle(&mut self, found: &mut [Running], now: SystemTime) {
        let kept = self.last.is_some_and(|last| now.duration_since(last).is_ok_and(|gone| gone <= FORGET_AFTER));
        if !kept {
            self.seen.clear();
        }
        self.last = Some(now);
        let running: std::collections::HashSet<(Product, &str)> = found.iter().map(|one| (one.product, one.id.as_str())).collect();
        self.seen.retain(|(product, id), _| running.contains(&(*product, id.as_str())));
        for one in found.iter_mut() {
            let first = *self.seen.entry((one.product, one.id.clone())).or_insert_with(|| one.since.unwrap_or(now));
            one.since = Some(one.since.map_or(first, |said| said.min(first)));
        }
    }
}

// ---- the files of this computer -----------------------------------------------------------------------------------------

/// The folders of a project that the agents may say a session was in: the project's, where the system says it is (an agent says where it was as the system
/// tells a program, never through a link, and the shell may say it as it was typed), and the same for each copy of it that a task made.
pub fn roots_of(root: &Path) -> Vec<PathBuf> {
    let mut places = vec![root.to_path_buf()];
    places.extend(crate::projects::copies_of(root).into_iter().map(|copy| copy.root));
    let mut roots: Vec<PathBuf> = Vec::new();
    for place in places {
        let real = crate::os_fs::canonical(&place).ok();
        for path in std::iter::once(place).chain(real) {
            if !roots.contains(&path) {
                roots.push(path);
            }
        }
    }
    roots
}

/// The pid files in `dir`: those that tell of a program, in no order. The folder not being there is told apart from it being shut to us: the first is
/// an agent that was never run here, the second is a list that cannot be read.
fn markers_in(dir: &Path) -> std::io::Result<Vec<Marker>> {
    let entries = std::fs::read_dir(dir)?;
    // The newest `MOST_MARKERS` of the `.json` files, and not the first that the folder lists: a folder that holds more than that has pid files
    // that nobody cleared (a program that was killed leaves its own), and the programs that run now are the newer ones. What is not a `.json` file
    // takes no place of one that is.
    let mut files: Vec<(Option<SystemTime>, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("json"))
        .map(|entry| (entry.metadata().ok().and_then(|meta| meta.modified().ok()), entry.path()))
        .collect();
    files.sort_by_key(|(written, _)| std::cmp::Reverse(*written));
    files.truncate(MOST_MARKERS);
    Ok(files.into_iter().filter_map(|(written, path)| read_small(&path).and_then(|text| marker_of(&text, written))).collect())
}

/// Claude Code's reader (`Way::Files`): the pid file of each program that runs, in its own folder, and the transcript of that session for the folder it
/// was in. The file is what Claude Code's own list of agents is made from, so a session of it that runs in the background is in this too.
pub fn claude_registry(look: &Look) -> Reading {
    let markers = match markers_in(&look.homes.claude.join("sessions")) {
        Ok(markers) => markers,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Reading::Absent,
        Err(error) => return Reading::Unreadable(crate::io_words::why(&error)),
    };
    let claude = Product::Claude.spec().sessions;
    Reading::Said(by_pid(&markers, Program::look, |id| {
        let store = claude?;
        store.sessions(&look.roots, store.home_in(&look.homes), look.now, true, Reach::one(id)).into_iter().find(|past| past.id == id)
    }))
}

/// The reader of an agent that writes its session's file as it goes (`Way::Files`: Codex, omp, pi): a file written less than `LIVE` ago is a session that
/// is going on. Only the files written since a session could be going on are opened, and only the newest of them (see `Reach`).
pub fn write_clock(product: Product, look: &Look) -> Reading {
    // In one folder that both are told to keep their sessions in, whose is which cannot be said: they are omp's.
    if product == Product::Pi && look.homes.pi == look.homes.omp {
        return Reading::Absent;
    }
    let Some(store) = product.spec().sessions else { return Reading::Absent };
    let reach = Reach { files: LIVE_FILES, since: look.now.checked_sub(LIVE + SKEW), only: None };
    Reading::Said(by_write(&store.sessions(&look.roots, store.home_in(&look.homes), look.now, true, reach), look.now))
}

/// The reader of an agent that keeps its sessions where only it can read them and says what it has when it is asked (`Way::Files`: dsh): what it said
/// when the window asked it (`Look::caches`), and for dsh the clock of its own log (`file_clock`). Asking an agent starts it, so this never does.
pub fn asked_clock(product: Product, look: &Look) -> Reading {
    let mine: Vec<asked::Cache> = look.caches.iter().filter(|cache| Product::named(&cache.agent) == Some(product)).cloned().collect();
    Reading::Said(by_asked(&mine, look.now, |product, said| file_clock(&look.homes, product, said)))
}

/// What the readers whose way is `Files` find in `roots`, put in one list: Claude Code's programs and the files of Codex, omp, pi and dsh. What a
/// `Command` reader says is the window's to keep, for it is asked once a minute and not every time. Nothing is started and nothing is written.
/// The window asks each reader on its own (a slow one must not hold back the rest); this is the whole look in one call, for the tests.
#[cfg(test)]
pub fn read_running(homes: &Homes, roots: &[PathBuf], now: SystemTime) -> Vec<Running> {
    let look = Look { homes: homes.clone(), roots: roots.to_vec(), now, caches: Vec::new() };
    let mut found = Vec::new();
    for product in Product::all() {
        let Some(reader) = product.spec().running.filter(|reader| reader.way == Way::Files) else { continue };
        if let Reading::Said(list) = (reader.read)(&look) {
            found.extend(list);
        }
    }
    found
}

/// What the files say of when a session that an agent only SAID it had was last written to, for `by_asked`. dsh keeps a log for each session in
/// its own folder (`dsh_time`, as the list of earlier sessions reads it for a session that dsh gave no time for); None for one whose folder
/// is not there, which leaves the answer of the agent to decide. An agent that has no file of its own to ask (Cursor Agent, OpenCode) gets the
/// epoch, which is "old": its list says `updatedAt` and no more, it is asked only every ten minutes (and asking starts the agent), so a
/// session of it is not said to run on the strength of that. What a real Cursor Agent or OpenCode shows on disk while it works is the one thing
/// to look at with the real program before this changes; the line to change after it is the `Product::Cursor | Product::OpenCode` arm below.
pub fn file_clock(homes: &Homes, product: Product, said: &asked::Said) -> Option<SystemTime> {
    match product {
        Product::Dsh => dsh_session_dirs(homes).iter().find_map(|dir| crate::vendors::dsh::dsh_time(dir, &said.cwd, &said.id)).map(crate::asked::time_of),
        Product::Cursor | Product::OpenCode => Some(SystemTime::UNIX_EPOCH),
        _ => None,
    }
}
