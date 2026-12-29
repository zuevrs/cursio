//! The session server turns into another build of itself, in place, with every pane still running (`Request::Upgrade`).
//!
//! A person updates Cursio, and the window of the new build finds the server of the old one holding the programs of every pane: a server that is of another build than the window is the one thing that a window could
//! not mend, because ending it ends the panes. The server now puts the new build's program over itself with `exec`, which keeps its process number, so the programs of the panes stay its children and are reaped as they were,
//! and keeps every descriptor that is not closed on exec: the master end of each pane's terminal, the socket that the server listens on and the turn that it holds. What cannot cross a process (the memory) is written to a
//! file first (`server_swap_state`), and the new image reads it, takes the descriptors as its own and goes on, as the same server with the same number (the windows know it by that), within a moment.
//!
//! How a turn goes, and what must hold at each step so that nothing is lost:
//! 1. The window of the new build asks (`Request::Upgrade` with its own program's path) once it has seen that the server is of another build and says `upgrade` among what it reads. The server looks at the program first (it is a
//!    file of the person's own, nobody else may write to it, and it answers `--resume-formats` with a layout of the file that it reads and the language of the wire that it speaks, and a version that is not older) and at the
//!    moment (no start is being typed into a pane, no pane is being replaced, no start waits for a place): anything of that is a refusal, and the server goes on as it was.
//! 2. The windows that said `UpgradeNews` are told `Begins` and keep what a person types from then on (`session.rs`), and for `GRACE` the server goes on reading what was typed before they heard.
//! 3. The gate shuts: a request, a window's keys, a plugin's call and the start of a pane wait at it (`enter`), and the server waits for those that are in the gate to come out. A thing that cannot come out in
//!    `FREEZE_WITHIN` (a start that waits for a place is the one) makes the turn give up.
//! 4. What the keys of the last moments wrote into the panes has been written (`unread` is empty); what the server keeps in files is written (`lineage`, `workflows`, the Managers' notes). The waiter of a pane takes the
//!    status of an ended program only inside the gate (`wait_pane`), so a program that ends now is still waited for by the system when the program is put over the server, and the new image takes it.
//! 5. Every pane's lock is taken, without waiting for one for ever (a lock that cannot be had in `LOCK_WITHIN` makes the turn give up). A reader waits for output with no lock held and takes the pane's lock before it reads
//!    (`hear`), so a server that holds every lock holds every byte that has been read: what has not been read is in the terminal's own queue, which the new image reads first.
//! 6. The file is written, read back to see that it can be read, and the descriptors are told to stay open over the `exec`.
//! 7. The plugin host is ended, and the program is put over the server. If that fails, the descriptors are told to close on exec again, the file is taken away, the host is started and the gate is opened: the server and its panes go on
//!    as they were and the windows are told `Off` with the reason.
//!
//! A turn that gives up at any step before the last has changed nothing. A turn that did happen is seen by a window as its connection ending, and it finds the server again at the same socket: the connections that were queued
//! for a server that did not answer are answered by the new image once it is up, for the socket is the same one.

use super::*;
use crate::wire::SwapNews;
use std::cell::Cell;

#[cfg(unix)]
#[path = "server_swap_state.rs"]
mod state;
#[cfg(unix)]
pub use state::FORMAT;

#[cfg(all(test, unix))]
#[path = "server_swap_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "server_swap_real_tests.rs"]
mod real_tests;

#[cfg(all(test, unix))]
#[path = "server_swap_replaced_tests.rs"]
mod replaced_tests;

#[cfg(all(test, unix))]
#[path = "server_swap_private_tests.rs"]
mod private_tests;

/// How long the windows have, after they are told, to keep what is typed and to say what they typed before they heard: the server goes on reading it and writing it into the panes.
#[cfg(unix)]
pub(super) const GRACE: Duration = Duration::from_millis(250);

/// How long the server waits for the requests that are in the gate to come out when it shuts it.
#[cfg(unix)]
const FREEZE_WITHIN: Duration = Duration::from_millis(1500);

/// How long the panes wait for what was written into them to be taken (the writers' queues to be empty).
#[cfg(unix)]
const DRAIN_WITHIN: Duration = Duration::from_millis(600);

