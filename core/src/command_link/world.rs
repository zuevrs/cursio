//! What the window acts on when it links the command: this Mac, or a made-up one.
//!
//! The real one is the person's home and the login shell they use: Settings and the palette ask it, and what they do is a link in one
//! of the person's folders. A test, a scripted run, the offscreen build and a picture must never write into the home of whoever runs
//! them, so there the same code (`state`, `install`, `remove`: nothing is faked but the disk and what the shell says) acts on a Mac that
//! is made of a few entries in memory, with the same words and the same paths every time. `CURSIO_FAKE_COMMAND_LINK` names which Mac:
//! the app that is missing a link (the default), one that has nowhere to put it, one that has it, one whose link is stale, one whose link goes
//! to another install of Cursio that is there, one with a `cursio` of somebody else's, one whose shell cannot be asked, one whose Cursio is
//! not in Applications, and two Windows, one whose PATH has no `cursio` and one whose PATH has it.

use super::first_run::{self, FirstRun};
use super::{Disk, Done, Entry, Gathered, Know, OnWindows, Outside, RealDisk, State, by_hand_for};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Which made-up Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// A link is wanted and has a place (`~/.local/bin`).
    Missing,
    /// A link is wanted and none of the four places can have it.
    NoPlace,
    /// The link is there and goes to this app.
    Linked,
    /// The link is there and goes to an app that is gone.
    Stale,
    /// The link is there and goes to another install of Cursio that is there: it is that install's, and a removal leaves it.
    Another,
    /// A `cursio` of somebody else's is in `/opt/homebrew/bin`.
    Elsewhere,
    /// The shell does not answer.
    Unknown,
    /// This Cursio is not in Applications.
    Outside,
    /// A Windows, where Cursio makes no link and the PATH has no `cursio`.
    Windows,
    /// A Windows whose PATH has a `cursio`.
    WindowsOnPath,
}

impl Made {
    /// The word of `CURSIO_FAKE_COMMAND_LINK`; a word that is none of them is the default.
    pub fn from_word(word: &str) -> Made {
        match word {
            "no_place" => Made::NoPlace,
            "linked" => Made::Linked,
            "stale" => Made::Stale,
            "another" => Made::Another,
            "elsewhere" => Made::Elsewhere,
            "unknown" => Made::Unknown,
            "outside" => Made::Outside,
            "windows" => Made::Windows,
            "windows_on_path" => Made::WindowsOnPath,
            _ => Made::Missing,
        }
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// Which Mac a test of this thread wants: the tests of the crate are threads of one process, and the Mac of one must not be the Mac of
    /// another that draws the same page beside it.
    static CHOSEN: std::cell::Cell<Option<Made>> = const { std::cell::Cell::new(None) };
}

/// Says which made-up Mac the tests of this thread get.
#[cfg(any(test, test_support))]
pub fn choose(made: Made) {
    CHOSEN.with(|chosen| chosen.set(Some(made)));
}

/// The made-up Mac to act on, or none where this Mac is to be: a test, the offscreen build and a scripted run take one (the default
/// one unless the variable says another), and so does anything that sets the variable.
pub fn made_up_wanted() -> Option<Made> {
    #[cfg(any(test, test_support))]
    if let Some(made) = CHOSEN.with(std::cell::Cell::get) {
        return Some(made);
    }
    if let Some(word) = std::env::var_os("CURSIO_FAKE_COMMAND_LINK") {
        return Some(Made::from_word(&word.to_string_lossy()));
    }
    (crate::flavour::scripted() || std::env::var_os("CURSIO_SCRIPT").is_some()).then_some(Made::Missing)
}

/// A disk of a few entries, in memory: the folders that are there, which of them are closed, and what stands at `cursio` in each.
#[derive(Default)]
pub struct MemoryDisk {
    inner: Mutex<MemoryInner>,
}

#[derive(Default)]
struct MemoryInner {
    folders: HashSet<PathBuf>,
    closed: HashSet<PathBuf>,
    entries: HashMap<PathBuf, Entry>,
}

impl MemoryDisk {
    fn lock(&self) -> std::sync::MutexGuard<'_, MemoryInner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A folder that is there, and open to Cursio unless `closed`.
    pub fn folder(self, dir: &str, closed: bool) -> MemoryDisk {
        {
            let mut inner = self.lock();
            inner.folders.insert(PathBuf::from(dir));
            if closed {
                inner.closed.insert(PathBuf::from(dir));
            }
        }
        self
    }

