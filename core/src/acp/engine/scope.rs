//! What a Thread may do, as its agent last said it, and what becomes of that when a session is made again for the same Thread.
//!
//! A session that is made again for a Thread (the agent begun again for another account, woken or restarted for an update, the Thread opened again from the list, or a new session begun in the place of
//! one that the agent would not open) comes up with the access that the agent gives it. Codex's adapter matches the permissions that the saved session had to one of its modes, and a profile that the
//! saved session had and the agent does not offer now (renamed, removed, or forbidden by a policy) is its default mode, with no word of it. The chip says the new mode and nothing else does, and the
//! next message would go out with rights that the person never gave the Thread.
//!
//! The access is the agent's `mode` setting, or where the agent names its mode by an id of its own (Droid's `autonomy_level`) the setting of the category `mode`. What the Thread had is the value
//! that the agent last said of it (`Guard::seen`), and for a Thread that is opened again, or begun in a new session in the place of the one it asked for, the one that was kept on disk under that session
//! (`scopes/`). When the new session is up and what was asked of it again has been answered, the value that it says is compared with the one the Thread had: by
//! the id, and by what the card of the agent says of that id (`vendors::power::mode_row`), never by the name, which the agent may change, and never by a guess. The same id that the agent words
//! otherwise than it did (another line, with both lines said) is no access that the Thread had: Codex's adapter gives `workspace-write` the same id and name and another line where the folder configures
//! a sandbox, and the id alone would call it the same. A Thread that goes on in another folder (`Continue in project`) is a program that is begun there for the same session: what the Thread had is
//! kept for it under that folder before it is begun (`carry_access`), and it is judged as one that is opened again. What an agent says of its options
//! before it has answered the request for its session is said of a session that is not up (Devin does, for the session it loads and for one it begins): it is no word of what the Thread has, and
//! is not kept as that (`Guard::begun`). A value that is wider, or that is not known to be as narrow (an id that no row names, or none said at all), holds what would be sent: the messages stay
//! where they are and are shown waiting, with a line that says what changed, until the person presses Send now on one or picks an access. A narrower value holds nothing and is said. A pick that is wider than
//! what the Thread had is the person's word only where the agent has it: where the agent refuses it, does not answer it or says another, what the Thread had is what it is judged by (`Guard::picked_over`). An agent that is begun again while such a pick
//! waits for its answer is not asked for it: the pick is taken back as one that no answer came for, and the person picks again in the session that is up (`scope_drops_unanswered_pick`). An agent whose
//! card has no row for its modes is not touched: nothing is known of it here, and nothing is held for it.
//!
//! omp on its own protocol (`omp --mode rpc`) lists no access in its session: how freely it acts is the approval mode of its config, which the window reads and tells (`Input::Approval`). That is what the Thread has,
//! and it is kept and judged as any access is, ranked by what the card says of the same words after `--approval-mode` (`omp::approval_level`). A value that no row names, and a read that did not come, are not known,
//! and what is not known is held. A Thread that came back waits for that word silently for a moment (`approval_awaited`, `APPROVAL_WAIT`), and is held as one whose agent says none when it does not come. The engine
//! never writes omp's config: the person's pick in the chip that omp's config took is their word, and Send now is the other.
//!
//! A fork goes on in a session of its own from a Thread whose agent kept what it last said its access was, under the session that the fork is made from. That record is the only word of what the access of
//! the Thread was: the chip of the window also shows a pick that the agent never answered, or took back, or answered late, and the window gives a fork no more than the record says (`kept_access`). The
//! fork is judged by it as a session that is made again is, when the person picks an access or the first message is about to begin and not before, for the window asks it for the options that it carries
//! as soon as it is up (`Guard::deferred`): a fork that comes up wider than the Thread was, or in an access that is not known to be as narrow, holds that message until the person says so. The fork keeps
//! what its Thread had under its own session from the start, so that a fork of it, or the fork opened again, is held to the same.

use super::*;
use super::account::identity::unique;
use crate::vendors::power::{Level, mode_row};

/// The setting that is the access of a Thread: the agent's mode, as `mode_is` reads it.
const ACCESS: &str = "mode";

/// The setting that holds the access: the one called `mode`, and where the agent calls its mode by another id (Droid's `autonomy_level`), the one of the category `mode`.
fn access_of(settings: &[chat::Setting]) -> Option<&chat::Setting> {
    settings.iter().find(|setting| setting.id == ACCESS).or_else(|| settings.iter().find(|setting| setting.category == ACCESS))
}

/// The most records that the folder keeps: one for each session that said its access, the oldest go first.
const KEPT: usize = 256;

/// What an agent said its access is: the id of the value of its `mode` setting, the name that it gave the value and the line that it gave it. The id is what is compared, with what the card says of it;
/// the name is what the person reads. The line is compared only for the same id (`worded_apart`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Scope {
    /// The agent that said it, as the Thread names it: a record of another agent's is not read.
    agent: String,
    value: String,
    name: String,
    /// What the agent said the value allows (the line of its row). An adapter that keeps the id and the name of a value and changes what is behind it says so only here: Codex's `workspace-write` under a
    /// sandbox that the folder configures. A record that was kept before the line was, and a row without one, have none.
    #[serde(default)]
    words: String,
}

impl Scope {
    fn unverified(agent: &str) -> Self {
        Self { agent: agent.into(), value: String::new(), name: String::new(), words: String::new() }
    }

    // An empty record contains no grant to replay.
    fn needs_choice(&self) -> bool {
        self.value.is_empty() && self.name.is_empty() && self.words.is_empty()
    }
}