/// How long the server tries for the lock of a pane that something else holds, all panes together.
#[cfg(unix)]
const LOCK_WITHIN: Duration = Duration::from_millis(1500);

/// How long the new program has to say what it reads.
#[cfg(unix)]
const ASK_WITHIN: Duration = Duration::from_secs(5);

/// What the server counts at its gate: how many threads are inside, and whether it is shut.
#[derive(Default)]
struct Counts {
    inside: usize,
    shut: bool,
}

thread_local! {
    /// How many gates this thread is inside of. A thread that is inside passes again (a request that starts a pane), or it would wait for itself when the gate shut between the two.
    static INSIDE: Cell<u32> = const { Cell::new(0) };
}

/// What a server keeps to turn into another build: the gate, the windows that are told and the descriptors that are handed on.
pub(super) struct Swap {
    gate: Mutex<Counts>,
    moved: Condvar,
    /// Whether a turn is going on: one at a time.
    #[cfg(unix)]
    running: AtomicBool,
    /// The connections that said `Request::UpgradeNews`.
    news: Mutex<Vec<Arc<Client>>>,
    /// The socket that the server listens on and the turn that it holds (`-1`: none), which are what stays open over the `exec`.
    #[cfg(unix)]
    listener: std::sync::atomic::AtomicI32,
    #[cfg(unix)]
    turn: std::sync::atomic::AtomicI32,
}

impl Default for Swap {
    fn default() -> Self {
        Swap {
            gate: Mutex::new(Counts::default()),
            moved: Condvar::new(),
            #[cfg(unix)]
            running: AtomicBool::new(false),
            news: Mutex::new(Vec::new()),
            #[cfg(unix)]
            listener: std::sync::atomic::AtomicI32::new(-1),
            #[cfg(unix)]
            turn: std::sync::atomic::AtomicI32::new(-1),
        }
    }
}

/// A place inside the gate, given back when this is dropped.
pub(super) struct Busy<'a> {
    swap: &'a Swap,
    /// Whether it counts: a thread that was inside already does not count twice.
    counted: bool,
}

/// Whether a request waits at the gate: every one does but the ask for the turn and the word that a window can be told (the turn is made by the thread that asked, which is inside the gate for no longer than it takes
/// to shut it).
pub(super) fn gated(request: &Request) -> bool {
    !matches!(request, Request::Upgrade { .. } | Request::UpgradeNews)
}

impl Swap {
    /// Goes in at the gate, waiting while it is shut. A thread that is in already passes.
    pub(super) fn enter(&self) -> Busy<'_> {
        let nested = INSIDE.with(|inside| {
            let was = inside.get();
            inside.set(was + 1);
            was > 0
        });
        if nested {
            return Busy { swap: self, counted: false };
        }
        let mut counts = lock(&self.gate);
        while counts.shut {
            counts = self.moved.wait(counts).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        counts.inside += 1;
        Busy { swap: self, counted: true }
    }

    /// Shuts the gate and waits, for at most `within`, for every thread that is in to come out. When some do not, the gate is opened again and this says none. What it gives opens the gate when it
    /// is dropped, a panic included: there is no way to shut the gate and not open it again, and a gate that stayed shut would hold every request of every window for ever.
    #[cfg(unix)]
    fn shut(&self, within: Duration) -> Option<Shut<'_>> {
        let until = Instant::now() + within;
        let mut counts = lock(&self.gate);
        counts.shut = true;
        while counts.inside > 0 {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                counts.shut = false;
                self.moved.notify_all();
                return None;
            }
            counts = self.moved.wait_timeout(counts, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
        Some(Shut { swap: self })
    }

    /// The connection says it can be told of a turn.
    pub(super) fn listen(&self, client: &Arc<Client>) {
        let mut news = lock(&self.news);
        if !news.iter().any(|known| known.id == client.id) {
            news.push(client.clone());
        }
    }

    /// A connection ended: it is told nothing more.
    pub(super) fn forget_news_of(&self, client: u64) {
        lock(&self.news).retain(|known| known.id != client);
    }

