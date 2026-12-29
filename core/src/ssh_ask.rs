//! The questions that ssh asks while a Computer is reached, answered in the window.
//!
//! ssh asks on a terminal, and the connection of a window has none to give it. With `BatchMode` it never asks, so a Computer that needs the
//! passphrase of a key, a password or a yes to a host it has not met could only fail, and say so. Here ssh is given the program that it runs in
//! place of a terminal (`SSH_ASKPASS`) and told to use it whatever else it has (`SSH_ASKPASS_REQUIRE`, OpenSSH 8.4): the program is Cursio itself
//! (`askpass_run`, which `main` calls first when `CURSIO_ASKPASS` is set, a variable that only the ssh of a connection is given). It takes the
//! question to the window over a socket, waits for the answer and prints it where ssh reads it.
//!
//! The socket stands in a folder that is the person's own and no one else's (`private_folder`: made for them alone, its owner looked at every
//! time) and its name is short enough for a socket (`SOCKET_PATH_MAX`). On Windows the name is a file there that holds the port of a loopback connection and the key that
//! it asks for (`os_socket`), and a name of that kind has no length to fit. A question belongs to the attempt that ssh is making (`Ticket`): when the
//! attempt ends, however it ends, its questions are withdrawn, so a card never stays for an ssh that has given up. What is typed is never kept
//! or written down: it goes from the card to the socket to ssh, and the types that carry it print no more than its length.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::os_fs;
use crate::remote::askpass_vars as vars;
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead as _, Read as _, Write as _};
use std::path::Path;
use std::process::Command;
use std::sync::Weak;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
// Where the standard library has no Unix socket the same names are the loopback socket with a key (`os_socket`).
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(windows)]
use crate::os_socket::{Listener as UnixListener, Stream as UnixStream};

#[cfg(test)]
mod tests;

/// What ssh reads as the two answers to a host's key and to a use of a key that an agent asks leave for.
pub const YES: &str = "yes";
pub const NO: &str = "no";
/// The most that all the answers of one attempt may take: a passphrase is looked up and a code is waited for, but a card that stays untouched does not hold the
/// attempt for ever.
pub const ANSWERS_WITHIN: Duration = Duration::from_secs(10 * 60);
/// The most bytes in the name of a socket, with the mark that ends it: `sockaddr_un` has 104 on macOS and 108 on Linux.
#[cfg(unix)]
const SOCKET_PATH_MAX: usize = 104;
/// Windows has no such limit: the name is a file with a key in it, and not an address.
#[cfg(windows)]
const SOCKET_PATH_MAX: usize = usize::MAX;
/// The longest line that is read from the other end: a question is a few lines of ssh's words, and an answer is a passphrase.
const MAX_LINE: u64 = 16 * 1024;
/// How many letters of a question the card gets: the words about a host's key are the longest that ssh asks.
const MOST_TEXT: usize = 2000;
/// How long a question waits before it looks again whether the one who asked has gone.
const LOOK: Duration = Duration::from_millis(250);
/// How long a program that connected has to say what it asks, and how long the window has to take what it answered.
const SAY_WITHIN: Duration = Duration::from_secs(5);

/// What an answer is wanted as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A passphrase, a password or a code: typed, and not shown.
    Secret,
    /// Yes or no: a host's key that ssh has not met, or a use of a key that an agent asks leave for.
    Confirm,
    /// Something to read while ssh goes on, such as a key to touch: nothing is answered.
    Note,
}

impl Kind {
    /// ssh says what it wants in `SSH_ASKPASS_PROMPT` when it knows (`confirm` is yes or no, `none` is only to be read) and says nothing when
    /// it wants a secret. The question that a host's key is comes as a line to type, so it is known by its words.
    pub fn of(prompt: &str, hint: Option<&str>) -> Kind {
        match hint.map(str::trim) {
            Some("confirm") => return Kind::Confirm,
            Some("none") => return Kind::Note,
            _ => {}
        }
        let lower = prompt.to_lowercase();
        if lower.contains("please type 'yes'") || lower.contains("(yes/no") { Kind::Confirm } else { Kind::Secret }
    }
}

/// A question that is open, as the window shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: u64,
    /// The Computer that is being reached.
    pub machine: String,
    /// What ssh said, as it said it.
    pub text: String,
    pub kind: Kind,
}

