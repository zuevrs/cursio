use super::*;
use crate::agents::recovery::login::installation::login_environment;
use crate::os_process;
use crate::vendors::launch::{Launch, SignIn};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize};

// ---- the world -------------------------------------------------------------------------------

/// The agent, for what ends this to end it too.
pub(super) static AGENT: AtomicI32 = AtomicI32::new(0);
/// The program of a sign-in that is run at the terminal, while one is: it is of the group of this program, so it is
/// told alone.
static LOGIN: AtomicI32 = AtomicI32::new(0);
/// Whether the keys are lent to a sign-in that is run at the terminal, and whether the thread that reads them has let
/// go of them: what the person types then is the sign-in's.
static KEYS_LENT: AtomicBool = AtomicBool::new(false);
static KEYS_FREE: AtomicBool = AtomicBool::new(false);
/// The end of a pipe that whoever lends the keys writes to, so that the thread that reads them can wait for a key with no end (`wait_for_keys`): -1 until
/// that thread has made it.
#[cfg(unix)]
static KEYS_KNOCK: AtomicI32 = AtomicI32::new(-1);

#[cfg(unix)]
pub(super) extern "C" fn ended_by(signal: libc::c_int) {
    // A hang-up says that the terminal is closed, or is being closed by the window at this very moment: there is nothing to put
    // back on it, and asking it anything then is what brought macOS 26.5.1 down four times (see `ttyio::gone`).
    if signal == libc::SIGHUP {
        ttyio::gone();
    }
    ttyio::restore_now();
    let agent = AGENT.load(Ordering::Relaxed);
    // An agent whose own Stop is what ends its commands (Hermes Agent) is told to stop first, with a turn at work, and is given a moment before anything is ended: nothing here finds those commands.
    super::close_cancel::say_from_signal(agent);
    // The commands that the agent asked this program to run are groups of their own, which nothing but this ends (`engine::client_terminal`).
    engine::end_all_from_signal();
    // What the agent started in groups of its own (the shell of one of Cursor Agent's commands is one) is asked to end with it, from the look that was last kept for this
    // (`look_at_commands`), and is killed at the end of this if it did not.
    let commands_asked_at = engine::command_groups::ask_from_signal(agent);
    if agent > 0 {
        // SAFETY: nanosleep and _exit are async-signal-safe, and so are the kills of `os_process` and `stand_down_from_signal`
        // (loads, kill and waitpid, no lock). The agent has a group of its own, which is all of what it started.
        unsafe {
            // The holder of the group is let go of first: it is a member of the group, and would be found alive by the polls below and ask the group a second time.
            os_process::stand_down_from_signal(agent);
            let _ = os_process::terminate_group(agent);
            // What does not end by it is killed a moment later, as the end of a chat does: the group is the agent's, and
            // nothing else is going to end it when this is gone (a lister that a window gave up on is ended by this alone).
            // The moment is a second by the clock and not a hundred sleeps of 10 ms: a sleep takes longer than it was asked for where the machine is busy or the
            // timers of a low priority are coalesced, a hundred of them took more than the two seconds that the server gives a program to end before it kills it,
            // and a program that is killed in the middle of this leaves nobody to kill what ignores the request (b4065).
            let tick = libc::timespec { tv_sec: 0, tv_nsec: 10_000_000 };
            let ended = os_process::wait_by_the_clock(
                1_000_000_000,
                1000,
                os_process::monotonic_nanos,
                || !os_process::is_group_alive(agent),
                || {
                    libc::nanosleep(&tick, std::ptr::null_mut());
                },
            );
            if !ended {
                let _ = os_process::kill_hard_group(agent);
            }
        }
    }
    engine::command_groups::end_from_signal(agent, commands_asked_at);
    let login = LOGIN.load(Ordering::Relaxed);
    if login > 0 {
        let _ = os_process::terminate(login);
    }
    // SAFETY: _exit is async-signal-safe.
    unsafe { libc::_exit(128 + signal) };
}

/// What a signal that the terminal sends to the sign-in (Ctrl-C, there) is met with here, for as long as one runs: nothing.
/// It is not for this program, and it is not left ignored, for a program that is run would be left ignoring it too.
#[cfg(unix)]
extern "C" fn left_to_the_login(_: libc::c_int) {}

/// What the thread that reads the keys heard while it waited for one.
#[cfg(unix)]
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Waited {
    /// There is something to read on the keys (or the terminal hung up: reading says which).
    Typed,
    /// The moment that a half-typed key is waited for is over.
    Quiet,
    /// A knock, or a signal: the keys may have been lent, so look again.
    Again,
    /// The wait itself failed: the terminal is gone.
    Broken,
}

/// A pipe for knocking on the thread that reads the keys: its two ends do not block, and neither is inherited by what this program starts. `None` where one
/// cannot be made (the thread then looks again every moment, as it always did).
#[cfg(unix)]
pub(super) fn knock_pipe() -> Option<(libc::c_int, libc::c_int)> {
    let mut ends = [0 as libc::c_int; 2];
    // SAFETY: a pipe is made into an array of two descriptors of our own, and flags are set on those.
    unsafe {
        if libc::pipe(ends.as_mut_ptr()) != 0 {
            return None;
        }
        for fd in ends {
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(fd, libc::F_SETFL, libc::fcntl(fd, libc::F_GETFL) | libc::O_NONBLOCK);
        }
    }
    Some((ends[0], ends[1]))
}

/// Knocks: one byte on the pipe (one that is full has a knock in it already).
#[cfg(unix)]
pub(super) fn knock(fd: libc::c_int) {
    if fd >= 0 {
        // SAFETY: writes one byte from a local to a descriptor of the program.
        unsafe { libc::write(fd, [1_u8].as_ptr().cast(), 1) };
    }
}

/// Waits for a key on `keys`. A Thread that rests waits for ever: nothing is looked at while nobody types, and whoever lends the keys knocks on `knock`
/// (what is read there is thrown away). A key that is half there is waited for a moment, and is then what it was: Escape, alone. Where there is no knock
/// the wait is a moment too, and it is looked again whether the keys are lent.
#[cfg(unix)]
pub(super) fn wait_for_keys(keys: libc::c_int, knock: Option<libc::c_int>, half_typed: bool) -> Waited {
    let wait: libc::c_int = if half_typed { 40 } else if knock.is_some() { -1 } else { 100 };
    let mut watch = [libc::pollfd { fd: keys, events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: knock.unwrap_or(-1), events: libc::POLLIN, revents: 0 }];
    // SAFETY: polls an array of two descriptors of our own (a negative one is left out).
    let ready = unsafe { libc::poll(watch.as_mut_ptr(), 2, wait) };
    if ready == 0 {
        return Waited::Quiet;
    }
    if ready < 0 {
        return if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { Waited::Again } else { Waited::Broken };
    }
    if let Some(knock) = knock.filter(|_| watch[1].revents != 0) {
        let mut thrown = [0_u8; 16];
        // SAFETY: reads from a descriptor that does not block into a buffer of our own, until it has nothing.
        while unsafe { libc::read(knock, thrown.as_mut_ptr().cast(), thrown.len()) } > 0 {}
        return Waited::Again;
    }
    Waited::Typed
}

#[cfg(unix)]
fn keys_in(tx: mpsc::Sender<Ev>) {
    let mut decoder = Decoder::default();
    let mut buffer = [0_u8; 4096];
    let pipe = knock_pipe();
    if let Some((_, write)) = pipe {
        KEYS_KNOCK.store(write, Ordering::Release);
    }
    loop {
        // Lent to a sign-in, the keys are not read: not one of them is this program's.
        if KEYS_LENT.load(Ordering::Acquire) {
            KEYS_FREE.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        if KEYS_FREE.swap(false, Ordering::AcqRel) {
            // What was half a key then is nothing now.
            decoder = Decoder::default();
        }
        match wait_for_keys(0, pipe.map(|(read, _)| read), decoder.waiting()) {
            Waited::Typed => {}
            Waited::Quiet => {
                for key in decoder.quiet() {
                    let _ = tx.send(Ev::Key(key));
                }
                continue;
            }
            Waited::Again => continue,
            Waited::Broken => {
                ttyio::gone();
                break;
            }
        }
        // SAFETY: reads a descriptor into a buffer of our own.
        let got = unsafe { libc::read(0, buffer.as_mut_ptr().cast(), buffer.len()) };
        if got <= 0 {
            // The keys ended: the other side of the terminal is closed, and it is not asked anything after that.
            ttyio::gone();
            break;
        }
        for key in decoder.feed(&buffer[..got as usize]) {
            stop_the_fetch_on(&key);
            if tx.send(Ev::Key(key)).is_err() {
                return;
            }
        }
    }
    let _ = tx.send(Ev::InputEnd);
}

/// The person's Stop on the card that says the adapter is being fetched (`adapters::is_fetching`): the engine has not begun and cannot hear it, for the start waits for npm in the thread that
/// will run it, so the wait is ended from the reader of the keys, which is already running (`adapters::stop_fetch`). The frame goes on to the engine as it came, and is a Cancel of a turn that is
/// not there. Every other key, and a Cancel while nothing is fetched, is not looked at twice.
fn stop_the_fetch_on(key: &Key) {
    if let Key::Chat(json) = key
        && crate::adapters::is_fetching()
        && matches!(serde_json::from_str::<chat::Input>(json), Ok(chat::Input::Cancel))
    {
        crate::adapters::stop_fetch();
    }
}

/// The keys of a Windows console are read as the console gives them (`ttyio::Keys`): its keys were asked for as VT input (`ttyio::Raw`), so what it gives is
/// the bytes that a Unix terminal sends, and they go to the same decoder, in the same loop as above. A frame of the window (`ESC ] 7701 ; json BEL`) is among
/// them, carried to the console as keys (`os_conpty::frames`).
#[cfg(windows)]
fn keys_in(tx: mpsc::Sender<Ev>) {
    let mut decoder = Decoder::default();
    let mut keys = ttyio::Keys::on(0);
    loop {
        // Lent to a sign-in, the keys are not read: not one of them is this program's.
        if KEYS_LENT.load(Ordering::Acquire) {
            KEYS_FREE.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        if KEYS_FREE.swap(false, Ordering::AcqRel) {
            // What was half a key then is nothing now.
            decoder = Decoder::default();
        }
        // A key that is half there is waited for a moment, and is then what it was: Escape, alone. Where none is, it is looked again whether the keys are lent.
        let wait = Duration::from_millis(if decoder.waiting() { 40 } else { 100 });
        match keys.wait(wait) {
            ttyio::Heard::Quiet => {
                for key in decoder.quiet() {
                    let _ = tx.send(Ev::Key(key));
                }
            }
            ttyio::Heard::Typed(bytes) => {
                for key in decoder.feed(&bytes) {
                    stop_the_fetch_on(&key);
                    if tx.send(Ev::Key(key)).is_err() {
                        return;
                    }
                }
            }
            ttyio::Heard::Gone => break,
        }
    }
    let _ = tx.send(Ev::InputEnd);
}

/// The longest line that is taken from an agent's standard output, where its messages are (loading a session sends the whole
/// of it in one): more than ten times the largest one a real agent was seen to send. What is past it is let go of, and not
/// held: a bound is what keeps an agent that never ends a line from filling the memory of this program.
pub(super) const MOST_MESSAGE: usize = 128 << 20;
/// The same for its error output, where there is only talk.
pub(super) const MOST_TALK: usize = 1 << 20;
/// How long what an agent said last is given to be passed on once the agent itself is gone: what is in its pipes is at most
/// the pipes' own size, and is passed on at once. A pipe that a child of the agent holds open is not waited for longer. This is
/// a quiet that is counted again while the reader of its messages is making an event of a line it has read (`wait_for_last_words`).
const LAST_WORDS: Duration = Duration::from_millis(500);
/// The most that what an agent said last is waited for, however long the reader of its messages is kept at work: a child of the
/// agent that holds the pipe open and keeps saying things is no end of last words.
const LAST_WORDS_AT_MOST: Duration = Duration::from_secs(30);

/// How long an agent whose output is shut (what it says can be heard no more) is given to end by itself: one that does ends within
/// moments, and its end is told with the code it ended with. One that lives on is told gone when this is over, since nothing it could
/// answer would reach the engine, and the request that waits for its answer would wait for as long as it lives (`when_mute`).
const MUTE_WAIT: Duration = Duration::from_secs(3);

/// Each line that `reader` gives, as text, until it ends or `each` says to stop by returning false: it is given the line, and
/// whether it was longer than `most` bytes, in which case it is the first `most` bytes of it and the rest was let go of. A
/// line that is not UTF-8 is a line all the same, with `\u{fffd}` for what is not: to stop at the first one is to stop hearing an
/// agent that is alive, and to stop emptying its pipe, which stops the agent.
pub(super) fn each_line(reader: impl std::io::Read, most: usize, each: impl FnMut(String, bool) -> bool) {
    each_line_holding(reader, most, &AtomicBool::new(false), each);
}

/// `each_line`, which says through `holding` that it holds a line, from the moment the line is whole until `each` is done with it: the thread that
/// waits for an agent asks it, once the agent is gone, to tell a reader at work on what the agent said from one that waits on a pipe that nobody
/// says anything on (`wait_for_last_words`).
pub(super) fn each_line_holding(reader: impl std::io::Read, most: usize, holding: &AtomicBool, each: impl FnMut(String, bool) -> bool) {
    each_line_as(reader, most, holding, |bytes| String::from_utf8_lossy(bytes).into_owned(), each);
}

/// `each_line_holding`, with the text of a line made by `text` from its bytes: what a program says in the code page of its computer is read in that page
/// (`talk_text`, `printed_text`) and is not made into replacement characters.
pub(super) fn each_line_as(reader: impl std::io::Read, most: usize, holding: &AtomicBool, text: impl Fn(&[u8]) -> String, mut each: impl FnMut(String, bool) -> bool) {
    let mut reader = BufReader::new(reader);
    let mut bytes = Vec::new();
    loop {
        let long = match crate::far::read_line_capped(&mut reader, &mut bytes, most) {
            Ok(crate::far::LineRead::End) | Err(_) => return,
            Ok(crate::far::LineRead::Line) => false,
            Ok(crate::far::LineRead::Long) => true,
        };
        holding.store(true, Ordering::Release);
        let more = each(text(&bytes), long);
        holding.store(false, Ordering::Release);
        if !more {
            return;
        }
    }
}

/// What the thread that waits for an agent does once the agent is gone and before its end is told, so that the end comes after the agent's last words: the
/// readers of its pipes are given `quiet` to pass them on, and given it again from each look at which the reader of its messages is found holding a line
/// (`holding`). A line is whole only when its end is read, so a message of ten megabytes that an agent says as it ends is begun on as the agent ends, and making an
/// event of it can take longer than `quiet` (on a busy machine, and in a test build on any): that is waited for, and the line behind it. A pipe that a child of the
/// agent holds open and nobody says anything on is given up after `quiet`, and one that keeps the reader at work is given up `most` from the agent's end.
/// `done` says that the readers have said all they had, `let_go` that the engine let go of the agent and there is nobody to tell.
pub(super) fn wait_for_last_words(done: impl Fn() -> bool, holding: impl Fn() -> bool, let_go: impl Fn() -> bool, quiet: Duration, most: Duration) {
    let ended = Instant::now();
    let mut seen_at_work = ended;
    while !done() && !let_go() {
        let now = Instant::now();
        if holding() {
            seen_at_work = now;
        }
        if now >= ended + most || now >= seen_at_work + quiet {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// `bytes` as text: as they are when they are UTF-8, else as the code page `page` has them. What a program of Windows prints on a console is in the OEM page of the
/// computer (866 on a Russian one), and read as UTF-8 it is only replacement characters. Where there is no page (not Windows), or the system cannot read the bytes in
/// it, what is not UTF-8 is `\u{fffd}`, as `each_line` has it.
pub(super) fn line_text(bytes: &[u8], page: Option<u32>) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    page.and_then(|page| in_page(bytes, page)).unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned())
}

/// What a program of the person's printed, as text, for a place outside the engine that tells it (`mcp_setup`): as it is when it is UTF-8, else in the code page of
/// this computer's console (`line_text`). A batch file is run by the system's command interpreter, which says what it cannot do in the language and the code page of
/// the computer, and that is not UTF-8.
pub fn program_text(bytes: &[u8]) -> String {
    line_text(bytes, oem_page())
}

/// A line of an agent's error output, where its talk is, as text.
fn talk_text(bytes: &[u8]) -> String {
    line_text(bytes, oem_page())
}

/// A line of an agent's standard output as text: a message is JSON, which is UTF-8 (what is damaged in one is damaged, as `each_line` has it), and any other line is
/// what a program prints, which is read as its error output is.
fn printed_text(bytes: &[u8]) -> String {
    if bytes.trim_ascii_start().starts_with(b"{") { String::from_utf8_lossy(bytes).into_owned() } else { talk_text(bytes) }
}

/// The code page that the programs of this computer print in on a console: Windows' OEM page. None where there is no such thing (not Windows), and where it is UTF-8
/// itself, for bytes that are not UTF-8 are then not text of that page either.
#[cfg(windows)]
pub(super) fn oem_page() -> Option<u32> {
    const UTF8: u32 = 65001;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetOEMCP() -> u32;
    }

    // SAFETY: the call takes nothing and says the number of a setting of the system.
    let page = unsafe { GetOEMCP() };
    (page != 0 && page != UTF8).then_some(page)
}

#[cfg(not(windows))]
pub(super) fn oem_page() -> Option<u32> {
    None
}

/// `bytes` as the code page `page` has them, as text; none when the system has no such page or cannot read them in it.
#[cfg(windows)]
fn in_page(bytes: &[u8], page: u32) -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MultiByteToWideChar(page: u32, flags: u32, from: *const u8, from_len: i32, to: *mut u16, to_len: i32) -> i32;
    }

    let from_len = i32::try_from(bytes.len()).ok().filter(|len| *len > 0)?;
    // SAFETY: with no room for an answer the call only counts the letters that `from_len` bytes make, and reads no more bytes than that.
    let room = unsafe { MultiByteToWideChar(page, 0, bytes.as_ptr(), from_len, std::ptr::null_mut(), 0) };
    let mut letters = vec![0u16; usize::try_from(room).ok().filter(|room| *room > 0)?];
    // SAFETY: the call writes at most `room` letters, which is the room that `letters` has, and reads the same bytes as before.
    let made = unsafe { MultiByteToWideChar(page, 0, bytes.as_ptr(), from_len, letters.as_mut_ptr(), room) };
    letters.truncate(usize::try_from(made).ok()?);
    Some(String::from_utf16_lossy(&letters))
}

#[cfg(not(windows))]
fn in_page(_: &[u8], _: u32) -> Option<String> {
    None
}

/// How much of what an agent said may be waiting to be taken up by the engine: past it the readers stop reading, the pipes fill, and
/// the agent waits in its own write, which is the way to slow down one that says more than the terminal takes. A line is let
/// through whole whenever less than this is waiting, so a loaded session (one line) is not held up by it.
pub(super) const MOST_QUEUED: usize = 16 << 20;

/// What each event of the agent costs besides its text: the event, and what holds it.
const PER_EVENT: usize = 128;

/// How much of what the agent said is waiting for the engine, in bytes. Only what the agent's readers send is counted
/// (`weight`), so the other senders of the channel (keys, the clock) are left as they were: the engine says what it has taken.
pub(super) struct Backlog {
    queued: AtomicUsize,
    most: usize,
}

impl Backlog {
    pub(super) fn new(most: usize) -> Backlog {
        Backlog { queued: AtomicUsize::new(0), most }
    }

    /// Sends an event of the agent for the engine, after waiting while too much is waiting already (and no longer than the
    /// agent is not let go of). False when nobody is there to hear it.
    fn send(&self, tx: &mpsc::Sender<Ev>, ev: Ev, retired: &AtomicBool) -> bool {
        while self.queued.load(Ordering::Acquire) >= self.most && !retired.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.queued.fetch_add(weight(&ev), Ordering::AcqRel);
        tx.send(ev).is_ok()
    }

    /// The engine took this event up: it is not waiting any more.
    pub(super) fn taken(&self, ev: &Ev) {
        let cost = weight(ev);
        if cost > 0 {
            // The name is kept as the compiler that the CI pins (`RUST_VERSION` of ci.yml) has it: a newer one (1.99) calls it deprecated for `try_update`.
            #[allow(deprecated)]
            let _ = self.queued.try_update(Ordering::AcqRel, Ordering::Acquire, |now| Some(now.saturating_sub(cost)));
        }
    }

    #[cfg(any(test, test_support))]
    fn queued(&self) -> usize {
        self.queued.load(Ordering::Acquire)
    }
}

/// What an event holds, about, in bytes: what the agent's readers send, and nothing of the rest.
fn weight(ev: &Ev) -> usize {
    let held = match ev {
        Ev::Noise(text) | Ev::Log(text) => text.len(),
        Ev::Agent(Message::Request { id, method, params }) => size_of_value(id) + method.len() + size_of_value(params),
        Ev::Agent(Message::Notice { method, params }) => method.len() + size_of_value(params),
        Ev::Agent(Message::Response { id, result }) => {
            size_of_value(id)
                + match result {
                    Ok(value) => size_of_value(value),
                    Err(failure) => failure.message.len() + failure.data.as_ref().map_or(0, size_of_value),
                }
        }
        _ => return 0,
    };
    PER_EVENT + held
}

/// About how many bytes a value holds: its text and its keys, and a little for each place that holds them.
fn size_of_value(value: &Value) -> usize {
    match value {
        Value::String(text) => text.len() + 24,
        Value::Array(items) => 24 + items.iter().map(size_of_value).sum::<usize>(),
        Value::Object(members) => 24 + members.iter().map(|(key, value)| key.len() + 24 + size_of_value(value)).sum::<usize>(),
        _ => 24,
    }
}

/// What a line of an agent's standard output is to the engine: a message, or talk. One that was too long is only talk, and what
/// it says of itself is how it began and that the rest of it is not here (it is not read as a message: it would be a cut one).
pub(super) fn event_of(line: String, long: bool) -> Ev {
    if long {
        return Ev::Noise(format!("{} (a line of more than {} MiB, the rest of it is left out)", cut(&line, 160), MOST_MESSAGE >> 20));
    }
    match parse(&line) {
        Some(message) => Ev::Agent(message),
        // A line of more parts than a message is read to is talk, which says how it began and why it is no more: it is not read (`wire::MOST_PARTS`).
        None if !super::wire::parts_within(&line, super::wire::MOST_PARTS) => {
            Ev::Noise(format!("{} (a message of more than {} parts, it is not read)", cut(&line, 160), super::wire::MOST_PARTS))
        }
        None => Ev::Noise(line),
    }
}