    /// Tells what is happening to the windows that said they can be told, and to the one that asked. A window whose line is full is not waited for: it would hold up the turn, and it is told by the end of its connection.
    #[cfg(unix)]
    fn tell(&self, news: &SwapNews, asker: Option<&Arc<Client>>) {
        let frame: Frame = Arc::new(wire::control(&Reply::Swap(news.clone())));
        let mut told: Vec<Arc<Client>> = lock(&self.news).clone();
        if let Some(asker) = asker.filter(|asker| !told.iter().any(|known| known.id == asker.id)) {
            told.push(asker.clone());
        }
        for client in told {
            let _ = client.out.try_send(frame.clone());
        }
    }

    /// The socket and the turn that this server holds, for the turn into another build to hand over.
    #[cfg(unix)]
    pub(super) fn inherits(&self, listener: i32, turn: Option<i32>) {
        self.listener.store(listener, Ordering::Release);
        self.turn.store(turn.unwrap_or(-1), Ordering::Release);
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        INSIDE.with(|inside| inside.set(inside.get().saturating_sub(1)));
        if self.counted {
            let mut counts = lock(&self.swap.gate);
            counts.inside = counts.inside.saturating_sub(1);
            if counts.inside == 0 {
                self.swap.moved.notify_all();
            }
        }
    }
}

/// The gate while it is shut: what waits at it goes on when this is dropped.
#[cfg(unix)]
struct Shut<'a> {
    swap: &'a Swap,
}

#[cfg(unix)]
impl Drop for Shut<'_> {
    fn drop(&mut self) {
        lock(&self.swap.gate).shut = false;
        self.swap.moved.notify_all();
    }
}

/// A turn that is going on, which is over when this is dropped, a panic included: a flag that stayed set would tell every window that asks afterwards that a turn is going on, and none would ever be made.
#[cfg(unix)]
struct Going<'a> {
    swap: &'a Swap,
}

#[cfg(unix)]
impl Drop for Going<'_> {
    fn drop(&mut self) {
        self.swap.running.store(false, Ordering::Release);
    }
}

// ---- what a reader of a pane does -----------------------------------------------------------------------------------------

/// What one wait of a pane's reader came to.
pub(super) enum Heard<'a> {
    /// `read` bytes are in the buffer, and the pane is locked (`guard`) as it must be from the read to the end of what the server makes of the bytes.
    Bytes(usize, MutexGuard<'a, PaneInner>),
    /// Nothing came (a wait that ended, or was cut short by a signal): the reader looks again.
    Nothing,
    /// The program's end: nothing more will come.
    Over,
}

/// Waits for what the program of `pane` prints, with nothing held, and reads it with the pane locked. The order is what a swap of the server needs: the lock is the server's whole picture of the pane, so whoever holds
/// it must not leave a byte in the hand of a reader that waits for the lock. A wait that is ended by the time of a synchronized update that never ended (`deadline`) cuts it short.
#[cfg(unix)]
pub(super) fn hear<'a>(server: &Server, pane: &'a Pane, file: &pty::Master, buffer: &mut [u8], deadline: Option<Instant>) -> Heard<'a> {
    use std::io::Read as _;
    let wait = deadline.map_or(-1, |at| at.saturating_duration_since(Instant::now()).as_millis().min(1000) as i32 + 1);
    match pty::wait_readable(file, wait) {
        Err(_) => return Heard::Over,
        Ok(pty::Heard::Idle) => {
            if deadline.is_some() {
                end_sync_if_due(server, pane);
            }
            return Heard::Nothing;
        }
        // The system does not know how to wait for this descriptor: it is read as it was before there was a wait, with nothing held, and locked after.
        Ok(pty::Heard::Unknown) => {
            let mut file = file;
            return match file.read(buffer) {
                Ok(0) => Heard::Over,
                Ok(read) => Heard::Bytes(read, lock(&pane.inner)),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => Heard::Nothing,
                Err(_) => Heard::Over,
            };
        }
        Ok(pty::Heard::Output) => {}
    }
    let guard = lock(&pane.inner);
    let mut file = file;
    match file.read(buffer) {
        Ok(0) => Heard::Over,
        Ok(read) => Heard::Bytes(read, guard),
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => Heard::Nothing,
        Err(_) => Heard::Over,
    }
}

