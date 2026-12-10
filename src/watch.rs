//! Hearing that the files of a project change, as it happens.
//!
//! The panels beside the panes show what git says has changed in the project and the diff of a file, and they used to look
//! at them again on a timer: two to six seconds late, and by asking git every time, whether or not anything had moved.
//! Here the folder is listened to instead (`notify`: FSEvents on a Mac), and what is heard is sorted. What git leaves out
//! is not news, nor is what a build writes, thousands of files at a time; a `git add` or a commit is, for it changes the
//! list without changing a file. What is news becomes one wake, after the files have been still for a moment, and no
//! more than one a second while they are not.
//!
//! What decides is plain functions with the times and the paths given (`Debounce`, `relevant`); `start` is the part that
//! touches the system.
//!
//! The system may also say that its own listening failed (a limit of watches reached, a folder that went away, a stream that ended):
//! the changes that came meanwhile were not heard, so a failure is news as a change is, and the listening of a project is started
//! again after a pause that grows to a bound (`Backoff`), so that a limit that stays is asked about a few times a minute and not hammered.

use ::notify::event::{MetadataKind, ModifyKind};
use ::notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long the files must have been still before they are looked at again: an editor or an agent writes a file in
/// a few steps, and git is asked after the last.
pub const QUIET: Duration = Duration::from_millis(250);
/// The most often they are looked at again while they are never still: the longest a change waits under a storm.
pub const EVERY: Duration = Duration::from_secs(1);
/// The first pause before the listening of a project is started again after the system said it failed, and the longest the pauses grow to.
const FIRST_PAUSE: Duration = Duration::from_secs(2);
const MOST_PAUSE: Duration = Duration::from_secs(60);
/// How long the system must have said nothing of failing for the next failure to be a first again.
const CALM: Duration = Duration::from_secs(300);

/// What a project keeps in these folders is not looked at, whatever its `.gitignore` says (or does not say yet, in a
/// project that was just begun): a build writes thousands of files there in a moment.
pub(crate) const NEVER: &[&str] = &["target", "node_modules", ".vesibel-cache"];

/// What of a git folder changes what git says of the project: the index (`git add`, a commit), the head (a checkout)
/// and the refs (a commit, a branch). The objects and the logs only grow, and the rest is lock files and notes.
const GIT_SAYS: &[&str] = &["index", "HEAD", "refs", "packed-refs"];

/// When what was heard is to be acted on: once the files have been still for `quiet`, never twice within `every`, and
/// when they are not still, as often as that. It keeps no clock: it is told what time it is, so that what it decides can
/// be tried with any times.
#[derive(Clone, Copy, Debug)]
pub struct Debounce {
    quiet: Duration,
    every: Duration,
    /// The first and the latest of what was heard since the last wake.
    heard: Option<(Instant, Instant)>,
    woke: Option<Instant>,
}

impl Debounce {
    pub fn new(quiet: Duration, every: Duration) -> Debounce {
        Debounce { quiet, every, heard: None, woke: None }
    }

    /// Something was heard.
    pub fn event(&mut self, now: Instant) {
        self.heard = Some(match self.heard {
            Some((first, _)) => (first, now),
            None => (now, now),
        });
    }

    /// When the wake is due, when something waits for one: after the quiet, but not before `every` has passed since
    /// the last wake, and not later than `every` after the first thing that is waiting (or a storm would never be still).
    pub fn due(&self) -> Option<Instant> {
        let (first, last) = self.heard?;
        let still = last + self.quiet;
        let spaced = self.woke.map_or(still, |woke| still.max(woke + self.every));
        Some(spaced.min(first + self.every))
    }

    /// Whether it is time to wake, now. When it is, what was waiting is answered.
    pub fn take(&mut self, now: Instant) -> bool {
        if self.due().is_none_or(|due| now < due) {
            return false;
        }
        self.heard = None;
        self.woke = Some(now);
        true
    }
}

/// Where the git folder of a project is: in it for a clone, and where the file that is there says for a linked worktree,
/// which keeps its index and its head away from its files.
pub fn git_dir(root: &Path) -> Option<PathBuf> {
    let git = root.join(".git");
    if git.is_dir() {
        return Some(git);
    }
    let text = crate::os_fs::read_note(&git)?;
    let target = Path::new(text.trim().strip_prefix("gitdir:")?.trim());
    let found = if target.is_absolute() { target.to_path_buf() } else { root.join(target) };
    crate::os_fs::canonical(&found).ok().filter(|dir| dir.is_dir())
}

/// The folder that has what the worktrees of a clone share, `info/exclude` among it: the git folder itself for a clone.
fn common_dir(git: &Path) -> PathBuf {
    crate::os_fs::read_note(&git.join("commondir"))
        .and_then(|text| crate::os_fs::canonical(git.join(text.trim())).ok())
        .unwrap_or_else(|| git.to_path_buf())
}

/// What the project leaves out: its `.gitignore` and `.git/info/exclude`. The ignore files in the folders below the
/// root are not read: what they leave out is heard, and git says that nothing changed.
fn ignore_of(root: &Path, common: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(root);
    // What is added last wins, and in git the `.gitignore` has the say over the exclude file (a `!keep.log` in the one
    // takes back what the other leaves out), so the exclude file is first. Not there is the usual.
    let _ = builder.add(common.join("info").join("exclude"));
    let _ = builder.add(root.join(".gitignore"));
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

/// Whether a change to this path is news for the panels. `root` and `git` are the project and its git folder, as they
/// really are (a link followed), for that is how the system names what it heard.
pub fn relevant(root: &Path, git: &Path, path: &Path, ignore: &Gitignore) -> bool {
    if let Ok(inside) = path.strip_prefix(git) {
        return inside.components().next().is_some_and(|first| GIT_SAYS.iter().any(|name| first.as_os_str() == *name));
    }
    let Ok(inside) = path.strip_prefix(root) else { return false };
    let mut parts = inside.components();
    match parts.next() {
        // The root itself: it was moved or taken away.
        None => return true,
        // A linked worktree has a file here, which does not change; a clone's folder was dealt with above.
        Some(first) if first.as_os_str() == ".git" => return false,
        Some(_) => {}
    }
    if inside.components().any(|part| NEVER.iter().any(|name| part.as_os_str() == *name)) {
        return false;
    }
    // The path itself, as a folder would be told: a line of the ignore file that ends in a slash is for folders only, so whether the path is one matters
    // when that is the line that decided, and the system is asked then and not before. It was asked for every path, and a build tells tens of thousands
    // in a burst: on Windows that question cost more than all the rest of what is done with a path.
    let own = ignore.matched(inside, true);
    let own = match own.inner() {
        Some(line) if line.is_only_dir() && !path.is_dir() => ignore.matched(inside, false),
        _ => own,
    };
    if !own.is_none() {
        return !own.is_ignore();
    }
    // Nothing of its own: the folders above it say, and they are folders whatever the path is.
    !inside.parent().is_some_and(|above| ignore.matched_path_or_any_parents(above, true).is_ignore())
}

/// Whether this kind of event can change what is shown: a file read is not heard on every system, and the labels that
/// Finder and Spotlight put on files (extended attributes) are not in what git says.
fn matters(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(MetadataKind::Extended)))
}