/// What the person said to a question.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    /// The words typed, or `yes` and `no`.
    Answer(Typed),
    /// No answer: ssh is told that none was given.
    Refuse,
}

/// What a person typed to answer ssh. It prints how long it is and never what it says, so that a `{:?}` of a reply, or of anything that holds one, cannot put an
/// answer into a log.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Typed(String);

impl Typed {
    pub fn into_text(self) -> String {
        self.0
    }
}

impl From<&str> for Typed {
    fn from(text: &str) -> Typed {
        Typed(text.to_string())
    }
}

impl From<String> for Typed {
    fn from(text: String) -> Typed {
        Typed(text)
    }
}

impl std::fmt::Debug for Typed {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "<{} chars>", self.0.chars().count())
    }
}

/// What the program of ssh says over the socket.
#[derive(Serialize, Deserialize)]
struct Request {
    ticket: String,
    prompt: String,
    #[serde(default)]
    hint: Option<String>,
}

/// What it is told back: the answer, or nothing when there is none.
#[derive(Serialize, Deserialize, Default)]
struct Response {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer: Option<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The attempt that ssh is making.
struct Live {
    id: u64,
    /// The name that the program which ssh runs gives for this attempt, which only the socket's side reads.
    token: String,
    machine: String,
    /// The person said no to a question of it: the rest are not asked.
    refused: bool,
}

struct Open {
    question: Question,
    ticket: u64,
    reply: Option<Reply>,
}

#[derive(Default)]
struct State {
    next_ticket: u64,
    next_question: u64,
    tickets: Vec<Live>,
    open: Vec<Open>,
}

struct Inner {
    state: Mutex<State>,
    /// Told when a question is answered or withdrawn, to the programs that wait for it.
    answered: Condvar,
    /// Told when the open questions change: the window listens.
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Where the socket is, once there is one: it is made at the first attempt that asks, and not before.
    socket: Mutex<Option<PathBuf>>,
    /// The folder that the socket's own folder is made in, for a test that must not use the system's.
    base: Option<PathBuf>,
}

impl Inner {
    fn tell(&self) {
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// The question of a program that ssh ran, waited for until it is answered, withdrawn, or `gone` says that the program was ended.
    /// `None` is no answer. A note is answered at once and stays among the open ones until its attempt ends: it is something to read.
    fn ask(&self, request: Request, mut gone: impl FnMut() -> bool) -> Option<Reply> {
        let kind = Kind::of(&request.prompt, request.hint.as_deref());
        let id = {
            let mut state = lock(&self.state);
            let at = state.tickets.iter().position(|live| live.token == request.ticket && !live.refused)?;
            state.next_question += 1;
            let id = state.next_question;
            let (ticket, machine) = (state.tickets[at].id, state.tickets[at].machine.clone());
            let text = crate::graphemes::head(&request.prompt, MOST_TEXT).trim_end().to_string();
            let reply = (kind == Kind::Note).then(|| Reply::Answer(Typed::default()));
            state.open.push(Open { question: Question { id, machine, text, kind }, ticket, reply });
            id
        };
        self.tell();
        if kind == Kind::Note {
            return Some(Reply::Answer(Typed::default()));
        }
        let mut state = lock(&self.state);
        let reply = loop {
            let Some(at) = state.open.iter().position(|open| open.question.id == id) else { break None };
            if let Some(reply) = state.open[at].reply.take() {
                state.open.remove(at);
                break Some(reply);
            }
            let (next, _) = self.answered.wait_timeout(state, LOOK).unwrap_or_else(|poisoned| poisoned.into_inner());
            state = next;
            if gone() {
                state.open.retain(|open| open.question.id != id);
                break None;
            }
        };
        drop(state);
        self.tell();
        reply
    }

    /// The socket, made when it is first wanted.
    fn listening(self: &Arc<Self>) -> io::Result<PathBuf> {
        let mut slot = lock(&self.socket);
        if let Some(path) = slot.as_ref() {
            return Ok(path.clone());
        }
        let (folder, path) = socket_place(self.base.as_deref())?;
        clear_stale(&folder);
        let listener = crate::peer::bind_private(&path)?;
        let hub = Arc::downgrade(self);
        std::thread::Builder::new().name("ssh questions".into()).spawn(move || accept_loop(listener, hub))?;
        *slot = Some(path.clone());
        Ok(path)
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let socket = self.socket.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        if let Some(path) = socket {
            // The thread that accepts is waiting in the socket; one connection lets it see that nothing is left to serve.
            let _ = UnixStream::connect(&path);
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The questions of every attempt that a window makes to reach a Computer: the window reads them and answers them here.
#[derive(Clone)]
pub struct Hub {
    inner: Arc<Inner>,
}

impl Default for Hub {
    fn default() -> Hub {
        Hub::new()
    }
}

impl Hub {
    pub fn new() -> Hub {
        Hub::made_in(None)
    }

    /// A hub whose socket's folder is made in `base`, for a test.
    #[cfg(any(test, test_support))]
    pub fn in_folder(base: &Path) -> Hub {
        Hub::made_in(Some(base.to_path_buf()))
    }

    fn made_in(base: Option<PathBuf>) -> Hub {
        Hub {
            inner: Arc::new(Inner {
                state: Mutex::new(State::default()),
                answered: Condvar::new(),
                wake: Mutex::new(None),
                socket: Mutex::new(None),
                base,
            }),
        }
    }

    /// Calls `wake` whenever the open questions are not what they were, from any thread.
    pub fn on_change(&self, wake: impl Fn() + Send + Sync + 'static) {
        *lock(&self.inner.wake) = Some(Arc::new(wake));
    }

    /// An attempt to reach `machine`: what ssh is given to ask through the window (`Ticket::apply`). It fails when there is no place for the
    /// socket; the attempt is then made as before, with no questions.
    pub fn ticket(&self, machine: &str) -> std::io::Result<Ticket> {
        let socket = self.inner.listening()?;
        let token = token();
        let mut state = lock(&self.inner.state);
        state.next_ticket += 1;
        let id = state.next_ticket;
        state.tickets.push(Live { id, token: token.clone(), machine: machine.to_string(), refused: false });
        Ok(Ticket { hub: self.clone(), id, token, socket })
    }

    /// The questions that wait for a person, the oldest first, and the notes that ssh is showing.
    pub fn open(&self) -> Vec<Question> {
        let state = lock(&self.inner.state);
        state
            .open
            .iter()
            .filter(|open| open.question.kind == Kind::Note || open.reply.is_none())
            .map(|open| open.question.clone())
            .collect()
    }

    /// Whether ssh is waiting for an answer from this Computer's person (a note is not waited for).
    pub fn is_asking(&self, machine: &str) -> bool {
        self.open().iter().any(|question| question.machine == machine && question.kind != Kind::Note)
    }

    /// The person's answer to a question: ssh gets it. A note is put away.
    pub fn answer(&self, id: u64, reply: Reply) {
        {
            let mut state = lock(&self.inner.state);
            let Some(at) = state.open.iter().position(|open| open.question.id == id) else { return };
            if state.open[at].question.kind == Kind::Note {
                state.open.remove(at);
            } else {
                // A refusal is the person's word that this attempt is not to be asked any more.
                if matches!(reply, Reply::Refuse) {
                    let ticket = state.open[at].ticket;
                    if let Some(live) = state.tickets.iter_mut().find(|live| live.id == ticket) {
                        live.refused = true;
                    }
                }
                state.open[at].reply = Some(reply);
            }
        }
        self.inner.answered.notify_all();
        self.inner.tell();
    }

    /// The person let go of this Computer while it was being reached: what is asked of it is refused, and no more is asked of this attempt.
    pub fn cancel(&self, machine: &str) {
        {
            let mut state = lock(&self.inner.state);
            let ids: Vec<u64> = state
                .tickets
                .iter_mut()
                .filter(|live| live.machine == machine)
                .map(|live| {
                    live.refused = true;
                    live.id
                })
                .collect();
            state.open.retain_mut(|open| {
                if !ids.contains(&open.ticket) {
                    return true;
                }
                if open.question.kind == Kind::Note {
                    return false;
                }
                open.reply = Some(Reply::Refuse);
                true
            });
        }
        self.inner.answered.notify_all();
        self.inner.tell();
    }

    fn end(&self, ticket: u64) {
        {
            let mut state = lock(&self.inner.state);
            state.tickets.retain(|live| live.id != ticket);
            state.open.retain(|open| open.ticket != ticket);
        }
        self.inner.answered.notify_all();
        self.inner.tell();
    }
}

/// One attempt of ssh to reach a Computer. It lives as long as the attempt does: when it is dropped its questions are withdrawn.
pub struct Ticket {
    hub: Hub,
    id: u64,
    token: String,
    socket: PathBuf,
}

impl Ticket {
    /// What ssh needs to ask through the window: `askpass` is the program that it runs for each question.
    pub fn apply(&self, command: &mut Command, askpass: &Path) {
        command
            .env(vars::PROGRAM, askpass)
            .env(vars::REQUIRE, "force")
            .env(vars::SOCKET, &self.socket)
            .env(vars::TICKET, &self.token)
            // A hint that a shell's profile left is not about the question that comes: ssh gives its own with each.
            .env_remove(vars::PROMPT);
    }

    /// Whether a question of this attempt waits for the person.
    pub fn is_asking(&self) -> bool {
        let state = lock(&self.hub.inner.state);
        state.open.iter().any(|open| open.ticket == self.id && open.question.kind != Kind::Note && open.reply.is_none())
    }

    /// Whether the person said no to a question of this attempt, or let go of its Computer: the rest of it is not asked.
    pub fn is_refused(&self) -> bool {
        lock(&self.hub.inner.state).tickets.iter().any(|live| live.id == self.id && live.refused)
    }

    /// The program of ssh that asks `prompt` for this attempt, on a thread of its own because it waits for the answer; for a test of the window.
    #[cfg(all(any(test, test_support), unix))]
    pub fn asking_on_a_thread(&self, prompt: &str, hint: Option<&str>) -> std::thread::JoinHandle<Option<String>> {
        let (socket, token, prompt, hint) = (self.socket.clone(), self.token.clone(), prompt.to_string(), hint.map(str::to_string));
        std::thread::spawn(move || ask_over(&socket, &token, &prompt, hint.as_deref()))
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.hub.end(self.id);
    }
}

/// A name for an attempt that no other has, from the system's random numbers.
fn token() -> String {
    let mut bytes = [0_u8; 16];
    if os_fs::random_bytes(&mut bytes).is_none() {
        // Without the system's numbers the token is only a name for the attempt: it is the folder that keeps others out.
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        let count = u128::from(COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        bytes = (now ^ (u128::from(std::process::id()) << 64) ^ count).to_le_bytes();
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// ---- the socket, and what ssh runs -----------------------------------------------------------

/// The folder that is for this account alone, and the name of a socket in it that is short enough: the first of the system's own places for
/// such things that has room. A name that is too long is an error that is told, never a socket that is made somewhere else.
fn socket_place(base: Option<&Path>) -> io::Result<(PathBuf, PathBuf)> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let places: Vec<PathBuf> = match base {
        Some(base) => vec![base.to_path_buf()],
        None => system_places(),
    };
    let mut last = io::Error::other("there is no folder for the questions of ssh");
    for place in places {
        let outcome = private_folder(&place).and_then(|folder| {
            let path = folder.join(format!("{}-{}.sock", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
            if path.as_os_str().len() < SOCKET_PATH_MAX {
                Ok((folder, path))
            } else {
                Err(io::Error::other("the place for the questions of ssh has too long a name"))
            }
        });
        match outcome {
            Ok(found) => return Ok(found),
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// The system's own places for such things, the first that has room first: the account's temporary folder, and `/tmp` where there is one. A Windows has no `/tmp`, and the name of its
/// socket has no length to fit, so it has the temporary folder alone.
fn system_places() -> Vec<PathBuf> {
    let places = [std::env::temp_dir(), PathBuf::from("/tmp")];
    places.into_iter().take(if cfg!(windows) { 1 } else { 2 }).collect()
}

/// `cursio-ask-<account>` in `base`, made for the account alone by `peer::private_folder`: whatever stands there already is looked at without
/// following a link. A folder that is another account's, or a link, or not a folder is no place for it; one of this account's that others could
/// enter is shut.
fn private_folder(base: &Path) -> io::Result<PathBuf> {
    let folder = base.join(format!("cursio-ask-{}", os_fs::effective_user()));
    crate::peer::private_folder(&folder)?;
    Ok(folder)
}

/// Takes away the sockets that a program that has ended left (`PID-N.sock`, for a PID that no process has).
fn clear_stale(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|name| name.strip_suffix(".sock")).and_then(|name| name.split_once('-')).and_then(|(pid, serial)| {
            serial.chars().all(|c| c.is_ascii_digit()).then(|| pid.parse::<u32>().ok()).flatten()
        }) else {
            continue;
        };
        if pid != std::process::id() && !process_exists(pid) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(unix)]
fn process_exists(pid: u32) -> bool {
    // SAFETY: signal 0 sends nothing; it only says whether the process is there.
    let found = unsafe { libc::kill(pid as libc::pid_t, 0) };
    found == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Windows: a program that the system cannot be asked about is taken to be there, so that what it left is not taken away from a program that runs.
#[cfg(windows)]
fn process_exists(pid: u32) -> bool {
    crate::os_process::seen(pid as crate::os_process::Pid) != Some(false)
}

fn accept_loop(listener: UnixListener, hub: Weak<Inner>) {
    for stream in listener.incoming() {
        let Some(inner) = hub.upgrade() else { break };
        match stream {
            // A program of another account is not read from, whatever it says: only a program of the person's own is ssh's.
            Ok(stream) if crate::peer::same_user(&stream) => {
                let _ = std::thread::Builder::new().name("ssh question".into()).spawn(move || serve(&inner, stream));
            }
            Ok(_) => {}
            // A descriptor that cannot be had is not a reason to spin on it.
            Err(_) => std::thread::sleep(LOOK),
        }
    }
}

/// One program of ssh: what it asks is put to the window, and what the person answers is written back.
fn serve(hub: &Inner, stream: UnixStream) {
    let _ = stream.set_read_timeout(Some(SAY_WITHIN));
    let mut line = String::new();
    if io::BufReader::new((&stream).take(MAX_LINE)).read_line(&mut line).is_err() {
        return;
    }
    let Ok(request) = serde_json::from_str::<Request>(line.trim()) else { return };
    // The program says nothing more, so a read that ends is the program that ended.
    let _ = stream.set_read_timeout(None);
    if stream.set_nonblocking(true).is_err() {
        return;
    }
    let reply = hub.ask(request, || has_gone(&stream));
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_write_timeout(Some(SAY_WITHIN));
    let answer = match reply {
        Some(Reply::Answer(text)) => Some(text.into_text()),
        Some(Reply::Refuse) | None => None,
    };
    if let Ok(text) = serde_json::to_string(&Response { answer }) {
        let _ = writeln!(&stream, "{text}");
    }
}

/// Whether the other end of a socket that is not blocking was closed.
fn has_gone(stream: &UnixStream) -> bool {
    let mut byte = [0_u8; 1];
    match (&*stream).read(&mut byte) {
        Ok(read) => read == 0,
        Err(error) => !matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted),
    }
}

/// What `main` does first: when ssh has run this program for a question (`CURSIO_ASKPASS` names the socket of the window, and the question
/// is the one word that ssh gives), it asks the window, prints the answer for ssh to read and says how it ended. `None` is any other run.
pub fn askpass_run() -> Option<i32> {
    let socket = std::env::var_os(vars::SOCKET)?;
    let words: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let ticket = std::env::var(vars::TICKET).unwrap_or_default();
    let hint = std::env::var(vars::PROMPT).ok();
    askpass_through(Path::new(&socket), &words, &ticket, hint.as_deref(), &mut std::io::stdout().lock())
}

/// `askpass_run` for what it is given: `words` are the arguments of the run, and the answer is written to `out`. `None` is a run that is not ssh's (more than one word, or none
/// that is a question: ssh gives one).
fn askpass_through(socket: &Path, words: &[std::ffi::OsString], ticket: &str, hint: Option<&str>, out: &mut impl std::io::Write) -> Option<i32> {
    if words.len() > 1 {
        return None;
    }
    let prompt = words.first().map(|prompt| prompt.to_string_lossy().into_owned()).unwrap_or_default();
    Some(match ask_over(socket, ticket, &prompt, hint) {
        Some(answer) => {
            let _ = out.write_all(answer.as_bytes());
            let _ = out.write_all(b"\n");
            let _ = out.flush();
            0
        }
        // Nothing is printed: what ssh's error output holds is what a person reads when the connection fails.
        None => 1,
    })
}

/// The question put to the window at `socket`, and its answer, which is `None` when the person gave none.
pub fn ask_over(socket: &Path, ticket: &str, prompt: &str, hint: Option<&str>) -> Option<String> {
    // What a person types is given to a socket that is theirs, in a folder that is theirs alone, and to no other.
    if !crate::peer::own_socket(socket) {
        return None;
    }
    let mut stream = UnixStream::connect(socket).ok()?;
    let request = Request { ticket: ticket.to_string(), prompt: prompt.to_string(), hint: hint.map(str::to_string) };
    writeln!(stream, "{}", serde_json::to_string(&request).ok()?).ok()?;
    let mut line = String::new();
    io::BufReader::new((&stream).take(MAX_LINE)).read_line(&mut line).ok()?;
    serde_json::from_str::<Response>(line.trim()).ok()?.answer
}

// ---- the connection that asks ------------------------------------------------------------------

/// What the window gives one attempt to put its questions through: the attempt, the program that ssh runs for each of them, and how long the answers may take.
pub struct Through<'a> {
    pub ticket: &'a Ticket,
    pub askpass: &'a Path,
    pub patience: Duration,
}

impl crate::remote::Asked for Through<'_> {
    fn ready(&self, command: &mut Command) {
        self.ticket.apply(command, self.askpass);
    }

    fn is_asking(&self) -> bool {
        self.ticket.is_asking()
    }

    fn patience(&self) -> Duration {
        self.patience
    }

    fn is_refused(&self) -> bool {
        self.ticket.is_refused()
    }
}

/// One try to reach `machine` for the window whose questions `hub` keeps. ssh puts its questions to the window when the one that is run can be
/// asked to (`asks_of`) and there is a place for the socket; otherwise the try is made as it always was, with ssh told to ask nothing, and where the
/// ssh is an OpenSSH that is too old to be asked, a try that fails says so after what ssh said (`too_old_words`).
pub fn connect(program: &str, machine: &crate::config::MachineConfig, timeout: Duration, hub: &Hub) -> io::Result<UnixStream> {
    let asks = asks_of(program);
    if asks == Asks::Yes
        && let Ok(askpass) = std::env::current_exe()
        && let Ok(ticket) = hub.ticket(&machine.name)
    {
        let through = Through { ticket: &ticket, askpass: &askpass, patience: ANSWERS_WITHIN };
        return crate::remote::connect_inner(program, machine, timeout, Some(&through));
    }
    let made = crate::remote::connect_with(program, machine, timeout);
    match asks {
        Asks::Older(major, minor) => made.map_err(|error| io::Error::new(error.kind(), format!("{}\n{}", crate::io_words::why(&error), too_old_words(major, minor)))),
        Asks::Yes | Asks::Unknown => made,
    }
}

/// What the ssh of a connection is, as far as asking through the window goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asks {
    /// OpenSSH 8.4 or later: it runs the program of `SSH_ASKPASS` where there is no terminal and no display.
    Yes,
    /// An OpenSSH before 8.4, which has no `SSH_ASKPASS_REQUIRE` and so asks nothing where there is no terminal: its version, for the words.
    Older(u32, u32),
    /// A program that did not say that it is OpenSSH, or did not say in time (a stand-in, another ssh): it is run as it always was, and nothing is said of it.
    Unknown,
}

/// Whether the ssh at `program` runs the program of `SSH_ASKPASS` where there is no terminal and no display: OpenSSH 8.4 and later, which have
/// `SSH_ASKPASS_REQUIRE`. An older one would not ask at all, and a connection that waits for a question that comes never would only be late. What
/// `-V` says of the ssh is looked at once for each program; one that does not say OpenSSH (a stand-in, another ssh) is not asked through. A program that said nothing at all in time is asked again
/// after a while (`Known`), for a first start that is slow would otherwise leave every connection of the run asking nothing of the window.
fn asks_of(program: &str) -> Asks {
    static KNOWN: std::sync::OnceLock<Mutex<Known>> = std::sync::OnceLock::new();
    asks_in(KNOWN.get_or_init(Default::default), program, std::time::Instant::now, || version_of(program))
}

/// `asks_of` for a memory, a clock and a way to ask `-V` that are given. The memory is not held while the program is asked, so a program that is slow holds only the connection that asked.
fn asks_in(known: &Mutex<Known>, program: &str, now: impl Fn() -> std::time::Instant, ask: impl FnOnce() -> Said) -> Asks {
    if let Some(found) = lock(known).of(program, now()) {
        return found;
    }
    let said = ask();
    lock(known).keep(program, said, now())
}

/// How long a program that said nothing is taken for one that does not say (`Asks::Unknown`) before `-V` is asked of it again: the connections of that moment are made as they always were, with no
/// second wait of five seconds for each of them.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(30);

/// What `program -V` came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    /// The version of OpenSSH that it said.
    Version(u32, u32),
    /// It answered, and what it said is no OpenSSH's (a stand-in, another ssh): that is what the program is, and it is not asked again.
    Another,
    /// It could not be started or said nothing in `SAY_WITHIN`. A program that is slow to wake (the first start after an update, a scanner that looks at the file first) says nothing once and well the
    /// next time, so this is no answer to keep for good.
    Nothing,
}

/// What is known of the ssh programs that were asked, by the name they are run by: what each came to (`Asks`) and, for one that said nothing, when that was.
#[derive(Default)]
struct Known(std::collections::HashMap<String, (Asks, Option<std::time::Instant>)>);

impl Known {
    /// What is known of `program` at `now`: nothing where it is not known, and nothing where it said nothing and that was `ASK_AGAIN_AFTER` ago or longer.
    fn of(&self, program: &str, now: std::time::Instant) -> Option<Asks> {
        match self.0.get(program)? {
            (_, Some(silent_at)) if now.saturating_duration_since(*silent_at) >= ASK_AGAIN_AFTER => None,
            (asks, _) => Some(*asks),
        }
    }

    /// Keeps what `-V` of `program` came to at `now`, and says what it makes of the program.
    fn keep(&mut self, program: &str, said: Said, now: std::time::Instant) -> Asks {
        let (asks, silent_at) = match said {
            Said::Version(major, minor) if (major, minor) >= FIRST_WITH_REQUIRE => (Asks::Yes, None),
            Said::Version(major, minor) => (Asks::Older(major, minor), None),
            Said::Another => (Asks::Unknown, None),
            Said::Nothing => (Asks::Unknown, Some(now)),
        };
        self.0.insert(program.to_string(), (asks, silent_at));
        asks
    }
}

/// `asks_of` as a yes or a no.
#[cfg(any(test, test_support))]
fn asks_through_the_window(program: &str) -> bool {
    asks_of(program) == Asks::Yes
}

/// What a person is told, after what ssh said, when the ssh is one that cannot ask through the window: the questions that it would have put
/// there it did not, and a login that needs one failed for that.
fn too_old_words(major: u32, minor: u32) -> String {
    format!(
        "This ssh is OpenSSH {major}.{minor}, which cannot put its questions to the window of Cursio (that needs OpenSSH 8.4 or later). \
         Update OpenSSH, or log in once in a terminal, where it can ask."
    )
}

/// The first OpenSSH that has `SSH_ASKPASS_REQUIRE` (8.4, September 2020).
const FIRST_WITH_REQUIRE: (u32, u32) = (8, 4);

/// What `program -V` says, with five seconds to say it.
fn version_of(program: &str) -> Said {
    let Ok(mut child) = crate::os_exec::command(program)
        .arg("-V")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
    else {
        return Said::Nothing;
    };
    let Some(mut said) = child.stderr.take() else { return Said::Nothing };
    let (told, heard) = std::sync::mpsc::channel();
    let reader = std::thread::Builder::new().name("ssh version".into()).spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut said).take(1024).read_to_end(&mut bytes);
        let _ = told.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    if reader.is_err() {
        return Said::Nothing;
    }
    match heard.recv_timeout(SAY_WITHIN) {
        Ok(text) => {
            let _ = child.wait();
            version_in(&text).map_or(Said::Another, |(major, minor)| Said::Version(major, minor))
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            Said::Nothing
        }
    }
}

/// The major and minor number in what `ssh -V` says (`OpenSSH_10.2p1, LibreSSL 3.3.6`, `OpenSSH_for_Windows_9.5p2, LibreSSL 3.8.2`): the first two numbers after
/// `OpenSSH_`.
pub fn version_in(text: &str) -> Option<(u32, u32)> {
    let after = text.split_once("OpenSSH_")?.1;
    let numbers = after.trim_start_matches(|c: char| !c.is_ascii_digit());
    let (major, rest) = numbers.split_once('.')?;
    let minor: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((major.parse().ok()?, minor.parse().ok()?))
}