/// The wait of a reader on Windows, which has no turn into another build: what it was before, a read that waits, or one that gives up at the time of a synchronized update, and the pane locked once it has bytes.
#[cfg(not(unix))]
pub(super) fn hear<'a>(server: &Server, pane: &'a Pane, file: &pty::Master, buffer: &mut [u8], deadline: Option<Instant>) -> Heard<'a> {
    let read = match deadline {
        None => {
            use std::io::Read as _;
            let mut file = file;
            match file.read(buffer) {
                Ok(read) => Some(read),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => None,
                Err(_) => return Heard::Over,
            }
        }
        Some(deadline) => {
            let wait = deadline.saturating_duration_since(Instant::now());
            match pty::read_timeout(file, buffer, wait.as_millis().min(1000) as i32 + 1) {
                Ok(Some(read)) => Some(read),
                Ok(None) => {
                    end_sync_if_due(server, pane);
                    None
                }
                Err(_) => return Heard::Over,
            }
        }
    };
    match read {
        None => Heard::Nothing,
        Some(0) => Heard::Over,
        Some(read) => Heard::Bytes(read, lock(&pane.inner)),
    }
}

// ---- the other side of the turn: the file's leftover and the flag --------------------------------------------------

/// What `--resume-formats` says: which layouts of the file this build reads, the language of the wire that it speaks, the layout of the saved tabs that it reads and writes (`state_version`: a way back to
/// a build is offered only when that build says it) and its own version and build, as one line of JSON. The server that is asked to turn into a program asks it
/// first, and does not put a program over itself that does not answer. A build that cannot take a server over (Windows) says layout 0.
pub fn formats_line() -> String {
    #[cfg(unix)]
    let format = FORMAT;
    #[cfg(not(unix))]
    let format = 0;
    serde_json::json!({
        "format": format,
        "wire": wire::VERSION,
        "state_version": crate::config::STATE_VERSION,
        "version": env!("CURSIO_VERSION"),
        "build": crate::build_stamp::build(),
    })
    .to_string()
}

/// A file of a turn that did not end well, which no server will read: taken away when a server starts new (`run_daemon`).
pub(super) fn forget_leftover(dir: &std::path::Path) {
    #[cfg(unix)]
    {
        let _ = std::fs::remove_file(dir.join(state::FILE));
    }
    #[cfg(not(unix))]
    let _ = dir;
}

#[cfg(unix)]
mod turn {
    use super::*;
    use serde::Deserialize;
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

    /// What a program that is asked `--resume-formats` says (`formats_line`).
    #[derive(Deserialize)]
    struct Formats {
        format: u32,
        wire: u32,
        version: String,
    }

    /// A version as its numbers and its pre-release part (what `version_key` gives).
    type VersionKey = (Vec<u64>, Option<(String, u64)>);