/// What is told to the thread that sorts what the system heard.
enum Heard {
    Event(Event),
    /// The system's listening said it failed, where an event was to come: what changed since is not known.
    Failed,
    Stop,
}

/// The system's listening, in a slot that a `Watch` shares with the thread that sorts: when the system's gave out, that thread puts a new one there.
type Listening = Arc<Mutex<Option<RecommendedWatcher>>>;

fn kept(watcher: RecommendedWatcher) -> Listening {
    Arc::new(Mutex::new(Some(watcher)))
}

/// The slot, taken: one whose holder panicked is a slot still.
fn held(slot: &Listening) -> MutexGuard<'_, Option<RecommendedWatcher>> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A project's folder being listened to, for as long as this lives. Dropping it stops it, and ends the thread behind it.
pub struct Watch {
    listening: Listening,
    stop: mpsc::Sender<Heard>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        // The system stops listening first, so that nothing more is passed on; then the thread that sorts is told to end.
        held(&self.listening).take();
        let _ = self.stop.send(Heard::Stop);
    }
}

/// What the callback of the system's listening does with what it is handed: an event is passed on to be sorted, and an error is passed on as a failure, never dropped, for the
/// changes that it stands in for were not heard.
fn pass_on(sender: &mpsc::Sender<Heard>, said: ::notify::Result<Event>) {
    match said {
        Ok(event) => {
            #[cfg(test)]
            storm_tests::count_heard(&event);
            let _ = sender.send(Heard::Event(event));
        }
        Err(_) => {
            let _ = sender.send(Heard::Failed);
        }
    }
}

/// How long to wait before the listening is started again, and how that grows while the system keeps failing: twice as long each time from `first` up to `most`, and from `first`
/// again once nothing has failed for `calm`. The times are given, so that what it decides can be tried with any.
struct Backoff {
    first: Duration,
    most: Duration,
    calm: Duration,
    failures: u32,
    last: Option<Instant>,
}

impl Backoff {
    fn new(first: Duration, most: Duration, calm: Duration) -> Backoff {
        Backoff { first, most, calm, failures: 0, last: None }
    }

    /// The pause after a failure that happened at `now`.
    fn failed(&mut self, now: Instant) -> Duration {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) > self.calm) {
            self.failures = 0;
        }
        self.last = Some(now);
        let pause = self.first.saturating_mul(1u32 << self.failures.min(16)).min(self.most);
        self.failures = self.failures.saturating_add(1);
        pause
    }
}

/// What the thread that sorts needs to have the system's listening started again: a way to start it (true once it listens) and the pauses between the tries.
struct Revive {
    start: Box<dyn FnMut() -> bool + Send>,
    backoff: Backoff,
}

/// What is needed to sort what was heard.
struct Rules {
    root: PathBuf,
    git: PathBuf,
    /// The git folder that has the exclude file: the same as `git`, but for a linked worktree.
    common: PathBuf,
    ignore: Gitignore,
}

impl Rules {
    fn new(root: PathBuf, git: PathBuf) -> Rules {
        let common = common_dir(&git);
        Rules { ignore: ignore_of(&root, &common), root, git, common }
    }

    /// Whether this is one of the two files that say what the project leaves out: when one is written, what was read
    /// from it when the listening began is not what it says.
    fn says_what_is_left_out(&self, path: &Path) -> bool {
        match path.file_name().and_then(|name| name.to_str()) {
            Some(".gitignore") => path == self.root.join(".gitignore"),
            Some("exclude") => path == self.common.join("info").join("exclude"),
            _ => false,
        }
    }

    fn hears(&mut self, event: &Event) -> bool {
        // The system lost some events: what changed is not known, so something did.
        if event.need_rescan() {
            return true;
        }
        if !matters(&event.kind) {
            return false;
        }
        if event.paths.iter().any(|path| self.says_what_is_left_out(path)) {
            self.ignore = ignore_of(&self.root, &self.common);
        }
        event.paths.is_empty() || event.paths.iter().any(|path| relevant(&self.root, &self.git, path, &self.ignore))
    }
}

/// Whether the folder is the home folder, where a clone of dotfiles may be rooted: every program on the computer writes
/// in a home folder, so it is no folder to listen to whole.
fn is_home(root: &Path, home: Option<PathBuf>) -> bool {
    home.and_then(|home| crate::os_fs::canonical(&home).ok()).is_some_and(|home| home == root)
}

/// Starts listening to the folder of a project, here on this computer. The wakes come on the receiver, one for a
/// stretch of changes (see `Debounce`); it ends when the listening does.
///
/// Only a clone is listened to: a folder that is not one has no changes to follow, and may be the home folder, which is
/// no folder to listen to whole (nor is it when a clone is rooted in it). What cannot be listened to (the system
/// refuses, or there is no such folder) is the reason in words, and the caller goes on looking on a timer, as it did.
pub fn start(root: &Path) -> Result<(Watch, UnboundedReceiver<()>), String> {
    let root = crate::os_fs::canonical(root).map_err(|error| crate::io_words::why(&error))?;
    if is_home(&root, crate::os_paths::home_var().map(PathBuf::from)) {
        return Err("it is the home folder".to_string());
    }
    let git = git_dir(&root).ok_or("it is not a clone")?;
    let rules = Rules::new(root, git);
    let (heard, sorted) = mpsc::channel();
    // The system's listening, as it is begun here and as it is begun again when it gave out.
    let (folder, git_folder, sender) = (rules.root.clone(), rules.git.clone(), heard.clone());
    let listen = move || -> Result<RecommendedWatcher, String> {
        let sender = sender.clone();
        let mut watcher = ::notify::recommended_watcher(move |said: ::notify::Result<Event>| pass_on(&sender, said)).map_err(|why| why.to_string())?;
        watcher.watch(&folder, RecursiveMode::Recursive).map_err(|why| why.to_string())?;
        // A linked worktree keeps its index and its head in a folder of its own, away from the files.
        if !git_folder.starts_with(&folder) {
            watcher.watch(&git_folder, RecursiveMode::Recursive).map_err(|why| why.to_string())?;
        }
        Ok(watcher)
    };
    let listening = kept(listen()?);
    crate::start_log::note("project_watch", rules.root.display());
    let slot = Arc::clone(&listening);
    let revive = Revive {
        start: Box::new(move || match listen() {
            Ok(watcher) => {
                *held(&slot) = Some(watcher);
                true
            }
            Err(_) => false,
        }),
        backoff: Backoff::new(FIRST_PAUSE, MOST_PAUSE, CALM),
    };
    let (wake, woken) = unbounded();
    std::thread::Builder::new()
        .name("cursio-watch".to_string())
        .spawn(move || sort(sorted, wake, rules, Debounce::new(QUIET, EVERY), Some(revive)))
        .map_err(|error| crate::io_words::why(&error))?;
    Ok((Watch { listening, stop: heard }, woken))
}