fn lines_in(tx: mpsc::Sender<Ev>) {
    each_line(std::io::stdin(), MOST_MESSAGE, |line, _| {
        if line.contains("\x1b]7701;") {
            let mut decoder = Decoder::default();
            for key in decoder.feed(line.as_bytes()) {
                stop_the_fetch_on(&key);
                if tx.send(Ev::Key(key)).is_err() {
                    return false;
                }
            }
            return true;
        }
        tx.send(Ev::Said(line)).is_ok()
    });
    let _ = tx.send(Ev::InputEnd);
}

/// What the environment of an agent is given besides what it inherits, by the program that is run (by its name, not by where it
/// is). OpenCode is told that a client speaks to it over ACP, and its 1 line that it has no question tool: ACP could not answer one, and the
/// agent would wait for ever (the 2 line asks with `elicitation/create`, which a Thread shows, so nothing is switched off for it); Droid is told not to update itself; Node, npm and npx are told to believe the roots of the system as well as their own list (a network that re-signs
/// what it carries is believed by the system and not by Node). What the owner has set himself is left as he set it: `set` says whether he has.
const OPENCODE_ONE: &[(&str, &str)] = &[("OPENCODE_CLIENT", "acp"), ("OPENCODE_ENABLE_QUESTION_TOOL", "false")];
const OPENCODE_TWO: &[(&str, &str)] = &[("OPENCODE_CLIENT", "acp")];

pub(super) fn agent_env(program: &str, set: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    // The name is the program's with the ending of a program taken off (`opencode.cmd` is what npm makes on Windows, and `opencode.exe` its own build).
    let table: &[(&str, &str)] = match Path::new(program).file_name().and_then(|name| name.to_str()).map(crate::vendors::without_program_extension) {
        // The line of the program on this computer, as it was last asked (`vendors::opencode::Line::asked`: this start is a program of its own for each Thread and no window waits on it, so it
        // may walk the folders); the 1 line where it is not known yet.
        Some(name) if name.eq_ignore_ascii_case("opencode") => {
            if crate::vendors::opencode::Line::asked().is_two() { OPENCODE_TWO } else { OPENCODE_ONE }
        }
        // Droid is not to update itself in the middle of a session: the two variables that its registry entry gives with its line (its card holds them).
        Some(name) if name.eq_ignore_ascii_case("droid") => crate::vendors::droid::START_ENV,
        // The line of a Thread as it was given (`npx -y PACKAGE`, or a `node FILE` of the person's own), and the direct start of an adapter, whose line begins with `npx` too: the npm that
        // installed the adapter was given the same (`adapters::npm_command`).
        _ if crate::adapters::runs_on_node(program) => &[(crate::adapters::SYSTEM_CA_VAR, "1")],
        _ => &[],
    };
    table.iter().filter(|(name, _)| !set(name)).copied().collect()
}

/// The character set of what an agent runs, where the app was opened from the Dock or Finder, which hand an app no locale at all: a shell of the agent then counts, matches and cuts by bytes
/// (`grep -i` of Cyrillic finds nothing, `wc -m` counts bytes, `cut -c` halves a letter), and a Terminal pane is given `LANG` for the same case (`pty`). Only the letters are named, as `complete`
/// names them for its own helper (`UTF-8` on a Mac, `C.UTF-8` on another Unix), so that the order of `sort` and the language of what programs say stay as they were. Only where the person's
/// environment has none of the three variables that name a locale (`set` says whether it has); a Windows program has no use for one.
pub(super) fn utf8_locale(set: impl Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    let named = ["LC_ALL", "LC_CTYPE", "LANG"].iter().any(|name| set(name));
    (cfg!(unix) && !named).then_some(("LC_CTYPE", if cfg!(target_os = "macos") { "UTF-8" } else { "C.UTF-8" }))
}

/// The name that the adapter of Claude Code reads for the program it runs as Claude Code (`@agentclientprotocol/claude-agent-acp` 0.99.0, `acp-agent.js`:
/// `claudeCliPath`, and the `query` option `pathToClaudeCodeExecutable`). Where it is not set the adapter runs the native `claude` that its own SDK carries.
/// The adapter starts what it is given by itself, with no shell, so it must be a program and not a script that runs one (`spawns_without_shell`).
const CLAUDE_EXECUTABLE: &str = "CLAUDE_CODE_EXECUTABLE";

/// What a Claude Code adapter is told besides what it inherits (fix215): to run the person's own `claude`, the one they start in a terminal, so that a Thread
/// and the agent's own screen are one program (a session that one wrote is resumed by the other, and `claude --version` is what the Thread is). Only for the
/// adapter that the card of Claude Code knows by its line (`acp_vendor`: the package, the program on the PATH, a path to it), never for another agent's;
/// only where the person set no `CLAUDE_CODE_EXECUTABLE` (`own` says whether the name is in their environment: an empty one is theirs too); and only where the
/// card's terminal program is found in `dirs` as `agent start` finds it (`agents::find`) and is a program that the adapter can start (`spawns_without_shell`:
/// an npm install on Windows leaves `claude.cmd`, which Node refuses to start with no shell, and the Thread never began for it, fix325). Where none is found,
/// or the one found is such a script, nothing is added and the adapter runs the one it carries, as it did.
///
/// What it costs (b2982): `claude-agent-acp` 0.108.2-preview.6 (#1669) sends the MCP servers of a session and its settings (the model configuration, the route of a provider or a gateway) to Claude
/// Code over stdin only to the CLI that the adapter ships; to a program that `CLAUDE_CODE_EXECUTABLE` names it gives both as flags, for the version of that program is not known (2.1.323 refuses
/// `--initialize-fields=settings`). A Thread that this gives the person's `claude` therefore always takes the flag way: the env of an enabled Library server and a gateway's settings stay on `claude`'s
/// command line, as they did with the adapter at 0.102.0 (before `vendors::claude` pinned 0.112.0), and a frame of a Cursio Thread is no proof of the stdin way. A client's own `_meta.claudeCode.options.mcpServersDelivery`
/// and `settingsDelivery` win over the adapter's rule, so stdin may be asked for once a version of `claude` that takes it is known (`claude --version`, read on one real check, and a gate on it): never
/// blind, for an older `claude` fails the session at its start. So the Thread's requests that begin a session say `"argv"` for both keys wherever this gave the program
/// (`Engine::delivers_by_argv`, `session.rs`: `with_argv_delivery`), and a move of the adapter to a version that sends them over stdin to every program changes nothing for the
/// person; where they set `CLAUDE_CODE_EXECUTABLE` themselves nothing is said, and the hidden one-off session sends `options.tools` alone (`one_off_session_meta`).
pub fn own_program_env(command: &[String], omp_rpc: bool, own: &dyn Fn(&str) -> bool, dirs: &[PathBuf]) -> Option<(&'static str, PathBuf)> {
    own_program_env_with(command, omp_rpc, own, |binary| crate::agents::find(binary, dirs))
}

/// `own_program_env` with what finds a program by its name given, so that a test can hand it what a Windows machine finds (`claude.cmd` in an npm folder):
/// a Unix looks for the bare name only and can never meet that by looking.
pub(super) fn own_program_env_with(command: &[String], omp_rpc: bool, own: &dyn Fn(&str) -> bool, find: impl Fn(&str) -> Option<PathBuf>) -> Option<(&'static str, PathBuf)> {
    let card = crate::vendors::acp_vendor(command, "", omp_rpc).filter(|card| card.id == crate::vendors::VendorId::Claude)?;
    if own(CLAUDE_EXECUTABLE) {
        return None;
    }
    Some((CLAUDE_EXECUTABLE, find(card.tui_binary).filter(|program| spawns_without_shell(program))?))
}

/// Whether the adapter can start `path` itself: it hands the program to Node, which starts it with no shell, and on Windows Node refuses a script that way
/// (`spawn EINVAL` for a `.cmd` or a `.bat`, since the fix of CVE-2024-27980; a `.ps1` is no program to the system at all). An npm install of Claude Code puts
/// those shims on the PATH (`...\npm\claude.cmd`), where the installer of Claude Code itself puts `claude.exe` and a Unix has the program under its bare name.
/// The ending is read whatever the case of its letters, and the same on every machine: a script that runs the program is never the file to give.
pub(super) fn spawns_without_shell(path: &Path) -> bool {
    !path.extension().is_some_and(|ending| ["cmd", "bat", "ps1"].into_iter().any(|script| ending.eq_ignore_ascii_case(script)))
}

/// Whether `exe`, the program that runs, may be given to a Codex adapter as its `codex` (`CODEX_PATH`): the relay is `<exe> app-server`,
/// which the subcommand makes, not the name. It is Cursio's own name, `cursio`, or on a Computer that Cursio updated the file of a
/// build, or on a Mac Computer the link `current` that `current_exe` says there (`remote_update::is_cursio_path`, the rule of every
/// place that has a path); cargo's test binary, `cursio-<16 digits>`, is none of them, and would run the tests.
fn is_cursio_file(exe: &Path) -> bool {
    crate::remote_update::is_cursio_path(exe)
}

/// The agent that a command runs, for its account: one that has a folder for it (`accounts::env_var`) and whose variable the person has not
/// set in the environment this runs in (`own` says whether they have): what they set is theirs, and a profile never replaces it. An agent
/// that is none of this has no account to look at, and is never begun again for one.
pub(super) fn account_product(command: &[String], own: &dyn Fn(&str) -> bool) -> Option<crate::sessions::Product> {
    let product = crate::accounts::product_for_command(command, "")?;
    let var = crate::accounts::env_var(product)?;
    (!own(var)).then_some(product)
}

/// What the environment of an agent is given for its account: the variable, and the folder of the profile that the agent works on under `base`: the account of the project that `folder` (where the
/// agent starts) is in, where that project has one of its own, and the one in use everywhere else.
fn account_env_in(base: &Path, command: &[String], own: &dyn Fn(&str) -> bool, folder: &Path) -> Option<(&'static str, PathBuf)> {
    crate::accounts::active_env_for_in(base, account_product(command, own)?, Some(folder), 0)
}

/// `cursio acp`.
pub fn command(args: &[String]) -> i32 {
    // Keeps the mark of a program that asks nothing of a terminal that is gone in the binary, for `lanes` to look for.
    std::hint::black_box(ttyio::TTY_SAFE);
    let tty = ttyio::is_tty(0) && ttyio::is_tty(1);
    let color = ttyio::is_tty(1) && std::env::var_os("NO_COLOR").is_none();
    let LaunchOptions { mut options, assistant } = match parse_launch(args, tty, color, ttyio::columns(1)) {
        Ok(options) => options,
        Err(message) if message.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("cursio: acp: {message}\n\n{USAGE}");
            return 2;
        }
    };
    // A folder that is not there is said alone: the line was right, and the usage is for a line that is not (b438). A Thread of the window is told it as well, as any start that ends
    // before its agent is up is, for with nothing but this line on its screen it read `stopped (exit code 2)`.
    if let Some(line) = folder_line(&options.cwd) {
        let (code, technical, events) = folder_failure_events(&options, &line);
        say_failed_start(&mut std::io::stdout(), &mut std::io::stderr(), chat::token_here().as_ref(), &events, &technical);
        return code;
    }
    if options.list {
        return super::list::run(options);
    }
    // The tools that were asked for are this program, started by the agent: they are known now, and not before.
    options.mcp_servers = servers_here_for(options.tools, assistant.as_deref());
    // `--warm`: this program only holds the agent's adapter, ready for a Thread to take; `--warm-take`: this Thread may take one. Both are read once the tools are known,
    // for the environment that a holder gives the adapter has the tools in it, as a Thread's does.
    match take_parsed_warm() {
        Some(WarmWord::Hold) => return super::warm::hold(options),
        Some(WarmWord::Take(socket)) => super::warm::offer(socket),
        None => {}
    }
    // Whether the turns keep checkpoints is the config's to say, and is asked at each turn. A side keeps none: it only reads, and a snapshot of
    // the folder for each question would be the one thing it leaves behind.
    if options.side.is_none() {
        options.checkpoints = Some(checkpoints_by_config);
    }
    // A start on a computer that is busy is given a longer wait for `initialize` (`computer_load::start_factor`). It is read here, once, on the computer the agent runs on, and carried in the
    // options, so that the engine asks the machine nothing and its tests keep the usual wait.
    options.start_factor = super::computer_load::start_factor_here();
    run(options, assistant)
}

/// How much of what is said to an agent may be waiting to be written to it, in bytes. The largest thing said to an agent is a
/// prompt with pictures in it (each at most `MOST_IMAGE`, together at most `dialect::MOST_PICTURE_BYTES`, and a third more as base64),
/// which an agent that reads takes at once; this is half as much again as that, and what the other direction is bounded by
/// (`MOST_QUEUED`). Past it the agent has not read for as long as it takes to answer a hundred thousand of its requests (one that
/// floods them is answered each time), and one that is only busy has taken some of it by then.
pub(super) const MOST_WAITING: usize = 16 << 20;

/// What each line said to an agent costs besides its text: its end, and what holds it while it waits.
const PER_LINE: usize = 64;

/// How long the end of a call of Cursio's own tool waits for the lines that stand before it to be written to the agent (`Out::Answer`): an agent that does not
/// read is not waited for longer than this.
const ANSWER_AFTER_WRITES: Duration = Duration::from_secs(1);

/// What is said to an agent on its way to the thread that writes it, and how much of it waits there. The engine's loop is not to
/// wait for an agent (a write that waited for room would stop the keys, the clock and Stop), and it is not to fill the memory
/// for one that does not read either: a line that finds `MOST_WAITING` or more waiting is given back, so that the one who said
/// it can decide what it means that it was not written (see `Ev::NotRead`). A line is let through whole whenever less than that
/// is waiting, as in the other direction (`Backlog`), so a prompt with a picture in it is not held up by it.
#[derive(Clone)]
pub(super) struct Outbox {
    /// What holds the agent's input open: the writer thread ends, and the input with it, when the last holder of this is gone. The agent's own
    /// readers do not hold it (they say through `Replies`), so that the engine letting go of the agent is what ends its input.
    lines: Arc<mpsc::Sender<String>>,
    waiting: Arc<AtomicUsize>,
    most: usize,
}

/// What the agent's own readers say back to it (a reply to what it asked of the host, a tool of the host that has run): the same writer and the
/// same bound as `Outbox`, but it does not keep the agent's input open. A reader that held a whole `Outbox` held the input open until the agent's
/// output ended, so an agent that waited for its input to end (the way a program that reads it is told it is over) never heard it.
#[derive(Clone)]
pub(super) struct Replies {
    lines: std::sync::Weak<mpsc::Sender<String>>,
    waiting: Arc<AtomicUsize>,
    most: usize,
}

impl Replies {
    /// As `Outbox::send`; the line comes back when the engine has let go of the agent, its input being closed then.
    pub(super) fn send(&self, line: String) -> Result<(), String> {
        match self.lines.upgrade() {
            Some(lines) => Outbox { lines, waiting: self.waiting.clone(), most: self.most }.send(line),
            None => Err(line),
        }
    }
}

impl Outbox {
    /// What the agent's own readers say through: the same line to the agent, and no hold on its input.
    pub(super) fn replies(&self) -> Replies {
        Replies { lines: Arc::downgrade(&self.lines), waiting: self.waiting.clone(), most: self.most }
    }

    /// Hands a line to the thread that writes it, without waiting for it to be written. The line comes back when it was not
    /// handed over: the agent does not read (too much waits already), or there is nobody to write it (its input is closed).
    pub(super) fn send(&self, line: String) -> Result<(), String> {
        if self.waiting.load(Ordering::Acquire) >= self.most {
            return Err(line);
        }
        let cost = line.len() + PER_LINE;
        self.waiting.fetch_add(cost, Ordering::AcqRel);
        self.lines.send(line).map_err(|failed| {
            self.waiting.fetch_sub(cost, Ordering::AcqRel);
            failed.0
        })
    }

    /// How much of what was handed over is not written to the agent yet: nothing when all of it is. What must not come to the agent before the lines that
    /// stand before it (the end of a call of Cursio's own tool, after a Stop's cancel) looks at it.
    fn still_to_write(&self) -> Arc<AtomicUsize> {
        self.waiting.clone()
    }

    #[cfg(any(test, test_support))]
    fn waiting(&self) -> usize {
        self.waiting.load(Ordering::Acquire)
    }
}

/// Says a line to the agent; the engine is told when it was not written (the agent does not read), to answer whoever it was for.
/// Nothing waits here: what the engine says is never held up by an agent.
pub(super) fn say(to: &Outbox, line: String, tx: &mpsc::Sender<Ev>) {
    if let Err(unsaid) = to.send(line) {
        let _ = tx.send(Ev::NotRead(unsaid));
    }
}

/// An agent that runs: what is said to it, and what ends it.
pub(super) struct Agent {
    pub(super) pid: i32,
    /// What is said to it, a line at a time. It is written from a thread of its own: an agent that does not read (it is busy, or
    /// stuck) fills the pipe, and a write that waited for room would stop the keys, the clock and Stop with it.
    pub(super) to: Outbox,
    /// Set when it is let go of: what it says after is not heard, and that it ended is no event.
    retired: Arc<AtomicBool>,
    /// The folder of the account that its environment was given (`account_env_in`), none when it was given none: what the engine compares
    /// the account in use with when a turn begins (`Engine::watch_account`).
    pub(super) account: Option<PathBuf>,
    /// Only this run's private relay. Never looked up by pane, account name or session id.
    codex_relay: Option<PathBuf>,
    /// What holds the agent's group to this program, so that its programs do not outlive a program that is killed outright (`os_process::guard_group_gently`):
    /// none for an adapter that a warm holder started, whose group is the holder's to hold (`warm`), and where no holder could be made. It is let go of when the
    /// engine lets go of the agent (the thread that writes to it ends: `SharedGuard::let_go_at_end`), which is before anything of Cursio's own asks after the group
    /// or signals it, and `retire` keeps it for the two seconds that it gives.
    held: os_process::SharedGuard,
    /// Whether it was given the person's own `claude` to run (`Built::own_program`).
    pub(super) own_program: bool,
    launch: Launch,
}

impl Agent {
    fn for_same_thread(self, engine: &super::engine::Engine) -> std::io::Result<Self> {
        if engine.same_process_profile(self.account.as_deref()) {
            return Ok(self);
        }
        self.retire();
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    /// Lets go of it, as a connection that was and is not the one that goes on: what it says from now on is not heard, it
    /// is asked to end, and it is made to if it does not. The agent's own end is not its group's (see `end_group`): it may
    /// end at the request, and a child of it that ignores the request is left, so what is left of the group is what is asked. The commands that it started in groups
    /// of their own are not in its group, and are asked and ended with it (`engine::command_groups`).
    pub(super) fn retire(self) {
        self.retired.store(true, Ordering::Release);
        let Agent { pid, to, held, .. } = self;
        // The commands are read first: once the agent is gone nobody is their parent, and no look finds them.
        let commands = engine::command_groups::look(pid);
        // The holder of the group is kept for the two seconds that the group is given, and let go of at their end: one that was let go of now would leave them
        // with nobody to end the group should this program be killed in them, and one that was dropped at the end of this function would end the group at
        // once, which is not what a retired agent is given. It is taken out before the input closes, which would let it go.
        let held = held.take();
        drop(to);
        // The agent's group is ours to end.
        let _ = os_process::terminate_group(pid);
        engine::command_groups::ask(&commands);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            // The holder is a member of the group: it is let go of before the group is asked after, or the group would never be found empty by a request that
            // ended every program of the agent (and one that was not let go of would ask it again).
            if let Some(held) = held {
                held.stand_down();
            }
            // As above; asking after the group only asks whether anyone of it is left (its number is not given out again
            // while one is).
            if os_process::is_group_alive(pid) {
                let _ = os_process::kill_hard_group(pid);
            }
            engine::command_groups::end(&commands);
        });
    }
}

/// Runs the agent, and says what it says as events: its messages, what it writes on its error output, and its end.
/// How often the processes under the agent are looked at: a look is a few system calls for each process, and a Thread that has nothing running
/// has the agent's own helpers and no more.
const LEFTOVERS_EVERY: Duration = Duration::from_millis(1500);

/// Reads what runs under the agent and gives it to the engine, now and then, for as long as the engine is there. Nothing is sent while the agent
/// has nothing under it, after the one look that said that it has not (the engine takes what was listed away then). While the Thread sleeps (its agent was let go of) the thread wakes once
/// in a beat of a Thread that sleeps (`engine::ticks::leftovers_wait`), and not once in `LEFTOVERS_EVERY`, for there is nothing to look at.
fn look_for_leftovers(tx: &mpsc::Sender<Ev>) {
    let mut empty = true;
    loop {
        std::thread::sleep(engine::ticks::leftovers_wait(LEFTOVERS_EVERY, AGENT.load(Ordering::Relaxed) > 0));
        let agent = AGENT.load(Ordering::Relaxed);
        if agent <= 0 {
            continue;
        }
        let seen = crate::running::scan(agent);
        if seen.is_empty() && empty {
            continue;
        }
        empty = seen.is_empty();
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
        if tx.send(Ev::Procs { unix, seen }).is_err() {
            return;
        }
    }
}

/// How often the commands under the agent are looked at for the handler of a signal to end, while the Thread counts time (`engine::ticks::keep_looking`): a few
/// system calls for each program under the agent. A Thread that waits for its person starts no command, and is looked at once more as it begins to wait.
#[cfg(unix)]
const COMMANDS_LOOKED_AT_EVERY: Duration = Duration::from_millis(500);

/// Looks at what the agent's commands run in, and keeps the look for the handler of a signal that ends this program, which cannot take one (`ended_by`).
#[cfg(unix)]
fn look_at_commands() {
    let agent = AGENT.load(Ordering::Relaxed);
    let found = if agent > 0 { engine::command_groups::look(agent) } else { Vec::new() };
    engine::command_groups::keep(agent, &found);
}

pub(super) fn start_agent(command: &[String], cwd: &Path, tx: &mpsc::Sender<Ev>, backlog: &Arc<Backlog>) -> std::io::Result<Agent> {
    start_agent_mode(command, cwd, tx, backlog, false)
}