    /// The words of a version as numbers, for comparing: `0.1.0-alpha.12` is `[0, 1, 0]` and the pre-release part `alpha`, `12`. A version with no pre-release part comes after one that has.
    fn version_key(version: &str) -> Option<VersionKey> {
        let (core, pre) = match version.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (version, None),
        };
        let numbers: Option<Vec<u64>> = core.split('.').map(|part| part.parse().ok()).collect();
        let pre = pre.map(|pre| match pre.split_once('.') {
            Some((label, number)) => (label.to_string(), number.parse().unwrap_or(0)),
            None => (pre.to_string(), 0),
        });
        Some((numbers?, pre))
    }

    /// Whether `theirs` is an older version than `ours`. A version that cannot be read is not older: it is a build of a developer's own.
    pub(in super::super) fn older(theirs: &str, ours: &str) -> bool {
        let (Some((their_core, their_pre)), Some((our_core, our_pre))) = (version_key(theirs), version_key(ours)) else {
            return false;
        };
        if their_core != our_core {
            return their_core < our_core;
        }
        match (their_pre, our_pre) {
            (Some(theirs), Some(ours)) => theirs < ours,
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// Looks at the program that the server is asked to turn into, and runs it once for what it reads. It must be a file of this person's own (or the system's) that no other account can write, executable, and it must say a
    /// layout of the file and a language of the wire that this build speaks, and a version that is not older. The path is the whole answer: what is said of it is a line that a person is told.
    pub(in super::super) fn check_program(binary: &str) -> Result<std::path::PathBuf, String> {
        let path = std::path::PathBuf::from(binary);
        if !path.is_absolute() {
            return Err("the new build was named by a path that is not whole".to_string());
        }
        let meta = std::fs::metadata(&path).map_err(|error| format!("the new build cannot be looked at: {}", crate::io_words::why(&error)))?;
        if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
            return Err("the new build is not a program".to_string());
        }
        if meta.mode() & 0o022 != 0 {
            return Err("the new build can be written by other accounts".to_string());
        }
        // SAFETY: asks for the account that this program runs as.
        let me = unsafe { libc::geteuid() };
        if meta.uid() != me && meta.uid() != 0 {
            return Err("the new build belongs to another account".to_string());
        }
        let said = ask_formats(&path)?;
        if said.format != FORMAT {
            return Err(format!("the new build keeps what it hands over in layout {}, and this one in {FORMAT}", said.format));
        }
        if said.wire != wire::VERSION {
            return Err(format!("the new build speaks version {} to its windows, and this one {}", said.wire, wire::VERSION));
        }
        if older(&said.version, env!("CURSIO_VERSION")) {
            return Err(format!("the new build is {}, which is older than this server ({})", said.version, env!("CURSIO_VERSION")));
        }
        Ok(path)
    }

    /// Runs the program with `--resume-formats` and reads what it says, within `ASK_WITHIN`: a program that does not say it in time is ended.
    fn ask_formats(path: &std::path::Path) -> Result<Formats, String> {
        use std::io::Read as _;
        use std::process::{Command, Stdio};
        let mut child = Command::new(path)
            .arg("--resume-formats")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env_remove("CURSIO_SCRIPT")
            .spawn()
            .map_err(|error| format!("the new build cannot be run: {}", crate::io_words::why(&error)))?;
        let mut out = child.stdout.take().ok_or_else(|| "the new build gave no output".to_string())?;
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = (&mut out).take(4096).read_to_string(&mut text);
            text
        });
        let until = Instant::now() + ASK_WITHIN;
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return Err("the new build does not know how to take over a server".to_string()),
                Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("the new build did not say what it reads in time".to_string());
                }
                Err(error) => return Err(format!("the new build cannot be waited for: {}", crate::io_words::why(&error))),
            }
        }
        let text = reader.join().unwrap_or_default();
        serde_json::from_str(text.trim()).map_err(|_| "the new build says what it reads in words that are not understood".to_string())
    }

    /// The argv of the program that is put over the server: its name, `--daemon`, and where the file is.
    fn argv(binary: &std::path::Path, file: &std::path::Path) -> Vec<std::ffi::OsString> {
        vec![binary.as_os_str().to_owned(), "--daemon".into(), "--resume".into(), file.as_os_str().to_owned()]
    }

    /// Puts the program `binary` over this process with the words `argv`. It returns only when that did not work, and says why. The signal mask is cleared first: it is inherited by the program that is put over.
    pub(in super::super) fn put_over(binary: &std::path::Path, file: &std::path::Path) -> std::io::Error {
        #[cfg(any(test, test_support))]
        if std::env::var_os("CURSIO_SWAP_TEST_EXEC_FAILS").is_some() {
            return std::io::Error::other("the system would not run it (a test said so)");
        }
        let program = match std::ffi::CString::new(binary.as_os_str().as_bytes()) {
            Ok(program) => program,
            Err(_) => return std::io::Error::other("the path of the new build has a zero in it"),
        };
        let words: Vec<std::ffi::CString> = argv(binary, file).into_iter().filter_map(|word| std::ffi::CString::new(word.as_bytes()).ok()).collect();
        let mut pointers: Vec<*const libc::c_char> = words.iter().map(|word| word.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: only the mask of this thread is cleared; `execv` is given NUL-terminated strings that live until it returns, and a list that ends in a null pointer.
        unsafe {
            pty::unblock_signals();
            libc::execv(program.as_ptr(), pointers.as_ptr());
        }
        std::io::Error::last_os_error()
    }
}

