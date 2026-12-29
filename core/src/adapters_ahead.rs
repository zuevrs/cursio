//! What a window does for an agent's adapter before a Thread of the agent asks for it, so that the Thread does not wait for it.
//!
//! The first is the person's own program: `own::too_old` runs it once for each file (`claude --version`, kept in `NAME.own`), and the first run of a file that was put on the Mac a
//! moment ago (an update of the agent) costs seconds for the system's first look at it. A Thread paid that before its adapter could start, so the window pays it as it starts.
//!
//! The second is the fetch itself (npm, 9 to 74 s in a fresh home, the whole of a first Thread's wait). A window makes it, in the background and at a low priority, at the moment the
//! agent is switched on: as the window starts (`install_ahead`, for each agent that is here and is on), on the first screen's set-up, and when the person puts the agent on in Settings
//! (Opens as Thread, In the + menu, Set up). It is made ONCE for an agent: an ask while one is going joins it and a fetch that is done is in place on the disk (`in_place`), so a second ask
//! has nothing to do. It reaches for the registry of npm and nothing else: no session, no prompt, no sign-in and no call of a vendor's with the person's login. Where it fails, its words
//! are kept for the row of the agent (`standing`) for ten minutes, and the first Thread of the agent tries by itself as it always did. The window going away ends it (`end_all`): npm is
//! stopped with all it started, as the person's Stop of a Thread's fetch stops it (`own::stop_wanted`).

use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, MutexGuard, PoisonError};