pub(super) fn start_agent_mode(
    command: &[String],
    cwd: &Path,
    tx: &mpsc::Sender<Ev>,
    backlog: &Arc<Backlog>,
    omp_rpc: bool,
) -> std::io::Result<Agent> {
    start_agent_with(command, cwd, tx, backlog, omp_rpc, true)
}

/// `start_agent_mode`, where `direct` says whether an adapter that is installed on this computer may be started from its folder as `node FILE`
/// (`adapters`, fix105). A start that fell back from it asks for no.
pub(super) fn start_agent_with(
    command: &[String],
    cwd: &Path,
    tx: &mpsc::Sender<Ev>,
    backlog: &Arc<Backlog>,
    omp_rpc: bool,
    direct: bool,
) -> std::io::Result<Agent> {
    let accounts = crate::accounts::accounts_dir();
    let start = Start { command, cwd, omp_rpc, accounts: &accounts, own: &|name| std::env::var_os(name).is_some(), direct };
    start_agent_in(&start, tx, backlog)
}

/// What it takes to run the agent's program: `run` runs it at the start and again when the account in use is another (`restart_agent`).
#[derive(Clone, Copy)]
pub(super) struct Start<'a> {
    pub(super) command: &'a [String],
    pub(super) cwd: &'a Path,
    pub(super) omp_rpc: bool,
    /// Where the account profiles are (`accounts::accounts_dir`; a test names a folder of its own).
    pub(super) accounts: &'a Path,
    /// Whether the person set a variable in the environment of their own (a test says none is set).
    pub(super) own: &'a dyn Fn(&str) -> bool,
    /// Whether an adapter that is installed on this computer may be started from its folder as `node FILE` (`adapters`, fix105): the line that
    /// was given asks the registry at every start. A start that fell back from it asks for no.
    pub(super) direct: bool,
}

pub(super) fn start_agent_in(start: &Start, tx: &mpsc::Sender<Ev>, backlog: &Arc<Backlog>) -> std::io::Result<Agent> {
    start_agent_logged(start, tx, backlog, super::traffic::Traffic::asked_for())
}

/// What a start comes to before anything is run: the program with its arguments, its folder and its environment, and what the making of them learned
/// (`agent_command`).
pub(super) struct Built {
    /// What a spawn would run: the same for a Thread that starts the agent and for the holder of a warm adapter (`warm`), which is why it is made in one place.
    pub(super) cmd: Command,
    /// Where the adapter's own programs are, when it is started from its folder as `node FILE`.
    pub(super) bin_dir: Option<PathBuf>,
    /// The folder of the account whose profile was put in the environment (`account_env_in`).
    pub(super) account: Option<PathBuf>,
    /// The socket that Codex's steering is told by, for an adapter of Codex.
    pub(super) steer_sock: Option<PathBuf>,
    /// Whether the adapter was given the person's own `claude` to run (`own_program_env`), where the person named none: the engine then asks the adapter to hand that
    /// program its MCP servers and its settings as flags (`Engine::delivers_by_argv`).
    pub(super) own_program: bool,
    launch: Launch,
}

/// Use the server's parser: the default grant and an explicit Panes group
/// can both carry a changing assistant catalog. This never grants a tool.
pub(super) fn assistant_catalog(args: &[String]) -> bool {
    args.split_first().is_some_and(|(program, flags)| {
        program == "mcp" && crate::mcp::Options::parse(flags).is_ok_and(|options| {
            !options.read_only && options.groups.contains(&crate::mcp::Group::Panes)
        })
    })
}

/// How the agent of `start` is run, and nothing is run: what `start_agent_logged` spawns, and what the holder of a warm adapter spawns as well, so that the two
/// are the same program in the same folder with the same environment where Cursio decides it. What the process inherits from the one that starts it is not made here.
pub(super) fn agent_command(start: &Start) -> Built {
    let Start { command, cwd, omp_rpc, accounts, own, direct } = *start;
    // What runs. The agent is still known by the line that was given (the account it takes, what the bridge is told of it), not by the
    // `node` that stands in its place.
    let (argv, bin_dir) = match direct.then(|| crate::adapters::start_of(command)) {
        Some(crate::adapters::Start::Direct { argv, bin_dir, .. }) => (argv, Some(bin_dir)),
        _ => (command.to_vec(), None),
    };
    // A bare name is looked for in the folders named from the root only (`agents::on_path`, fix102 s7); a direct start names `node` by the
    // path that `adapters` found.
    let program = if bin_dir.is_some() { PathBuf::from(&argv[0]) } else { crate::agents::on_path(&argv[0]) };
    let mut cmd = crate::os_exec::command(&program);
    cmd.args(&argv[1..])
        .envs(agent_env(&command[0], |name| std::env::var_os(name).is_some()))
        // The key of this pane is for this program alone: the agent, and what it runs, have no use for it.
        .env_remove(chat::PANE_VARIABLE)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    os_process::own_group(&mut cmd);
    // The letters of what the agent runs, where the app has no locale (`utf8_locale`).
    if let Some((name, value)) = utf8_locale(|name| std::env::var_os(name).is_some()) {
        cmd.env(name, value);
    }
    // What a session of an agent left in the environment that Cursio was started in (Claude Code's `CLAUDECODE` and its session ids) is not this
    // agent's: a Claude Code started under it takes itself for a nested session (b856). A folder an agent reads for itself, and the account put
    // below, are not among the names.
    crate::vendors::outer_session::forget(&mut cmd);
    // A Claude Code adapter runs the person's own `claude` where it is found and they named none (fix215): the Thread and the agent's own screen are one program.
    let own_program = own_program_env(command, omp_rpc, own, &crate::agents::search_dirs());
    if let Some((name, program)) = &own_program {
        cmd.env(name, program);
    }
    // A Claude Code adapter is given tool search turned on (b5366: Cursio's own tools are sent by name and looked up when one is needed). The card and the person's own word are asked in `tool_search_in`.
    if let Some((name, value)) = crate::vendors::forced_effort::tool_search_in(crate::vendors::acp_vendor(command, "", omp_rpc), own) {
        cmd.env(name, value);
    }
    // The account in use is put in the environment of the agent, once, here: what the person set in theirs is theirs. What was put is kept for
    // the engine, which looks at the store when a turn begins and begins the agent again when the account in use is not this one.
    let account = account_env_in(accounts, command, own, cwd).map(|(var, dir)| {
        cmd.env(var, &dir);
        dir
    });
    let tools_env = tools::last_thread_tools_env();
    if let Some((tools_word, mcp_args)) = &tools_env {
        cmd.env("CURSIO_TOOLS", tools_word);
        cmd.env("CURSIO_MCP_ARGS", mcp_args);
        if std::env::var_os("CURSIO_BIN").is_none()
            && let Ok(exe) = std::env::current_exe()
        {
            cmd.env("CURSIO_BIN", exe);
        }
        if tools_word != "none"
            && crate::vendors::acp_vendor(command, "", omp_rpc).is_some_and(|v| v.id == crate::vendors::VendorId::Pi)
        {
            crate::plugins::refresh_if_old(crate::plugins::Which::Pi);
        }
        // The start of pi's own protocol is told that the Thread has an address to put the tool that asks the person at: the extension that was just brought up to date registers the tool only then.
        if let Some((name, value)) = crate::vendors::pi_rpc::asks_env(command, tools_word) {
            cmd.env(name, value);
        }
    }
    let steer_sock = crate::codex_bridge::is_codex_adapter(command).then(|| {
        let sock = crate::codex_bridge::steer_socket_for_child();
        cmd.env(crate::codex_bridge::STEER_SOCK_ENV, &sock);
        if crate::codex_bridge::is_registry_adapter(command)
            && std::env::var_os("CODEX_PATH").is_none()
            && let Ok(exe) = std::env::current_exe()
            && is_cursio_file(&exe)
        {
            // The person's `codex` goes by its whole way, found here before the adapter's folder is put first in the PATH below: a bare `codex` is looked up there by the relay, and the
            // adapter's own script of that name is what it finds (a lean install has no program under it: `Missing optional dependency @openai/codex-darwin-arm64`).
            cmd.env("CURSIO_CODEX", crate::codex_bridge::codex_program_in(&crate::agents::search_dirs())).env("CODEX_PATH", exe);
            let dynamic = tools_env.as_ref().is_some_and(|(_, args)| {
                let words: Vec<_> = args.split_whitespace().map(String::from).collect();
                assistant_catalog(&words)
            });
            if !own("CURSIO_CODEX_SOCK")
                && (dynamic || crate::screen::attended_agent::capabilities::offered_here(crate::vendors::VendorId::Codex))
            {
                crate::codex_bridge::catalog_config(&mut cmd, own);
            }
        }
        sock
    });
    if let Some(joined) = bin_dir.as_deref().and_then(crate::adapters::path_with) {
        // What the adapter's own programs are looked for in, as `npx` makes it for the package it runs.
        cmd.env("PATH", joined);
    } else if bin_dir.is_none()
        && let Some(joined) = crate::adapters::path_for_launcher(&program)
    {
        // The line that was given runs `npx`, which asks `env` for the `node` beside it: where this process's PATH lacks that folder (a window from the Dock, a pane no login shell began) the folder is added last.
        cmd.env("PATH", joined);
    }
    // Node keeps the code it compiled for the adapter between starts (s1 of build89): only for a start from the adapter's folder.
    for (name, value) in crate::adapters::direct_env(bin_dir.is_some(), &crate::adapters::home(), own) {
        cmd.env(name, value);
    }
    // OpenCode, omp and Pi have no fence of their own: with the person's setting on, on a Mac, the agent starts inside one (`fence`), the engine that talks to it does not.
    let vendor = crate::vendors::acp_vendor(command, "", omp_rpc).map(|card| card.id);
    let cmd = match crate::fence::thread_prefix(vendor, cwd, &|name| env_of(&cmd, name)) {
        Some(words) => fenced(cmd, &words, cwd),
        None => cmd,
    };
    // A direct adapter runs Node and a local entry file, even when npx is absent.
    let entry = bin_dir.as_ref().map(|_| Path::new(&argv[1]));
    let launch = Launch::capture(&program, entry, own_program.as_ref().map(|(_, path)| path.as_path()));
    Built { cmd, bin_dir, account, steer_sock, own_program: own_program.is_some(), launch }
}

/// What the environment of `cmd` holds under `name`: what was set on it, nothing where it was taken out of it, and what this process has where it was not told.
pub(super) fn env_of(cmd: &Command, name: &str) -> Option<std::ffi::OsString> {
    match cmd.get_envs().find(|(key, _)| *key == std::ffi::OsStr::new(name)) {
        Some((_, value)) => value.map(std::ffi::OsStr::to_os_string),
        None => std::env::var_os(name),
    }
}

/// `cmd` run behind the words that put a program under a fence (`fence::prefix`): the same program, arguments, environment and folder, with the pipes and the
/// group of its own that `agent_command` gives every agent.
pub(super) fn fenced(cmd: Command, words: &[String], cwd: &Path) -> Command {
    let mut fenced = crate::os_exec::command(&words[0]);
    fenced.args(&words[1..]).arg(cmd.get_program()).args(cmd.get_args());
    for (name, value) in cmd.get_envs() {
        match value {
            Some(value) => fenced.env(name, value),
            None => fenced.env_remove(name),
        };
    }
    fenced.current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    os_process::own_group(&mut fenced);
    fenced
}

/// Named variables and headers can carry arbitrary secrets that a pattern-based scrub cannot recognize.
pub(super) fn outgoing_record(line: &str) -> std::borrow::Cow<'_, str> {
    if !line.contains("mcpServers") {
        return line.into();
    }
    let Ok(mut message) = serde_json::from_str::<Value>(line) else { return crate::report::GONE.into() };
    if let Some(servers) = message.pointer_mut("/params/mcpServers").and_then(Value::as_array_mut) {
        for server in servers {
            for field in ["env", "headers"] {
                if let Some(pairs) = server.get_mut(field) {
                    *pairs = json!([]);
                }
            }
        }
    }
    message.to_string().into()
}

/// `start_agent_in`, with the record that the lines of the agent's three pipes are written to (`traffic`: none unless the person asked for one).
pub(super) fn start_agent_logged(
    start: &Start,
    tx: &mpsc::Sender<Ev>,
    backlog: &Arc<Backlog>,
    traffic: Option<&'static super::traffic::Traffic>,
) -> std::io::Result<Agent> {
    start_guarded(start, tx, backlog, traffic, None)
}

/// For a login replacement check the actual launch environment before
/// claiming a warm process or spawning anything. Preserve it on fallback.
fn start_guarded(
    start: &Start,
    tx: &mpsc::Sender<Ev>,
    backlog: &Arc<Backlog>,
    traffic: Option<&'static super::traffic::Traffic>,
    original: Option<(&Engine, &Launch)>,
) -> std::io::Result<Agent> {
    use super::traffic::Way;
    let Start { command, omp_rpc, .. } = *start;
    let mut built = agent_command(start);
    if original.is_some_and(|(engine, launch)| {
        !engine.same_process_profile(built.account.as_deref()) || !launch.permits(&built.launch)
    }) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    // An adapter that was started ahead and asked `initialize` (`warm`) is taken in place of a spawn when it is the one this start would have made: the same line to
    // say first and the same program, folder and environment. Anything else is a start as it always was.
    let taken = if start.direct && original.is_none() { super::warm::claim(&built, start) } else { None };
    type Pipes = (i32, Box<dyn Write + Send>, Box<dyn std::io::Read + Send>, Box<dyn std::io::Read + Send>, Box<dyn FnOnce() -> Option<i32> + Send>);
    // The line that a taken adapter has already and is not written, and what is said when the engine's first line is at the door.
    type Skipped = (String, Box<dyn FnOnce(bool) + Send>);
    let (taken_skip, (pid, stdin, from_agent, errors, wait), held): (Option<Skipped>, Pipes, os_process::SharedGuard) = match taken {
        // A taken adapter's group is held by the warm holder that started it (`warm::hold_with`): nothing here holds it.
        Some(taken) => (Some((taken.skip, taken.answer)), (taken.pid, taken.stdin, taken.from_agent, taken.errors, taken.wait), os_process::SharedGuard::default()),
        None => {
            // A fork in another thread while a stand-in script was being written can hold the script's write count open for a moment, and
            // `execve` then says ETXTBSY (only in the multi-threaded test binary, in practice). The crate's one bounded retry of such
            // errors waits it out; it is far under what a person notices, and the same in a test and in a window.
            let mut child = match crate::catalogue::spawn_until(&mut built.cmd, std::time::Instant::now() + std::time::Duration::from_millis(500)) {
                Ok(child) => child,
                // `node` or the file went away since the look: the line that was given runs, as it did before.
                Err(_) if original.is_none() && built.bin_dir.is_some() => return start_guarded(&Start { direct: false, ..*start }, tx, backlog, traffic, original),
                // A folder that is gone fails the start in the system's words about a path, which name no folder (`io_words::start_failure_in`).
                Err(error) => return Err(crate::io_words::start_failure_in(start.cwd, error)),
            };
            let pid = child.id() as i32;
            // The adapter leads a group of its own (`agent_command`), which nothing holds to this program: the programs it started stay when this program is killed
            // outright, which no code of this program can answer. A gentle holder is one `/bin/sh` of about 2.1 MiB for each adapter and ends the group, asking it
            // first, when the line to it closes; on Windows the group is held by a job, which ends it at once when this program is gone. An adapter that was left without
            // one (the holder did not start, the group could not be held) is as it always was.
            let held = os_process::SharedGuard::new(os_process::guard_group_gently(pid).ok());
            let stdin = child.stdin.take().expect("piped");
            let from_agent = child.stdout.take().expect("piped");
            let errors = child.stderr.take().expect("piped");
            // A program that a signal ended (the system's kill for want of memory, a Stop from outside) left no code of its own: it is told as a shell tells it, 128 and the signal, so
            // that the Thread names what happened to it and not only that it stopped (`thread_states::ended`).
            let wait: Box<dyn FnOnce() -> Option<i32> + Send> = Box::new(move || child.wait().ok().map(crate::pty::exit_code));
            (None, (pid, Box::new(stdin), Box::new(from_agent), Box::new(errors), wait), held)
        }
    };
    let codex_relay = built.steer_sock.clone().filter(|_| {
        taken_skip.is_none() && crate::codex_bridge::is_registry_adapter(command)
            && built.cmd.get_envs().any(|(name, path)| name == "CODEX_PATH" && path.is_some())
            && env_of(&built.cmd, "CURSIO_CODEX_SOCK").is_none()
    });
    let Built { account, steer_sock, own_program, launch, .. } = built;
    let retired = Arc::new(AtomicBool::new(false));
    let bridge = omp_rpc.then(|| Arc::new(std::sync::Mutex::new(super::omp_rpc::OmpRpcBridge::for_command(command))));
    // An agent whose card has a second way in and whose line is on it (dsh's `--profile sdk`) is bridged to ACP here, as omp's own protocol is above.
    let sdk_bridge = (!omp_rpc && super::dsh_sdk::is_sdk_command(command)).then(|| Arc::new(std::sync::Mutex::new(super::dsh_sdk::DshSdkBridge::new())));
    // pi's own protocol is spoken for by a bridge of its own, where the line is `pi --mode rpc` (`vendors::pi::Route`).
    let pi_bridge = crate::vendors::pi::is_rpc_line(command).then(|| Arc::new(std::sync::Mutex::new(super::pi_rpc::PiRpcBridge::for_command(command))));

    let (lines, written) = mpsc::channel::<String>();
    let waiting = Arc::new(AtomicUsize::new(0));
    let to = Outbox { lines: Arc::new(lines), waiting: waiting.clone(), most: MOST_WAITING };
    let (write_tx, write_retired, write_backlog, write_bridge, write_steer) = (
        tx.clone(),
        retired.clone(),
        backlog.clone(),
        bridge.clone(),
        steer_sock.clone(),
    );
    let write_sdk = sdk_bridge.clone();
    let mut skip = taken_skip;
    let write_held = held.clone();
    let write_pi = pi_bridge.clone();
    std::thread::spawn(move || {
        let mut stdin = stdin;
        // The holder of the agent's group is let go of when what writes to the agent is over, however it ends: the engine let go of the agent (its input closes then)
        // or the agent does not read any more. After that the group is Cursio's own to ask after and to end (`end_group`), and a holder that stood in it would be
        // found alive for ever and, left armed, would ask the group a second time. Declared after the input, so that it is let go of first, and the holder is not
        // in the group when the agent hears that its input is over.
        let _let_go = write_held.let_go_at_end();
        for line in written {
            // A line goes out whole with its end, in one write. It waits, and is counted, until it is written: one that a
            // full pipe holds up is not room for more.
            let cost = line.len() + PER_LINE;
            let (out_lines, loopbacks) = if let Some(ref b) = write_bridge {
                let mut guard = b.lock().unwrap_or_else(|e| e.into_inner());
                guard.from_engine(&line)
            } else if let Some(ref b) = write_sdk {
                b.lock().unwrap_or_else(|e| e.into_inner()).hear_engine(&line)
            } else if let Some(ref b) = write_pi {
                // What the engine says is made into pi's commands; what pi's reader says in answer to a dialog goes through as it is (`PiRpcBridge::from_engine`).
                let mut guard = b.lock().unwrap_or_else(|e| e.into_inner());
                guard.from_engine(&line)
            } else if let Some(ref sock) = write_steer
                && crate::codex_bridge::is_steer_request(&line)
                && sock.exists()
                && let Some(reply) = crate::codex_bridge::send_steer_via_socket(sock, &line)
                && let Some(msg) = super::wire::parse(&reply)
            {
                (Vec::new(), vec![msg])
            } else {
                (vec![line], Vec::new())
            };
            let mut wrote = Ok(());
            for out_line in out_lines {
                if let Some(traffic) = traffic {
                    traffic.line(Way::To, &outgoing_record(&out_line));
                }
                // The first line of a Thread that took a warm adapter is one the adapter has been asked already, and has answered: nothing is written, and what it
                // answered is given now, after the engine has said the line (the engine is waiting for it from this moment on, and not before). A first line that is
                // any other is written as it is, and what the adapter said of the first is not given: the adapter answers the line it was written.
                if let Some((first, answer)) = skip.take() {
                    let same = first == out_line;
                    answer(same);
                    if same {
                        continue;
                    }
                }
                wrote = stdin.write_all(format!("{out_line}\n").as_bytes()).and_then(|()| stdin.flush());
                if wrote.is_err() {
                    break;
                }
            }
            if wrote.is_err() {
                waiting.fetch_sub(cost, Ordering::AcqRel);
                return;
            }
            for msg in loopbacks {
                if write_retired.load(Ordering::Acquire) || !write_backlog.send(&write_tx, Ev::Agent(msg), &write_retired) {
                    waiting.fetch_sub(cost, Ordering::AcqRel);
                    return;
                }
            }
            waiting.fetch_sub(cost, Ordering::AcqRel);
        }
        // The engine let go of the agent: dsh's server is asked to shut down (it has no end of a session and no cancel), and its process ends after it.
        if let Some(ref b) = write_sdk {
            let last = b.lock().unwrap_or_else(|e| e.into_inner()).on_input_closed();
            for out_line in last {
                if let Some(traffic) = traffic {
                    traffic.line(Way::To, &outgoing_record(&out_line));
                }
                if stdin.write_all(format!("{out_line}\n").as_bytes()).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
        }
    });

    let (log_tx, log_retired, log_backlog) = (tx.clone(), retired.clone(), backlog.clone());
    let log = std::thread::spawn(move || {
        each_line_as(errors, MOST_TALK, &AtomicBool::new(false), talk_text, |line, _| {
            if let Some(traffic) = traffic {
                traffic.line(Way::Error, &line);
            }
            log_retired.load(Ordering::Acquire) || log_backlog.send(&log_tx, Ev::Log(line), &log_retired)
        });
    });
    let (says_tx, says_retired, says_backlog, says_bridge, says_to) = (tx.clone(), retired.clone(), backlog.clone(), bridge, to.replies());
    let says_sdk = sdk_bridge;
    let says_pi = pi_bridge;
    let (mute_tx, mute_retired) = (tx.clone(), retired.clone());
    // Whether the reader of its messages holds a line that it is making an event of, for the thread that waits for the agent (`wait_for_last_words`).
    let says_holding = Arc::new(AtomicBool::new(false));
    let holding = says_holding.clone();
    let says = std::thread::spawn(move || {
        // Once it is let go of, what it says is emptied and not heard (an agent whose pipe is full is stuck, not gone).
        each_line_as(from_agent, MOST_MESSAGE, &holding, printed_text, |line, long| {
            if let Some(traffic) = traffic {
                traffic.line(Way::From, &line);
            }
            if says_retired.load(Ordering::Acquire) {
                return true;
            }
            if let Some(ref b) = says_bridge {
                if long {
                    return says_backlog.send(&says_tx, event_of(line, true), &says_retired);
                }
                if omp_rpc::parse_stdout_frame(&line).is_none() {
                    // A question that omp waits for and the bridge cannot read is cancelled by its id: omp holds the turn until it is answered (fix187 t3).
                    if let Some(reply) = omp_rpc::cancel_for_unread_dialog(&line) {
                        let _ = says_to.send(reply);
                    }
                    return says_backlog.send(&says_tx, Ev::Noise(line), &says_retired);
                }
                let (replies, msgs, pending_tool) = {
                    let mut guard = b.lock().unwrap_or_else(|e| e.into_inner());
                    guard.from_rpc_defer_host_tool(&line)
                };
                for r in replies {
                    let _ = says_to.send(r);
                }
                if let Some(call) = pending_tool {
                    let tool_bridge = b.clone();
                    let tool_to = says_to.clone();
                    let tool_retired = says_retired.clone();
                    std::thread::spawn(move || {
                        let id = call.id().to_string();
                        let reply = call.execute();
                        {
                            let mut guard = tool_bridge.lock().unwrap_or_else(|e| e.into_inner());
                            guard.finish_host_tool(&id);
                        }
                        if !tool_retired.load(Ordering::Acquire) {
                            let _ = tool_to.send(reply.to_json_line());
                        }
                    });
                }
                for m in msgs {
                    if !says_backlog.send(&says_tx, Ev::Agent(m), &says_retired) {
                        return false;
                    }
                }
                true
            } else if let Some(ref b) = says_sdk {
                if long {
                    return says_backlog.send(&says_tx, event_of(line, true), &says_retired);
                }
                if super::wire::parse(&line).is_none() {
                    return says_backlog.send(&says_tx, Ev::Noise(line), &says_retired);
                }
                let (replies, msgs) = b.lock().unwrap_or_else(|e| e.into_inner()).hear_server(&line);
                for r in replies {
                    let _ = says_to.send(r);
                }
                for m in msgs {
                    if !says_backlog.send(&says_tx, Ev::Agent(m), &says_retired) {
                        return false;
                    }
                }
                true
            } else if let Some(ref b) = says_pi {
                if long {
                    return says_backlog.send(&says_tx, event_of(line, true), &says_retired);
                }
                let heard = {
                    let mut guard = b.lock().unwrap_or_else(|e| e.into_inner());
                    guard.from_pi(&line)
                };
                match heard {
                    // A line that is no record is what a program prints, and is talk; the engine never reads it as a message. (What pi writes on its error output is talk too,
                    // by the thread above, and is never read as a record.)
                    None => says_backlog.send(&says_tx, Ev::Noise(line), &says_retired),
                    Some((replies, msgs)) => {
                        for reply in replies {
                            let _ = says_to.send(reply);
                        }
                        for message in msgs {
                            if !says_backlog.send(&says_tx, Ev::Agent(message), &says_retired) {
                                return false;
                            }
                        }
                        true
                    }
                }
            } else {
                says_backlog.send(&says_tx, event_of(line, long), &says_retired)
            }
        });
        // Its output is shut. If the agent ends with it, the thread that waits for the agent says so; if it does not, it is said here.
        when_mute(mute_tx, mute_retired);
    });
    let (end_tx, end_retired) = (tx.clone(), retired.clone());
    std::thread::spawn(move || {
        // It is waited for itself and not for its pipes: a child of it that inherited them holds them open after it is gone,
        // and what it says then has no end.
        let code = wait();
        // What it said last is in the pipes still, and its error output comes before that it ended: the readers are given a
        // moment to pass it on, and are not waited for after it, but for one that is at work on a line they have read.
        wait_for_last_words(
            || says.is_finished() && log.is_finished(),
            || says_holding.load(Ordering::Acquire),
            || end_retired.load(Ordering::Acquire),
            LAST_WORDS,
            LAST_WORDS_AT_MOST,
        );
        // What is said after its end (by what outlived it) is not heard.
        if !end_retired.swap(true, Ordering::AcqRel) {
            let _ = end_tx.send(Ev::Gone(code));
        }
    });
    Ok(Agent { pid, to, retired, account, codex_relay, held, own_program, launch })
}

/// An agent whose output is shut and that is not gone: after `MUTE_WAIT` it is told gone, once (the guard is the one that its own end
/// goes by), so that the turn that waits for it ends with words and a person can begin it again. What ends the agent is the end of its
/// group, which the run does when it is told (`end_group`), as for any agent that is gone.
fn when_mute(tx: mpsc::Sender<Ev>, retired: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let until = Instant::now() + MUTE_WAIT;
        while Instant::now() < until {
            // Let go of, or ended already: nothing is left to tell.
            if retired.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !retired.swap(true, Ordering::AcqRel) {
            let _ = tx.send(Ev::Gone(None));
        }
    });
}