/// Sorts what the system heard, and wakes when it is time. It ends when it is told to, when the listening is let go of
/// (nothing can come then), or when nobody is waiting for the wakes.
fn sort(heard: mpsc::Receiver<Heard>, wake: UnboundedSender<()>, mut rules: Rules, debounce: Debounce, revive: Option<Revive>) {
    sort_by(
        heard,
        wake,
        move |event| {
            let news = rules.hears(event);
            #[cfg(test)]
            storm_tests::count_sorted(news);
            news
        },
        debounce,
        revive,
    );
}

/// `sort`, with what is news said by `hears`: a project has its rules (`Rules`), a folder of looks its own (`looks_heard`). A failure of the system's listening is news too, and where
/// there is a way to start the listening again (`revive`) it is started again after the pause that `Backoff` gives, and tried again after longer ones until the system listens.
fn sort_by(heard: mpsc::Receiver<Heard>, wake: UnboundedSender<()>, hears: impl FnMut(&Event) -> bool, debounce: Debounce, revive: Option<Revive>) {
    Sorting::new(hears, debounce, revive).run(heard, move || wake.unbounded_send(()).is_ok());
}

/// What the sorting keeps from one thing heard to the next, and what it decides from it: what is news (`hears`), when the panel is woken (`Debounce`), and when the listening is started again
/// after it failed (`Revive`). It keeps no clock: it is told what time it is, as `Debounce` and `Backoff` are, so that what it decides can be tried with any times, and `run` is the thread
/// that tells it the real one.
struct Sorting<F: FnMut(&Event) -> bool> {
    hears: F,
    debounce: Debounce,
    revive: Option<Revive>,
    /// When the listening is to be started again, from a failure until it listens.
    retry_at: Option<Instant>,
}

impl<F: FnMut(&Event) -> bool> Sorting<F> {
    fn new(hears: F, debounce: Debounce, revive: Option<Revive>) -> Sorting<F> {
        Sorting { hears, debounce, revive, retry_at: None }
    }

    /// When something is due: a wake, or the listening to be started again.
    fn due(&self) -> Option<Instant> {
        [self.debounce.due(), self.retry_at].into_iter().flatten().min()
    }

    /// What the system's listening said at `now`: an event is news when `hears` says so, and a failure is news as a change is, and sets the pause after which the listening is started again,
    /// where there is a way to start it.
    fn hear(&mut self, said: Heard, now: Instant) {
        match said {
            Heard::Event(event) => {
                if (self.hears)(&event) {
                    self.debounce.event(now);
                }
            }
            Heard::Failed => {
                self.debounce.event(now);
                if let (Some(revive), None) = (self.revive.as_mut(), self.retry_at) {
                    self.retry_at = Some(now + revive.backoff.failed(now));
                }
            }
            Heard::Stop => {}
        }
    }

    /// What is to be done at `now`: the listening is started again when its pause is over (and tried again after a longer one when the system refuses), and the answer is whether the panel
    /// is to be woken.
    fn tick(&mut self, now: Instant) -> bool {
        if let (Some(at), Some(revive)) = (self.retry_at, self.revive.as_mut())
            && now >= at
        {
            self.retry_at = None;
            if (revive.start)() {
                // What changed while nothing listened was not heard: the panel looks once more.
                self.debounce.event(now);
            } else {
                self.retry_at = Some(now + revive.backoff.failed(now));
            }
        }
        self.debounce.take(now)
    }