    /// What stands at `cursio` in a folder.
    pub fn entry_in(self, dir: &str, entry: Entry) -> MemoryDisk {
        self.lock().entries.insert(PathBuf::from(dir), entry);
        self
    }
}

impl Disk for MemoryDisk {
    fn entry(&self, dir: &Path) -> Entry {
        self.lock().entries.get(dir).cloned().unwrap_or(Entry::Nothing)
    }

    fn writable(&self, dir: &Path) -> bool {
        let inner = self.lock();
        inner.folders.contains(dir) && !inner.closed.contains(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> std::io::Result<()> {
        let dir = at.parent().unwrap_or(Path::new("/")).to_path_buf();
        let mut inner = self.lock();
        if !inner.folders.contains(&dir) || inner.closed.contains(&dir) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        inner.entries.insert(dir, Entry::Link { to: to.to_path_buf(), works: true });
        Ok(())
    }

    fn unlink(&self, at: &Path) -> std::io::Result<()> {
        let dir = at.parent().unwrap_or(Path::new("/")).to_path_buf();
        self.lock().entries.remove(&dir);
        Ok(())
    }

    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        let mut inner = self.lock();
        if inner.closed.contains(dir) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        inner.folders.insert(dir.to_path_buf());
        Ok(())
    }

    fn mine(&self, dir: &Path) -> bool {
        !self.lock().closed.contains(dir)
    }
}

/// The Mac that is acted on: what is known of it, and its disk.
pub struct World {
    pub gathered: Gathered,
    disk: Box<dyn Disk + Send>,
    /// The program of this Cursio as it runs, wherever it stands: what the words about a copy outside Applications and the line to link it by hand are
    /// made from (`gathered.binary` is only a program that a link to can last).
    running: Option<PathBuf>,
    /// What a Windows has to say of the command (`OnWindows`), where this is one: Cursio makes no link there, and the row tells where the `cursio` of the PATH is instead of what a Mac
    /// would say of a copy that is not in Applications.
    windows: Option<OnWindows>,
}

/// The made-up home, and where Cursio stands in it.
const HOME: &str = "/Users/demo";
const APP: &str = "/Applications/Cursio.app/Contents/MacOS/cursio";
/// The made-up Windows: where Cursio runs, as `cursio doctor` writes it, and the `cursio` that the PATH finds when it finds one.
const WINDOWS_APP: &str = r"C:\Users\demo\AppData\Local\Programs\Cursio\cursio.exe";
const WINDOWS_EXE: &str = r"%LOCALAPPDATA%\Programs\Cursio\cursio.exe";
const WINDOWS_ON_PATH: &str = r"~\.local\bin\cursio.exe";

impl World {
    /// This computer, with the login shell asked for what it searches (where it has one): slow, so it runs out of the way of the window.
    pub fn real() -> World {
        World { gathered: Gathered::of_this_app().with_shell_path(), disk: Box::new(RealDisk), running: std::env::current_exe().ok(), windows: OnWindows::here() }
    }