/// Begins the agent again, for the engine that asked it (`Out::Restart`): the new one is run, the old one is let go of, and the event that
/// tells the engine how it went is given back. What the old one said and the ticks that went by are not for the new one; what a person
/// typed, the size of the terminal and the end of the keys are, and are said again. Where the new one cannot be run the old one is as it
/// was: the engine ends the conversation, which lets go of it.
pub(super) fn restart_agent(
    agent: &mut Option<Agent>,
    start: &Start,
    tx: &mpsc::Sender<Ev>,
    rx: &mpsc::Receiver<Ev>,
    backlog: &Arc<Backlog>,
) -> Ev {
    replace_agent(agent, start, tx, rx, backlog, start_agent_in(start, tx, backlog))
}

fn replace_agent(
    agent: &mut Option<Agent>,
    start: &Start,
    tx: &mpsc::Sender<Ev>,
    rx: &mpsc::Receiver<Ev>,
    backlog: &Arc<Backlog>,
    replacement: std::io::Result<Agent>,
) -> Ev {
    match replacement {
        Ok(fresh) => {
            let account = fresh.account.clone();
            if let Some(old) = agent.replace(fresh) {
                old.retire();
            }
            let mut kept = Vec::new();
            while let Ok(ev) = rx.try_recv() {
                backlog.taken(&ev);
                if matches!(ev, Ev::Key(_) | Ev::Said(_) | Ev::Resize(_) | Ev::InputEnd) {
                    kept.push(ev);
                }
            }
            for ev in kept {
                let _ = tx.send(ev);
            }
            Ev::Restarted(Ok(account))
        }
        Err(error) => Ev::Restarted(Err(format!("cannot run {}: {}", start.command[0], why_not_run(&start.command[0], &error)))),
    }
}

/// What is left to do after a Stop of a Thread of dsh on its SDK, once the engine has said `Stopped` (`dsh_sdk::Stopped`): the process is begun again, and the new bridge is told what the old one knew.
pub(super) struct Again {
    /// The first line of the new bridge (`dsh_sdk::RESUME`).
    pub(super) resume: String,
    /// What the engine said to the agent in answer to the Stop: it is for the new process, and waits for it to open.
    pub(super) lines: Vec<String>,
    /// The answers of the prompts that were cut off, after the first (which the engine has heard): the engine hears them once the new process is begun.
    pub(super) rest: Vec<Message>,
}

/// How long a process of dsh that was let go of is waited for before another is begun: the server keeps a session for one process at a time, and a second that asks for it while the first lives is
/// told it is `occupied`. Past it the new process is begun anyway, and says so in words if the session is still held.
const OLD_PROCESS_ENDS_WITHIN: Duration = Duration::from_secs(3);

/// What a Stop of a Thread of dsh on its SDK does to its process, which has nothing that cancels (`dsh_sdk::Stopped`): the old one is let go of and waited for, a little while, and another is run for the
/// same line. The caller says to the new one what the old one knew and what the person typed meanwhile.
fn begin_again(old: Option<Agent>, command: &[String], cwd: &Path, tx: &mpsc::Sender<Ev>, backlog: &Arc<Backlog>) -> std::io::Result<Agent> {
    if let Some(old) = old {
        let pid = old.pid;
        old.retire();
        let until = Instant::now() + OLD_PROCESS_ENDS_WITHIN;
        while os_process::is_group_alive(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    start_agent_mode(command, cwd, tx, backlog, false)
}

/// What the loop does once the engine has said `Stopped` (`Again`): the old process is ended and another is begun in its place (`begin_again`) in `agent`, and the new one is told first what the old one
/// knew (`dsh_sdk::RESUME`) and then what the engine said in answer to the Stop. What the old process said, and the ticks that went by, are not for the new one; what the person did meanwhile is kept and
/// said again after, and so are the answers that were left. Where the new process cannot be run `agent` is left empty, and the error is the program's own.
pub(super) fn resume_after_stop(
    again: Again,
    agent: &mut Option<Agent>,
    command: &[String],
    cwd: &Path,
    tx: &mpsc::Sender<Ev>,
    rx: &mpsc::Receiver<Ev>,
    backlog: &Arc<Backlog>,
) -> std::io::Result<()> {
    let Again { resume, lines, rest } = again;
    let previous = agent.as_ref().map(|old| old.account.clone());
    let fresh = begin_again(agent.take(), command, cwd, tx, backlog)?;
    if previous.as_ref() != Some(&fresh.account) {
        fresh.retire();
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let mut kept = Vec::new();
    while let Ok(pending_ev) = rx.try_recv() {
        backlog.taken(&pending_ev);
        if !matches!(pending_ev, Ev::Agent(_) | Ev::Noise(_) | Ev::Log(_) | Ev::Gone(_) | Ev::Tick) {
            kept.push(pending_ev);
        }
    }
    say(&fresh.to, resume, tx);
    for line in lines {
        say(&fresh.to, line, tx);
    }
    *agent = Some(fresh);
    for pending_ev in kept {
        let _ = tx.send(pending_ev);
    }
    for answer in rest {
        let _ = tx.send(Ev::Agent(answer));
    }
    Ok(())
}

/// What an agent that is let go of is given to end, one step after the other (`end_group`). The most an end takes is the three together.
#[derive(Clone, Copy)]
pub(super) struct EndTimes {
    /// With its input closed and nothing asked of it: a program that reads its input is told by the end of it that it is over, and saves what it holds.
    pub(super) alone: Duration,
    /// After the agent alone is asked to end: it may take the programs it started with it, or wait for them to save.
    pub(super) leader: Duration,
    /// After what is left of its group is asked: the last time before it is killed.
    pub(super) group: Duration,
}

impl EndTimes {
    #[cfg(any(test, test_support))]
    pub(super) const fn total(self) -> Duration {
        self.alone.saturating_add(self.leader).saturating_add(self.group)
    }
}

/// What every agent is given: 1.5 s alone, 2 s when it alone is asked, 1 s when its group is (4.5 s at the most, where a second was before).
pub(super) const END_TIMES: EndTimes =
    EndTimes { alone: Duration::from_millis(1500), leader: Duration::from_secs(2), group: Duration::from_secs(1) };

/// Ends what the agent started, gently first, and the whole of it at the end. The caller has let go of the agent's input, which closes it, and
/// the agent is given `END_TIMES.alone` to end by that: it saves its login and what it holds, which a signal to its whole group at once cut
/// short (MonoCode found a Claude Code signed out that way). If it is still there, the agent alone is asked to end, and given `END_TIMES.leader`
/// (it may be waiting for what it started, and take it along). What is left of its group after that is asked to end, given `END_TIMES.group`, and
/// killed. The agent's own end is not its group's: a child of it that ignores the request stays when the agent is gone, and is asked then.
pub(super) fn end_group(pid: i32, rx: &mpsc::Receiver<Ev>) {
    end_group_within(pid, rx, END_TIMES);
}

/// `end_group` with the times it gives; a test gives short ones.
pub(super) fn end_group_within(pid: i32, rx: &mpsc::Receiver<Ev>, times: EndTimes) {
    // The agent and what it started are all of the group: it is over when none of it is left, and the agent's end alone is not that, for what it
    // started may be saving what it holds as the agent goes.
    if waited_for(rx, times.alone, || !os_process::is_group_alive(pid)) {
        return;
    }
    // The agent alone is asked next. Its end ends the wait, and what it left behind is asked at once.
    if os_process::is_alive(pid) && os_process::terminate(pid).is_ok() {
        waited_for(rx, times.leader, || !os_process::is_alive(pid));
    }
    // What is left of the group is ours to end: asked, and killed when it ignored the request. Asking after the group only asks whether anyone of
    // it is left (its number is not given out again while one is).
    if !os_process::is_group_alive(pid) {
        return;
    }
    let _ = os_process::terminate_group(pid);
    if !waited_for(rx, times.group, || !os_process::is_group_alive(pid)) {
        let _ = os_process::kill_hard_group(pid);
    }
}

/// Waits until `over` says yes or `within` has gone by, and says whether it was over. What the agent's readers say meanwhile is taken off the line
/// and let go of, as nobody asks for it any more, so that none of them waits for room.
fn waited_for(rx: &mpsc::Receiver<Ev>, within: Duration, over: impl Fn() -> bool) -> bool {
    let until = Instant::now() + within;
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        if over() {
            return true;
        }
        match rx.recv_timeout(wait.min(Duration::from_millis(20))) {
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                std::thread::sleep(wait.min(Duration::from_millis(20)));
            }
        }
    }
    over()
}

/// Runs the agent's own program at this terminal, with what a way of signing in adds to it, for the person to go through,
/// and waits for it to end: this program lends the terminal as a shell lends it to what it runs, and what comes of it is
/// its exit status, which is 0 when they are signed in. A signal for it (Ctrl-C) is not one for this program. A way that names
/// a program of its own (`program`) runs that one, with `args` and none of the line `command` that the agent is started with.
fn sign_in_here(bound: LoginTarget, command: &[String], program: Option<&str>, cwd: &Path, args: &[String], env: &[(String, String)]) -> Result<(), String> {
    // Windows has no SIGQUIT and meets Ctrl-C as a console event: no handler is registered there until M4, so nothing is put in place or back.
    // SAFETY: the handler does nothing, which is safe in one; both are set before the program is, and put back after.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGINT, left_to_the_login as *const () as libc::sighandler_t);
        libc::signal(libc::SIGQUIT, left_to_the_login as *const () as libc::sighandler_t);
    }
    let result = run_login_bound(command, program, cwd, args, env, Some(bound), SIGN_IN_WITHIN, &mut || typed_ago(0));
    // SAFETY: as above.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGINT, ended_by as *const () as libc::sighandler_t);
        libc::signal(libc::SIGQUIT, libc::SIG_DFL);
    }
    result
}

/// The program, as it is run: with the terminal of this one, and an answer that is how it ended. It is waited for while there are
/// signs of the person at the terminal, and given up on after `SIGN_IN_WITHIN` of none (a sign-in in a browser is as long as a
/// person is, but not for ever).
#[cfg(any(test, test_support))]
pub(super) fn run_login(command: &[String], program: Option<&str>, cwd: &Path, args: &[String], env: &[(String, String)]) -> Result<(), String> {
    run_login_within(command, program, cwd, args, env, SIGN_IN_WITHIN, &mut || typed_ago(0))
}

/// How often a sign-in that goes on is looked at, for its end and for the person.
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// How long a sign-in that is given up on is given to end when it is asked to, before it is made to.
const GIVEN_TO_END: Duration = Duration::from_secs(2);

/// `run_login`, with the time that is waited for, and what says how long ago the person was at the terminal (`typed_ago`),
/// as arguments: a test gives them.
///
/// The line that is run is `command` with `args` added to it, as the protocol's way of signing in says. A way that names a line of its own (`program`:
/// OpenCode 1.19.0's `opencode auth login`, where the agent is started as `opencode acp`) runs that one program with `args` and none of `command`, which
/// would put `acp` before `auth login`.
#[cfg(any(test, test_support))]
fn run_login_within(
    command: &[String],
    program: Option<&str>,
    cwd: &Path,
    args: &[String],
    env: &[(String, String)],
    within: Duration,
    typed: &mut dyn FnMut() -> Option<Duration>,
) -> Result<(), String> {
    run_login_bound(command, program, cwd, args, env, None, within, typed)
}

struct LoginTarget<'a> {
    path: &'a Path,
    profile: Option<(&'a str, Option<&'a Path>)>,
}

fn run_login_bound(
    command: &[String],
    program: Option<&str>,
    cwd: &Path,
    args: &[String],
    env: &[(String, String)],
    target: Option<LoginTarget<'_>>,
    within: Duration,
    typed: &mut dyn FnMut() -> Option<Duration>,
) -> Result<(), String> {
    let (program, before) = match program {
        Some(own) => (own, &[][..]),
        None => match command.split_first() {
            Some((first, rest)) => (first.as_str(), rest),
            None => return Err("there is no program to run".to_string()),
        },
    };
    let executable = match &target {
        Some(bound) => bound.path.to_path_buf(),
        None => crate::agents::on_path(program),
    };
    let mut run = Command::new(executable);
    run.args(before).args(args).current_dir(cwd).stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
    // It writes on the pane's own screen: it has no key to say a conversation by.
    run.env_remove(chat::PANE_VARIABLE);
    // And it is not a part of the session that started Cursio (b856), as the agent's own start is not.
    crate::vendors::outer_session::forget(&mut run);
    login_environment(&mut run, env, target.and_then(|bound| bound.profile));
    let mut child = run.spawn().map_err(|error| cannot_run(program, &crate::io_words::start_failure_in(cwd, error)))?;
    LOGIN.store(child.id() as i32, Ordering::Relaxed);
    let status = wait_for_login(&mut child, within, typed);
    LOGIN.store(0, Ordering::Relaxed);
    match status {
        Some(Ok(status)) if status.success() => Ok(()),
        Some(Ok(status)) => Err(how_it_ended(status.code(), os_process::signal_of(&status))),
        Some(Err(error)) => Err(format!("cannot wait for {program}: {}", crate::io_words::why(&error))),
        None => Err(no_sign_of_it(within)),
    }
}

/// How long ago what the person typed at the terminal `fd` was taken up by a program that reads it, which is the time the system
/// keeps of when the terminal was last read from: none where it cannot be told. What the program writes is not a sign of the
/// person (a sign-in that waits for a browser may draw a spinner for as long as it waits), and so it is not looked at.
#[cfg(unix)]
fn typed_ago(fd: i32) -> Option<Duration> {
    if fd < 0 {
        return None;
    }
    // SAFETY: the descriptor is only borrowed, to make a copy of it that is asked about and closed here.
    let own = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().ok()?;
    let read_at = std::fs::File::from(own).metadata().ok()?.accessed().ok()?;
    Some(std::time::SystemTime::now().duration_since(read_at).unwrap_or_default())
}

/// A Windows console keeps no time of when it was last read from that a program can ask for: none, which is what the call says where it cannot be told.
#[cfg(windows)]
fn typed_ago(fd: i32) -> Option<Duration> {
    let _ = fd;
    None
}

/// When a sign-in last showed a sign of the person: when it began, or the time that the terminal was last read from if that is
/// after it (`typed_ago`, as it was at `now`). What was read before it began is nobody's of it.
fn last_sign(began: Instant, now: Instant, typed_ago: Option<Duration>) -> Instant {
    typed_ago.and_then(|ago| now.checked_sub(ago)).map_or(began, |at| at.max(began))
}