    /// Sorts what `heard` brings until it says to stop, or until nothing is left to bring it (the listening is let go of), or until nobody is waiting for the wakes (`wake` says whether
    /// somebody is).
    fn run(mut self, heard: mpsc::Receiver<Heard>, mut wake: impl FnMut() -> bool) {
        loop {
            let got = match self.due() {
                Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match got {
                Ok(Heard::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(said) => self.hear(said, Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.tick(Instant::now()) && !wake() {
                return;
            }
        }
    }
}

/// What each thing that the system's listening says is handed to.
type Callback = Box<dyn FnMut(::notify::Result<Event>) + Send>;

/// The system's listening of `folder`, begun with `callback`.
fn system_listening(folder: &Path, mode: RecursiveMode, callback: Callback) -> Result<Option<RecommendedWatcher>, String> {
    let mut watcher = ::notify::recommended_watcher(callback).map_err(|why| why.to_string())?;
    watcher.watch(folder, mode).map_err(|why| why.to_string())?;
    Ok(Some(watcher))
}

/// The listening of a folder as it is begun, apart from the thread that sorts what it says: the listening in its slot, the way to the sorting (`heard` is what the callback sends into and
/// what `Watch` ends the thread by, `sorted` is where the sorting takes it from), and the sorting itself.
struct Begun<F: FnMut(&Event) -> bool> {
    listening: Listening,
    heard: mpsc::Sender<Heard>,
    sorted: mpsc::Receiver<Heard>,
    sorting: Sorting<F>,
}

/// Begins the listening of a folder as the folder of looks and a plugin's folder have it. `listen` starts the system's listening, or stands in for it in a test, with the callback that it is
/// to call with whatever it says (it gives no listening to keep where it is a stand-in, and the reason where it cannot start); it is called again, with a callback of its own, when the
/// listening gave out. What the listening says goes to be sorted by `hears`, an error that it says in place of an event as a failure (`pass_on`), and the listening is started again after
/// the pauses of `Backoff`.
fn begin<F: FnMut(&Event) -> bool>(
    mut listen: impl FnMut(Callback) -> Result<Option<RecommendedWatcher>, String> + Send + 'static,
    hears: F,
    debounce: Debounce,
) -> Result<Begun<F>, String> {
    let (heard, sorted) = mpsc::channel();
    let sender = heard.clone();
    let callback = move || -> Callback {
        let sender = sender.clone();
        Box::new(move |said| pass_on(&sender, said))
    };
    let listening: Listening = Arc::new(Mutex::new(listen(callback())?));
    let slot = Arc::clone(&listening);
    let revive = Revive {
        start: Box::new(move || match listen(callback()) {
            Ok(watcher) => {
                *held(&slot) = watcher;
                true
            }
            Err(_) => false,
        }),
        backoff: Backoff::new(FIRST_PAUSE, MOST_PAUSE, CALM),
    };
    Ok(Begun { listening, heard, sorted, sorting: Sorting::new(hears, debounce, Some(revive)) })
}

/// Whether a change is news for the looks that a person wrote by hand (`schemes/NAME.toml`): a file of the folder that is a `.toml`
/// (an editor's temporary files are not), the folder itself (made, moved or taken away), and anything the system lost track of.
/// `dir` is the folder as the system names it.
pub fn looks_heard(event: &Event, dir: &Path) -> bool {
    if event.need_rescan() {
        return true;
    }
    if !matters(&event.kind) {
        return false;
    }
    event.paths.is_empty()
        || event.paths.iter().any(|path| path == dir || (path.parent() == Some(dir) && path.extension().is_some_and(|extension| extension == "toml")))
}

/// Starts listening to the folder of the looks written by hand, here on this computer. The wakes come on the receiver, one for a stretch
/// of changes (`Debounce`: after a quarter of a second of quiet, and not less than a second apart), so that a file that is saved is read
/// within about a second. The folder may not be there yet (it is made by the person who writes the first look): the folder above it is
/// listened to then, to hear it made, and the last answer is false; a caller that finds the folder there at a wake asks again, and
/// the answer is true, for the folder itself is what is listened to then. What cannot be listened to (the system refuses, or the folder
/// above is not there either) is the reason in words. When the system's listening fails later, that is heard as a change is (one wake, for what changed meanwhile was not heard), and the
/// listening is begun again after 2 seconds, and after twice as long each time it fails again, up to a minute (`Backoff`).
pub fn start_schemes(dir: &Path) -> Result<(Watch, UnboundedReceiver<()>, bool), String> {
    let inside = dir.is_dir();
    let listened = if inside { dir } else { dir.parent().ok_or("there is no folder above it")? };
    let listened = crate::os_fs::canonical(listened).map_err(|error| crate::io_words::why(&error))?;
    // Where the folder is, or will be, as the system names it.
    let named = if inside { listened.clone() } else { listened.join(dir.file_name().ok_or("it has no name")?) };
    let Begun { listening, heard, sorted, sorting } = schemes_listening(named, move |callback| system_listening(&listened, RecursiveMode::NonRecursive, callback))?;
    let (wake, woken) = unbounded();
    std::thread::Builder::new()
        .name("cursio-schemes-watch".to_string())
        .spawn(move || sorting.run(sorted, move || wake.unbounded_send(()).is_ok()))
        .map_err(|error| crate::io_words::why(&error))?;
    Ok((Watch { listening, stop: heard }, woken, inside))
}

/// The listening of the folder of looks as `start_schemes` begins it: `named` is the folder as the system names it, and `listen` starts the system's listening (`begin`). What is news is what
/// `looks_heard` says, and a failure of the listening is news too and starts it again.
fn schemes_listening(named: PathBuf, listen: impl FnMut(Callback) -> Result<Option<RecommendedWatcher>, String> + Send + 'static) -> Result<Begun<impl FnMut(&Event) -> bool>, String> {
    begin(listen, move |event| looks_heard(event, &named), Debounce::new(QUIET, EVERY))
}

/// Starts listening to a plugin folder (`src/`, `Cargo.toml`, `plugin.toml`) with a 300 ms
/// debounce using `Debounce`, without requiring the folder to be a git clone. When the system's listening fails later, that is heard as a change is (one wake), and the listening is begun
/// again after 2 seconds, and after twice as long each time it fails again, up to a minute (`Backoff`).
pub fn start_plugin(root: &Path) -> Result<(Watch, mpsc::Receiver<()>), String> {
    let root = crate::os_fs::canonical(root).map_err(|error| crate::io_words::why(&error))?;
    let watched = root.clone();
    let Begun { listening, heard, sorted, sorting } = plugin_listening(root, move |callback| system_listening(&watched, RecursiveMode::Recursive, callback))?;
    let (wake_tx, wake_rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("cursio-plugin-watch".to_string())
        .spawn(move || sorting.run(sorted, move || wake_tx.send(()).is_ok()))
        .map_err(|error| crate::io_words::why(&error))?;
    Ok((Watch { listening, stop: heard }, wake_rx))
}

/// The listening of a plugin's folder as `start_plugin` begins it: what is news is a change of a file that a plugin is built from (`is_plugin_source_path`), after 300 ms of quiet, and a failure
/// of the listening is news too and starts it again (`begin`).
fn plugin_listening(root: PathBuf, listen: impl FnMut(Callback) -> Result<Option<RecommendedWatcher>, String> + Send + 'static) -> Result<Begun<impl FnMut(&Event) -> bool>, String> {
    let news = move |event: &Event| matters(&event.kind) && event.paths.iter().any(|path| crate::plugin_build::is_plugin_source_path(&root, path));
    begin(listen, news, Debounce::new(Duration::from_millis(300), EVERY))
}

#[cfg(test)]
mod failure_tests;
#[cfg(test)]
mod folder_failure_tests;
#[cfg(test)]
mod storm_tests;
#[cfg(test)]
mod odd_names_tests;
// The test asks the program for its own counts (`testkit::process_counts`), which are there on Windows and where the window tests are built.
#[cfg(all(test, any(windows, feature = "offscreen")))]
mod leak_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-watch-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // The way the system names it: a link of the temporary folder followed.
        crate::os_fs::canonical(&dir).unwrap()
    }

    /// A project with a `.gitignore`, an exclude file and the folders of a clone.
    fn project(name: &str) -> PathBuf {
        let root = folder(name);
        fs::create_dir_all(root.join(".git/info")).unwrap();
        fs::create_dir_all(root.join(".git/objects/ab")).unwrap();
        fs::create_dir_all(root.join(".git/refs/heads")).unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join(".gitignore"), "*.log\nbuild/\ndist\n").unwrap();
        fs::write(root.join(".git/info/exclude"), "secret.txt\n").unwrap();
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        root
    }

    fn matters_to(root: &Path, path: &str) -> bool {
        let git = git_dir(root).unwrap();
        let ignore = ignore_of(root, &common_dir(&git));
        relevant(root, &git, &root.join(path), &ignore)
    }

    #[test]
    fn it_waits_for_the_files_to_be_still_and_then_wakes_once() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut debounce = Debounce::new(QUIET, EVERY);
        assert_eq!(debounce.due(), None, "nothing was heard: nothing is due");
        assert!(!debounce.take(at(5_000)));
        // Three writes in a row: it is the last that the quiet is counted from.
        debounce.event(at(0));
        debounce.event(at(100));
        debounce.event(at(200));
        assert_eq!(debounce.due(), Some(at(450)));
        assert!(!debounce.take(at(449)));
        assert!(debounce.take(at(450)));
        // The wake answered them: nothing is due until something else is heard.
        assert_eq!(debounce.due(), None);
        assert!(!debounce.take(at(10_000)));
    }

    #[test]
    fn under_a_storm_it_wakes_once_a_second_and_not_never() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut debounce = Debounce::new(QUIET, EVERY);
        let mut woke = Vec::new();
        // A file written every 10 ms for five seconds: it is never still for the quiet.
        for ms in (0..5_000).step_by(10) {
            debounce.event(at(ms));
            if debounce.take(at(ms)) {
                woke.push(ms);
            }
        }
        assert_eq!(woke, [1_000, 2_010, 3_020, 4_030], "a wake a second, the first a second after the first write");
        // It ends, and the quiet that follows is a wake of its own.
        assert!(debounce.take(at(5_000 + 250 + 1_000)));
    }