/// Asks the person's own program of each agent whose card names a floor for its version, here and now, so that a Thread that follows finds the answer written (`own::version_of_own`:
/// the file's size and time are the key). Nothing is said of what it found: an old program is told by the Thread that needs it, and a program that cannot be run is no news. For a program
/// that did not change since it was asked, this is two small reads.
pub(super) fn ask_own_versions(w: &Where) {
    for adapter in known() {
        let _ = own::too_old(w, &adapter);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The fetches that this window has on.

/// How long what a fetch that failed said is kept for the row of its agent: a page that is opened later has nothing of it, and the first Thread of the agent tries by itself in any case.
const FAILED_KEPT: Duration = Duration::from_secs(600);

/// How long the window waits for its fetches to end when it is closed: they look at the end of the window every fortieth of a second (`run_tool`).
const END_WITHIN: Duration = Duration::from_millis(2000);

/// What the fetch of one adapter is doing, or what it came to, as the row of its agent says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It goes on, and has gone on for this long.
    Going(Duration),
    /// It ended, and this is what it said.
    Failed(Failed),
}

enum Slot {
    /// Looking at whether there is anything to fetch (a few reads): nothing of it is shown.
    Looking,
    Going(Instant),
    Failed(Failed, Instant),
}

struct Entry {
    slot: Slot,
    /// Set when the window is closed: the fetch ends as a Stop ends it.
    end: Arc<AtomicBool>,
}

/// The fetches by the folder of the adapters and the agent: a test has a folder of its own, and a window has one.
type Key = (PathBuf, &'static str);

static FETCHES: Mutex<BTreeMap<Key, Entry>> = Mutex::new(BTreeMap::new());

fn fetches() -> MutexGuard<'static, BTreeMap<Key, Entry>> {
    FETCHES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The right to fetch one adapter of one folder, one at a time: a second ask while a fetch is on gets none, and joins it. What a fetch came to goes into the registry when this is dropped:
/// nothing where it ended well or was ended, and its words where it failed.
struct Claim {
    key: Key,
    end: Arc<AtomicBool>,
    failed: Option<Failed>,
}

impl Claim {
    fn take(home: &Path, name: &'static str) -> Option<Claim> {
        let key = (home.to_path_buf(), name);
        let mut fetches = fetches();
        if fetches.get(&key).is_some_and(|entry| matches!(entry.slot, Slot::Looking | Slot::Going(_))) {
            return None;
        }
        let end = Arc::new(AtomicBool::new(false));
        fetches.insert(key.clone(), Entry { slot: Slot::Looking, end: end.clone() });
        Some(Claim { key, end, failed: None })
    }

    /// There is something to fetch, and it begins: the row says so from now on.
    fn going(&self) {
        if let Some(entry) = fetches().get_mut(&self.key) {
            entry.slot = Slot::Going(Instant::now());
        }
    }

    fn ended(&self) -> bool {
        self.end.load(Ordering::SeqCst)
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut fetches = fetches();
        match self.failed.take() {
            Some(failed) => {
                if let Some(entry) = fetches.get_mut(&self.key) {
                    entry.slot = Slot::Failed(failed, Instant::now());
                }
            }
            None => {
                fetches.remove(&self.key);
            }
        }
    }
}

/// What the fetch of this agent's adapter is doing: going on, or the words of how it failed, kept for ten minutes and not once the adapter is in place (a Thread may have put it there
/// since). None where nothing was asked, the fetch went well, or the window ended it.
pub fn standing(home: &Path, name: &str) -> Option<Standing> {
    let (failed, at) = {
        let fetches = fetches();
        let (_, entry) = fetches.iter().find(|((folder, agent), _)| folder == home && *agent == name)?;
        match &entry.slot {
            Slot::Looking => return None,
            Slot::Going(since) => return Some(Standing::Going(since.elapsed())),
            Slot::Failed(failed, at) => (failed.clone(), *at),
        }
    };
    let mended = known().into_iter().find(|adapter| adapter.name == name).is_none_or(|adapter| in_place(home, &adapter));
    (at.elapsed() < FAILED_KEPT && !mended).then_some(Standing::Failed(failed))
}

/// Whether a fetch of this agent's adapter is going on: no read of the disk, so a row may ask it at every frame.
pub fn going_for(home: &Path, name: &str) -> bool {
    fetches().iter().any(|((folder, agent), entry)| folder == home && *agent == name && matches!(entry.slot, Slot::Going(_)))
}

/// Whether a fetch of this folder is on, or is being looked into: what a page that shows its words keeps looking at.
pub fn going_in(home: &Path) -> bool {
    fetches().iter().any(|((folder, _), entry)| folder == home && matches!(entry.slot, Slot::Looking | Slot::Going(_)))
}

/// The window is going away: every fetch that it has on is ended, and what npm started with it, and the window waits a moment for that to be done (npm is in a group of its own and would
/// go on after the window).
pub fn end_all() {
    end_where(None);
}

/// `end_all` for the fetches into one folder: a test has a folder of its own, and the fetches of the others go on.
#[cfg(any(test, test_support))]
fn end_in(home: &Path) {
    end_where(Some(home));
}

fn end_where(only: Option<&Path>) {
    let on = |key: &Key, entry: &Entry| only.is_none_or(|home| key.0 == home) && matches!(entry.slot, Slot::Looking | Slot::Going(_));
    for (key, entry) in fetches().iter() {
        if on(key, entry) {
            entry.end.store(true, Ordering::SeqCst);
        }
    }
    let begun = Instant::now();
    while begun.elapsed() < END_WITHIN && fetches().iter().any(|(key, entry)| on(key, entry)) {
        std::thread::sleep(Duration::from_millis(LOOK_EVERY_MS));
    }
}

/// What a fetch that was asked for came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The adapter is on this computer already: nothing was done.
    InPlace,
    /// The agent is not on this computer: its adapter is not put there for it.
    NotHere,
    /// It was put in place, or a move to the pin was.
    Fetched(Looked),
    /// The window was closed while it went on.
    Ended,
    Failed(Failed),
}

/// The fetch of a claim, as the person's own act asks for it: nothing is done where the adapter is in place or the agent is not on this computer (`here`, the person's own program
/// is found); else npm runs at a low priority, with no day's gate and no wait after a failure that a start makes (`force`: the person has just put the agent on).
fn begin(w: &Where, adapter: &Adapter, mut claim: Claim, here: &dyn Fn(&Adapter) -> bool) -> Outcome {
    if claim.ended() {
        return Outcome::Ended;
    }
    if in_place(&w.home, adapter) {
        return Outcome::InPlace;
    }
    if !here(adapter) {
        return Outcome::NotHere;
    }
    claim.going();
    let done = with_the_window_end(&claim, || {
        LOWER.with(|lower| lower.set(true));
        let done = update(w, adapter, SystemTime::now(), true, &mut |_| {});
        LOWER.with(|lower| lower.set(false));
        done
    });
    match done {
        Ok(looked) => Outcome::Fetched(looked),
        Err(failed) if failed.reason == Some(Reason::Stopped) => Outcome::Ended,
        Err(failed) => {
            claim.failed = Some(failed.clone());
            Outcome::Failed(failed)
        }
    }
}

/// Runs `fetch` on this thread with the end of the window as one of its Stops.
fn with_the_window_end<T>(claim: &Claim, fetch: impl FnOnce() -> T) -> T {
    own::end_when(Some(claim.end.clone()));
    let done = fetch();
    own::end_when(None);
    done
}

/// The fetch of an agent's adapter that the person's act asks for, done here on this thread: None where one is on already (the ask joins it), else what it came to. What a window runs on
/// a thread of its own is `fetch_for`.
#[cfg(any(test, test_support))]
pub fn fetch_in(w: &Where, adapter: &Adapter, here: &dyn Fn(&Adapter) -> bool) -> Option<Outcome> {
    Some(begin(w, adapter, Claim::take(&w.home, adapter.name)?, here))
}

/// A fetch that the launch of a window makes of one adapter that `wanted_ahead` named, as `install_quietly` makes it (the day's gate and the wait after a failure stand): the row of the
/// agent says so while it goes on and says why where it failed. A fetch that is on already is joined, and nothing is begun.
pub(super) fn quietly(w: &Where, adapter: &Adapter) -> Result<Looked, Failed> {
    let Some(mut claim) = Claim::take(&w.home, adapter.name) else { return Ok(Looked::NotDue) };
    claim.going();
    let done = with_the_window_end(&claim, || install_quietly(w, adapter));
    if let Err(failed) = &done
        && failed.reason != Some(Reason::Stopped)
    {
        claim.failed = Some(failed.clone());
    }
    done
}

/// Puts the adapter of this agent on this computer in the background, once, so that its first Thread does not wait for it (`install_in_background`). The ask is quick and reads nothing: the
/// registry has the fetch from now on (a page that looks for it finds it), and a thread does the rest. A test and a scripted window never reach for the network.
pub fn fetch_for(name: &str) {
    #[cfg(any(test, test_support))]
    ASKED.with(|asked| asked.borrow_mut().extend(known().into_iter().find(|adapter| adapter.name == name).map(|adapter| adapter.name)));
    if cfg!(test) || std::env::var_os("CURSIO_SCRIPT").is_some() || off() {
        return;
    }
    let Some(adapter) = known().into_iter().find(|adapter| adapter.name == name) else { return };
    let Some(claim) = Claim::take(&home(), adapter.name) else { return };
    let _ = std::thread::Builder::new().name("adapters-fetch".into()).spawn(move || {
        let w = Where::of_window();
        begin(&w, &adapter, claim, &|adapter| been_here(&w, adapter));
    });
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The agents that a test's thread asked a fetch for (`fetch_for`), by the cards' keys: the call itself reaches for nothing in a test.
    static ASKED: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A fetch that a test says is going on, or has failed, in a folder of its own: the entry goes when this is dropped.
#[cfg(any(test, test_support))]
pub struct Stood(Key);

#[cfg(any(test, test_support))]
impl Drop for Stood {
    fn drop(&mut self) {
        fetches().remove(&self.0);
    }
}

/// `name` is being fetched into `home`, for as long as the guard lives.
#[cfg(any(test, test_support))]
pub fn stand_in_going(home: &Path, name: &'static str) -> Stood {
    let key = (home.to_path_buf(), name);
    fetches().insert(key.clone(), Entry { slot: Slot::Going(Instant::now()), end: Arc::new(AtomicBool::new(false)) });
    Stood(key)
}

/// The fetch of `name` into `home` failed just now with `failed`, for as long as the guard lives.
#[cfg(any(test, test_support))]
pub fn stand_in_failed(home: &Path, name: &'static str, failed: Failed) -> Stood {
    let key = (home.to_path_buf(), name);
    fetches().insert(key.clone(), Entry { slot: Slot::Failed(failed, Instant::now()), end: Arc::new(AtomicBool::new(false)) });
    Stood(key)
}

/// What this thread of a test asked `fetch_for` for since it began, or last asked this.
#[cfg(any(test, test_support))]
pub fn asked() -> Vec<&'static str> {
    ASKED.with(|asked| std::mem::take(&mut *asked.borrow_mut()))
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Which agents are on.

/// Whether the person has this agent on: it is in the `+` menu (not hidden there) and it opens as a Thread, which is what the agent does where nothing was said. An agent that is hidden,
/// or that the person opens in its own screen, has no Thread that waits for an adapter, so a window does not put one on the computer for it as it starts; the person who puts it on in
/// Settings is the one that begins its fetch (`settings_ui::agents_page::switch_on`).
pub fn is_on(config: &config::Config, adapter: &Adapter) -> bool {
    !config.agent_menu.is_hidden(&crate::catalogue::id_of_known(adapter.display)) && crate::agents::opens_in(config, adapter.display) == crate::agents::Form::Chat
}

/// The cards' keys of the agents that have an adapter and are on, as this config says it (`is_on`): what a window puts on the computer as it starts.
pub fn on_in(config: &config::Config) -> Vec<&'static str> {
    known().into_iter().filter(|adapter| is_on(config, adapter)).map(|adapter| adapter.name).collect()
}

/// What a window asks to be put on the computer as it starts: none at all on the first launch, and the agents that are on on every later one. The first launch asks for nothing, and does not
/// even tidy the adapters that are there: the welcome has not been read, nobody has said which agent is theirs or confirmed what the first run may do, and an adapter fetched now would be a
/// download that nobody agreed to (one that stays when the person skips the welcome). The agent that is chosen there is fetched when the person confirms it.
pub fn startup_set(config: &config::Config, welcome_read: bool) -> Option<Vec<&'static str>> {
    welcome_read.then(|| on_in(config))
}

#[cfg(test)]
#[path = "adapters_ahead_tests.rs"]
mod tests;
