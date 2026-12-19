//! A Computer that lives in this process, for the tests of a window that asks it which project each of its folders is in. Each folder says what the test gave it
//! (`Say`), at once, after a pause, or only when the test lets it (`When`). Every question is answered on a thread of its own, as a far end whose disks are slow
//! does it, so a folder that is held holds nothing else, and what was asked is counted: which folders, in what order, and how many at once.
//!
//! It reads no disk and runs no program: `far::serve_in`, which does, is not used here (but in `serving_here`, whose far end is the real one, for the tests of a folder that does not answer). The connection is a
//! pair of pipes, so the window's side is the real `Far` with its real reader, its patience and its way of telling that a question is not answered.

use crate::far::{Asked, Far, Line, Question, READY, Told, VERSION};
use crate::testkit::slack_for;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The home folder that the Computer says it has, with every answer.
pub const HOME: &str = "/home/dev";

/// What a folder says when it is asked which project it is in.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// In the project at `root`, on `branch`.
    Project { root: String, branch: String },
    /// In no project.
    NoProject,
    /// It cannot say, and says why (a disk that fails).
    Fails(String),
}

impl Say {
    pub fn project(root: &str, branch: &str) -> Say {
        Say::Project { root: root.to_string(), branch: branch.to_string() }
    }

    pub fn fails(why: &str) -> Say {
        Say::Fails(why.to_string())
    }
}

/// When a folder says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    AtOnce,
    /// After a pause, as a disk that is slow.
    After(Duration),
    /// Not until the test lets it (`FolderComputer::release`), as a disk that has stopped answering.
    Held,
}

#[derive(Default)]
struct Folders {
    /// What each folder says, and when. A folder that is not here is in no project, and says so at once.
    says: HashMap<String, (Say, When)>,
    /// The folders that are held now.
    held: HashSet<String>,
    /// The folders that were asked about, in the order the questions came.
    asked: Vec<String>,
    /// The folders whose answer has been written, in order.
    answered: Vec<String>,
    /// The questions that are not answered yet, and the most there were at one moment.
    out: usize,
    most_out: usize,
    closed: bool,
}