    #[test]
    fn two_wakes_are_not_less_than_a_second_apart_though_the_files_were_still_between() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut debounce = Debounce::new(QUIET, EVERY);
        debounce.event(at(0));
        assert!(debounce.take(at(250)));
        // Written again 350 ms after the wake: still for the quiet at 850, but a second is not up until 1,250.
        debounce.event(at(600));
        assert_eq!(debounce.due(), Some(at(1_250)));
        assert!(!debounce.take(at(850)));
        assert!(debounce.take(at(1_250)));
        // A long time after one wake, the next is only the quiet.
        debounce.event(at(60_000));
        assert_eq!(debounce.due(), Some(at(60_250)));
    }

    #[test]
    fn with_no_quiet_the_first_thing_wakes_at_once_and_a_burst_after_it_is_one_more() {
        // What the panels ask for when an agent says something: at once, and then no more than a wake a second.
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut debounce = Debounce::new(Duration::ZERO, EVERY);
        debounce.event(at(0));
        assert!(debounce.take(at(0)));
        for ms in [100, 200, 300, 400] {
            debounce.event(at(ms));
            assert!(!debounce.take(at(ms)), "within the second of the last wake it waits");
        }
        assert_eq!(debounce.due(), Some(at(1_000)));
        assert!(debounce.take(at(1_000)));
        assert_eq!(debounce.due(), None);
    }

    #[test]
    fn what_a_project_leaves_out_and_what_a_build_writes_is_not_news() {
        let root = project("rules");
        // Written, so that a folder that is a folder is known to be one.
        fs::create_dir_all(root.join("build/deep")).unwrap();
        for path in [
            "target/release/cursio",
            "crates/app/target/debug/x.o",
            "node_modules/left-pad/index.js",
            "debug.log",
            "src/trace.log",
            "build/deep/a.o",
            "dist",
            "secret.txt",
            ".git/objects/ab/cdef",
            ".git/logs/HEAD",
            ".git/index.lock",
            ".git/COMMIT_EDITMSG",
            ".git/config",
        ] {
            assert!(!matters_to(&root, path), "{path} is not news");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_line_that_ends_in_a_slash_leaves_out_a_folder_that_has_the_name_and_not_a_file_or_what_is_gone() {
        let root = project("folders-only");
        fs::create_dir_all(root.join("build")).unwrap();
        fs::create_dir_all(root.join("src/build")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs/build"), "a file").unwrap();
        // `build/` is for folders: the two that are folders are left out, with what is in them, and a file with that name is not, nor is a path that is not
        // there (what was taken away is told as the file that it cannot be known not to be).
        for path in ["build", "src/build", "build/a.o", "src/build/deep/a.o"] {
            assert!(!matters_to(&root, path), "{path} is left out");
        }
        for path in ["docs/build", "docs/gone/build", "gone/build"] {
            assert!(matters_to(&root, path), "{path} is news");
        }
        // A line with no slash is for both, and a folder that a later line takes back is not left out.
        fs::write(root.join(".gitignore"), "build\n!src/build/\n").unwrap();
        assert!(!matters_to(&root, "docs/build"));
        assert!(!matters_to(&root, "build"));
        assert!(matters_to(&root, "src/build"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_of_the_project_is_news_and_so_is_what_a_git_command_changes() {
        let root = project("news");
        for path in [
            "src/main.rs",
            "README.md",
            ".gitignore",
            "new/folder/file.txt",
            // A folder named like what is left out is not what is left out: only the names, and the patterns.
            "targets/a",
            "src/builder.rs",
            ".git/index",
            ".git/HEAD",
            ".git/refs/heads/main",
            ".git/packed-refs",
        ] {
            assert!(matters_to(&root, path), "{path} is news");
        }
        // The root itself, and what is not in it.
        let git = git_dir(&root).unwrap();
        let ignore = ignore_of(&root, &common_dir(&git));
        assert!(relevant(&root, &git, &root, &ignore));
        assert!(!relevant(&root, &git, Path::new("/somewhere/else/file.txt"), &ignore));
        // What a pattern takes back is not left out.
        fs::write(root.join(".gitignore"), "*.log\n!keep.log\n").unwrap();
        assert!(!matters_to(&root, "a.log"));
        assert!(matters_to(&root, "keep.log"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_git_folder_is_found_for_a_clone_and_for_a_linked_worktree_and_not_for_a_folder_that_is_neither() {
        let root = folder("gitdir");
        assert_eq!(git_dir(&root), None);
        fs::create_dir_all(root.join("clone/.git")).unwrap();
        assert_eq!(git_dir(&root.join("clone")), Some(root.join("clone/.git")));
        // A worktree has a file, with the way to its folder: written as an absolute path, or from the worktree.
        let own = root.join("main/.git/worktrees/feature");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("commondir"), "../..\n").unwrap();
        fs::create_dir_all(root.join("main/.git/info")).unwrap();
        fs::create_dir_all(root.join("wt")).unwrap();
        fs::write(root.join("wt/.git"), format!("gitdir: {}\n", own.display())).unwrap();
        assert_eq!(git_dir(&root.join("wt")), Some(own.clone()));
        fs::create_dir_all(root.join("wt2")).unwrap();
        fs::write(root.join("wt2/.git"), "gitdir: ../main/.git/worktrees/feature\n").unwrap();
        assert_eq!(git_dir(&root.join("wt2")), Some(own.clone()));
        // Its exclude file is the clone's, and it is in the folder that it names.
        assert_eq!(common_dir(&own), root.join("main/.git"));
        // A file that says nothing of the kind, or a folder that is not there.
        fs::create_dir_all(root.join("odd")).unwrap();
        fs::write(root.join("odd/.git"), "something else").unwrap();
        assert_eq!(git_dir(&root.join("odd")), None);
        fs::create_dir_all(root.join("gone")).unwrap();
        fs::write(root.join("gone/.git"), "gitdir: /cursio/is/not/here").unwrap();
        assert_eq!(git_dir(&root.join("gone")), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn what_a_linked_worktree_does_in_its_own_git_folder_is_news_too() {
        let root = folder("linked");
        let own = root.join("main/.git/worktrees/feature");
        fs::create_dir_all(own.join("logs")).unwrap();
        fs::create_dir_all(root.join("wt/src")).unwrap();
        fs::write(root.join("wt/.git"), format!("gitdir: {}\n", own.display())).unwrap();
        let wt = root.join("wt");
        let git = git_dir(&wt).unwrap();
        let ignore = ignore_of(&wt, &common_dir(&git));
        assert!(relevant(&wt, &git, &own.join("index"), &ignore));
        assert!(relevant(&wt, &git, &own.join("HEAD"), &ignore));
        assert!(!relevant(&wt, &git, &own.join("logs/HEAD"), &ignore));
        assert!(relevant(&wt, &git, &wt.join("src/lib.rs"), &ignore));
        // The file that stands for the git folder in the worktree does not change.
        assert!(!relevant(&wt, &git, &wt.join(".git"), &ignore));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_gitignore_has_the_say_over_the_exclude_file_as_it_does_in_git() {
        let root = project("order");
        // The exclude file leaves out every log, and the project's own file says that this one is not left out.
        fs::write(root.join(".git/info/exclude"), "*.log\n").unwrap();
        fs::write(root.join(".gitignore"), "!keep.log\n").unwrap();
        assert!(!matters_to(&root, "a.log"));
        assert!(matters_to(&root, "keep.log"), "git lists keep.log, so a change to it is news");
        // And the other way round: what the .gitignore leaves out is not taken back by the exclude file.
        fs::write(root.join(".gitignore"), "*.tmp\n").unwrap();
        fs::write(root.join(".git/info/exclude"), "!keep.tmp\n").unwrap();
        assert!(!matters_to(&root, "keep.tmp"), "git does not list keep.tmp");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn what_the_gitignore_leaves_out_is_read_again_when_it_is_written() {
        use ::notify::event::DataChange;
        let root = project("rewritten");
        let mut rules = Rules::new(root.clone(), git_dir(&root).unwrap());
        let written = |path: PathBuf| Event::new(EventKind::Modify(ModifyKind::Data(DataChange::Content))).add_path(path);
        assert!(!rules.hears(&written(root.join("debug.log"))), "a log is left out by the .gitignore the listening began with");
        // The person takes the logs back into the project: the file that says so is news, and so are the logs from then on.
        fs::write(root.join(".gitignore"), "build/\n").unwrap();
        assert!(rules.hears(&written(root.join(".gitignore"))));
        assert!(rules.hears(&written(root.join("debug.log"))), "the listening went on with what the .gitignore said before");
        // What is left out newly stops being news, and so does what the exclude file leaves out (it is no news in itself).
        fs::write(root.join(".gitignore"), "build/\n*.tmp\n").unwrap();
        assert!(rules.hears(&written(root.join(".gitignore"))));
        assert!(!rules.hears(&written(root.join("scratch.tmp"))));
        fs::write(root.join(".git/info/exclude"), "scratch.txt\n").unwrap();
        assert!(!rules.hears(&written(root.join(".git/info/exclude"))));
        assert!(!rules.hears(&written(root.join("scratch.txt"))), "the exclude file was written and its words are not known");
        let _ = fs::remove_dir_all(&root);
    }

    /// Waits for a wake, for as long as `wait` stretched by the slack: whether one comes.
    fn wakes_within(woken: &mut UnboundedReceiver<()>, wait: Duration) -> bool {
        let until = Instant::now() + crate::testkit::slack_for(wait);
        while Instant::now() < until {
            if woken.try_recv().is_ok() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn a_folder_that_is_not_a_clone_is_not_listened_to() {
        let root = folder("plain");
        match start(&root) {
            Err(why) => assert!(why.contains("not a clone"), "{why}"),
            Ok(_) => panic!("a folder that is no clone is not listened to"),
        }
        assert!(start(&root.join("is/not/there")).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_home_folder_is_not_listened_to_whole_even_where_a_clone_of_dotfiles_is_rooted_in_it() {
        let home = folder("home");
        assert!(is_home(&home, Some(home.clone())));
        assert!(!is_home(&home.join("project"), Some(home.clone())));
        assert!(!is_home(&home, None));
        assert!(!is_home(&home, Some(home.join("is/not/there"))));
        let _ = fs::remove_dir_all(&home);
    }

    /// The system listened to without the sorting of `start`: what it tells of a folder, kept in the order it told it. What was not news is
    /// then asked of what was really told, and not of a quiet that was waited out: a wake that is not there after a second is no more than
    /// a system that has not yet said it, when the machine is busy.
    struct Overheard {
        root: PathBuf,
        said: mpsc::Receiver<Event>,
        _watcher: RecommendedWatcher,
    }

    impl Overheard {
        /// A listening that has just begun is not yet one (`notify` on macOS starts its FSEvents run-loop on a spawned thread, and tells
        /// of the creation of the folder a moment late): it is `settle`d before it is used.
        fn begin(root: &Path) -> Overheard {
            let (told, said) = mpsc::channel();
            let mut watcher = ::notify::recommended_watcher(move |event: ::notify::Result<Event>| {
                if let Ok(event) = event {
                    let _ = told.send(event);
                }
            })
            .expect("the system can be asked to listen");
            watcher.watch(root, RecursiveMode::Recursive).expect("a folder can be listened to");
            let overheard = Overheard { root: root.to_path_buf(), said, _watcher: watcher };
            overheard.settle();
            overheard
        }

        /// Lets go of all that is on its way: a file is written until the system tells of it, and what was told before that (the system
        /// tells in the order that it saw things in) is of earlier writes.
        fn settle(&self) {
            let until = Instant::now() + Duration::from_secs(60);
            let mut round = 0;
            loop {
                round += 1;
                fs::write(self.root.join("zz-live"), round.to_string()).unwrap();
                let asked = Instant::now() + Duration::from_millis(500);
                while let Ok(event) = self.said.recv_timeout(asked.saturating_duration_since(Instant::now())) {
                    if of(&event, "zz-live") {
                        return;
                    }
                }
                assert!(Instant::now() < until, "a file was written in the folder for a minute and the system told of nothing");
            }
        }

        /// Writes the files, and then a file of its own, and returns what the system told up to the word of that file, in the order that it
        /// told it: the system tells in the order of the writes, so all that it tells of the files is before the end's. What it could not
        /// keep up with it tells as one thing, "look again" (a rescan), in the place of what it dropped, and that is in the list too. The end
        /// is written again while its word is not heard (it is the word that may have been the one dropped), so that the wait is for the thing
        /// and for as long as the machine needs.
        fn burst(&self, files: &[PathBuf], end: &str) -> Vec<Event> {
            for file in files {
                fs::write(file, "x").unwrap();
            }
            let until = Instant::now() + Duration::from_secs(60);
            let mut told = Vec::new();
            let mut round = 0;
            loop {
                round += 1;
                fs::write(self.root.join(end), round.to_string()).unwrap();
                let asked = Instant::now() + Duration::from_millis(500);
                while let Ok(event) = self.said.recv_timeout(asked.saturating_duration_since(Instant::now())) {
                    if of(&event, end) {
                        return told;
                    }
                    // What the beginning wrote may still be told of, and it is not a build's.
                    if !of(&event, "zz-live") {
                        told.push(event);
                    }
                }
                assert!(Instant::now() < until, "the system did not tell of {end} in a minute: it told of {} things", told.len());
            }
        }
    }

    fn of(event: &Event, name: &str) -> bool {
        event.paths.iter().any(|path| path.ends_with(name))
    }

    /// Whether an event is about the files of a storm and about nothing else: what a build writes (the target folder), what a commit writes (the
    /// objects of git) and what a build prints (a log that the project's own rules leave out). The sorting is asked about these and about no other
    /// event that was heard in the same time: a write of the project's own (the index, a source file, the files that say what is left out) that the
    /// system tells late on a machine that is busy is news, as it should be, and is of an earlier write and not of the storm.
    fn is_the_storms(event: &Event, root: &Path) -> bool {
        !event.paths.is_empty()
            && event.paths.iter().all(|path| {
                path.starts_with(root.join("target")) || path.starts_with(root.join(".git").join("objects")) || path.extension().is_some_and(|kind| kind == "log")
            })
    }

    fn told_of(kind: EventKind, paths: &[&str], root: &Path) -> Event {
        paths.iter().fold(Event::new(kind), |event, path| event.add_path(root.join(path)))
    }

    #[test]
    fn an_event_is_the_storms_when_every_path_of_it_is_of_the_storm_and_no_other_late_write_is() {
        let root = PathBuf::from("/cursio-watch-kind");
        let write = EventKind::Modify(ModifyKind::Data(::notify::event::DataChange::Content));
        for storm in [&["target/build0/f1.o"][..], &["target"], &[".git/objects/ab/cdef0"], &["build0.log"], &["target/build0/f1.o", "target/build0/f2.o"]] {
            assert!(is_the_storms(&told_of(write, storm, &root), &root), "{storm:?} is the storm's");
        }
        for late in [
            &[".git/index"][..],
            &["src/main.rs"],
            &[".gitignore"],
            &[".git/info/exclude"],
            &[".git/HEAD"],
            &["zz-end0"],
            &["zz-live"],
            &["target/build0/f1.o", "src/main.rs"],
            &["src/log"],
            &[],
        ] {
            assert!(!is_the_storms(&told_of(write, late, &root), &root), "{late:?} is no part of the storm: it is of an earlier write");
        }
        // A folder that only has `target` in its name is no target folder.
        assert!(!is_the_storms(&told_of(write, &["targets/x.o"], &root), &root));
        // What is said to be of the storm and is news by the rules is a fault of the rules, and this is what the test is for.
        let mut rules = Rules::new(root.clone(), root.join(".git"));
        assert!(rules.hears(&told_of(write, &["src/main.rs"], &root)), "a source file is news");
    }

    #[test]
    fn the_system_tells_when_a_file_is_written_and_a_build_is_not_told_of() {
        let root = project("system");
        let _cleanup = crate::testkit::scratch::Scratch::at(root.clone());
        // A file written, and a command of git (it changes the index, and not a file), are told of: a wake comes. The write is made again
        // until it is heard, for a listening that has just begun is not yet one. (That the wake waits for the quiet, and is one for a burst,
        // is the `Debounce` tests' above, with the times given: it is not a thing to read off a clock that a busy machine does not keep.)
        let (watch, mut woken) = start(&root).expect("a folder can be listened to");
        for (what, path) in [("a file", "src/main.rs"), ("the index", ".git/index")] {
            let until = Instant::now() + Duration::from_secs(60);
            let mut round = 0;
            loop {
                round += 1;
                fs::write(root.join(path), format!("DIRC{round}")).unwrap();
                if wakes_within(&mut woken, Duration::from_secs(2)) {
                    break;
                }
                assert!(Instant::now() < until, "{what} was written for a minute and nothing was heard");
            }
        }
        // Let go of, it ends what is behind it: nobody is waiting for a wake that cannot come.
        drop(watch);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        let ended = loop {
            match woken.try_recv() {
                Err(futures::channel::mpsc::TryRecvError::Closed) => break true,
                _ if Instant::now() > until => break false,
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        assert!(ended, "the wakes did not end with the listening");

        // What is not news is not told of: two thousand files in the target folder, and the objects of a commit, as the system tells them to
        // the same sorting `start` has. What the system could not keep up with it tells as "look again" (a rescan), which is news by what the
        // listening promises (a wake that reads the folder again): it is the machine's and not the sorting's, so it is not counted, and a
        // storm of which the system told only that is made again (up to three times) for there must be words of the files to sort.
        let overheard = Overheard::begin(&root);
        let mut rules = Rules::new(root.clone(), git_dir(&root).unwrap());
        let mut told: Vec<Event> = Vec::new();
        for attempt in 0..3 {
            // What an attempt that was cut left on its way is not the next one's.
            overheard.settle();
            let folder = root.join(format!("target/build{attempt}"));
            fs::create_dir_all(&folder).unwrap();
            let mut files: Vec<PathBuf> = (0..2_000).map(|number| folder.join(format!("f{number}.o"))).collect();
            files.push(root.join(format!(".git/objects/ab/cdef{attempt}")));
            files.push(root.join(format!("build{attempt}.log")));
            told = overheard.burst(&files, &format!("zz-end{attempt}"));
            if told.iter().any(|event| !event.need_rescan() && event.paths.iter().any(|path| path.starts_with(root.join("target")))) {
                break;
            }
        }
        let named: Vec<&Event> = told.iter().filter(|event| !event.need_rescan()).collect();
        assert!(
            named.iter().any(|event| event.paths.iter().any(|path| path.starts_with(root.join("target")))),
            "the system told of nothing of the files of a storm of two thousand in three tries, only: {:?}",
            told.iter().take(3).collect::<Vec<_>>()
        );
        // The storm's own events are asked about. What else was heard in the time (a write of the project's, told late) is news by the rules, and
        // is counted and said, and never taken for a build's.
        let storm: Vec<&&Event> = named.iter().filter(|event| is_the_storms(event, &root)).collect();
        let news: Vec<&&&Event> = storm.iter().filter(|event| rules.hears(event)).collect();
        assert!(
            news.is_empty(),
            "a build was told of ({} of {} things of the storm, {} told in all, and {} of them of other writes): {:?}",
            news.len(),
            storm.len(),
            named.len(),
            named.len() - storm.len(),
            news.iter().take(3).collect::<Vec<_>>()
        );
    }

    // ---- the looks that a person wrote by hand (build101 t3) ------------------------------------------------------

    fn change(kind: EventKind, path: PathBuf) -> Event {
        Event::new(kind).add_path(path)
    }

    #[test]
    fn a_change_to_a_toml_file_of_the_folder_of_looks_is_news_and_an_editors_files_and_other_folders_are_not() {
        use ::notify::event::{AccessKind, CreateKind, DataChange, Flag, RemoveKind};
        let dir = PathBuf::from("/config/cursio/schemes");
        let data = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        assert!(looks_heard(&change(data, dir.join("midnight.toml")), &dir));
        assert!(looks_heard(&change(EventKind::Create(CreateKind::File), dir.join("new.toml")), &dir));
        assert!(looks_heard(&change(EventKind::Remove(RemoveKind::File), dir.join("old.toml")), &dir));
        // A file that is renamed over another (how an editor saves) is a change of the file that is left.
        assert!(looks_heard(&change(EventKind::Modify(ModifyKind::Name(::notify::event::RenameMode::To)), dir.join("midnight.toml")), &dir));
        // The folder itself: made (heard from the folder above), moved or taken away.
        assert!(looks_heard(&change(EventKind::Create(CreateKind::Folder), dir.clone()), &dir));
        assert!(looks_heard(&change(EventKind::Remove(RemoveKind::Folder), dir.clone()), &dir));
        // What is not a look's file: an editor's swap, backup and lock files, notes, a file of the folder above, a file deeper down.
        for other in ["midnight.toml.swp", "midnight.toml~", "midnight.toml.lock", "4913", "notes.txt", "midnight.toml.bak"] {
            assert!(!looks_heard(&change(data, dir.join(other)), &dir), "{other}");
        }
        assert!(!looks_heard(&change(data, PathBuf::from("/config/cursio/state.json")), &dir));
        assert!(!looks_heard(&change(data, dir.join("deeper/midnight.toml")), &dir));
        assert!(!looks_heard(&change(data, PathBuf::from("/config/cursio/schemes-old/midnight.toml")), &dir));
        // A file read, and the labels that Finder puts on a file, are not changes.
        assert!(!looks_heard(&change(EventKind::Access(AccessKind::Read), dir.join("midnight.toml")), &dir));
        assert!(!looks_heard(&change(EventKind::Modify(ModifyKind::Metadata(MetadataKind::Extended)), dir.join("midnight.toml")), &dir));
        // What the system lost track of is news: something changed.
        assert!(looks_heard(&Event::new(EventKind::Other).set_flag(Flag::Rescan), &dir));
    }

    #[test]
    fn the_folder_of_looks_is_heard_when_it_is_made_and_when_a_file_is_saved_in_it() {
        let config = folder("looks");
        let dir = config.join("schemes");
        assert!(start_schemes(&config.join("is/not/there/schemes")).is_err(), "no folder above, nothing to listen to");
        let (_first, mut woken, inside) = start_schemes(&dir).expect("the folder above is listened to");
        assert!(!inside, "the folder is not there yet");
        // A listening that has just begun tells of what happens a moment late: the folder is made again until the making is heard.
        let until = Instant::now() + Duration::from_secs(60);
        let mut heard = false;
        while !heard && Instant::now() < until {
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            heard = wakes_within(&mut woken, Duration::from_millis(1500));
        }
        assert!(heard, "the making of the folder was not heard in a minute");
        // Now that it is there it is listened to itself, and a file saved in it is heard.
        let (_second, mut woken, inside) = start_schemes(&dir).expect("the folder is listened to");
        assert!(inside);
        let mut heard = false;
        let mut round = 0;
        while !heard && Instant::now() < until {
            round += 1;
            fs::write(dir.join("midnight.toml"), format!("accent = \"#00000{}\"\n", round % 10)).unwrap();
            heard = wakes_within(&mut woken, Duration::from_millis(1500));
        }
        assert!(heard, "a file saved in the folder was not heard in a minute");
        let _ = fs::remove_dir_all(&config);
    }
}