/// Waits for a sign-in to end, and gives its status; or none, when it was given up on: there was no sign of the person for `within`
/// (see `last_sign`), and it was ended. Ctrl-C at the terminal is the sign-in's own end, as it was.
fn wait_for_login(
    child: &mut std::process::Child,
    within: Duration,
    typed: &mut dyn FnMut() -> Option<Duration>,
) -> Option<std::io::Result<std::process::ExitStatus>> {
    let began = Instant::now();
    let mut alive = began;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(Ok(status)),
            Ok(None) => {}
            Err(error) => return Some(Err(error)),
        }
        let now = Instant::now();
        alive = alive.max(last_sign(began, now, typed()));
        if now.saturating_duration_since(alive) > within {
            end_login(child);
            return None;
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// Ends a sign-in that is given up on: it is asked to, as Ctrl-C asks it to, and what has not ended in a moment is made to.
fn end_login(child: &mut std::process::Child) {
    // The sign-in is this program's own child.
    let _ = os_process::terminate_child(child);
    let until = Instant::now() + GIVEN_TO_END;
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(LOOK_EVERY);
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Lends the keys, and waits (a moment at most) until the thread that reads them has let go.
fn lend_keys() {
    KEYS_LENT.store(true, Ordering::Release);
    #[cfg(unix)]
    knock(KEYS_KNOCK.load(Ordering::Acquire));
    for _ in 0..50 {
        if KEYS_FREE.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn take_keys_back() {
    KEYS_LENT.store(false, Ordering::Release);
}

/// What an event is written as on the pane's screen, which is the frame that holds the key of the pane. A pane that has none
/// (where a person typed `cursio acp` by hand, as a plain program's is) is told nothing of a conversation.
fn chat_on_screen(key: Option<&chat::Token>, event: &chat::Event) -> Option<String> {
    key.map(|key| chat::event_command(key, event))
}

/// What the system says of a program it could not run, for after `cannot run {program}: `: the words of `io_words::why`, with the program
/// named where the system left the place of its name (`%1`: of a file that is no program Windows says "this version of %1 is not compatible
/// with the version of Windows you are running"). Every line of the program that says it goes through `io_words::why_not_run`, which this is.
fn why_not_run(program: &str, error: &std::io::Error) -> String {
    crate::io_words::why_not_run(program, error)
}

/// What the loop says where the agent's program could not be run and is begun again, `cannot run PROGRAM: WHY` (`why_not_run`): the Thread that wakes and the new start after a
/// sign-in say it with this, so that a test reads their words without the loop that reads the keys and the screen.
pub(super) fn cannot_run(program: &str, error: &std::io::Error) -> String {
    format!("cannot run {program}: {}", why_not_run(program, error))
}

/// What the engine is told when the Thread wakes and its agent cannot be run now (it was moved or taken away while the Thread slept): the reason as a line of what the program said,
/// and then that the agent is gone, as for an agent that ended at its start.
pub(super) fn told_of_a_wake_that_failed(program: &str, error: &std::io::Error) -> [Ev; 2] {
    [Ev::Noise(cannot_run(program, error)), Ev::Gone(None)]
}

/// The exit code of an agent's program as a Thread says it, after `exit code `. A program says a small number of its own (1, 2, 127), and it is that number. On Windows the
/// system itself ends a program that crashed, or that could not be loaded, with a status of 32 bits whose top bits say that it is one, and `ExitStatus::code` gives it as a
/// signed number (`-1073741515`) that nobody can look up: it is said in hex, as the system's own documents write it, and with its name where it has one (`win_exit_words`, a plain
/// table that a test on any system holds). Elsewhere a code is a number.
pub fn exit_words(code: i32) -> String {
    #[cfg(windows)]
    if let Some(words) = crate::win_exit_words::words(code) {
        return words;
    }
    code.to_string()
}

/// Whether `exit_words` says `code` as a status of the system, in words, and not as the number that a program chose: only Windows ends a program with one. The lines that a program's end
/// is told in (a Thread's, a pane's, a helper's, a read of models or of sessions) say a status as `exit_words` does, and one that is none as the number it is.
pub fn is_system_status(code: i32) -> bool {
    exit_words(code) != code.to_string()
}

/// The code that `exit_words` put first in `text`, as the number it was (what follows it up to the closing bracket is its name, and is let go of): the one place that reads
/// back what `exit_words` wrote, so that the band of a Thread still has the code of a program that Windows ended.
pub fn exit_code_of(text: &str) -> Option<i32> {
    let number = text.split([',', ')']).next()?.trim();
    match number.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok().map(|status| status as i32),
        None => number.parse().ok(),
    }
}

/// What `cursio acp` tells the window when the agent's own program cannot be started (`NotFound` is exit code 127,
/// anything else 126): the Thread comes up in its card instead of leaving the error on a bare shell screen, and the
/// technical line goes into the log for `Details`.
pub fn spawn_failure_events(options: &Options, program: &str, error: &std::io::Error) -> (i32, String, [chat::Event; 4]) {
    let code = if error.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 };
    let technical = format!("cursio: acp: cannot run {program}: {}", why_not_run(program, error));
    let events = [
        failed_hello(options),
        chat::Event::Note { text: format!("the agent ended (exit code {code})"), bad: true },
        chat::Event::Note { text: technical.clone(), bad: false },
        chat::Event::Over,
    ];
    (code, technical, events)
}

/// What `cursio acp` tells the window where the folder that its agent is to work in is no folder (`options::folder_line` is the line): in the shape of any start that ends before its agent is up
/// (`spawn_failure_events`), who the Thread is with and where it was to work, a note that says in a sentence what is the matter and what to do (as the note of a folder that goes while a Thread
/// runs does, `Engine::removed_note`) with the words of the line under it, and the end. The exit code is 2, as it was, and the line is for the pane's own screen and for `agent start`.
pub fn folder_failure_events(options: &Options, line: &str) -> (i32, String, [chat::Event; 3]) {
    let words = line.strip_prefix("cursio: acp: ").unwrap_or(line);
    let sentence = tr!("This Thread has no folder to work in. Start a new Thread in the project to go on.");
    let events = [failed_hello(options), chat::Event::Note { text: format!("{sentence}\n{words}"), bad: true }, chat::Event::Over];
    (2, line.to_string(), events)
}

/// The `Hello` of a Thread whose start ended before its agent was up (`ready: false`): who it is with, the folder it works in, and the session that it was to go back to. The
/// first of the events that say a failed start (`spawn_failure_events`, and `direct::stopped_events` for an adapter that could not be put on the computer).
pub fn failed_hello(options: &Options) -> chat::Event {
    let who = options
        .name
        .clone()
        .or_else(|| options.command.first().map(|bin| crate::os_paths::last_part(bin).to_string()))
        .unwrap_or_default();
    let cwd = match crate::os_paths::home_var().and_then(|home| options.cwd.strip_prefix(&home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => crate::os_paths::tilde_form(rest),
        None => options.cwd.to_string_lossy().into_owned(),
    };
    let session = options.resume.clone().or_else(|| options.fork.clone());
    chat::Event::Hello { who, cwd, ready: false, session }
}

/// What `cursio acp` writes where its agent's program could not be run (`spawn_failure_events`): the four events as frames on the
/// screen of a pane that has a key (`chat_on_screen`), which a screen does not show, and then the technical line on stderr, in every
/// pane. A pane that was typed `cursio acp` into is left with its shell, and `agent start` waits on that screen: the line is what
/// `control::shell_start_error` reads, so the wait ends at it, in its words, and not at `COMING_UP` with "did not come up" (b89).
pub fn say_failed_start(out: &mut impl Write, err: &mut impl Write, key: Option<&chat::Token>, events: &[chat::Event], technical: &str) {
    for event in events {
        if let Some(frame) = chat_on_screen(key, event) {
            let _ = out.write_all(frame.as_bytes());
        }
    }
    let _ = out.flush();
    let _ = writeln!(err, "{technical}");
}

/// The command that a Thread starts its agent with: the one that was configured, and where the Thread goes back to a session, Codex's bridge for Codex and omp's
/// own `--resume` for omp.
pub(super) fn command_to_start(options: &Options) -> Vec<String> {
    let command = crate::codex_bridge::wrap(&options.command, options.resume.as_deref());
    let command = match options.resume.as_deref() {
        // omp is started IN the session it is to go back to, by its own flag: its rpc has no way to open a session by its id once it runs
        // (`omp_rpc::resumed_command`).
        Some(session) if options.omp_rpc => super::omp_rpc::resumed_command(&command, session),
        _ => command,
    };
    // The session a Thread goes back to, or the one a side is a copy of, is what the folder is asked about: it keeps the folder it was made in.
    kept_at_home(&command, &options.cwd, options.resume.as_deref().or(options.fork.as_deref()))
}

/// `command_to_start`, and for omp, which lists no `additionalDirectories` but takes a folder by a flag of its own line (`--add-dir`, `vendors::session_reach`), the folders that were
/// added for this Thread (`Add folder…`, `dirs`): a program that is started with the flag works in them from its first moment, where the protocol's field is told to an agent that is up. It is
/// the line the agent is started with and no other: the line it was configured with, which a sign-in and a fall-back to omp's other way read, is left as it was.
pub(super) fn command_to_start_with_folders(options: &Options, dirs: &[PathBuf]) -> Vec<String> {
    let command = command_to_start(options);
    match crate::vendors::session_reach::of(crate::vendors::VendorId::Omp).folder_flag {
        Some(flag) if options.omp_rpc => super::options::with_folder_flag(&command, flag, dirs),
        _ => command,
    }
}

/// For an agent that takes a folder by a flag on the line that starts its program (omp), the folders of the Projects that the Thread asked for (`--project-folder`, `ids`) are resolved against the file and the
/// disk NOW, and the line is given the flag for each that can be given: the line, and what was given and what was held back, to be told with the session (`Engine::project_dirs_now`). Any other
/// agent, and a Thread that asked for none, is given the line as it was and nothing to tell. The flag is on THIS start only: a program that is begun again is begun from the line as it was configured, and is
/// told that it was not given them, so that no place is ever handed over again without being looked at.
pub(super) fn command_with_project_flags(command: Vec<String>, options: &Options, ids: &[String], store: &crate::project_folders::Store) -> (Vec<String>, Option<crate::project_folders::reach::Told>) {
    use crate::project_folders::reach::{self, By};
    let flag = crate::vendors::session_reach::of(crate::vendors::VendorId::Omp).folder_flag;
    let Some(flag) = flag.filter(|_| options.omp_rpc && options.side.is_none() && !ids.is_empty()) else { return (command, None) };
    let resolved = reach::resolve(ids, &store.read(), By::Flag);
    (super::options::with_folder_flag(&command, flag, &resolved.give), Some(resolved.told))
}

/// `command` as the card of its agent wants it started in `cwd` (`vendors::launch_folder`): an agent that moves itself away from the person's home folder
/// is told by its own flag to stay in it, so the Thread that says `~` has an agent that works there, and a side that goes into a copy of its session finds
/// the agent in the folder the copy's header says. A session that is gone back to (`session`) keeps what its header says: the flag is put only where the
/// header names the home folder as well, never against a header, and a session whose file says nothing is left to the agent. The line is returned as it
/// was for every program that is not one of a card with the fact.
pub(super) fn kept_at_home(command: &[String], cwd: &Path, session: Option<&str>) -> Vec<String> {
    let Some(spec) = command.first().and_then(|program| crate::vendors::by_binary(program)).map(|vendor| vendor.spec()) else { return command.to_vec() };
    if spec.launch_folder == crate::vendors::launch_folder::LaunchFolder::STAYS {
        return command.to_vec();
    }
    let home = crate::procinfo::home();
    if let Some(session) = session {
        let made_in = spec.sessions.zip(crate::sessions::homes_here()).and_then(|(store, homes)| store.made_in(store.home_in(&homes), session));
        if !made_in.zip(home.as_deref()).is_some_and(|(made_in, home)| crate::vendors::launch_folder::same_folder(&made_in, home)) {
            return command.to_vec();
        }
    }
    spec.launch_folder.kept_in(command, cwd, home.as_deref())
}

/// Whether omp's own protocol (`omp --mode rpc`) that has ended is replaced by `omp acp` for this Thread: it is when it ended before the session began, because it
/// could not answer. It is not when omp said, on its error output, that it does not have the session it was started in (`--resume ID`): `omp acp` would not have
/// it either, a second program would only say the same later, and the Thread says it in plain words (`Engine::omp_lacks_session`). Nor is it when omp said that the Bun that runs it is too old
/// (`Engine::bun_too_old`): `omp acp` runs on the same Bun.
pub(super) fn omp_falls_back(omp_rpc: bool, ev: &Ev, engine: &Engine) -> bool {
    omp_rpc && matches!(ev, Ev::Gone(_)) && engine.before_session() && !engine.omp_lacks_session() && engine.bun_too_old().is_none()
}

/// The flag that an ended start named as one the program does not know, where the card says that an older program lacks it and the line has it (`Engine::unknown_flag_of`): the start is begun once more
/// without that flag, the same agent in the same Thread, and the person is asked for nothing. The line that has no such flag is the one that runs next, so each flag is dropped once.
pub(super) fn unknown_flag_falls_back(ev: &Ev, engine: &Engine, command: &[String]) -> Option<String> {
    if matches!(ev, Ev::Gone(_)) { engine.unknown_flag_of(command) } else { None }
}

/// `line` without the word `flag`: the line that a start is begun with once more (`unknown_flag_falls_back`).
pub(super) fn without_flag(line: &[String], flag: &str) -> Vec<String> {
    line.iter().filter(|word| word.as_str() != flag).cloned().collect()
}

/// The place that a Thread holds from the moment its program begins, where the person limited how many Threads work at once and the Thread is started with its first message
/// (`Places::for_a_launch`): the message is its work, and what comes before its first turn (the adapter put in place, the agent started, a session opened) takes seconds, and minutes
/// where an adapter is fetched, in which a computer that is asked how many Threads work would otherwise not count it. A Thread with no words to say rests until a message is typed,
/// and holds none. The engine is handed it (`Engine::begins_in`); it is let go of with the program, by whatever way this ends.
pub(super) fn launch_place(options: &Options, places: &super::places::Places) -> Option<super::places::Place> {
    engine::first_words(options.prompt.as_deref())?;
    places.for_a_launch()
}

fn run(mut options: Options, assistant: Option<String>) -> i32 {
    // What this start notes for the clock of the window (`switch_timeline`): the time is counted from here.
    let begun = Instant::now();
    let mut stages = super::stages::Stages::here(crate::switch_timeline::unix_ms());
    // A Thread that is started with its first message is at work from here, and takes its place now: its engine begins after the adapter is put in place and the agent is started, which
    // takes seconds, and minutes where the adapter is fetched, and a computer that is asked meanwhile how many Threads work (`dispatch::real::fit_here`) would not count it. A start that
    // ends before the engine is made drops the place with this function (`launch_place`).
    let places = super::places::Places::of_this_computer();
    let launch = launch_place(&options, &places);
    // How a Thread gets its conversation: the window starts a pane whose shell runs this program with a key of its own in `CURSIO_CHAT` (`chat::token_here`, made in
    // `server::pane_chat_and_env`); the program talks to the agent over pipes and writes what it hears on its own output as frames (`chat::event_command`), which the reader
    // of the pane turns into the conversation to draw; and the window answers into the input of the pane with frames of its own (`chat::input_command`, read here as
    // `Key::Chat`). A Thread so needs a console that keys are read from and that frames go through both ways. On Windows there were four stops. The first was
    // before this program began: the line that the window types is written as a POSIX shell reads it (`"$CURSIO_BIN" acp ...`), which PowerShell and `cmd` do not
    // (`os_shell::with_bin_for` spells it for the shell of the pane when the server types it). The second was this line (a console was not one for `ttyio`, so the program
    // was no Thread and wrote no frame), the third the console that threw the frames of the window away (`os_conpty::frames`), and the fourth the front program of the pane,
    // which called the Thread ended when its agent ran a shell (`procinfo::front_of`).
    let mut raw = if options.interactive { ttyio::Raw::on(0) } else { None };
    options.interactive = raw.is_some();
    let interactive = options.interactive;
    // pi has two roads to a Thread (`vendors::pi::Route`): pi's own protocol, `pi --mode rpc`, which the bridge of `pi_rpc` speaks for and which a Thread takes where nothing says another, and the
    // adapter, which `route = "acp"` of `[agent_start.pi]` or `CURSIO_PI_ROUTE=acp` picks (its line is then left as it is).
    // The route is read only for the line of pi's adapter, and the choice is made before omp's resolve below, which takes any line that says `--mode rpc` for omp's own.
    if crate::vendors::pi::is_adapter_line(&options.command)
        && let Some(line) = crate::vendors::pi::rpc_start(&options.command, crate::vendors::pi::route_here())
    {
        options.command = line;
    }
    let pi_rpc = crate::vendors::pi::is_rpc_line(&options.command);
    if !pi_rpc && let Some(resolved_cmd) = super::omp_rpc::resolve_omp_rpc_command(&options.command, options.omp_rpc) {
        options.command = resolved_cmd;
        options.omp_rpc = true;
    }
    // An agent whose card has a second way in, and whose Threads the person put on it (`[agent_route]`), is started by that way: dsh's `--profile acp` becomes `--profile sdk`, which the bridge of
    // this program speaks (`dsh_sdk`). Made here, before the engine and the wake read the line.
    options.command = super::dsh_sdk::routed(&options.command);
    let mut omp_rpc = options.omp_rpc;
    // In a pane that was started to run a chat, which has a key of its own and shows the conversation in its own way
    // (see `chat::Token`). A pane that has none, as one where a person typed this by hand, is no chat: its screen is the
    // agent's own, and nothing of a conversation is written on it.
    let key = if interactive || omp_rpc { chat::token_here() } else { None };
    options.chat = key.is_some();
    if options.omp_rpc && let Err(error) = super::omp_mode::prepare(&mut options.command) {
        drop(raw);
        let (code, technical, events) = spawn_failure_events(&options, &options.command[0], &error);
        say_failed_start(&mut std::io::stdout(), &mut std::io::stderr(), key.as_ref(), &events, &technical);
        return code;
    }
    // The line that a Thread of this program says first is known now: a warm adapter that was asked the same may be taken for it (`warm::claim`).
    super::warm::arm(&options);
    // What was last said in the session that is gone back to is read from the agent's file and told to the window while the agent starts
    // (`preview`), before anything that waits: the adapter's install, the agent's own start.
    let preview = super::preview::begin(&options, key.as_ref());

    // The adapter of Codex, going back to a session, is run through the bridge that joins the shared server where it
    // holds that session, so that the chat does not wait for the minute it holds it (see `codex_bridge`).
    let mut command = command_to_start_with_folders(&options, &super::options::parsed_dirs());
    // The folders of the Projects that the Thread asked for go on the line of an agent that takes them there (omp), and the engine that is made after the start is told what was given.
    let (line, flagged) = command_with_project_flags(command, &options, &super::options::parsed_project_folders(), &crate::project_folders::Store::here());
    command = line;
    super::options::remember_flagged_project_folders(flagged);
    // What a sign-in runs at the terminal is the agent as it was configured, and the folder it works in.
    let (mut configured, cwd) = (options.command.clone(), options.cwd.clone());
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(Backlog::new(MOST_QUEUED));
    // What the person does is read from here on, and not from the moment the agent is up: the adapter below may be fetched for minutes, and the Stop of the card that says so
    // (`stop_the_fetch_on`) has to be heard while it is. The engine gets what was read once it begins, as the terminal would have kept it for it.
    if interactive {
        let tx = tx.clone();
        std::thread::spawn(move || keys_in(tx));
    } else {
        let tx = tx.clone();
        std::thread::spawn(move || lines_in(tx));
    }
    // The adapter of an agent that goes through a package is made ready before the agent starts: put on this computer the first time (the
    // Thread says so while it waits) and started from its folder after (`adapters`, fix105).
    // A pane that has no key is no Thread: no window reads the frames, so a person who typed this at a shell is told on the error output
    // instead, in the same words and from the same second (`list::quiet`).
    let mut err = std::io::stderr();
    let mut quiet = super::list::quiet::Quiet::new(&mut err, super::list::quiet::stderr_is_a_screen(), crate::adapters::COUNT_FROM);
    let prepared = super::direct::prepare(&options.command, |event| {
        if let Some(frame) = chat_on_screen(key.as_ref(), &event) {
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(frame.as_bytes());
            let _ = stdout.flush();
        } else if let chat::Event::Preparing { who, secs } = &event {
            quiet.tell(who, Duration::from_secs(u64::from(*secs)));
        }
    });
    quiet.over(prepared.in_use.is_some(), prepared.say.as_deref());
    // An agent whose own program is not on this computer ends the start here as any program that is not there does (code 127, the card that says it is not installed), where its adapter
    // would have fetched a copy of the program and run it against the vendor's servers.
    if let Some(program) = prepared.missing {
        drop(raw);
        let error = std::io::Error::from(std::io::ErrorKind::NotFound);
        let (code, technical, events) = spawn_failure_events(&options, program, &error);
        say_failed_start(&mut std::io::stdout(), &mut std::io::stderr(), key.as_ref(), &events, &technical);
        return code;
    }
    // An adapter that could not be put on the computer for a cause that `npx` would meet again ends the start here, at once and with the reason, where `npx` would wait more than
    // a minute to say the same or nothing.
    if let Some(stopped) = &prepared.stopped {
        drop(raw);
        let (code, technical, events) = super::direct::stopped_events(&options, stopped);
        say_failed_start(&mut std::io::stdout(), &mut std::io::stderr(), key.as_ref(), &events, &technical);
        return code;
    }
    if let Some(stages) = stages.as_mut() {
        stages.adapter_ready(begun.elapsed());
    }
    let by_npx = prepared.by_npx;
    let (mut direct, mut said) = (prepared.in_use, prepared.say);
    // A person who typed this at a shell is told what is being started: the spawn of the agent's program takes seconds on a slow computer, and the screen stood blank for all of them. A Thread has no
    // use for it, the window draws its own card from the first frame.
    if key.is_none() && super::list::quiet::stderr_is_a_screen() {
        super::list::quiet::say_starting(&mut err, true, &options.command, options.name.as_deref());
    }
    // Capture the configured launcher and the card's separate login command
    // before either a browser attempt or a PATH change can redirect the retry.
    let card_login = crate::vendors::acp_vendor(&configured, options.name.as_deref().unwrap_or_default(), omp_rpc)
        .and_then(|card| super::auth::terminal_line(card, &configured))
        .map(|(program, _)| program);
    let installation = SignIn::capture(&configured[0], &command[0], card_login.as_deref(), crate::agents::on_path);
    let first = match start_agent_mode(&command, &cwd, &tx, &backlog, omp_rpc) {
        Ok(agent) => agent,
        Err(error) => {
            // Made from the line as it was configured, not from the one that was started: that one carries omp's `--resume ID`, which `omp acp` is
            // not given (it is asked for the session by its id over ACP, as it always was).
            if omp_rpc
                && let Some(acp_cmd) = super::omp_rpc::fallback_omp_acp_command(&configured)
                && let Ok(fresh) = start_agent_mode(&acp_cmd, &cwd, &tx, &backlog, false)
            {
                omp_rpc = false;
                options.omp_rpc = false;
                options.command = acp_cmd.clone();
                // The line that omp's ACP is started with has none of the flags of the line that failed: nothing that was said to be given on it was.
                super::options::remember_flagged_project_folders(None);
                command = acp_cmd.clone();
                configured = acp_cmd;
                fresh
            } else {
                // `ttyio::Raw` puts the terminal (on Windows the console) back as it was when it goes.
                drop(raw);
                let program = &command[0];
                let (code, technical, events) = spawn_failure_events(&options, program, &error);
                say_failed_start(&mut std::io::stdout(), &mut std::io::stderr(), key.as_ref(), &events, &technical);
                return code;
            }
        }
    };
    AGENT.store(first.pid, Ordering::Relaxed);
    if let Some(stages) = stages.as_mut() {
        stages.spawned(begun.elapsed());
    }

    // None while the Thread sleeps: its agent was let go of (`Out::Sleep`) and is begun again at the wake (`Out::Wake`).
    let mut agent: Option<Agent> = Some(first);
    // Windows has no SIGHUP and meets Ctrl-C and a closed console as events: nothing is registered here for them and the program is ended as it is, but for the Stop that a close says first, which `close_cancel::keep` keeps for the handler of the console's events.
    #[cfg(unix)]
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only calls what is safe in one.
        unsafe {
            libc::signal(signal, ended_by as *const () as libc::sighandler_t);
        }
    }

    // The clock: quick while the engine counts something, once for each beat while it waits for the person (`engine::ticks`), told by `pacer` below.
    let (rate_tx, rate_rx) = mpsc::channel::<engine::ticks::Rate>();
    #[cfg(unix)]
    let (look_tx, look_rx) = mpsc::channel::<engine::ticks::Rate>();
    #[cfg(unix)]
    let paced = vec![rate_tx, look_tx];
    #[cfg(windows)]
    let paced = vec![rate_tx];
    let mut pacer = engine::ticks::Pacer::new(paced);
    let tick_tx = tx.clone();
    std::thread::spawn(move || engine::ticks::keep_ticking(&tick_tx, &rate_rx, interactive, || ttyio::columns(1)));

    // What the pane is told is told from a thread of its own: a server that
    // is slow to answer is not to stop the conversation.
    let (told_tx, told_rx) = mpsc::channel::<Told>();
    let teller = std::thread::spawn(move || {
        for told in told_rx {
            crate::hooks::report(told);
        }
    });

    let mut stdout = std::io::stdout();
    if interactive {
        let _ = stdout.write_all(ttyio::PASTE_ON.as_bytes());
    }
    let started = Instant::now();
    // What the agent left running is looked for from a thread of its own, for a Thread that a window shows (`running`, `engine/tray.rs`).
    if options.chat {
        let tx = tx.clone();
        std::thread::spawn(move || look_for_leftovers(&tx));
    }
    // What the agent's commands run in is looked at from a thread of its own, for every run: a signal's handler takes no look of its own. It follows the
    // rate of the clock above: it looks while the Thread counts time, and waits to be told while the Thread waits for its person.
    #[cfg(unix)]
    std::thread::spawn(move || engine::ticks::keep_looking(&look_rx, COMMANDS_LOOKED_AT_EVERY, look_at_commands));
    let mut engine = Engine::new(options);
    // A pane that a window shows watches the waits of its Thread: an agent at work that says nothing, and a Stop that it does not answer (`engine/waits.rs`).
    engine.watches_waits();
    if by_npx {
        engine.starts_by_npx();
    }
    if agent.as_ref().is_some_and(|agent| agent.own_program) {
        engine.delivers_by_argv();
    }
    // The door of a Thread that has one puts the questions of Cursio's own question tool to the person through the engine's event channel.
    engine.listen_for_tools(tx.clone());
    if let Some(gate) = preview {
        engine.holds_preview(gate);
    }
    // An agent that has profiles: the engine is told what this one was begun with, and looks at the store when a turn begins.
    let accounts = crate::accounts::accounts_dir();
    let own_env = |name: &str| std::env::var_os(name).is_some();
    if let Some(product) = account_product(&configured, &own_env) {
        engine.watch_account(accounts.clone(), product, agent.as_ref().and_then(|agent| agent.account.clone()));
        // The account is the one of the project that the folder is in, where that project has one of its own: it is asked about with the folder (`Engine::account_moved`).
        engine.watches_folder(cwd.clone());
    }
    // A turn that fails in a way that may pass is sent again by itself (`engine/retry.rs`); `CURSIO_RETRY_WAIT_MS` is for the tests that
    // watch it (a number of milliseconds for each wait, or `hold` to keep the first wait for a picture).
    engine.tries_again_by(super::options::retry_failed_turns_by_config, std::env::var("CURSIO_RETRY_WAIT_MS").ok().as_deref());
    // The agent is told where it runs, in the system prompt of its session, while the config's `client_prompt` is on (`system_paragraph`).
    engine.tells_where_by(super::system_paragraph::tells_where_by_config);
    // How many Threads of this computer may work at once, when the person set a limit (`engine/room.rs`): each turn that begins asks the settings file.
    engine.limit_work_by(places);
    engine.begins_in(launch);
    // The person's own instructions (`custom_instructions`) go with it: in the same field for the agents that take it, in a note at the first turn for the rest.
    engine.custom_instructions_by(super::system_paragraph::custom_text_by_config);
    // The same paragraph says what a reply may draw while the config's `draw_visuals` is on.
    engine.tells_visuals_by(super::system_paragraph::tells_visuals_by_config);
    // A Thread of Claude Code asks for summaries of its thoughts while the config's `thinking_summaries` is on (`thinking_summaries`), asked at the same requests.
    engine.asks_thinking_summaries_by(super::thinking_summaries::by_config);
    // A request to go into a mode that lets the agent do no more than it may now is answered for the person while the config's `agents_may_switch_mode` is on (`mode_switch`), asked at each request.
    engine.switches_modes_by(super::mode_switch::by_config);
    // `Restart agent` reads the tool servers anew, so that the agent that comes back is given the ones that are current and not the list this Thread began with (`engine/restart.rs`).
    if let Some(id) = assistant {
        engine.reads_assistant_servers_by(move |level| servers_here_for(level, Some(&id)));
    } else {
        engine.reads_servers_by(servers_here);
    }
    let mut outs = engine.on(Ev::Start, started.elapsed());
    // A Stop of a Thread of dsh on its SDK ends the process and begins another behind it: what is left to do once the engine has said `Stopped` (`dsh_sdk::Stopped`).
    let mut again: Option<Again> = None;
    let mut login_retry = false;
    let mut out_buf = Vec::with_capacity(64 * 1024);
    // What ran under the agent when the turn that goes on began, for the Stop that ends the commands that the turn started (`engine/command_end.rs`).
    let mut under_agent: Option<super::engine::tree::Snapshot> = None;
    let code = 'talk: loop {
        pacer.follow(&engine);
        if key.is_some() && let Some(agent) = agent.as_ref() && let Some(socket) = agent.codex_relay.as_deref() {
            engine.refresh_window_catalog(socket, agent.account.as_deref());
        }
        // What a close of the Thread says to the agent first, for the handler of a signal (`close_cancel`): none, and nothing to do, unless the card says that only the agent's own Stop ends its commands and a turn is at work.
        super::close_cancel::keep(agent.as_ref(), engine.close_cancel());
        let mut login = None;
        let mut restart = false;
        for out in outs.drain(..) {
            match out {
                Out::Screen(text) => {
                    out_buf.extend_from_slice(text.as_bytes());
                }
                Out::Agent(line) => {
                    if !out_buf.is_empty() {
                        let _ = stdout.write_all(&out_buf);
                        let _ = stdout.flush();
                        out_buf.clear();
                    }
                    if let Some(stages) = stages.as_mut() {
                        stages.sent(&line, begun.elapsed());
                    }
                    // What is said to an agent that was let go of is said to nobody: the engine says nothing of the kind while it sleeps.
                    if let Some(agent) = &agent {
                        say(&agent.to, line, &tx);
                    }
                }
                // The Thread sleeps: its agent is let go of, as one that is replaced is, and what it said and the ticks that went by are not for the
                // Thread that wakes; the keys, the size of the terminal and the end of the keys are.
                Out::Sleep => {
                    AGENT.store(0, Ordering::Relaxed);
                    if let Some(old) = agent.take() {
                        old.retire();
                    }
                    let mut kept = Vec::new();
                    while let Ok(ev) = rx.try_recv() {
                        backlog.taken(&ev);
                        if matches!(ev, Ev::Key(_) | Ev::Said(_) | Ev::Resize(_) | Ev::InputEnd) {
                            kept.push(ev);
                        }
                    }
                    for ev in kept {
                        let _ = tx.send(ev);
                    }
                }
                // The Thread wakes: the agent's program is run again, for the session the Thread has (the adapter of Codex through its bridge,
                // as for a session that was asked for). What the engine says to the agent after this, in the same list, is said to it.
                Out::Wake { session } => {
                    let woken = kept_at_home(&crate::codex_bridge::wrap(&configured, Some(&session)), &cwd, Some(&session));
                    match start_agent_mode(&woken, &cwd, &tx, &backlog, omp_rpc).and_then(|fresh| fresh.for_same_thread(&engine)) {
                        Ok(fresh) => {
                            AGENT.store(fresh.pid, Ordering::Relaxed);
                            engine.began_with(fresh.account.clone());
                            agent = Some(fresh);
                        }
                        // It cannot be run now (it was moved or taken away while the Thread slept): the engine is told as for an agent that ended
                        // at its start, with the reason first, and the Thread says so in the card of a Thread that did not open.
                        Err(error) => {
                            for told in told_of_a_wake_that_failed(&woken[0], &error) {
                                let _ = tx.send(told);
                            }
                        }
                    }
                }
                // The person pressed Stop on a program that the agent left running: the program of the pane signals it, and the engine is told if it
                // could not (the card says why).
                Out::Stop(stop) => {
                    if let Err(why) = crate::running::end(&stop) {
                        let _ = tx.send(Ev::StopFailed { pid: stop.pid, why });
                    }
                }
                // A turn begins for an agent whose card ends the commands of a stopped turn: what runs under the agent now is what the turn did not
                // start. Where it cannot be read (an agent that is gone) there is no record and the Stop ends nothing.
                Out::TurnBegins => {
                    under_agent = agent.as_ref().and_then(|agent| super::engine::tree::snapshot(agent.pid).ok());
                }
                // The wait after a Stop is over: the shells that the turn started and what they started are ended, from a thread of their own, for the
                // end waits for them to go (and 3 s more for one that does not). The engine is told how many were asked to end, for the note under the
                // Stop; with no record there is nothing to end and it is told at once that none was.
                Out::EndCommands => match under_agent.take() {
                    Some(before) => {
                        let tx = tx.clone();
                        std::thread::spawn(move || {
                            let found = super::engine::tree::end_new_since(&before, super::engine::tree::END_TIMES);
                            let _ = tx.send(Ev::CommandsEnded { found });
                        });
                    }
                    None => {
                        let _ = tx.send(Ev::CommandsEnded { found: 0 });
                    }
                },
                // The end of a call of Cursio's own tool: given when the list comes to it, so after the lines that stood before it were handed to the agent.
                // It reaches the agent by the Thread's address and not by its input, so a Stop's `session/cancel` is to be written first: an agent that reads
                // the end of its call before the cancel may end its turn as one that went well. This loop does not wait for the writing, a thread of its own
                // does (`Out::Answer`).
                Out::Answer { reply, said } => match agent.as_ref().map(|agent| agent.to.still_to_write()) {
                    Some(still) if still.load(Ordering::Acquire) > 0 => {
                        std::thread::spawn(move || {
                            let until = Instant::now() + ANSWER_AFTER_WRITES;
                            while still.load(Ordering::Acquire) > 0 && Instant::now() < until {
                                std::thread::sleep(Duration::from_millis(1));
                            }
                            let _ = reply.send(said);
                        });
                    }
                    _ => {
                        let _ = reply.send(said);
                    }
                },
                Out::Told(told) => {
                    let _ = told_tx.send(told);
                }
                Out::Chat(mut event) => {
                    if let chat::Event::Declared { said } = &mut event
                        && let Some((_, answer)) = &mut said.codex_thread
                        && key.is_some()
                        && let Some(agent) = agent.as_ref()
                        && let Some(socket) = agent.codex_relay.as_deref()
                    {
                        let profile = agent.account.as_deref();
                        *answer = engine.codex_thread_for(said.run, profile, || crate::codex_bridge::confirmed_thread(socket, profile));
                    }
                    // That the Thread said hello and that its agent is ready is noted for the clock of starts, for every Thread (fix209).
                    if let Some(stages) = stages.as_mut() {
                        stages.told(&event, begun.elapsed());
                    }
                    if let Some(frame) = chat_on_screen(key.as_ref(), &event) {
                        out_buf.extend_from_slice(frame.as_bytes());
                    }
                    // Why the adapter was not started directly stays as a quiet note once the agent is up (the notes told before are dropped then).
                    if matches!(event, chat::Event::Hello { ready: true, .. })
                        && let Some(text) = said.take()
                        && let Some(frame) = chat_on_screen(key.as_ref(), &chat::Event::Note { text, bad: false })
                    {
                        out_buf.extend_from_slice(frame.as_bytes());
                    }
                }
                Out::Exit(code) => {
                    if !out_buf.is_empty() {
                        let _ = stdout.write_all(&out_buf);
                        let _ = stdout.flush();
                        out_buf.clear();
                    }
                    break 'talk code;
                }
                // The last of what is said at a time: all of it before is written by now.
                Out::Login { args, env, program } => login = Some((args, env, program)),
                Out::Restart => restart = true,
            }
        }
        if !out_buf.is_empty() {
            let _ = stdout.write_all(&out_buf);
            let _ = stdout.flush();
            out_buf.clear();
        }
        if restart {
            // A new session, so the agent as it was configured, not the one that goes back to a session (`wrap`): the account in use is read
            // anew by the start itself.
            let start = Start { command: &configured, cwd: &cwd, omp_rpc, accounts: &accounts, own: &own_env, direct: true };
            // Abandoning a browser attempt can request a restart even on
            // terminal failure. Apply the same guard as on successful login.
            let told = if std::mem::take(&mut login_retry) {
                let Some(running) = agent.as_ref() else {
                    engine.login_blocked(false, &mut outs);
                    continue;
                };
                let start = Start { direct: running.launch.direct(), ..start };
                let replacement = start_guarded(&start, &tx, &backlog, super::traffic::Traffic::asked_for(), Some((&engine, &running.launch)))
                    .and_then(|fresh| fresh.for_same_thread(&engine));
                replace_agent(&mut agent, &start, &tx, &rx, &backlog, replacement)
            } else {
                restart_agent(&mut agent, &start, &tx, &rx, &backlog)
            };
            AGENT.store(agent.as_ref().map_or(0, |agent| agent.pid), Ordering::Relaxed);
            outs = engine.on(told, started.elapsed());
            continue;
        }
        if let Some((args, env, program)) = login {
            let login_word = program.as_deref().unwrap_or(&configured[0]);
            let Some(running) = agent.as_ref() else {
                engine.login_blocked(false, &mut outs);
                continue;
            };
            let current = || installation.verified(&running.launch, &configured[0], login_word, crate::agents::on_path);
            let folder = running.account.as_deref();
            let profile = crate::accounts::product_for_command(&configured, "").and_then(crate::accounts::env_var)
                .map(|key| (key, folder));
            let path = current().filter(|_| engine.same_process_profile(folder) && (folder.is_none() || profile.is_some()));
            if engine.login_blocked(path.is_some(), &mut outs) {
                continue;
            }
            let Some(path) = path else { continue };
            // The terminal is the sign-in's while it goes on: in the mode it was before this program made the keys raw, with
            // no key read here, and nothing written.
            let _ = stdout.write_all(ttyio::PASTE_OFF.as_bytes());
            let _ = stdout.flush();
            lend_keys();
            // `ttyio::Raw` puts the terminal (on Windows the console) back as it was when it goes.
            drop(raw.take());
            let mut result = sign_in_here(LoginTarget { path, profile }, &configured, program.as_deref(), &cwd, &args, &env);
            // What the program did to the terminal is undone, and the keys are this program's again.
            ttyio::restore_now();
            raw = ttyio::Raw::on(0);
            take_keys_back();
            let _ = stdout.write_all(format!("\x1b[0m\x1b[?25h{}", ttyio::PASTE_ON).as_bytes());
            let _ = stdout.flush();
            if engine.login_blocked(current().is_some(), &mut outs) {
                continue;
            }
            if result.is_ok() {
                // The agent that was is not the one that is signed in: this is begun again, and the old one let go of.
                let start = Start { command: &command, cwd: &cwd, omp_rpc, accounts: &accounts, own: &own_env, direct: running.launch.direct() };
                match start_guarded(&start, &tx, &backlog, super::traffic::Traffic::asked_for(), Some((&engine, &running.launch)))
                    .and_then(|fresh| fresh.for_same_thread(&engine))
                {
                    Ok(fresh) => {
                        // The new one is what ends with this program before the old one is let go of.
                        AGENT.store(fresh.pid, Ordering::Relaxed);
                        engine.began_with(fresh.account.clone());
                        if let Some(old) = agent.replace(fresh) {
                            old.retire();
                        }
                        // What the old one said, and the ticks that went by, are not for what begins now; the size of the
                        // terminal and the end of the keys are, and are said again.
                        let mut kept = Vec::new();
                        while let Ok(ev) = rx.try_recv() {
                            backlog.taken(&ev);
                            if matches!(ev, Ev::Resize(_) | Ev::InputEnd) {
                                kept.push(ev);
                            }
                        }
                        for ev in kept {
                            let _ = tx.send(ev);
                        }
                    }
                    Err(error) => result = Err(cannot_run(&command[0], &error)),
                }
            }
            outs = engine.on(Ev::LoginDone(result), started.elapsed());
            login_retry = outs.iter().any(|out| matches!(out, Out::Restart));
            continue;
        }
        if let Some(again) = again.take() {
            // The Thread shows `Stopped` already (the lines above wrote it): the old process is let go of and waited for, and another is run in its place.
            match resume_after_stop(again, &mut agent, &command, &cwd, &tx, &rx, &backlog) {
                Ok(()) => {
                    if let Some(fresh) = &agent {
                        AGENT.store(fresh.pid, Ordering::Relaxed);
                        engine.began_with(fresh.account.clone());
                    }
                }
                Err(_) => {
                    // It could not be run again: the Thread says that its agent is gone, as it does for any agent that ends.
                    AGENT.store(0, Ordering::Relaxed);
                    outs = engine.on(Ev::Gone(None), started.elapsed());
                    continue;
                }
            }
        }
        let Ok(ev) = rx.recv() else {
            break 1;
        };
        backlog.taken(&ev);
        // The keyboard going away is the terminal going away.
        if interactive && matches!(ev, Ev::InputEnd) {
            break 0;
        }
        // A Thread of dsh on its SDK was stopped: the server has nothing that cancels, so its process is ended and another is begun, once the engine has said `Stopped` (`dsh_sdk::Stopped`). What the
        // engine says to the agent in answer is for the new process. A request of a bridge that is not the newest is stale and ends nothing.
        if let Ev::Agent(message) = &ev
            && let Some(stopped) = super::dsh_sdk::stopped_of(message)
        {
            outs = Vec::new();
            if super::dsh_sdk::is_latest(stopped.generation) {
                let mut answers = stopped.answers.into_iter();
                let told = answers.next().map(|answer| engine.on(Ev::Agent(answer), started.elapsed())).unwrap_or_default();
                let (to_agent, now): (Vec<Out>, Vec<Out>) = told.into_iter().partition(|out| matches!(out, Out::Agent(_)));
                outs = now;
                let lines = to_agent.into_iter().filter_map(|out| if let Out::Agent(line) = out { Some(line) } else { None }).collect();
                again = Some(Again { resume: stopped.resume, lines, rest: answers.collect() });
            }
            continue;
        }
        // If omp's own protocol ends before answering its first session request, it is started once more in the next plainer way for this Thread, each
        // way once: from `--mode rpc-ui` to `--mode rpc`, and from there to `omp acp` (`omp_mode::next_after_ended`), so the person never has to choose or
        // restart by hand (made from the configured line: see the first start above).
        if omp_falls_back(omp_rpc, &ev, &engine)
            && let Some(next) = super::omp_mode::next_after_ended(&configured, &command)
            && let Ok(fresh) = start_agent_mode(&next.started, &cwd, &tx, &backlog, next.rpc).and_then(|fresh| fresh.for_same_thread(&engine))
        {
            omp_rpc = next.rpc;
            command = next.started.clone();
            configured = next.configured.clone();
            AGENT.store(fresh.pid, Ordering::Relaxed);
            engine.began_with(fresh.account.clone());
            if let Some(old) = agent.replace(fresh) {
                old.retire();
            }
            let mut kept = Vec::new();
            while let Ok(pending_ev) = rx.try_recv() {
                backlog.taken(&pending_ev);
                if matches!(pending_ev, Ev::Key(_) | Ev::Said(_) | Ev::Resize(_) | Ev::InputEnd) {
                    kept.push(pending_ev);
                }
            }
            for pending_ev in kept {
                let _ = tx.send(pending_ev);
            }
            outs = if next.rpc { engine.fallback_to_omp_plain(next.configured) } else { engine.fallback_to_omp_acp(next.configured) };
            continue;
        }
        // A program that is older than the Thread's line ended before it was up, naming in a parser's words a flag that its card says an older program lacks (`flags_an_older_program_lacks`): it is
        // started once more without that flag, the same agent in the same Thread, so a person who keeps an older version opens it as before. The line that has no such flag is the one that
        // runs next, so each flag is dropped once; a start that cannot be made again goes on to the end below, which says that the program is too old.
        if let Some(flag) = unknown_flag_falls_back(&ev, &engine, &command)
            && let Ok(fresh) = start_agent_mode(&without_flag(&command, &flag), &cwd, &tx, &backlog, omp_rpc).and_then(|fresh| fresh.for_same_thread(&engine))
        {
            command = without_flag(&command, &flag);
            configured = without_flag(&configured, &flag);
            AGENT.store(fresh.pid, Ordering::Relaxed);
            engine.began_with(fresh.account.clone());
            if let Some(old) = agent.replace(fresh) {
                old.retire();
            }
            let mut kept = Vec::new();
            while let Ok(pending_ev) = rx.try_recv() {
                backlog.taken(&pending_ev);
                if matches!(pending_ev, Ev::Key(_) | Ev::Said(_) | Ev::Resize(_) | Ev::InputEnd) {
                    kept.push(pending_ev);
                }
            }
            for pending_ev in kept {
                let _ = tx.send(pending_ev);
            }
            outs = engine.restart_without_flag(configured.clone());
            continue;
        }
        // An adapter that was started from its folder and ended before it answered `initialize` is not trusted again: the line that was
        // given runs for this Thread, and the next start does not begin with a newer folder that ended so, nor with the folder that works once it has ended so twice
        // with no answer between (`adapters::distrust`, fix105, b4836).
        if let Some(in_use) = direct.take_if(|_| matches!(ev, Ev::Gone(_)) && engine.initializing()) {
            super::direct::distrust(&in_use);
            if let Ok(fresh) = start_agent_with(&command, &cwd, &tx, &backlog, omp_rpc, false).and_then(|fresh| fresh.for_same_thread(&engine)) {
                AGENT.store(fresh.pid, Ordering::Relaxed);
                if let Some(old) = agent.replace(fresh) {
                    old.retire();
                }
                let mut kept = Vec::new();
                while let Ok(pending_ev) = rx.try_recv() {
                    backlog.taken(&pending_ev);
                    if matches!(pending_ev, Ev::Key(_) | Ev::Said(_) | Ev::Resize(_) | Ev::InputEnd) {
                        kept.push(pending_ev);
                    }
                }
                for pending_ev in kept {
                    let _ = tx.send(pending_ev);
                }
                outs = engine.restart_start();
                continue;
            }
        }
        if let Some(stages) = stages.as_mut() {
            stages.heard(&ev, begun.elapsed());
        }
        let now = started.elapsed();
        outs = engine.on(ev, now);
        // The adapter answered `initialize` from its folder: a newer one that was on trial now is the one that starts.
        if !engine.initializing()
            && let Some(in_use) = direct.take()
        {
            super::direct::proved(&in_use);
        }
    };

    if interactive {
        let _ = stdout.write_all(ttyio::PASTE_OFF.as_bytes());
        let _ = stdout.flush();
    }
    // `ttyio::Raw` puts the terminal (on Windows the console) back as it was when it goes.
    drop(raw);
    // A Thread that sleeps has no agent to end.
    if let Some(Agent { pid, to, .. }) = agent {
        // A turn that is at work for an agent whose own Stop is what ends its commands is stopped first, and the agent is given a moment (`close_cancel`).
        super::close_cancel::say_at_end(&to, engine.close_cancel());
        // What it started in groups of its own is read first: closing its input may end it, and nobody is the parent of what it leaves.
        let commands = engine::command_groups::look(pid);
        drop(to);
        end_group(pid, &rx);
        engine::command_groups::end_gently(&commands, Duration::from_secs(1));
    }
    drop(told_tx);
    let _ = teller.join();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opencode_is_told_it_speaks_acp_and_has_no_question_tool_unless_the_owner_said_otherwise() {
        let nothing_set = |_: &str| false;
        let both = [("OPENCODE_CLIENT", "acp"), ("OPENCODE_ENABLE_QUESTION_TOOL", "false")];
        assert_eq!(agent_env("opencode", nothing_set), both);
        // Where the program is does not matter, only what it is called.
        assert_eq!(agent_env("/Users/me/.opencode/bin/opencode", nothing_set), both);
        // What the owner set is his: the other is still given.
        assert_eq!(agent_env("opencode", |name| name == "OPENCODE_ENABLE_QUESTION_TOOL"), [("OPENCODE_CLIENT", "acp")]);
        assert_eq!(agent_env("opencode", |name| name == "OPENCODE_CLIENT"), [("OPENCODE_ENABLE_QUESTION_TOOL", "false")]);
        assert!(agent_env("opencode", |_| true).is_empty());
        // Any other program is given nothing, and a name that only has opencode in it is another program.
        for program in ["omp", "claude", "codex", "opencode-acp", "my-opencode", "/opt/opencode/bin/run", ""] {
            assert!(agent_env(program, nothing_set).is_empty(), "{program}");
        }
    }

    /// OpenCode 2 asks its own questions and has none to switch off: it is told only that a client speaks ACP to it, and what the owner set is his.
    #[test]
    fn opencode_of_the_2_line_is_told_it_speaks_acp_and_its_question_tool_is_left_on() {
        let _two = crate::vendors::opencode::forced(crate::vendors::opencode::Line::Two);
        assert_eq!(agent_env("opencode", |_: &str| false), [("OPENCODE_CLIENT", "acp")]);
        assert_eq!(agent_env("/Users/me/.opencode/bin/opencode", |_: &str| false), [("OPENCODE_CLIENT", "acp")]);
        assert!(agent_env("opencode", |name| name == "OPENCODE_CLIENT").is_empty());
    }

    /// A program that Windows names by the ending of its file is the program of the bare name to the adapters and to the environment of an agent (`build228` t6): npm makes
    /// `npx.cmd`, `codex-acp.cmd` and `opencode.cmd`, and a line copied from `where npx` has the ending. Every system reads the names alike, as `vendors::by_binary` does.
    #[test]
    fn a_program_that_windows_names_by_its_file_is_the_program_of_the_bare_name_to_the_adapters_and_to_the_environment_of_an_agent() {
        // The places that name a program with a `\` are places only where the system reads one (a Unix has no such place: the whole of it is a name).
        let placed = |names: &[&'static str], windows: &[&'static str]| -> Vec<&'static str> { names.iter().chain(if cfg!(windows) { windows } else { &[] }).copied().collect() };
        // The adapter is named with the version the card of Claude Code pins now (`adapter_for` takes a version that is not the card's for another adapter), so a raised pin does not make this test read an old one.
        let pin = crate::adapters::known().into_iter().find(|adapter| adapter.package == "@agentclientprotocol/claude-agent-acp").and_then(|adapter| adapter.pin).expect("the card of Claude Code pins its adapter");
        let spec = format!("@agentclientprotocol/claude-agent-acp@{pin}");
        let line = |npx: &str| vec![npx.to_string(), "-y".to_string(), spec.clone(), "--flag".to_string()];
        for npx in placed(&["npx", "npx.cmd", "NPX.CMD", "npx.exe", "/usr/local/bin/npx"], &[r"C:\Program Files\nodejs\npx.cmd", r"C:\Users\me\AppData\Roaming\npm\npx.cmd"]) {
            let (adapter, rest) = crate::adapters::adapter_for(&line(npx)).unwrap_or_else(|| panic!("{npx} runs the adapter of Claude Code"));
            assert_eq!(adapter.package, "@agentclientprotocol/claude-agent-acp", "{npx}");
            assert_eq!(rest, ["--flag"], "{npx}");
        }
        // Not npx: another program of npm, a name that only has it in it, a script that no program starts, and no program.
        for other in ["npm.cmd", "npxx", "my-npx.cmd", "npx.sh", "npx.cmd.txt", "node", ""] {
            assert!(crate::adapters::adapter_for(&line(other)).is_none(), "{other} is not npx");
        }
        // A Thread that goes to its screen and back keeps the flags that are the person's, whichever way npx was named: nothing of the adapter's own line goes with them.
        let carried = crate::sessions::Product::Claude.preserve_native_args(&["npx.cmd", "-y", spec.as_str(), "--model", "opus"]);
        assert_eq!(carried, ["--model", "opus"]);
        // The adapter of Codex by the name of its own program, and OpenCode by its own: with the ending that npm gives them.
        for program in placed(&["codex-acp", "codex-acp.cmd", "CODEX-ACP.EXE", "/opt/npm/bin/codex-acp"], &[r"C:\Users\me\AppData\Roaming\npm\codex-acp.cmd"]) {
            assert!(crate::codex_bridge::is_codex_adapter(&[program.to_string()]), "{program}");
        }
        for program in placed(&["opencode", "opencode.cmd", "OPENCODE.EXE", "/Users/me/.opencode/bin/opencode"], &[r"C:\Users\me\AppData\Roaming\npm\opencode.cmd"]) {
            assert_eq!(agent_env(program, |_| false).len(), 2, "{program}");
        }
        for program in ["opencode-acp.cmd", "my-opencode.exe", "codex-acp-x.cmd", "codex-acp.sh"] {
            assert!(agent_env(program, |_| false).is_empty() && !crate::codex_bridge::is_codex_adapter(&[program.to_string()]), "{program} is another program");
        }
        // Node, npm and npx are told to trust the roots of the system under every name they have (the line as it was given: `npx -y ...` when no adapter is installed, or a program of the
        // person's own that is `node FILE`), and what the person set is theirs; a name that only has one in it is another program.
        for program in placed(&["npx", "npx.cmd", "NPX.CMD", "node", "node.exe", "npm", "npm.cmd", "/usr/local/bin/npx"], &[r"C:\Program Files\nodejs\npx.cmd", r"C:\Program Files\nodejs\node.exe"]) {
            assert_eq!(agent_env(program, |_| false), [("NODE_USE_SYSTEM_CA", "1")], "{program}");
            assert!(agent_env(program, |name| name == "NODE_USE_SYSTEM_CA").is_empty(), "{program}: the person set it");
        }
        for program in ["nodejs", "my-npx", "npx-run.cmd", "npm.sh", "npm-check"] {
            assert!(agent_env(program, |_| false).is_empty(), "{program} is another program");
        }
    }

    #[test]
    fn catalog_tracking_uses_effective_grants() {
        for (scope, allowed) in [
            ("mcp", true), ("mcp --panes", true), ("mcp --all", true),
            ("mcp --browser --panes", true), ("mcp --panes --read-only", false),
            ("mcp --browser", false), ("mcp --unknown", false), ("", false),
        ] {
            let args: Vec<_> = scope.split_whitespace().map(String::from).collect();
            assert_eq!(assistant_catalog(&args), allowed);
        }
    }

    #[test]
    fn a_codex_adapter_is_given_this_program_as_its_codex_under_its_own_name_or_as_the_file_of_a_build_and_never_as_a_test_binary() {
        // A Computer that Cursio updated runs `~/.cursio/bin/cursio-<build>`, and its Threads of Codex went to the real `codex` with no
        // relay, for what that file is called (`app-server` is run by the subcommand, not by the name).
        for exe in ["/usr/local/bin/cursio", "cursio", "/home/me/.cursio/bin/cursio-9d8b40f12", "/home/me/.cursio/bin/cursio-9d8b40f12+0f0f0f0"] {
            assert!(is_cursio_file(Path::new(exe)), "{exe}");
        }
        // Cargo's test binary is `cursio-<16 digits>`: given as `codex` it would be run as `app-server`, and run the tests.
        for exe in ["/work/target/release/deps/cursio-585a734bdabb9712", "/home/me/bin/cursio-notes", "/usr/bin/cursiox", "/usr/bin/codex", "/"] {
            assert!(!is_cursio_file(Path::new(exe)), "{exe}");
        }
    }

    #[test]
    fn a_codex_adapter_is_given_the_link_of_a_mac_computer_as_its_codex_and_never_a_program_that_is_only_called_current() {
        // `current_exe` says the link `~/.cursio/bin/current` on a Mac that a Computer's Cursio was run through (Linux says the file it points
        // at), so the program that runs there is the link, and its Threads of Codex went to the real `codex` with no relay (b129).
        for exe in ["/Users/me/.cursio/bin/current", "/Users/my name/.cursio/bin/current", "/home/me/.cursio/bin/current", ".cursio/bin/current"] {
            assert!(is_cursio_file(Path::new(exe)), "{exe}");
        }
        // A program that is only called `current` is no one's but its owner's, wherever it is but in the folder that an update makes.
        for exe in [
            "current",
            "./current",
            "/usr/local/bin/current",
            "/Users/me/.cursio/current",
            "/Users/me/cursio/bin/current",
            "/Users/me/x.cursio/bin/current",
            "/Users/me/.cursio/bin/current/x",
            "/Users/me/.cursio/bin/previous",
            "/Users/me/.cursio/bin/current2",
        ] {
            assert!(!is_cursio_file(Path::new(exe)), "{exe}");
        }
    }

    #[test]
    fn a_conversation_is_written_on_the_screen_only_where_the_pane_has_a_key() {
        let event = chat::Event::Unqueued { at: 1 };
        // A pane where a person typed `cursio acp` by hand has none: nothing is written, and the screen is the agent's own.
        assert_eq!(chat_on_screen(None, &event), None);
        assert_eq!(chat::token_in(|name| (name == "CURSIO_PANE").then(|| "3".to_string())), None);
        // A pane that was started to run a chat has one, and the frame holds it, ahead of the JSON.
        let key = chat::Token::parse("00112233445566778899aabbccddeeff").unwrap();
        let frame = chat_on_screen(Some(&key), &event).expect("a frame");
        assert!(frame.starts_with("\x1b]7700;00112233445566778899aabbccddeeff;{") && frame.ends_with('\x07'), "{frame:?}");
    }

    fn words(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| part.to_string()).collect()
    }

    #[cfg(windows)]
    mod on_windows;

    #[cfg(unix)]
    #[test]
    fn a_sign_in_is_the_agents_program_with_what_the_way_adds_and_how_it_ends_is_the_answer() {
        let here = std::env::temp_dir();
        // `sh -c SCRIPT agent ARGS...`: the script sees the arguments that the way adds, and the variables it sets.
        let program = words(&["sh", "-c", r#"test "$1" = --terminal-login && test "$SIGN_IN_WAY" = "a b""#, "agent"]);
        let env = vec![("SIGN_IN_WAY".to_string(), "a b".to_string())];
        assert_eq!(run_login(&program, None, &here, &words(&["--terminal-login"]), &env), Ok(()));
        // What the way does not add is not there: the program ends badly, and that is said.
        assert_eq!(run_login(&program, None, &here, &[], &env), Err("it ended with exit code 1".to_string()));
        assert_eq!(run_login(&program, None, &here, &words(&["--terminal-login"]), &[]), Err("it ended with exit code 1".to_string()));
        // An exit code is what it says; a signal is named.
        assert_eq!(run_login(&words(&["sh", "-c", "exit 7"]), None, &here, &[], &[]), Err("it ended with exit code 7".to_string()));
        assert_eq!(run_login(&words(&["sh", "-c", "kill -9 $$"]), None, &here, &[], &[]), Err("it was ended by signal 9 (kill)".to_string()));
    }

    #[test]
    fn a_program_that_cannot_be_run_or_is_not_named_is_a_way_that_failed_too() {
        let here = std::env::temp_dir();
        let Err(words_of_it) = run_login(&words(&["/nonexistent/agent"]), None, &here, &[], &[]) else {
            panic!("it ran");
        };
        assert!(words_of_it.starts_with("cannot run /nonexistent/agent: "), "{words_of_it}");
        // The cause is said in words, not as the system's `No such file or directory (os error 2)`.
        assert_eq!(words_of_it, "cannot run /nonexistent/agent: it is not there");
        assert_eq!(run_login(&[], None, &here, &[], &[]), Err("there is no program to run".to_string()));
    }

    /// A backlog as the window has it, for an agent that says little.
    fn roomy() -> Arc<Backlog> {
        Arc::new(Backlog::new(MOST_QUEUED))
    }

    /// b856: the names that a Claude Code session leaves in the environment Cursio was started in are not carried on to the program of an adapter, nor
    /// to its sign-in; a folder an agent reads for itself and a person's own provider names stay. The names cannot be put in THIS process (no test
    /// changes the environment of the process that runs it): the test starts itself again as a program of its own, with them in the environment it
    /// gives that one, and the second run looks at what the programs it starts see. Only names are printed, through `cut`; no value.
    #[cfg(unix)]
    #[test]
    fn the_program_of_an_adapter_and_its_sign_in_start_without_the_names_of_the_session_that_started_cursio_and_keep_the_persons_own() {
        const CHILD: &str = "CURSIO_OUTER_SESSION_TEST_CHILD";
        const THIS: &str = "acp::cli::tests::the_program_of_an_adapter_and_its_sign_in_start_without_the_names_of_the_session_that_started_cursio_and_keep_the_persons_own";
        const STAYS: [&str; 5] = ["CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "CODEX_HOME", "CLAUDE_CODE_MADE_UP_BY_THE_TEST", "OPENAI_API_KEY"];
        let outer = crate::vendors::VendorId::Claude.spec().outer_session_env;
        if std::env::var_os(CHILD).is_some() {
            for name in outer.iter().chain(STAYS.iter()) {
                assert!(std::env::var_os(name).is_some(), "the test was not given {name}: what follows would prove nothing");
            }
            // The adapter's program: its environment is its names, one on a line.
            let (tx, rx) = mpsc::channel();
            let agent = start_agent(&words(&["/bin/sh", "-c", "env | cut -d= -f1"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
            let heard = heard_until_gone(&rx);
            drop(agent);
            let names: Vec<&str> = heard.iter().filter_map(|said| said.strip_prefix("noise: ")).collect();
            for name in outer {
                assert!(!names.contains(name), "the program of the adapter still has {name}");
            }
            for name in STAYS {
                assert!(names.contains(&name), "the program of the adapter lost {name}, which is not a session's");
            }
            // Its sign-in: a program that ends well when none of the names is set and every other one is.
            let tests: Vec<String> = outer
                .iter()
                .map(|name| format!("test -z \"${{{name}+set}}\""))
                .chain(STAYS.iter().map(|name| format!("test -n \"${{{name}+set}}\"")))
                .collect();
            let program = words(&["/bin/sh", "-c", &tests.join(" && "), "agent"]);
            assert_eq!(run_login(&program, None, &std::env::temp_dir(), &[], &[]), Ok(()), "the sign-in carries a name of the session, or lost one that is not");
            return;
        }
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--test-threads", "1", "--exact", THIS])
            .env(CHILD, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for name in outer.iter().chain(STAYS.iter()) {
            command.env(name, "a-value-of-the-test");
        }
        let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
        let out = child.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the second run:\n{said}");
    }

    /// What the engine is told by an agent that was started, as words, until it is gone.
    fn heard_until_gone(rx: &mpsc::Receiver<Ev>) -> Vec<String> {
        let mut heard = Vec::new();
        while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
            let gone = matches!(ev, Ev::Gone(_));
            heard.push(match ev {
                Ev::Noise(text) => format!("noise: {text}"),
                Ev::Log(text) => format!("log: {text}"),
                Ev::Agent(message) => format!("agent: {message:?}"),
                Ev::Gone(code) => format!("gone: {code:?}"),
                _ => "other".to_string(),
            });
            if gone {
                break;
            }
        }
        heard
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_says_what_is_not_text_is_still_heard_and_so_is_what_it_says_after() {
        let (tx, rx) = mpsc::channel();
        // A line that is not UTF-8 on each of its outputs, and after it a message, and a line of talk.
        let script = r#"printf '\377\376 not text\n{"jsonrpc":"2.0","method":"session/update"}\n'; printf '\377 oops\nafter it\n' >&2"#;
        let agent = start_agent(&words(&["sh", "-c", script]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let heard = heard_until_gone(&rx);
        drop(agent);
        assert!(heard.iter().any(|said| said == "noise: \u{fffd}\u{fffd} not text"), "{heard:?}");
        assert!(heard.iter().any(|said| said.starts_with("agent: Notice { method: \"session/update\"")), "{heard:?}");
        assert!(heard.iter().any(|said| said == "log: \u{fffd} oops"), "{heard:?}");
        assert!(heard.iter().any(|said| said == "log: after it"), "{heard:?}");
        assert_eq!(heard.last().map(String::as_str), Some("gone: Some(0)"), "{heard:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_ended_is_gone_though_a_child_of_it_still_holds_its_output_open() {
        let (tx, rx) = mpsc::channel();
        // The agent says a line on each output and ends; a child of it, which inherited both, lives on for half a minute.
        let script = "sleep 30 & echo said it; echo and this >&2; exit 3";
        let agent = start_agent(&words(&["sh", "-c", script]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let began = Instant::now();
        let heard = heard_until_gone(&rx);
        let took = began.elapsed();
        // The group of the agent that was started here is ended, so that the test does not leave the child running.
        let _ = os_process::kill_hard_group(agent.pid);
        assert!(heard.iter().any(|said| said == "noise: said it"), "{heard:?}");
        assert!(heard.iter().any(|said| said == "log: and this"), "{heard:?}");
        assert_eq!(heard.last().map(String::as_str), Some("gone: Some(3)"), "{heard:?}");
        assert!(took < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "its end was waited for for {took:?}");
    }

    /// An event of the engine as a word, for what the tests below look at.
    fn word_of(ev: &Ev) -> String {
        match ev {
            Ev::Gone(code) => format!("gone: {code:?}"),
            Ev::Noise(text) => format!("noise: {text}"),
            Ev::Log(text) => format!("log: {text}"),
            _ => "other".to_string(),
        }
    }

    /// (B1) The end of an agent that shut its output and lives on is told after a short wait, as it is told when it ends: nothing it
    /// could say can be heard any more, and a request that waits for its answer would wait for as long as it lives.
    #[cfg(unix)]
    #[test]
    fn an_agent_that_shut_its_output_and_lives_on_is_told_gone_within_moments_and_not_when_it_ends() {
        let (tx, rx) = mpsc::channel();
        // The shell shuts its standard output and then sleeps for half a minute, with its input open: it says nothing and ends in 30 s.
        let agent = start_agent(&words(&["sh", "-c", "exec 1>&-; sleep 30"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let began = Instant::now();
        let bound = crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30));
        let mut heard = Vec::new();
        while let Ok(ev) = rx.recv_timeout(bound) {
            heard.push(word_of(&ev));
            if matches!(ev, Ev::Gone(_)) {
                break;
            }
        }
        let took = began.elapsed();
        // The group of the agent that was started here is the test's own, and is ended.
        let _ = os_process::kill_hard_group(agent.pid);
        assert_eq!(heard.last().map(String::as_str), Some("gone: None"), "no end was told within {bound:?}: {heard:?}");
        assert!(took < bound, "its end was told after {took:?}");
    }

    /// (B1) It is told once: an agent that shut its output and then ended by itself, a moment after, is one end and not two.
    #[cfg(unix)]
    #[test]
    fn an_agent_that_shut_its_output_and_ended_a_moment_after_is_told_gone_once() {
        let (tx, rx) = mpsc::channel();
        let agent = start_agent(&words(&["sh", "-c", "exec 1>&-; sleep 1; exit 4"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        // Everything that is told in the time that the stand-in needs and that a late second end would need after it.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(8));
        let mut ends = Vec::new();
        while let Some(wait) = until.checked_duration_since(Instant::now()) {
            if let Ok(ev) = rx.recv_timeout(wait.min(crate::testkit::slack_for(Duration::from_millis(200))))
                && matches!(ev, Ev::Gone(_))
            {
                ends.push(word_of(&ev));
            }
        }
        let _ = os_process::kill_hard_group(agent.pid);
        assert_eq!(ends.len(), 1, "one end: {ends:?}");
        assert!(ends[0] == "gone: Some(4)" || ends[0] == "gone: None", "{ends:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_says_more_than_is_taken_up_is_not_read_further_until_it_is() {
        let (tx, rx) = mpsc::channel();
        let backlog = Arc::new(Backlog::new(1 << 20));
        // It says a line of a hundred bytes after another, for ever, as fast as they are read.
        let script = format!("yes {}", "x".repeat(99));
        let agent = start_agent(&words(&["sh", "-c", &script]), &std::env::temp_dir(), &tx, &backlog).unwrap();
        std::thread::sleep(Duration::from_millis(1000));
        // Nothing was taken up: what waits is what the bound lets through, and the reader stopped there.
        let waiting: usize = rx.try_iter().map(|ev| weight(&ev)).sum();
        let (held, most) = (backlog.queued(), 1 << 20);
        assert!(held >= most && held < most + 1024, "{held} bytes were let through, for a bound of {most}");
        assert_eq!(held, waiting, "what is counted is what waits");
        // It is read again when what waits is taken up.
        backlog.taken(&Ev::Noise("x".repeat(held)));
        let more = || backlog.queued();
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while Instant::now() < until && more() < most {
            std::thread::sleep(Duration::from_millis(20));
        }
        let said_again = more();
        // The group of the agent that was started here is the test's own, and is ended.
        let _ = os_process::kill_hard_group(agent.pid);
        assert!(said_again >= most, "it was not read again after what waited was taken up: {said_again}");
    }

    #[test]
    fn lines_are_read_as_text_whatever_the_bytes_and_one_that_is_too_long_is_cut_there() {
        let mut heard = Vec::new();
        each_line(&b"first\n\xff\xfe broken\nxxxxxxxxxxxxxxxxxxxx\nlast"[..], 10, |line, long| {
            heard.push((line, long));
            true
        });
        let said: Vec<(&str, bool)> = heard.iter().map(|(line, long)| (line.as_str(), *long)).collect();
        assert_eq!(said, [("first", false), ("\u{fffd}\u{fffd} broken", false), ("xxxxxxxxxx", true), ("last", false)]);
        // It stops where it is told to.
        let mut count = 0;
        each_line(&b"a\nb\nc\n"[..], 10, |_, _| {
            count += 1;
            count < 2
        });
        assert_eq!(count, 2);
    }

    #[test]
    fn a_line_that_was_too_long_is_talk_that_says_how_it_began_and_is_not_read_as_a_message() {
        let message = r#"{"jsonrpc":"2.0","method":"session/update"}"#;
        assert!(matches!(event_of(message.to_string(), false), Ev::Agent(_)));
        assert!(matches!(event_of("npm WARN deprecated".to_string(), false), Ev::Noise(text) if text == "npm WARN deprecated"));
        // The head of a message that was cut is not one, even if it reads as one.
        let Ev::Noise(said) = event_of(message.to_string(), true) else { panic!("it was read as a message") };
        assert!(said.starts_with(message) && said.contains("the rest of it is left out"), "{said}");
        let Ev::Noise(said) = event_of("x".repeat(100_000), true) else { panic!("it was read as a message") };
        assert!(said.chars().count() < 300, "{}", said.chars().count());
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_does_not_read_does_not_hold_up_what_is_said_to_it() {
        let (tx, _rx) = mpsc::channel();
        // It never reads: what is said is far more than a pipe holds.
        let agent = start_agent(&words(&["sh", "-c", "sleep 20"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let (said, over) = mpsc::channel();
        let to = agent.to.clone();
        std::thread::spawn(move || {
            for _ in 0..100 {
                let _ = to.send("x".repeat(100_000));
            }
            let _ = said.send(());
        });
        let waited = over.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5)));
        agent.retire();
        assert!(waited.is_ok(), "saying a line waited for the agent to read it");
    }

    /// What is said to an agent, with no thread that writes it, and a bound of its own: whatever is said waits.
    fn unwritten(most: usize) -> (Outbox, mpsc::Receiver<String>) {
        let (lines, written) = mpsc::channel();
        (Outbox { lines: Arc::new(lines), waiting: Arc::new(AtomicUsize::new(0)), most }, written)
    }

    #[test]
    fn what_waits_to_be_written_to_an_agent_is_counted_by_bytes_and_a_line_past_the_bound_is_given_back_whole() {
        let (to, written) = unwritten(1000);
        let line = "x".repeat(100);
        // Each costs its text and `PER_LINE`: the first six leave less than the bound waiting, the seventh is let through whole
        // (what waits is less than the bound when it is said), and the eighth finds the bound reached.
        for n in 1..=7 {
            assert_eq!(to.send(line.clone()), Ok(()), "line {n}");
        }
        assert_eq!(to.waiting(), 7 * (100 + PER_LINE));
        assert_eq!(to.send(line.clone()), Err(line.clone()));
        assert_eq!(to.send("another".to_string()), Err("another".to_string()));
        assert_eq!(to.waiting(), 7 * (100 + PER_LINE), "a line that was given back is not counted");
        assert_eq!(written.try_iter().count(), 7, "and is not queued");
        // A line larger than the bound is let through when nothing waits (a prompt with a picture), and then the bound is reached.
        let (to, _written) = unwritten(1000);
        assert_eq!(to.send("y".repeat(5000)), Ok(()));
        assert_eq!(to.send("next".to_string()), Err("next".to_string()));
    }

    #[test]
    fn what_the_readers_say_back_is_written_while_the_engine_holds_the_agent_and_does_not_keep_its_input_open_after() {
        let (to, written) = unwritten(1000);
        let replies = to.replies();
        let again = replies.clone();
        assert_eq!(replies.send("one".to_string()), Ok(()));
        assert_eq!(written.try_recv().as_deref(), Ok("one"));
        // The engine lets go of the agent: its input ends, though two readers still hold what they say through.
        drop(to);
        assert!(matches!(written.try_recv(), Err(mpsc::TryRecvError::Disconnected)), "what says back holds the input open");
        assert_eq!(again.send("late".to_string()), Err("late".to_string()));
    }

    #[test]
    fn a_line_that_was_not_written_is_told_to_the_engine_as_it_was_said_and_the_rest_is_not() {
        let (to, _written) = unwritten(1);
        let (tx, rx) = mpsc::channel();
        say(&to, "first".to_string(), &tx);
        say(&to, "second".to_string(), &tx);
        say(&to, "third".to_string(), &tx);
        let told: Vec<String> = rx.try_iter().map(|ev| format!("{ev:?}")).collect();
        assert_eq!(told, [r#"NotRead("second")"#, r#"NotRead("third")"#]);
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_never_reads_is_said_no_more_to_than_the_bound_and_the_saying_does_not_wait() {
        let (tx, _rx) = mpsc::channel();
        // It never reads: what is said is far more than a pipe holds, and than the bound.
        let agent = start_agent(&words(&["sh", "-c", "sleep 20"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let line = "x".repeat(100_000);
        let began = Instant::now();
        let (mut taken, mut refused_at) = (0, None);
        for n in 0..400 {
            match agent.to.send(line.clone()) {
                Ok(()) => taken += 1,
                Err(back) => {
                    assert_eq!(back, line, "the line is given back as it was said");
                    refused_at = Some(n);
                    break;
                }
            }
        }
        let took = began.elapsed();
        let waiting = agent.to.waiting();
        agent.retire();
        // The pipe holds a little; what the bound lets through is what waits when it is reached, and the line that crossed it.
        let cost = line.len() + PER_LINE;
        assert!(refused_at.is_some(), "400 lines of 100 KB were all taken, which is {} bytes", 400 * cost);
        assert!(waiting >= MOST_WAITING && waiting < MOST_WAITING + cost, "{waiting} bytes wait, for a bound of {MOST_WAITING}");
        assert_eq!(taken * cost, waiting, "what waits is what was taken, as nothing was read");
        assert!(took < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(20)), "saying waited for the agent: {took:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_reads_is_never_refused_however_much_is_said_to_it_over_time() {
        let (tx, _rx) = mpsc::channel();
        let agent = start_agent(&words(&["sh", "-c", "cat > /dev/null"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let line = "z".repeat(1 << 20);
        // Twice the bound, a line at a time, each once the one before it was written: what was written is no longer counted.
        for n in 0..40 {
            assert_eq!(agent.to.send(line.clone()), Ok(()), "line {n} was refused with {} waiting", agent.to.waiting());
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            while agent.to.waiting() > 0 && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(agent.to.waiting(), 0, "line {n} was not written");
        }
        agent.retire();
    }

    #[cfg(unix)]
    #[test]
    fn a_line_said_to_an_agent_whose_input_is_closed_is_given_back_and_not_counted() {
        let (tx, rx) = mpsc::channel();
        let agent = start_agent(&words(&["sh", "-c", "exit 0"]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        heard_until_gone(&rx);
        // The first line that is said finds the writer thread there, and ends it (the write fails: nobody reads); the next finds
        // nobody.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let mut back = None;
        while back.is_none() && Instant::now() < until {
            back = agent.to.send("hello".to_string()).err();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(back.as_deref(), Some("hello"));
        // What is given back is not counted as waiting (nothing is, when nobody is there to write it).
        let before = agent.to.waiting();
        assert_eq!(agent.to.send("again".to_string()), Err("again".to_string()));
        assert_eq!(agent.to.waiting(), before);
        agent.retire();
    }

    #[cfg(unix)]
    #[test]
    fn what_is_said_to_an_agent_reaches_it_a_line_at_a_time_in_order_and_ends_with_its_input() {
        let file = std::env::temp_dir().join(format!("cursio-said-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let (tx, _rx) = mpsc::channel();
        let script = format!("cat > '{}'", file.display());
        let agent = start_agent(&words(&["sh", "-c", &script]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        for line in ["one", r#"{"two":2}"#, "three"] {
            agent.to.send(line.to_string()).unwrap();
        }
        // Where the saying ends, its input ends: `cat` is done when what it was given is all there.
        let Agent { to, .. } = agent;
        drop(to);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let mut heard = String::new();
        while Instant::now() < until && !heard.ends_with("three\n") {
            std::thread::sleep(Duration::from_millis(20));
            heard = std::fs::read_to_string(&file).unwrap_or_default();
        }
        let _ = std::fs::remove_file(&file);
        assert_eq!(heard, "one\n{\"two\":2}\nthree\n");
    }

    // Stays on Unix: the child ignores `SIGTERM`, and a Windows program has no request to ignore (`terminate_group` ends at once what it cannot ask).
    #[cfg(unix)]
    #[test]
    fn what_an_agent_left_running_is_ended_with_it_even_when_it_ignores_the_request() {
        let (tx, rx) = mpsc::channel();
        // A child that ignores SIGTERM and says its number; the agent itself ends by it.
        let script = "(trap '' TERM; exec sh -c 'echo $$; exec sleep 30 >/dev/null 2>&1') & sleep 30";
        let agent = start_agent(&words(&["sh", "-c", script]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let child = loop {
            match rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
                Ok(Ev::Noise(line)) => break line.trim().parse::<i32>().expect("a number"),
                Ok(_) => {}
                Err(_) => panic!("the agent did not say its child"),
            }
        };
        let Agent { pid, to, .. } = agent;
        drop(to);
        end_group(pid, &rx);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until && os_process::is_alive(child) {
            std::thread::sleep(Duration::from_millis(20));
        }
        // The child is not left, whatever the test found.
        let alive = os_process::is_alive(child);
        let _ = os_process::kill_hard(child);
        assert!(!alive, "the child that ignores SIGTERM was left running");
    }

    // Stays on Unix: the agent ends at `SIGTERM` (`trap 'exit 0' TERM`) and its child ignores it, and a Windows program has no request to end at or to ignore.
    #[cfg(unix)]
    #[test]
    fn an_agent_that_is_let_go_of_takes_its_group_with_it_though_the_agent_itself_ended_at_the_request() {
        let (tx, rx) = mpsc::channel();
        // The agent ends at once when it is asked to (and is waited for then); its child ignores the request and says its number.
        let script = "trap 'exit 0' TERM; (trap '' TERM; exec sh -c 'echo $$; exec sleep 30 >/dev/null 2>&1') & wait";
        let agent = start_agent(&words(&["sh", "-c", script]), &std::env::temp_dir(), &tx, &roomy()).unwrap();
        let child = loop {
            match rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
                Ok(Ev::Noise(line)) => break line.trim().parse::<i32>().expect("a number"),
                Ok(_) => {}
                Err(_) => panic!("the agent did not say its child"),
            }
        };
        let began = Instant::now();
        agent.retire();
        // `retire` kills what is left two seconds after it asks: the child is gone soon after, and not before.
        let until = began + Duration::from_secs(8);
        while Instant::now() < until && os_process::is_alive(child) {
            std::thread::sleep(Duration::from_millis(20));
        }
        // The child is not left, whatever the test found.
        let alive = os_process::is_alive(child);
        let _ = os_process::kill_hard(child);
        assert!(!alive, "the child that ignores SIGTERM was left running after its agent was let go of, ended by the request");
    }

    #[test]
    fn the_last_sign_of_the_person_is_the_later_of_the_beginning_and_when_the_terminal_was_last_read() {
        let began = Instant::now();
        let at = |secs: u64| began + Duration::from_secs(secs);
        // Nothing is known of the terminal: the beginning is the last there is.
        assert_eq!(last_sign(began, at(500), None), began);
        // It was last read from 100 seconds before the 500th: that is the 400th.
        assert_eq!(last_sign(began, at(500), Some(Duration::from_secs(100))), at(400));
        assert_eq!(last_sign(began, at(500), Some(Duration::ZERO)), at(500));
        // Before the sign-in began is no sign of it, and an age that no clock goes back to is nothing.
        assert_eq!(last_sign(began, at(500), Some(Duration::from_secs(900))), began);
        assert_eq!(last_sign(began, at(500), Some(Duration::MAX)), began);
    }

    #[cfg(unix)]
    #[test]
    fn a_sign_in_with_no_sign_of_the_person_is_ended_when_the_time_is_over_and_says_so() {
        let pid_file = std::env::temp_dir().join(format!("cursio-login-pid-{}", std::process::id()));
        let _ = std::fs::remove_file(&pid_file);
        // The sign-in says its number and waits for a minute; the terminal is never read from.
        let program = words(&["sh", "-c", &format!("echo $$ > '{}'; exec sleep 60", pid_file.display())]);
        let began = Instant::now();
        let result = run_login_within(&program, None, &std::env::temp_dir(), &[], &[], Duration::from_secs(1), &mut || None);
        let took = began.elapsed();
        assert_eq!(result, Err("no sign of the sign-in for 1 second; run it again".to_string()));
        assert!(
            took >= Duration::from_secs(1) && took < crate::testkit::slack_below(Duration::from_secs(30), Duration::from_secs(60)),
            "it was waited for {took:?}"
        );
        // It is ended, and is not left running with the terminal.
        let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        let _ = std::fs::remove_file(&pid_file);
        assert!(!os_process::is_alive(pid), "the sign-in is still running");
    }

    #[cfg(unix)]
    #[test]
    fn a_way_that_names_its_own_program_runs_that_program_and_not_the_line_the_agent_is_started_with() {
        // The agent is started with a line that signs no one in: `sh -c 'exit 9' start` ends with 9 whatever is added after it. A way that names a program of
        // its own (OpenCode 1.19.0 says `opencode auth login` where the agent is started as `opencode acp`) is that program with its arguments, and none of the line.
        let here = std::env::temp_dir();
        let start = words(&["sh", "-c", "exit 9", "start"]);
        let own = words(&["-c", r#"test "$1" = login"#, "way", "login"]);
        let ended = |program: Option<&str>, line: &[String], args: &[String]| run_login_within(line, program, &here, args, &[], Duration::from_secs(60), &mut || None);
        assert_eq!(ended(Some("sh"), &start, &own), Ok(()), "the program of the way is run with the way's arguments");
        // The same arguments of a way that names no program come after the start line, which is what it was: they are that line's own words, and it ends with 9.
        assert_eq!(ended(None, &start, &own), Err("it ended with exit code 9".to_string()));
        // The program of the way is looked for as any program is and said where it is not there; and it needs no start line to stand after.
        assert_eq!(ended(Some("/nonexistent/opencode"), &start, &[]), Err("cannot run /nonexistent/opencode: it is not there".to_string()));
        assert_eq!(ended(Some("sh"), &[], &words(&["-c", "exit 0"])), Ok(()));
    }

    #[cfg(unix)]
    #[test]
    fn a_sign_in_that_the_person_is_at_is_not_ended_however_long_it_takes() {
        // The terminal was read from just now, whenever it is looked at: two seconds are four times the time that there is.
        let result = run_login_within(&words(&["sh", "-c", "sleep 2"]), None, &std::env::temp_dir(), &[], &[], Duration::from_millis(500), &mut || Some(Duration::ZERO));
        assert_eq!(result, Ok(()));
    }

    #[cfg(unix)]
    #[test]
    fn the_time_for_a_sign_in_is_counted_from_the_last_sign_of_the_person_and_not_from_the_beginning() {
        // Without the person it would be ended at 3 seconds. The person is there at 2 seconds, which moves that to 5: the sign-in that
        // is done at 4 is done in time.
        let began = Instant::now();
        let mut typed = || began.elapsed().checked_sub(Duration::from_secs(2));
        let result = run_login_within(&words(&["sh", "-c", "sleep 4"]), None, &std::env::temp_dir(), &[], &[], Duration::from_secs(3), &mut typed);
        assert_eq!(result, Ok(()));
        // How a sign-in that ends by itself, or by a signal, is told is as it was (a signal is what Ctrl-C at the terminal is).
        let ended = |script: &str| run_login_within(&words(&["sh", "-c", script]), None, &std::env::temp_dir(), &[], &[], Duration::from_secs(60), &mut || None);
        assert_eq!(ended("exit 3"), Err("it ended with exit code 3".to_string()));
        assert_eq!(ended("kill -TERM $$"), Err("it was ended by signal 15 (terminate)".to_string()));
    }

    /// What the system keeps of when a terminal was read from is what the person typed there: a program took it up.
    #[cfg(target_os = "macos")]
    #[test]
    fn what_the_person_types_at_a_terminal_is_when_a_program_last_read_from_it() {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: the out-pointers are valid; no name, modes or size are asked for.
        let made = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        if made != 0 {
            eprintln!("SKIPPED: this program is not given a pseudo terminal here");
            return;
        }
        // A terminal that nobody has read from is as old as it is.
        std::thread::sleep(Duration::from_millis(1300));
        let quiet = typed_ago(slave);
        // The person types, and a program takes it up.
        let mut taken = [0_u8; 8];
        // SAFETY: both descriptors are open and are ours; the buffers are as long as they are said to be.
        unsafe {
            libc::write(master, b"x\n".as_ptr().cast(), 2);
            libc::read(slave, taken.as_mut_ptr().cast(), taken.len());
        }
        let after = typed_ago(slave);
        // SAFETY: both were opened above and nothing else has them.
        unsafe {
            libc::close(master);
            libc::close(slave);
        }
        assert!(quiet.is_some_and(|ago| ago >= Duration::from_secs(1)), "{quiet:?}");
        assert!(after.is_some_and(|ago| ago < Duration::from_millis(1000)), "{after:?}");
        // What is not a descriptor has none.
        assert_eq!(typed_ago(-1), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_program_is_run_in_the_folder_of_the_chat() {
        let folder = crate::os_fs::canonical(std::env::temp_dir()).unwrap();
        let program = words(&["sh", "-c", &format!(r#"test "$(pwd -P)" = '{}'"#, folder.display())]);
        assert_eq!(run_login(&program, None, &folder, &[], &[]), Ok(()));
        assert_eq!(run_login(&program, None, Path::new("/"), &[], &[]), Err("it ended with exit code 1".to_string()));
    }

    #[test]
    fn active_account_profile_env_is_injected_for_agent_unless_already_set() {
        let base = std::env::temp_dir().join(format!("cursio-acp-acct-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let now = 1_760_000_000;
        crate::accounts::add_in(&base, crate::sessions::Product::Claude, "work", now).unwrap();
        crate::accounts::add_in(&base, crate::sessions::Product::Omp, "team", now).unwrap();

        // b79: the test calls the function that `start_agent_in` calls (it was a copy of its lines, and `now` is not asked of the store any more).
        let claude_cmd = words(&["claude-agent-acp"]);
        assert_eq!(
            account_env_in(&base, &claude_cmd, &|_| false, &base),
            Some(("CLAUDE_CONFIG_DIR", base.join("claude").join("work")))
        );
        assert_eq!(
            account_env_in(&base, &claude_cmd, &|name| name == "CLAUDE_CONFIG_DIR", &base),
            None
        );

        let omp_cmd = words(&["omp", "--mode", "rpc"]);
        assert_eq!(
            account_env_in(&base, &omp_cmd, &|_| false, &base),
            Some(("PI_CODING_AGENT_DIR", base.join("omp").join("team")))
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    /// (b219) An account is the environment that a process is given when it is STARTED. A switch is seen by the agent that starts after it
    /// and never by one that runs, which is why `Switch account` starts the agent again (`Workspace::carry_on_in_place`) and no longer says
    /// the failed turn again to the process that hit the limit: that one went on as the old account. The program is named as the adapter
    /// of Claude Code, which is what gives it an account, and says which one it has when it begins and at every line it is told.
    #[cfg(unix)]
    #[test]
    fn a_running_agent_keeps_the_account_it_began_with_and_the_one_that_starts_after_a_switch_takes_the_new_one() {
        if std::env::var_os("CLAUDE_CONFIG_DIR").is_some() {
            // The variable of the person wins over a profile (`start_agent_mode`): what is looked at here is the profile's.
            return;
        }
        let base = crate::testkit::scratch::fresh("acp-account");
        let store = base.join("accounts");
        let _store = crate::accounts::accounts_dir_for_test(&store);
        let (now, claude) = (1_760_000_000, crate::sessions::Product::Claude);
        crate::accounts::add_in(&store, claude, "alpha", now).unwrap();
        crate::accounts::add_in(&store, claude, "beta", now).unwrap();
        crate::accounts::use_profile_in(&store, claude, "alpha", now).unwrap();
        let (alpha, beta) = (store.join("claude").join("alpha"), store.join("claude").join("beta"));

        let log = base.join("says.log");
        let program = base.join("claude-agent-acp");
        let staged = base.join("claude-agent-acp.staged");
        let script = format!(
            "#!/bin/sh\necho \"began $CLAUDE_CONFIG_DIR\" >> '{log}'\nwhile read line; do echo \"told $CLAUDE_CONFIG_DIR\" >> '{log}'; done\n",
            log = log.display()
        );
        std::fs::write(&staged, script).unwrap();
        crate::os_fs::set_mode(&staged, 0o755).unwrap();
        std::fs::rename(&staged, &program).unwrap();
        // What the program has written, once at least `count` lines of it are there.
        let says = |count: usize| -> Vec<String> {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
            loop {
                let lines: Vec<String> = std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect();
                if lines.len() >= count || Instant::now() > until {
                    return lines;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        };

        let (tx, _rx) = mpsc::channel();
        let command = words(&[program.to_str().unwrap()]);
        let first = start_agent(&command, &base, &tx, &roomy()).unwrap();
        assert_eq!(says(1), [format!("began {}", alpha.display())], "the agent that began as the account in use has its folder");
        // The switch: the store says beta now. The agent that runs has been told nothing of it, and is told a line: it is alpha still.
        crate::accounts::use_profile_in(&store, claude, "beta", now).unwrap();
        first.to.send("a line, as a failed turn said again is".to_string()).unwrap();
        assert_eq!(
            says(2),
            [format!("began {}", alpha.display()), format!("told {}", alpha.display())],
            "a process keeps what it was given: saying the turn again to it runs it as the old account"
        );
        // The agent that is started after the switch has the new one.
        let second = start_agent(&command, &base, &tx, &roomy()).unwrap();
        let lines = says(3);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(lines[2], format!("began {}", beta.display()), "{lines:?}");
        // The old one is let go of: its group is gone, which is what lets the new one take its place.
        let gone = |pid: i32| {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            while os_process::is_group_alive(pid) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            !os_process::is_group_alive(pid)
        };
        let (old, new) = (first.pid, second.pid);
        first.retire();
        assert!(gone(old), "the group of the old agent is gone after it was let go of");
        second.retire();
        assert!(gone(new));
    }
}