struct Shared {
    folders: Mutex<Folders>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Folders> {
        self.folders.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Takes the question of `dir`, waits as long as the folder is to take, and gives what it says then.
    fn settle(&self, dir: &str) -> Say {
        let mut folders = self.lock();
        folders.asked.push(dir.to_string());
        folders.out += 1;
        folders.most_out = folders.most_out.max(folders.out);
        self.changed.notify_all();
        let when = folders.says.get(dir).map_or(When::AtOnce, |(_, when)| *when);
        // A folder that is held is let go by the test; a test that forgets does not keep the thread for ever.
        let until = Instant::now() + match when {
            When::AtOnce => Duration::ZERO,
            When::After(pause) => pause,
            When::Held => slack_for(Duration::from_secs(30)),
        };
        while !folders.closed && (matches!(when, When::After(_)) || folders.held.contains(dir)) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            folders = self.changed.wait_timeout(folders, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
        folders.out -= 1;
        // What it says is what it says when it answers: a test may have changed it while the question was out.
        folders.says.get(dir).map_or(Say::NoProject, |(say, _)| say.clone())
    }

    fn written(&self, dir: &str) {
        self.lock().answered.push(dir.to_string());
        self.changed.notify_all();
    }
}

/// A Computer called `devbox`, whose folders answer as the test says.
pub struct FolderComputer {
    shared: Arc<Shared>,
}

impl Default for FolderComputer {
    fn default() -> Self {
        FolderComputer::new()
    }
}

impl FolderComputer {
    pub fn new() -> FolderComputer {
        FolderComputer { shared: Arc::new(Shared { folders: Mutex::default(), changed: Condvar::new() }) }
    }

    /// The folder `dir` says `say`, `when`.
    pub fn folder(self, dir: &str, say: Say, when: When) -> FolderComputer {
        {
            let mut folders = self.shared.lock();
            if when == When::Held {
                folders.held.insert(dir.to_string());
            }
            folders.says.insert(dir.to_string(), (say, when));
        }
        self
    }

    /// The window's side: the real `Far`, over pipes to this Computer. A question that is not answered in `patience` is told there is no answer.
    pub fn far_within(&self, patience: Duration) -> Arc<Far> {
        let shared = self.shared.clone();
        Far::over_within(
            "devbox".to_string(),
            Duration::from_millis(50),
            patience,
            Arc::new(move || {
                let (far_reads, window_writes) = std::io::pipe()?;
                let (window_reads, far_writes) = std::io::pipe()?;
                let shared = shared.clone();
                std::thread::spawn(move || serve(&shared, far_reads, far_writes));
                Ok(Line { input: Box::new(window_writes), output: Box::new(window_reads), said: Arc::default(), hang_up: Box::new(|| {}) })
            }),
        )
    }

    /// The same, with the patience of a window that has not been changed: a minute is more than any test of this waits.
    pub fn far(&self) -> Arc<Far> {
        self.far_within(Duration::from_secs(45))
    }

    /// Lets a held folder answer, now and when it is asked again.
    pub fn release(&self, dir: &str) {
        self.shared.lock().held.remove(dir);
        self.shared.changed.notify_all();
    }

    /// What the folder says from now on, to the questions that are out as well as to those that come.
    pub fn answer_with(&self, dir: &str, say: Say) {
        let mut folders = self.shared.lock();
        let when = folders.says.get(dir).map_or(When::AtOnce, |(_, when)| *when);
        folders.says.insert(dir.to_string(), (say, when));
    }

    /// The folders asked about, in the order the questions came.
    pub fn asked(&self) -> Vec<String> {
        self.shared.lock().asked.clone()
    }

    pub fn times_asked(&self, dir: &str) -> usize {
        self.shared.lock().asked.iter().filter(|asked| *asked == dir).count()
    }

    /// How many answers of `dir` have been written to the window.
    pub fn times_answered(&self, dir: &str) -> usize {
        self.shared.lock().answered.iter().filter(|answered| *answered == dir).count()
    }

    /// The most questions that were out at one moment.
    pub fn most_out(&self) -> usize {
        self.shared.lock().most_out
    }

    /// Waits until this many questions have come to the Computer, so that what is then counted is not short of a question that is still on its way.
    pub fn wait_asked(&self, count: usize) {
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        let mut folders = self.shared.lock();
        while folders.asked.len() < count {
            let left = until.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "{count} questions did not come; asked: {:?}", folders.asked);
            folders = self.shared.changed.wait_timeout(folders, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
    }

    /// Waits until the answer of `dir` has been written to the window, so that what the window then does not do is not for want of an answer.
    pub fn wait_answered(&self, dir: &str) {
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        let mut folders = self.shared.lock();
        while !folders.answered.iter().any(|answered| answered == dir) {
            let left = until.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "{dir} was not answered; answered: {:?}", folders.answered);
            folders = self.shared.changed.wait_timeout(folders, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
    }
}

impl Drop for FolderComputer {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_all();
    }
}

/// The window's side of a Computer whose far end is the real one (`far::serve_in`), over pipes in this process, reading the disk of THIS machine: for the tests of what a folder that does not answer
/// does to the others (`disk_watch::Watch::stalling`), with folders that the test makes itself. No other computer is reached and no program runs.
pub fn serving_here() -> Arc<Far> {
    Far::over(
        "devbox".to_string(),
        Duration::from_millis(50),
        Arc::new(|| -> std::io::Result<Line> {
            let (far_reads, window_writes) = std::io::pipe()?;
            let (window_reads, far_writes) = std::io::pipe()?;
            std::thread::spawn(move || {
                let place = Arc::new(|| crate::asked::Place { candidates: Vec::new(), found: Default::default(), exe: std::path::PathBuf::new() });
                let _ = crate::far::serve_in(far_reads, far_writes, place);
            });
            Ok(Line { input: Box::new(window_writes), output: Box::new(window_reads), said: Arc::default(), hang_up: Box::new(|| {}) })
        }),
    )
}

fn serve(shared: &Arc<Shared>, reads: PipeReader, writes: PipeWriter) {
    let writes = Arc::new(Mutex::new(writes));
    if !write_line(&writes, &format!("{READY} {VERSION}")) {
        return;
    }
    let mut questions = BufReader::new(reads);
    let mut line = String::new();
    loop {
        line.clear();
        if !matches!(questions.read_line(&mut line), Ok(count) if count > 0) {
            return;
        }
        let Ok(asked) = serde_json::from_str::<Asked>(&line) else { continue };
        let (shared, writes) = (shared.clone(), writes.clone());
        std::thread::spawn(move || answer(&shared, asked, &writes));
    }
}

fn answer(shared: &Shared, asked: Asked, writes: &Mutex<PipeWriter>) {
    let mut told = Told { id: asked.id, ..Told::default() };
    let Question::Project { dir } = asked.question else {
        told.error = Some("this stand-in knows only which project a folder is in".to_string());
        write_line(writes, &serde_json::to_string(&told).unwrap_or_default());
        return;
    };
    match shared.settle(&dir) {
        Say::Project { root, branch } => {
            told.root = Some(root);
            told.branch = Some(branch);
            told.home = Some(HOME.to_string());
        }
        Say::NoProject => told.home = Some(HOME.to_string()),
        Say::Fails(why) => told.error = Some(why),
    }
    write_line(writes, &serde_json::to_string(&told).unwrap_or_default());
    shared.written(&dir);
}

fn write_line(writes: &Mutex<PipeWriter>, line: &str) -> bool {
    let mut writes = writes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    writes.write_all(format!("{line}\n").as_bytes()).and_then(|()| writes.flush()).is_ok()
}