/// Why the server will not turn, as a line that a person can be told: the turn did not happen and nothing has changed.
#[cfg(unix)]
struct Refusal(String);

#[cfg(unix)]
fn refuse(why: impl Into<String>) -> Refusal {
    Refusal(why.into())
}

/// What `server.upgrade` does on a system where a program cannot be put over a running one: it says so, and nothing changes.
#[cfg(not(unix))]
impl Server {
    pub(super) fn upgrade(self: &Arc<Self>, client: &Arc<Client>, _binary: &str) {
        client.reply(&Reply::Swap(SwapNews::Off("this system cannot turn a running server into a new build".to_string())));
    }
}

#[cfg(unix)]
impl Server {
    /// A window of another build asks the server to turn into the program at `binary` (`Request::Upgrade`). The asker is told `Off` with why when it does not (and every window that was told `Begins`); when it does, this never
    /// returns: the program is put over the server.
    pub(super) fn upgrade(self: &Arc<Self>, client: &Arc<Client>, binary: &str) {
        if self.swap.running.swap(true, Ordering::AcqRel) {
            // The turn that goes on is the one that this window wants: it is told as the others are, and keeps what is typed meanwhile.
            self.swap.listen(client);
            client.reply(&Reply::Swap(SwapNews::Begins));
            return;
        }
        let refusal = {
            let _going = Going { swap: &self.swap };
            self.turn_into(client, binary)
        };
        let why = refusal.0;
        eprintln!("cursio: the server did not turn into the new build: {why}");
        // Every window that can be told is told that it does not, with why: the ones that were told it begins let go of what they kept, and the one that asked is told in any case.
        self.swap.tell(&SwapNews::Off(why), Some(client));
    }