/// Limit the name and value read from the separate omp approval command.
const MOST_WORDS: usize = 400;

/// Whether the same value was worded differently: both sayings have a line, and it is not the same line. A line that is missing on either side says nothing of what changed.
fn worded_apart(was: &Scope, now: &Scope) -> bool {
    !was.words.is_empty() && !now.words.is_empty() && was.words != now.words
}

/// How a value is named to the person beside the value that it stands against: by its name, and where the other has the same name and the same id, by its line as well, which is what differs.
fn named_beside(own: &Scope, other: Option<&Scope>) -> String {
    match other {
        Some(other) if own.value == other.value && own.name == other.name && worded_apart(own, other) => format!("{} ({})", own.name, own.words),
        _ => own.name.clone(),
    }
}

/// How the access that a session came up with stands against the one the Thread had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shift {
    /// The same value, or another that the card puts at the same step of the ladder.
    Same,
    /// Known to be narrower.
    Narrower,
    /// Known to be wider.
    Broader,
    /// Not known: an id that no row of the card names, on either side, no value said at all, or the same value that the agent words otherwise than it did.
    Unclear,
}

/// A change of the access that waits for the person's word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Held {
    was: Scope,
    now: Option<Scope>,
}

/// What the engine keeps of the access of its Thread.
#[derive(Debug, Default)]
pub(super) struct Guard {
    /// What the agent last said, or what the person last chose, while nobody was comparing.
    seen: Option<Scope>,
    /// What the Thread had before a session was made again for it, until the one that came up is judged.
    restoring: Option<Scope>,
    /// What was asked of the new session again has been asked, and may be answered: only then is it judged.
    ready: bool,
    /// The settings that the next answer says are those of a session that was made again (`learn_settings` asks once): what it does not say is not what the session before it said.
    fresh: bool,
    /// What waits for the person's word.
    pub(super) held: Option<Held>,
    /// What was last written, and where, so that it is written once.
    written: Option<(PathBuf, Scope)>,
    /// The answer to the request that makes the session was taken (`scope_begin`) and no other session has been asked for since (`scope_asked`). What an agent says of its options before that answer is
    /// said of a session that is not up: Devin tells its options, and the mode it is in, before it answers the request that begins a session or goes back to one (`before_answer`).
    begun: bool,
    /// The session that the Thread went back to and the agent would not open, while a new one is begun in its place (`scope_gives_up`): what the Thread had is what was kept for that one, and the new
    /// session is judged by it when it comes up, once.
    given_up: Option<String>,
    /// What the Thread had before the person picked an access that is wider than it, until the agent says an access of its own: a pick is their word for what the Thread has only where the agent has
    /// it. An agent that refuses it, does not answer it, or takes it and says another does not give the Thread more than it had, and what is said of the Thread is what it had, not the pick.
    picked_over: Option<Scope>,
    /// A fork that is not judged yet (`scope_begin`): it is judged by what the Thread it was made from had, when the person picks an access (`scope_chosen`) or the first message is about to begin
    /// (`scope_holds_back`), and not when it comes up. The window asks a fork for the options that it carries as soon as it is up, and a comparison made before they were asked would find a fork that
    /// has not got what it was given yet, and hold a message for an access that is on its way.
    deferred: bool,
    /// What the window read of omp's approval mode and told (`Input::Approval`), for a Thread of omp on its own protocol, whose session lists no access: none until it is told in this session (`scope_begin`
    /// forgets it, for what was read before the agent came back is not what it holds now), and `Some(None)` where the read did not come. It is what the Thread has where the agent says nothing itself (`access_now`).
    told: Option<Option<Scope>>,
    /// When a Thread that waits, silently, for that word stops waiting and is held as one whose agent says no access (`scope_wait_tick`).
    until: Option<Duration>,
}

/// How long a Thread of omp that came back waits for the window to read omp's approval mode and tell it (`Input::Approval`) before it is held as one whose agent says no access: a read runs omp's own
/// `config get`, on this computer or over ssh. A window that is not there to read it, or an older one, leaves nothing to wait for forever.
const APPROVAL_WAIT: Duration = Duration::from_secs(10);

/// The words of a value that the person reads: its name, and its id where the agent gave none.
fn words_of(choice: &chat::Choose) -> String {
    if choice.name.trim().is_empty() { choice.value.clone() } else { choice.name.clone() }
}

/// Keep the same description that the adapter supplied to the menu. A shorter
/// prefix can omit the only permission that changed when a Thread reopened.
fn line_of(choice: &chat::Choose) -> String {
    crate::graphemes::head(choice.note.trim(), MOST_CHOICE_NOTE).to_string()
}

/// Where the record of the access of a session is kept in the state folder `home`: by the agent, the place of the folder and the session. The place is the folder as the system names it (`os_fs::place_text`): on Windows
/// `C:\Users\Анна\проект`, `c:/users/анна/проект/` and `\\?\C:\Users\Анна\проект` are one folder, and a Thread that goes back to its session in the folder spelled otherwise than it was left in is the same
/// Thread, held to what it had there. Found by the spelling alone, it would be taken for a new Thread, and would take whatever access its agent gave it. On a Unix the place is the folder as it is written. The
/// messages that wait are the other way (`Engine::queue_key`): a message that is kept for a folder goes only to the folder that it was said in, as it was spelled, and a record of access never sends anything.
fn scope_file(home: &Path, cwd: &Path, session: &str, agent: &str) -> PathBuf {
    // Session ids belong to one adapter. A second adapter can issue the same id in the same folder.
    let place = crate::os_fs::place_text(cwd);
    scope_file_keyed(home, &format!("scope-agent:{}:{agent}:{}:{place}:{session}", agent.len(), place.len()))
}