    /// A Mac made of a few entries in memory.
    pub fn made_up(made: Made) -> World {
        let local = format!("{HOME}/.local/bin");
        let disk = MemoryDisk::default().folder(&local, false).folder("/opt/homebrew/bin", true).folder("/usr/bin", true);
        let (binary, path, disk) = match made {
            Made::Missing => (Some(APP), Some(vec![local.as_str(), "/opt/homebrew/bin", "/usr/bin"]), disk),
            Made::NoPlace => (Some(APP), Some(vec!["/usr/bin", "/bin"]), disk),
            Made::Linked => (
                Some(APP),
                Some(vec![local.as_str(), "/usr/bin"]),
                disk.entry_in(&local, Entry::Link { to: PathBuf::from(APP), works: true }),
            ),
            Made::Stale => (
                Some(APP),
                Some(vec![local.as_str(), "/usr/bin"]),
                disk.entry_in(&local, Entry::Link { to: PathBuf::from("/Applications/Cursio Old.app/Contents/MacOS/cursio"), works: false }),
            ),
            Made::Another => (
                Some(APP),
                Some(vec![local.as_str(), "/usr/bin"]),
                disk.entry_in(&local, Entry::Link { to: PathBuf::from("/Applications/Cursio Beta.app/Contents/MacOS/cursio"), works: true }),
            ),
            Made::Elsewhere => (Some(APP), Some(vec!["/opt/homebrew/bin", local.as_str()]), disk.entry_in("/opt/homebrew/bin", Entry::Other)),
            Made::Unknown => (Some(APP), None, disk),
            Made::Outside => (None, Some(vec![local.as_str(), "/usr/bin"]), disk),
            // A Windows has no Applications and no shell to ask: nothing of a Mac is known of it.
            Made::Windows | Made::WindowsOnPath => (None, None, disk),
        };
        let gathered = Gathered {
            binary: binary.map(PathBuf::from),
            path: path.map(|dirs| dirs.into_iter().map(PathBuf::from).collect()),
            home: PathBuf::from(HOME),
        };
        // The made-up copy that is outside stands in a folder of Downloads, which is where a person who has not moved it yet has it.
        let running = Some(PathBuf::from(match made {
            Made::Outside => "/Users/demo/Downloads/Cursio.app/Contents/MacOS/cursio",
            Made::Windows | Made::WindowsOnPath => WINDOWS_APP,
            _ => APP,
        }));
        let windows = match made {
            Made::Windows => Some(OnWindows { exe: WINDOWS_EXE.to_string(), on_path: None }),
            Made::WindowsOnPath => Some(OnWindows { exe: WINDOWS_EXE.to_string(), on_path: Some(WINDOWS_ON_PATH.to_string()) }),
            _ => None,
        };
        World { gathered, disk: Box::new(disk), running, windows }
    }

    /// The Mac to act on now: the made-up one where a test or a script runs, this one otherwise.
    pub fn current() -> World {
        match made_up_wanted() {
            Some(made) => World::made_up(made),
            None => World::real(),
        }
    }

    fn know(&self) -> Know<'_> {
        self.gathered.know()
    }

    pub fn home(&self) -> &Path {
        &self.gathered.home
    }

    pub fn state(&self) -> State {
        super::state(&self.know(), &*self.disk)
    }

    pub fn install(&self) -> Result<Done, String> {
        super::install(&self.know(), &*self.disk)
    }

    /// Links or mends as a row showed things (`seen`): what stands there is looked at again, and a link that is not the one that was shown is left as it is, with the words that say where it goes now (`command_link::install_shown`).
    pub fn install_shown(&self, seen: &State) -> Result<Done, String> {
        super::install_shown(&self.know(), &*self.disk, seen)
    }

    /// Takes the links of this install away: a link that another install keeps its command in, or that this copy cannot tell the owner of, is left where it is, and the refusal says so (`command_link::owned`).
    /// A refusal says how many links it took away all the same (`command_link::Refused`). What stands at each name is read when this runs, so a second press looks again.
    pub fn remove(&self) -> Result<Vec<PathBuf>, super::Refused> {
        super::owned::remove_own(&self.know(), &*self.disk)
    }

    /// A Mac of a test's own making: what is known of it, and its disk. It is where a test puts a link that another install made.
    #[cfg(any(test, test_support))]
    pub fn of(gathered: Gathered, disk: MemoryDisk) -> World {
        World { gathered, disk: Box::new(disk), running: None, windows: None }
    }

    /// The command for the person to run for the link, where this app has one to link, or, for a copy that stands outside Applications in an
    /// ordinary folder, the one that links it by hand.
    pub fn by_hand(&self) -> Option<String> {
        by_hand_for(&self.know(), &*self.disk).or_else(|| self.outside().and_then(|(_, command)| command))
    }

    /// What a Windows has to say of the command, where this is one.
    pub fn windows(&self) -> Option<&OnWindows> {
        self.windows.as_ref()
    }

    /// Where this copy stands when it is not in Applications: which kind of place, and the line for a person to run where there is one. A Windows has no Applications to stand outside of: its
    /// words are `windows`'s.
    pub fn outside(&self) -> Option<(Outside, Option<String>)> {
        if self.gathered.binary.is_some() || self.windows.is_some() {
            return None;
        }
        let running = self.running.as_deref()?;
        let kind = super::outside_of(running);
        let command = (kind == Outside::Elsewhere).then(|| super::by_hand_outside(running, &self.know(), &*self.disk));
        Some((kind, command))
    }

    /// The first run on this Mac, with the mark kept in `data`: nothing is said and nothing is asked of the person.
    pub fn at_first_run(&self, data: &Path) -> FirstRun {
        first_run::at_first_run(&self.know(), &*self.disk, data)
    }
}