    /// Whether this is no time to turn: something that is on its way would be lost. Said as a line that a person can be told.
    fn not_now(&self) -> Option<&'static str> {
        if !lock(&self.early).is_empty() {
            return Some("a program is being started in a pane");
        }
        if !lock(&self.pending_replacements).is_empty() {
            return Some("a pane is being replaced");
        }
        if lock(&self.place_book).any_waiting() {
            return Some("a start is waiting for a place");
        }
        None
    }

    /// The whole of a turn. Returns only when it did not happen, with why.
    fn turn_into(self: &Arc<Self>, asker: &Arc<Client>, binary: &str) -> Refusal {
        if !self.standalone {
            return refuse("this server goes with its window, and there is no other to put over it");
        }
        let listener = self.swap.listener.load(Ordering::Acquire);
        if listener < 0 {
            return refuse("this server has no address of its own to hand over");
        }
        if self.ending.load(Ordering::Acquire) != hard_end::NOT_ENDING {
            return refuse("the server is ending");
        }
        let binary = match turn::check_program(binary) {
            Ok(binary) => binary,
            Err(why) => return refuse(why),
        };
        if let Some(why) = self.not_now() {
            return refuse(why);
        }

        // The windows keep what is typed from here on, and what was typed before they heard is written into the panes.
        self.swap.tell(&SwapNews::Begins, Some(asker));
        std::thread::sleep(GRACE);

        // The plugin host is ended before the gate shuts: what it is told to end waits for its plugins' calls, which are held at the gate once it is shut. A turn that gives up starts it again.
        let host = lock(&self.plugins).take();
        let host_was_up = host.is_some();
        if let Some(host) = host {
            let _ = hard_end::within(Duration::from_secs(2), move || host.shutdown());
        }
        // Only a turn that did not happen gets here, with the gate open again.
        let refusal = self.turn_with_the_gate_shut(&binary);
        if host_was_up {
            let _ = self.plugin_host();
        }
        refusal
    }

    /// The part of the turn that is made with the gate shut. It shuts it, and opens it only to say that the turn did not happen: whichever way this returns, a panic too, the gate is open again once
    /// every lock that it took is let go of.
    fn turn_with_the_gate_shut(self: &Arc<Self>, binary: &std::path::Path) -> Refusal {
        let Some(_shut) = self.swap.shut(FREEZE_WITHIN) else {
            return refuse("the server was busy with a request that did not end");
        };
        if let Some(why) = self.not_now() {
            return refuse(why);
        }
        // What was typed is written into the panes before the panes are looked at.
        let panes: Vec<Arc<Pane>> = {
            let mut all: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
            all.sort_by_key(|pane| pane.id);
            all
        };
        let drained_by = Instant::now() + DRAIN_WITHIN;
        while panes.iter().any(|pane| pane.unread.bytes.load(Ordering::Acquire) > 0) {
            if Instant::now() >= drained_by {
                return refuse("what was typed into a pane has not been taken by its program");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // What the server keeps in files that the new one reads (`lineage.json`, the runs, the Managers' notes) is written.
        for written in [self.lineage_flush(), self.workflows_flush(), self.notes_flush()] {
            if let Err(error) = written {
                return refuse(format!("what the server keeps could not be written: {}", crate::io_words::why(&error)));
            }
        }
        let now = Instant::now();
        let kept: Vec<(Option<u32>, Option<u64>)> = panes
            .iter()
            .map(|pane| {
                let left = (*lock(&pane.kept)).map(|until| u64::try_from(until.saturating_duration_since(now).as_millis()).unwrap_or(u64::MAX));
                (pane.parent(), left)
            })
            .collect();

        // Every pane's lock, one after the other and never waited for for ever: the thread that holds one may be waiting for another that this thread holds.
        let mut guards: Vec<MutexGuard<'_, PaneInner>> = Vec::with_capacity(panes.len());
        let until = Instant::now() + LOCK_WITHIN;
        'locks: for pane in &panes {
            loop {
                match pane.inner.try_lock() {
                    Ok(guard) => guards.push(guard),
                    Err(std::sync::TryLockError::Poisoned(poisoned)) => guards.push(poisoned.into_inner()),
                    Err(std::sync::TryLockError::WouldBlock) => {
                        if Instant::now() >= until {
                            return refuse(format!("pane {} was busy", pane.id));
                        }
                        std::thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                }
                continue 'locks;
            }
        }
        // The table is the same as it was when the panes were listed: a pane that came or went in between is one that the file would get wrong.
        {
            let table = lock(&self.panes);
            if table.len() != panes.len() || panes.iter().any(|pane| !table.contains_key(&pane.id)) {
                return refuse("a pane came or went while the server was made ready");
            }
        }
        if let Some(why) = self.not_now() {
            return refuse(why);
        }

        let mut state = self.server_state();
        let mut screens = Vec::with_capacity(panes.len());
        for ((pane, guard), (parent, left)) in panes.iter().zip(guards.iter_mut()).zip(kept) {
            let (pane_state, screen) = pane.state_of(guard, parent, left);
            state.panes.push(pane_state);
            screens.push(screen);
        }
        state.listener_fd = self.swap.listener.load(Ordering::Acquire);
        let turn = self.swap.turn.load(Ordering::Acquire);
        state.turn_fd = (turn >= 0).then_some(turn);

        let bytes = state::encode(&state, &screens);
        if let Err(why) = state::decode(&bytes) {
            return refuse(format!("what the server would hand over could not be read back: {why}"));
        }
        let file = config::data_dir().join(state::FILE);
        if let Err(error) = crate::atomic_file::write(&file, &bytes, crate::atomic_file::PRIVATE) {
            return refuse(format!("what the server would hand over could not be written: {}", crate::io_words::why(&error)));
        }

        // The descriptors that must be open in the new image are told to stay open over the `exec`; a failure puts back those that were set.
        let mut kept_open: Vec<i32> = state.panes.iter().map(|pane| pane.master_fd).collect();
        kept_open.push(state.listener_fd);
        kept_open.extend(state.turn_fd);
        let mut set = Vec::new();
        for fd in kept_open {
            if let Err(error) = pty::keep_over_exec(fd, true) {
                for done in set {
                    let _ = pty::keep_over_exec(done, false);
                }
                let _ = std::fs::remove_file(&file);
                return refuse(format!("a pane's terminal could not be kept for the new server: {}", crate::io_words::why(&error)));
            }
            set.push(fd);
        }

        // Nothing more is done in this process: the program is put over it, with every lock held. If it cannot be, everything is as it was.
        let error = turn::put_over(binary, &file);
        for fd in set {
            let _ = pty::keep_over_exec(fd, false);
        }
        let _ = std::fs::remove_file(&file);
        refuse(format!("the new build could not be run: {}", crate::io_words::why(&error)))
    }
}

/// The waiter of a pane that came over a turn: the program is a child of this process that this image did not start, so it is waited for by its number, as `wait_pane` waits for one that this image started: without taking
/// its status until the gate is passed, so that a program that ended while the turn was made is still waited for by the system, and is taken here.
#[cfg(unix)]
pub(super) fn wait_adopted(server: Arc<Server>, pane: Arc<Pane>) {
    pty::wait_ended(pane.pid);
    let _inside = server.swap.enter();
    let code = pty::wait_pid(pane.pid).map_or(-1, pty::exit_code);
    finish_wait(&server, &pane, code);
}

/// The standalone server that takes the place of another build of itself: reads the file that the old one wrote (`server_swap_state`), takes the descriptors that it handed over, makes the panes again, and then serves as a
/// server that began new would, at the same socket, with the same number, and the same panes with their programs running. It returns as a server does, when it ends.
#[cfg(unix)]
pub(super) fn run_resumed(file: &std::path::Path) -> std::io::Result<()> {
    use std::os::fd::FromRawFd as _;
    let dir = config::data_dir();
    make_data_dir(&dir)?;
    let bytes = state::take_file(file)?;
    let (handed, screens) = state::decode(&bytes).map_err(|why| std::io::Error::other(why.to_string()))?;
    // The socket and the turn are this image's own again: closed on exec as every descriptor of the server is, or the programs of the panes would hold them.
    pty::keep_over_exec(handed.listener_fd, false)?;
    // SAFETY: the number is of a descriptor that the old image left open for this one; it is a socket that listens, and nobody else in this image has it.
    let listener = unsafe { UnixListener::from_raw_fd(handed.listener_fd) };
    let turn = match handed.turn_fd {
        Some(fd) => {
            pty::keep_over_exec(fd, false)?;
            // SAFETY: the same: the file of the turn that the old image held.
            Some(unsafe { std::fs::File::from_raw_fd(fd) })
        }
        None => None,
    };
    pane_tape::sweep(&dir);
    let server = Server::with_id(true, handed.server_id);
    server.take_server_state(&handed);
    for (pane, screen) in handed.panes.iter().zip(screens) {
        if let Err(why) = server.adopt_pane(pane, screen) {
            eprintln!("cursio: a pane could not be taken over, and its program is ended: {why}");
            // SAFETY: the descriptor is the old image's terminal for this pane, open and not taken by anyone here; closing it hangs the program up.
            unsafe {
                libc::close(pane.master_fd);
            }
        }
    }
    // The helpers and the runs are read as they are: the panes that they are of did not end (`Lineage::load_carrying`).
    server.remember_carrying(&dir);
    server.workflows_carrying(&dir);
    eprintln!("cursio: the server took over from build {} with {} panes", handed.from_build, handed.panes.len());
    // The plugins are told what is there as a host that begins is.
    let _ = server.plugin_host();
    for pane in &handed.panes {
        server.notify_plugin_event(crate::plugin_proto::PluginEvent::PaneStarted {
            pane: pane.id,
            ts: crate::plugin_host::now_ms(),
            name: pane.name.clone(),
            cwd: pane.cwd.clone(),
            process: pane.process.clone(),
            parent: pane.parent,
        });
    }
    // A pane that draws its own document is asked to draw it again: the window that looks sends its size, which the program takes as a reason to.
    for pane in handed.panes.iter().filter(|pane| pane.tsp && pane.exited.is_none()) {
        if let Some(pane) = server.pane(pane.id) {
            let size = lock(&pane.inner).size;
            let nudged = Size { cols: size.cols.saturating_add(1), ..size };
            pty::set_size(&pane.master, nudged);
            pty::set_size(&pane.master, size);
        }
    }
    serve_standalone(server, listener, turn, dir)
}