// A managed profile can issue the same session id as another profile or the
// default login. Use the complete folder name, never a shortened menu label.
fn profile_file(home: &Path, cwd: &Path, session: &str, agent: &str, profile: &str) -> PathBuf {
    let place = crate::os_fs::place_text(cwd);
    let key = format!("scope-profile:{}:{agent}:{}:{profile}:{}:{place}:{session}", agent.len(), profile.len(), place.len());
    scope_file_keyed(home, &key)
}

/// Where a record was kept before the place of the folder was the key: by the folder as it was spelled (the old place key on systems with one spelling). It is read, so that a Thread that was left under an
/// earlier build is held to what it had, and never written again.
fn spelled_file(home: &Path, cwd: &Path, session: &str) -> PathBuf {
    scope_file_keyed(home, &format!("scope-session:{}:{session}", cwd.display()))
}

fn scope_file_keyed(home: &Path, key: &str) -> PathBuf {
    home.join("scopes").join(format!("{:016x}.scope.json", crate::scrollsave::checksum(key.as_bytes())))
}

/// The record in `path`, where `agent` said it: none where there is none, where it cannot be read, or where another agent said it.
fn read_scope(path: &Path, agent: &str) -> Option<Scope> {
    let bytes = std::fs::read(path).ok()?;
    parse_scope(&bytes, agent)
}

fn parse_scope(bytes: &[u8], agent: &str) -> Option<Scope> {
    let record: Scope = serde_json::from_slice(bytes).ok()?;
    (record.agent == agent && (!record.value.is_empty() || record.needs_choice())).then_some(record)
}

/// Older builds keyed records by place or spelling alone. The agent inside such a record must still match.
fn read_kept(home: &Path, cwd: &Path, session: &str, agent: &str) -> Option<Scope> {
    if let Some(record) = read_scope(&scope_file(home, cwd, session, agent), agent) {
        return Some(record);
    }
    let place = scope_file_keyed(home, &format!("scope-session:{}:{session}", crate::os_fs::place_text(cwd)));
    let spelled = spelled_file(home, cwd, session);
    read_scope(&place, agent).or_else(|| if spelled == place { None } else { read_scope(&spelled, agent) })
}

fn profile_record(home: &Path, cwd: &Path, session: &str, agent: &str, profile: &str) -> Option<Scope> {
    // Only a missing file permits migration. A damaged record may have held
    // a pending choice, which an older grant must never supersede.
    match std::fs::read(profile_file(home, cwd, session, agent, profile)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if profile.is_empty() { read_kept(home, cwd, session, agent) } else { None }
        }
        Ok(bytes) => Some(parse_scope(&bytes, agent).unwrap_or_else(|| Scope::unverified(agent))),
        Err(_) => Some(Scope::unverified(agent)),
    }
}

/// What `agent` last said the access of the session `session` was, in the folder `cwd`: the id of the value of its `mode` setting, as the engine of that Thread kept it in the state folder `home`. It is
/// what the Thread had, and the only word of it: the chip of a window shows also a pick that the agent never answered, or took back, or answered late. None where nothing was kept.
#[cfg(any(test, test_support))]
pub fn kept_access_in(home: &Path, cwd: &Path, session: &str, agent: &str) -> Option<String> {
    profile_record(home, cwd, session, agent, "").filter(|record| !record.needs_choice()).map(|record| record.value)
}

/// `kept_access_in` in the state folder of this computer: what a window asks before it gives a Thread that goes on from another the access that the other had.
pub fn kept_access(cwd: &Path, session: &str, agent: &str, profile: &str) -> Option<String> {
    if !crate::vendors::session_actions::Said::full_account_name(profile) { return None }
    profile_record(&crate::config::data_dir(), cwd, session, agent, profile).filter(|record| !record.needs_choice()).map(|record| record.value)
}

/// The ways a folder may be spelled in the key of a record: as it was given, and as the system spells it. A program reads its own working folder, which the system spells with the links resolved, and a
/// folder that the person picked by a link is named by the link.
fn spelled(folder: &Path) -> Vec<PathBuf> {
    let mut spelled = vec![folder.to_path_buf()];
    if let Ok(real) = std::fs::canonicalize(folder)
        && real != folder
    {
        spelled.push(real);
    }
    spelled
}

/// What `agent` last said the access of the session `session` was in the folder `from`, kept for the same session in the folder `to` of the state folder `home`: a Thread that goes on in another
/// folder (`Continue in project`) is a program that is begun there for the session, and it looks for what the Thread had under the folder that it works in. It is judged by it as a session that is gone back to is.
/// True where the record was there and is kept under the new folder; nothing is copied where `agent` kept none for the session in `from`, and a record that was kept under `to` already is written over.
#[cfg(any(test, test_support))]
pub fn carry_access_in(home: &Path, from: &Path, to: &Path, session: &str, agent: &str) -> bool {
    carry_profile(home, from, to, session, agent, "")
}

fn carry_profile(home: &Path, from: &Path, to: &Path, session: &str, agent: &str, profile: &str) -> bool {
    let Some(record) = spelled(from).iter().find_map(|folder| profile_record(home, folder, session, agent, profile)) else { return false };
    write_project_record(home, to, session, agent, profile, &record)
}

fn write_project_record(home: &Path, to: &Path, session: &str, agent: &str, profile: &str, record: &Scope) -> bool {
    let Ok(bytes) = serde_json::to_vec(record) else { return false };
    let mut kept = false;
    let mut written: Vec<PathBuf> = Vec::new();
    for folder in spelled(to) {
        let path = profile_file(home, &folder, session, agent, profile);
        // Two spellings of a folder that are one place (Windows) are one file.
        if written.contains(&path) {
            continue;
        }
        // An incomplete quick write requires a fresh access choice on restore.
        if crate::atomic_file::write_quick(&path, &bytes, crate::atomic_file::Mode::Exact(0o600)).is_ok() {
            kept = true;
        } else if record.needs_choice() {
            return false;
        }
        written.push(path);
    }
    if let Some(folder) = profile_file(home, to, session, agent, profile).parent() {
        prune(folder);
    }
    kept
}

/// `carry_access_in` in the state folder of this computer: what the window asks before it begins the program that goes on in another folder.
pub fn carry_access(home: &Path, from: &Path, to: &Path, session: &str, agent: &str, profile: &str, selected: Option<&Path>) -> bool {
    use crate::vendors::session_actions::Said;
    if Said::full_account_name(profile) && selected.is_none_or(|dir| dir.file_name().and_then(|name| name.to_str()) == Some(profile)) {
        return carry_profile(home, from, to, session, agent, profile);
    }
    // Never use a shortened label as a path or a source of permissions. Mark
    // only the independently selected destination, even if it has an older record.
    let Some(dir) = selected.filter(|dir| Said::account_name(dir) == profile) else { return false };
    let Some(full) = dir.file_name().and_then(|name| name.to_str()) else { return false };
    if crate::accounts::valid_profile_name(full).ok() != Some(full) { return false }
    let pending = Scope::unverified(agent);
    write_project_record(home, to, session, agent, full, &pending)
}

/// The records past `KEPT`, the oldest, are taken away.
fn prune(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut records: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".scope.json"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    if records.len() <= KEPT {
        return;
    }
    records.sort();
    let extra = records.len() - KEPT;
    for (_, file) in records.into_iter().take(extra) {
        let _ = std::fs::remove_file(file);
    }
}

impl Engine {
    /// Whether the access of this Thread is looked after: a window is there to say what changed, and the card of the agent says what each of its modes allows. An agent whose card has no row
    /// for its modes is left as it was: a change of its mode is not known to be wider or narrower. A side that reads only is put in the mode that changes nothing on purpose: it is no Thread of its own.
    fn scope_tracked(&self) -> bool {
        self.chat.on && self.opts.side.is_none() && self.vendor().is_some_and(|card| !card.power.mode_power.is_empty())
    }

    /// What the agent says its access is now: the value of its `mode` setting, when the setting lists it. None where there is no such setting, or it says no value that it lists. Where there is none because the
    /// agent is omp on its own protocol, which lists no access, it is what the window read of omp's config and told (`Input::Approval`): none until it is told, and none where it could not be read.
    fn access_now(&self) -> Option<Scope> {
        let Some(setting) = access_of(&self.settings) else {
            return if self.opts.omp_rpc { self.scope.told.clone().flatten() } else { None };
        };
        let choice = unique(setting.choices.iter(), &setting.current, |row| row.value.as_str())?;
        Some(self.scope_of(choice))
    }

    /// Whether the Thread waits, silently, for the window to tell omp's approval mode: it is judged by what it had, its agent is omp on its own protocol and lists no access, the window has not said it in this
    /// session, and the words that started omp do not set the mode themselves, for the window reads nothing then. A moment only (`APPROVAL_WAIT`): the window reads it as soon as the Thread is up.
    fn approval_awaited(&self) -> bool {
        self.opts.omp_rpc
            && self.scope.restoring.is_some()
            && self.scope.told.is_none()
            && access_of(&self.settings).is_none()
            && !crate::vendors::omp::approval_pinned(&self.opts.command.join(" "))
    }

    /// Whether the engine counts the time for the access: a Thread waits for the window to tell omp's approval mode (`scope_wait_tick`).
    pub(super) fn scope_counts_time(&self) -> bool {
        self.scope.until.is_some()
    }

    /// The window read omp's approval mode, or could not (`Input::Approval`). A Thread of omp on its own protocol lists no access, so this is what it has, and it is judged as an access that an agent says is: a
    /// reconnect that finds it wider than it was, or finds none, or finds a value that the card does not name, holds what waits until the person says so, and what omp says is never written over what the Thread had.
    /// Said as the person's pick that omp's config took (`picked`) it is their word for the Thread, as a pick in the menu of an agent that lists its access is (`scope_chosen`). Nothing is written to omp's config
    /// from here, and a value that no row of the card ranks stays unknown.
    pub(super) fn told_approval(&mut self, value: Option<String>, name: String, picked: bool, out: &mut Vec<Out>) {
        if !self.opts.omp_rpc || access_of(&self.settings).is_some() {
            return;
        }
        let told = value.filter(|value| !value.is_empty() && value.trim() == value && value.chars().count() <= MOST_WORDS).map(|value| {
            let name = if name.trim().is_empty() { value.clone() } else { name.trim().to_string() };
            Scope {
                agent: self.who.clone(),
                value,
                name: crate::graphemes::head(&name, MOST_WORDS).to_string(),
                words: String::new(),
            }
        });
        self.scope.until = None;
        if picked && let Some(picked) = told.clone() {
            // The person's word for what the Thread has, whatever it came up with: what waits goes when the config has it. omp's config took it, so it is the agent that has it.
            if self.scope.held.is_some() || self.scope.restoring.is_some() {
                self.scope.restoring = Some(picked.clone());
                self.scope.ready = true;
            }
            self.scope.picked_over = None;
            self.scope.deferred = false;
            self.scope.seen = Some(picked);
        }
        self.scope.told = Some(told);
        self.scope_followed(out);
    }

    /// The time that the window was given to tell omp's approval mode is up, and it did not: what omp holds is not known, and the Thread is held as one whose agent says no access, with what it had.
    pub(super) fn scope_wait_tick(&mut self, out: &mut Vec<Out>) {
        let Some(until) = self.scope.until else { return };
        if self.now < until {
            return;
        }
        self.scope.until = None;
        if self.approval_awaited() {
            self.scope.told = Some(None);
            self.scope_followed(out);
        }
    }

    /// A value of the access as this Thread's agent says it: its id, its name and its line.
    fn scope_of(&self, choice: &chat::Choose) -> Scope {
        Scope { agent: self.who.clone(), value: choice.value.clone(), name: words_of(choice), words: line_of(choice) }
    }

    /// Whether a change of the access waits for the agent's answer: the setting says what was asked then, and not yet what the agent holds.
    pub(super) fn access_change_waits(&self) -> bool {
        let own = access_of(&self.settings).map(|setting| setting.id.as_str());
        self.changes.values().any(|change| !change.taken_back && (change.id == ACCESS || Some(change.id.as_str()) == own))
    }

    /// How `now` stands against `was`, by the ids and by the rows of the card. The same id is the same, whatever the card knows of it, unless the agent words it otherwise than it did: an adapter that
    /// keeps the id and the name of a value and changes what is behind it says so only in its line, and that is no value that the Thread had. Two ids that the card names are as the card ranks them.
    /// Anything else, a name that was changed included, is not known to be narrower.
    fn scope_shift(&self, was: &Scope, now: Option<&Scope>) -> Shift {
        if was.value.is_empty() { return Shift::Unclear }
        let Some(now) = now else { return Shift::Unclear };
        if was.value == now.value {
            return if worded_apart(was, now) { Shift::Unclear } else { Shift::Same };
        }
        // omp on its own protocol has the approval modes of its config for its access, and the card ranks them as it ranks the same words of a start line (`omp::approval_level`): a value that it does not name is unknown.
        let unrated = |value: &str| if self.opts.omp_rpc { crate::vendors::omp::approval_level(value) } else { Level::Unknown };
        let level = |value: &str| self.vendor().and_then(|card| mode_row(card, value)).map_or_else(|| unrated(value), |row| row.level);
        let (before, after) = (level(&was.value), level(&now.value));
        if after.above(before) {
            Shift::Broader
        } else if before.above(after) {
            Shift::Narrower
        } else if before != Level::Unknown && after != Level::Unknown {
            Shift::Same
        } else {
            Shift::Unclear
        }
    }

    /// The agent would not open the session that the Thread went back to, and a new one is begun in its place (`session.rs`): the Thread was in the access that was kept for the session it asked for,
    /// and the new session, whatever it comes up with, is judged by that as one that a Thread is opened again in. What was asked for is given up and no longer the Thread's session, so it is said here.
    pub(super) fn scope_gives_up(&mut self, session: Option<String>) {
        self.scope.given_up = session;
    }

    /// A session is about to say its settings, for a Thread that has had one: what the Thread had is what is judged against. `carrying` is for the agent that is begun again or woken, which has it
    /// in memory; a Thread that is opened again from its list has it on disk, where the session that is asked for was kept, and so has one that is begun in the place of a session that the agent would not
    /// open (`scope_gives_up`). A Thread that has none of either is a new one, and takes what it is given.
    pub(super) fn scope_begin(&mut self, carrying: bool) {
        let given_up = self.scope.given_up.take();
        // A fork that was not judged yet (`Guard::deferred`) has what its Thread had to be judged by still: an agent that is begun again before the first message is not let off it.
        let unjudged = if std::mem::take(&mut self.scope.deferred) { self.scope.restoring.clone() } else { None };
        self.scope.begun = true;
        self.scope.restoring = None;
        self.scope.ready = false;
        self.scope.fresh = false;
        // What the window read of omp's approval mode before this session answered is not what the session holds: it is read again when the Thread is up (`Input::Approval`).
        self.scope.told = None;
        self.scope.until = None;
        // A pick that was made while the agent was away goes with the Thread to the session that is made again for it, over what it stood in the place of (one that the agent was asked and never
        // answered is taken back before: `scope_drops_unanswered_pick`); a Thread that is opened again has none.
        if !carrying {
            self.scope.picked_over = None;
        }
        if !self.scope_tracked() {
            return;
        }
        self.scope.fresh = true;
        self.scope.restoring = if carrying {
            // A Thread that is held has not said what it has: what the person last chose or the agent said while nobody compared is nothing yet, and what was kept for the session is what it had. That
            // is what the session that comes is judged by, so that the record is not written over with the access that holds the Thread, and the hold stands until the person says so.
            self.scope.held.as_ref().map(|held| held.was.clone()).or_else(|| self.scope.seen.clone()).or(unjudged)
        } else if self.opts.fork.is_none() {
            self.opts.resume.clone().or_else(|| given_up.clone()).and_then(|session| self.scope_read(&session))
        } else {
            // A fork has what the Thread it was made from last said: judged when the person says something of the access or a message is about to begin, not before (`Guard::deferred`).
            let had = self.opts.fork.clone().and_then(|session| self.scope_read(&session));
            self.scope.deferred = had.is_some();
            had
        };
        // What the Thread had goes with it to the new session: one that is closed before the person has said anything is judged by it when it is opened again, and not by what the new session came up with.
        // A fork has it under its own session from the start, so that a fork of it, or the fork itself opened again, is held to what the first Thread had and not to what the agent gave it.
        if (given_up.is_some() || self.scope.deferred) && !carrying && self.scope.restoring.is_some() {
            self.scope.seen = self.scope.restoring.clone();
            self.scope_write();
        }
    }

    /// A session is asked for: the agent is started, begun again, woken, or asked for another session. What it says of its options until it answers is not what the Thread has: it was taken for that
    /// and written as the access of the session, over what the Thread had, and the answer was then judged against itself, so that a wider access than the Thread had held nothing.
    pub(super) fn scope_asked(&mut self) {
        self.scope.begun = false;
    }

    /// Whether the session that was asked for has not answered yet (`scope_begin` is the answer). A Thread that is at rest or at work holds a session that answered, whatever was asked since and not
    /// answered (a session that could not be opened leaves the Thread as it was).
    fn before_answer(&self) -> bool {
        !self.scope.begun && matches!(self.phase, Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login)
    }

    /// Whether the settings that are about to be learned are those that a session made again says (`scope_begin` asked): once, for the answer to the request that makes the session.
    pub(super) fn scope_fresh(&mut self) -> bool {
        std::mem::take(&mut self.scope.fresh)
    }

    /// What was asked of the new session again has been asked: the access that it says is judged, as soon as no change of it waits for the agent.
    pub(super) fn scope_end(&mut self, out: &mut Vec<Out>) {
        if self.scope.deferred {
            return;
        }
        self.scope.ready = true;
        // omp on its own protocol lists no access: what it holds is told by the window as soon as the Thread is up, and the Thread waits for that, silently and for a moment (`approval_awaited`).
        if self.approval_awaited() && self.scope.until.is_none() {
            self.scope.until = Some(self.now + APPROVAL_WAIT);
        }
        self.scope_look(out);
    }

    /// Whether nothing is to begin: the access waits for the person's word, or for the agent's answer to the change of it that a session that was made again was asked for (it is judged when that
    /// comes, and the first turn of the session is not sent in the access that the answer may refuse), or for the window's word of what omp holds, where the agent lists no access.
    pub(super) fn scope_waits(&self) -> bool {
        self.task_edit_wait.is_some() || self.scope.held.is_some() || (self.scope.restoring.is_some() && (self.access_change_waits() || self.approval_awaited()))
    }

    /// `scope_look` at a time when the Thread may be at rest: what waited for the access goes where that is settled.
    pub(super) fn scope_followed(&mut self, out: &mut Vec<Out>) {
        if self.scope_look(out) && self.phase == Phase::Idle && !self.queue.is_empty() {
            self.next(out);
        }
    }

    /// The settings were told. Where nobody compares, the value that the agent says is what the Thread has. Where a session was made again, it is judged now, if it is time. True where that
    /// is settled, or a hold is let go of: what waited for it may go.
    pub(super) fn scope_look(&mut self, out: &mut Vec<Out>) -> bool {
        // An agent that is let go of says nothing: what its chip shows then is what the person picked, and a pick is not an access that the agent has.
        if !self.scope_tracked() || self.before_answer() || self.access_change_waits() || self.approval_awaited() || self.phase == Phase::Asleep {
            return false;
        }
        let now = self.access_now();
        let Some(was) = self.scope.restoring.clone() else {
            if let Some(now) = now {
                self.scope.seen = Some(now);
                self.scope.picked_over = None;
                self.scope_write();
            }
            return false;
        };
        if !self.scope.ready {
            return false;
        }
        let shift = self.scope_shift(&was, now.as_ref());
        // A pick that is wider than what the Thread had is the person's word only where the agent has it. Where the agent refused it, did not answer it, or took it and says another, it is judged as if it
        // had not been made: by what the Thread had, which is also what is said of it (`scope_chosen`).
        let (was, shift) = match self.scope.picked_over.clone() {
            Some(over) if shift != Shift::Same || (over.needs_choice() && now.as_ref().is_none_or(|actual| actual.value != was.value)) => {
                let shift = self.scope_shift(&over, now.as_ref());
                (over, shift)
            }
            _ => (was, shift),
        };
        match (shift, now) {
            (Shift::Same | Shift::Narrower, Some(now)) => {
                self.scope.restoring = None;
                self.scope.picked_over = None;
                self.scope.seen = Some(now.clone());
                self.scope_write();
                if shift == Shift::Narrower {
                    self.scope_say(&was, Some(&now), false, out);
                }
                self.scope.held = None;
                true
            }
            (_, now) => {
                let held = Held { was, now };
                if self.scope.held.as_ref() != Some(&held) {
                    self.scope_say(&held.was, held.now.as_ref(), true, out);
                    self.scope.held = Some(held);
                }
                false
            }
        }
    }

    /// The Thread says what changed: a line in red where it holds what would be sent, a quiet one where it only tells.
    fn scope_say(&mut self, was: &Scope, now: Option<&Scope>, holds: bool, out: &mut Vec<Out>) {
        let who = self.who.clone();
        // A value that the agent worded otherwise is named with its two lines, or the sentence would say that the access is the one it had.
        let was_named = named_beside(was, now);
        let words = match (now, holds) {
            (_, true) if was.needs_choice() => tr!("Choose access for this project before sending a message. The previous account could not be verified.").to_string(),
            (Some(now), true) => tr_f!(
                "{who} now works in {now}; it had {was}. Nothing is sent until you press Send now on a message that waits, or pick an access.",
                who = who,
                now = named_beside(now, Some(was)),
                was = was_named
            ),
            (Some(now), false) => tr_f!("{who} now works in {now}; it had {was}.", who = who, now = named_beside(now, Some(was)), was = was_named),
            (None, _) => tr_f!(
                "{who} does not say what access it has now; it had {was}. Nothing is sent until you press Send now on a message that waits, or pick an access.",
                who = who,
                was = was_named
            ),
        };
        let shown = if holds { format!("{} {words}", self.look.red("\u{2717}")) } else { self.look.dim(&format!("\u{b7} {words}")) };
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words, bad: holds });
    }

    /// The person picks an access: that is their word for what the Thread has, whatever the agent came up with. Where something waits for the access, it waits for the agent to have the one that was
    /// picked, and not for the request: an agent that refuses it keeps what waits where it was, and says again what it has. A pick that is known to be wider than what the Thread had is that word
    /// only where the agent has it (`Guard::picked_over`): where it does not, what the Thread had is what is said and judged.
    pub(super) fn scope_chosen(&mut self, id: &str, value: &str) {
        if !self.scope_tracked() {
            return;
        }
        let chosen = access_of(&self.settings).filter(|setting| setting.id == id)
            .and_then(|setting| unique(setting.choices.iter(), value, |row| row.value.as_str()));
        let Some(choice) = chosen else { return };
        let picked = self.scope_of(choice);
        // What the Thread had before the pick: what an earlier pick that the agent has not answered stood over, else what it had when the session was made again, else what the agent last said.
        let had = self.scope.picked_over.take().or_else(|| self.scope.restoring.clone()).or_else(|| self.scope.seen.clone());
        let shift = had.as_ref().map(|had| self.scope_shift(had, Some(&picked)));
        self.scope.picked_over = had.filter(|before| before.needs_choice() || shift == Some(Shift::Broader));
        // Even a Thread that reopened with unchanged access may now be switching to read-only.
        // Keep new messages and the restored queue behind that choice until the agent confirms it.
        if self.scope.held.is_some() || self.scope.restoring.is_some() || shift == Some(Shift::Narrower) {
            self.scope.restoring = Some(picked.clone());
            self.scope.ready = true;
        }
        // A fork that is picked an access for is judged by that, as any Thread that is held to what it had is.
        self.scope.deferred = false;
        self.scope.seen = Some(picked);
    }

    /// The agent is begun again after a pick of the access that it never answered, and the pick is wider than what the Thread had (`picked_over`), wider than what the chip showed before it, or not known to be
    /// as narrow: the new session is not asked for it. The chip shows what the person pressed and the agent never said yes to, and carried over (`carry_chips`) it would be asked of a session whose answer
    /// lets go of everything that waits, for an access that nobody confirmed. A pick that still waits is taken back as one that no answer came for (`take_back_change`): the chip goes back to what it showed
    /// before and the Thread says that the access did not change. A pick that was taken back already is no more the Thread's: what the Thread had is what the new session is judged by (`scope_begin`), and
    /// not the pick. An answer that the old program gives late belongs to a request that is no longer one (`wake` clears the changes) and is ignored. The person picks again in the session that is up, where
    /// they still mean it. A pick that is not wider is carried as it was, and so is one that was made while the agent was away: it has no request to take back, and it is the person's word, asked once when
    /// the agent is back (`carry_choice`).
    pub(super) fn scope_drops_unanswered_pick(&mut self, out: &mut Vec<Out>) {
        if !self.scope_tracked() {
            return;
        }
        let own = access_of(&self.settings).map(|setting| setting.id.clone());
        let mut asked: Vec<(u64, String, String, bool)> = self
            .changes
            .iter()
            .filter(|(_, change)| change.id == ACCESS || Some(&change.id) == own.as_ref())
            .map(|(call, change)| (*call, change.before.clone(), change.value.clone(), change.taken_back))
            .collect();
        // The oldest was asked over what the chip showed before it, and the newest says what the person picked last. A pick that is known to be wider than what the Thread had (`picked_over`) is one even
        // where the chip showed a wider access than the Thread had before it: the agent was in it, and the Thread was held at what it had.
        asked.sort_unstable_by_key(|(call, _, _, _)| *call);
        let (Some((_, shown, _, _)), Some((_, _, picked, _))) = (asked.first(), asked.last()) else { return };
        let named = |value: &str| Scope { agent: self.who.clone(), value: value.to_string(), name: String::new(), words: String::new() };
        let wider = self.scope.picked_over.is_some() || !matches!(self.scope_shift(&named(shown), Some(&named(picked))), Shift::Same | Shift::Narrower);
        if !wider {
            return;
        }
        let picked = picked.clone();
        for (call, _, _, taken_back) in &asked {
            if !taken_back {
                self.take_back_change(*call, out);
            }
        }
        // The guard stands over the pick that was asked, and not over one that was made while the agent was away: that one is asked when the agent is back, and is the Thread's if the agent takes it.
        if self.scope.seen.as_ref().is_some_and(|seen| seen.value == picked)
            && let Some(had) = self.scope.picked_over.take()
        {
            self.scope.seen = Some(had.clone());
            if self.scope.restoring.is_some() {
                self.scope.restoring = Some(had);
            }
        }
    }

    /// The person pressed Send now on a message that waits: they have read what changed and go on in the access that the agent has.
    pub(super) fn scope_accepted(&mut self) {
        // The menu already shows a requested change while the agent may still have the wider access.
        // Only its answer can release that hold. A refusal leaves the message waiting for another press.
        if self.scope.held.as_ref().is_none_or(|held| held.was.needs_choice()) || self.access_change_waits() || self.approval_awaited() || self.before_answer() {
            return;
        }
        // An ambiguous row cannot be confirmed by pressing Send now.
        if access_of(&self.settings).is_some() && self.access_now().is_none() {
            return;
        }
        self.scope.held = None;
        self.scope.restoring = None;
        self.scope.picked_over = None;
        if let Some(now) = self.access_now() {
            self.scope.seen = Some(now);
            self.scope_write();
        }
    }

    /// The first message of a fork that nobody has judged is about to begin, or was just said to a fork at rest: what the fork came up with is compared with what its Thread had, and held there if it
    /// is wider or not known to be as narrow. It is asked before the window is told whether the message waits (`said_with`), so that a message that is held is shown waiting where it was said.
    pub(super) fn scope_judges_first(&mut self, out: &mut Vec<Out>) {
        if std::mem::take(&mut self.scope.deferred) {
            self.scope.ready = true;
            self.scope_look(out);
        }
    }

    /// A turn that would begin while the access waits for the person's word is put first in the queue, shown waiting, and begins when they have given it. None for the words that wait.
    pub(super) fn scope_holds_back(&mut self, prompt: Saying, announce: bool, out: &mut Vec<Out>) -> Option<Saying> {
        self.scope_judges_first(out);
        if !self.scope_waits() {
            return Some(prompt);
        }
        if announce {
            self.window(out, chat::Event::User { text: prompt.text.clone(), queued: true, files: prompt.files.clone() });
        }
        self.queue.push_front(prompt);
        self.save_queue();
        None
    }

    fn scope_profile(&self) -> String {
        self.account_folder().as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn scope_path(&self, session: &str) -> PathBuf {
        profile_file(&self.queue_home(), &self.opts.cwd, session, &self.who, &self.scope_profile())
    }

    /// A missing history has no baseline. An unverifiable profile requires a choice.
    fn scope_read(&self, session: &str) -> Option<Scope> {
        let home = self.queue_home();
        let profile = self.scope_profile();
        let record = profile_record(&home, &self.opts.cwd, session, &self.who, &profile);
        // Old records do not identify a managed account. Require a decision
        // without applying or disclosing another profile's access.
        if record.is_none() && !profile.is_empty() && read_kept(&home, &self.opts.cwd, session, &self.who).is_some() {
            return Some(Scope::unverified(&self.who));
        }
        record
    }

    /// What the agent last said of the access is kept under the session, once for each value. A record that cannot be written is the Thread's loss only: what comes of it is that a Thread
    /// opened again has nothing to be judged against.
    fn scope_write(&mut self) {
        let Some(seen) = self.scope.seen.clone() else { return };
        let Some(session) = self.session.clone().filter(|session| !session.is_empty()) else { return };
        let path = self.scope_path(&session);
        if self.scope.written.as_ref().is_some_and(|(at, said)| *at == path && *said == seen) {
            return;
        }
        let Ok(bytes) = serde_json::to_vec(&seen) else { return };
        if crate::atomic_file::write(&path, &bytes, crate::atomic_file::Mode::Exact(0o600)).is_ok() {
            if let Some(folder) = path.parent() {
                prune(folder);
            }
            self.scope.written = Some((path, seen));
        }
    }
}

#[cfg(test)]
mod profile_restore_tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn an_explicitly_different_destination_cannot_receive_a_short_profile_grant() {
        let home = Scratch::new("scope-transfer");
        let from = home.path().join("thread");
        let to = home.path().join("project");
        let source = profile_file(home.path(), &from, "s1", "codex", "work");
        std::fs::create_dir_all(source.parent().unwrap()).unwrap();
        std::fs::write(source, br#"{"agent":"codex","value":"agent-full-access","name":"Full"}"#).unwrap();
        assert!(!carry_access(home.path(), &from, &to, "s1", "codex", "work", Some(Path::new("profiles/alpha"))));
        assert!(profile_record(home.path(), &to, "s1", "codex", "work").is_none());
    }

    #[test]
    fn damaged_profile_cannot_revive_an_older_grant() {
        let home = Scratch::new("scope-migration");
        let cwd = home.path().join("project");
        let old = scope_file(home.path(), &cwd, "s1", "codex");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(old, br#"{"agent":"codex","value":"agent-full-access","name":"Full"}"#).unwrap();
        assert_eq!(kept_access_in(home.path(), &cwd, "s1", "codex").as_deref(), Some("agent-full-access"));
        assert!(profile_record(home.path(), &cwd, "s1", "codex", "work").is_none());

        for profile in ["", "work"] {
            let path = profile_file(home.path(), &cwd, "s1", "codex", profile);
            std::fs::write(path, b"{").unwrap();
            assert!(profile_record(home.path(), &cwd, "s1", "codex", profile).unwrap().needs_choice());
        }
        assert!(kept_access_in(home.path(), &cwd, "s1", "codex").is_none());
    }

    #[test]
    fn foreign_record_requires_choice_until_the_profile_has_its_own_access() {
        let home = Scratch::new("scope-owner");
        let cwd = home.path().join("project");
        let path = profile_file(home.path(), &cwd, "s1", "codex", "work");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let read = || profile_record(home.path(), &cwd, "s1", "codex", "work").unwrap();
        std::fs::write(&path, br#"{"agent":"other","value":"agent","name":"Agent"}"#).unwrap();
        assert!(read().needs_choice());
        std::fs::write(&path, br#"{"agent":"codex","value":"read-only","name":"Read"}"#).unwrap();
        assert_eq!(read().value, "read-only");
    }
}
