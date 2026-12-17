//! The pseudo-console of Windows (ConPTY) for a pane (Windows milestone M4, `build175`).
//!
//! A pane on macOS and Linux is a shell on a pseudo-terminal, and the server reads it and types into it through one `File` (`pty`). Windows has
//! no such file. A program there writes to a CONSOLE, and the console is made for it by `conhost`: `CreatePseudoConsole` is given two pipes (the
//! one that the program's keys come in at, the one that its screen goes out at) and makes a console on them; a program started with that console
//! (`CreateProcessW` with an attribute list that names it) prints into the output pipe as the terminal's own bytes (VT sequences), and what is
//! written into the input pipe is what its keyboard sent. This file is that, and `os_pty::WinPtyHandle` is its name for the rest of the program.
//!
//! What is here for every system (and run by the unit tests of every system) is plain Rust that has nothing to do with Windows: how a command
//! line is written (`command_line`), how an environment is handed over (`environment_block`), the queue that the output of a pane waits in until
//! the server reads it (`Output`), how long the last of a program's output is waited for after it ends (`settle`), and the way a console is
//! closed without the caller ever waiting for it (`close_apart`). What is in `win` is the calls themselves, and is only built on Windows.
//!
//! The words of a command reach a program as the line of ONE string that `CreateProcessW` takes (`launch_line`: `command_line` for a program, and for a batch file, which Windows starts through `cmd`,
//! a spelling that `cmd` and the C runtime read the same way, so that a word is never a command of `cmd`; `launch` says why, and `args_tests` starts a stand-in that writes the words it was given).
//!
//! The one thing that this is built around, because every ConPTY program learns it the hard way: before Windows 11 24H2 `ClosePseudoConsole`
//! does not return until the output pipe has been read to its end, so a console that is closed while nobody reads it (the program printed a
//! page and its pane was closed) hangs the program that closes it, for ever (the lesson of `alacritty_terminal`'s `conpty.rs`, which says it
//! in a comment at its `Drop`). Here nothing waits for it: the output of a console is read at once by a thread of its own into `Output`
//! (a reader that is slow makes the program wait, as a Unix pipe does, up to `MOST_KEPT`), a close first makes `Output` throw away what comes
//! (`Output::discard`) so that the reader cannot be held up, and then calls `ClosePseudoConsole` on a thread of its own (`close_apart`).
//!
//! What a console says of itself when it starts is `ESC [ ? 9001 h` (it asks to be typed to in the win32 input mode, a record for each key) and
//! `ESC [ ? 1004 h` (it asks to be told when the pane gains or loses focus). A pane takes the second, as the emulator's own mode, and does not answer
//! the first: the keys it writes are VT, and the console reads VT as keys whole (`keys_tests` writes every key of `cursio keys`, and the ones with
//! Control and Shift held, to a program that asked for VT input, and reads back the bytes that were written). What VT cannot spell the console may lose: Shift+Enter as the kitty
//! keyboard types it (`ESC [ 13 ; 2 u`) is read as it is by a program that reads VT bytes, and a program that reads key records (`ReadConsoleInputW`) is given no record for it,
//! while the win32 input form of the key (`ESC [ 16 ; 42 ; 0 ; 1 ; 16 ; 1 _` and the three after it) is understood by the console, though the pane never answered its `ESC [ ? 9001 h`,
//! and gives that program the key with Shift held (`matrix_tests`).
//!
//! What a pane writes into the console's input is taken whole and in order, whatever it is: a line of a hundred thousand letters, the three ends of a
//! line, Cyrillic, an emoji, a megabyte (`typing_tests` writes each to a program that reads 16-bit units and compares what it read). The console takes
//! it at about a megabyte a second and keeps what no program reads, without a bound, so a megabyte holds the one thread that writes (`server::write_pane`)
//! for about a second and holds no other: the window's side only hands bytes to the queue of that thread, a new size and the end of a pane do not wait
//! for it, and the end of the pane lets it go. A Ctrl-C written behind a paste that nobody read is read after it, and ends the program.
//!
//! What the console does not keep is an operating system command: the keys it reads are letters it knows, and a command is thrown away whole. A Thread is
//! answered by the window with such a command (`ESC ] 7701 ; json BEL`), so on Windows the server writes it as a key for each letter in the win32 input mode, which the
//! console keeps (`frames`; `console_keys_tests` writes frames to a program that reads keys and compares what it read). What goes the other way, the frames that a
//! Thread says on its screen (`ESC ] 7700 ; ...`), come out of the console whole (`passthrough_tests`).
//! So do the reports of an agent that tells how it is (`ESC ] 777 ; notify ; warp://cli-agent ; json BEL`), which the files of pi and of OpenCode write to standard output where there is no `/dev/tty`:
//! the files themselves are run on a console, and the reader of a pane hears what comes (`state_reports_tests`).
//!
//! A console that is resized (`ResizePseudoConsole`, which `pty::set_size` calls) paints its screen again from the first row, every row cleared to its end:
//! the rows it had, and empty ones below if it is taller, for it keeps no history. A grid that showed the last lines of its history in the new rows would have
//! them painted over, so a grid is resized by `os_pty::resize_grid`, which leaves the lines that scrolled off where they are. The console takes its size when it
//! reads the signal, not when the call returns: what a program prints right after (the echo of a key) is in the rows that it paints and the grid has not seen it, so
//! a pane resized while its program prints can lose a line at the top of its screen (a key typed at once lost one in 12 of 46 runs of four resizes, and none
//! in 50 runs that waited for the painting, as `display_tests` does). A shell that reads its keys through the console (the bash of Git for Windows) takes a new size when it next reads a
//! key and loses that key, at once or long after the size, in about one line in three: a pane writes the Shift key behind each new size, which is the one that is lost (`frames::SIZE_TAKEN`).
//! Colours of 16, 256 and 24 bits, bold and underline, box drawing, wide characters, a variation selector and a combining mark come out of the console as the grid takes them (`display_tests`).
//!
//! The flags that `CreatePseudoConsole` is given are none: `win::open_console` passes 0, as `alacritty_terminal` 0.26 does. Of the four that the call takes only
//! `PSEUDOCONSOLE_INHERIT_CURSOR` (1) is written in anything that is here to read (`consoleapi.h` of the Windows SDK 10.0.26100.0, the `windows-sys` and `windows` crates);
//! the other three, `PSEUDOCONSOLE_RESIZE_QUIRK` (2), `PSEUDOCONSOLE_WIN32_INPUT_MODE` (4) and `PSEUDOCONSOLE_PASSTHROUGH_MODE` (8), are the Windows Terminal's, and nothing here
//! can check their values. They were tried on Windows 11 build 26200, each in its turn in place of the 0 (the flag was read from the environment for the run, and that was taken out
//! again), with `matrix_tests`: the table of what the console passes on and what it answers is the same with each of them, so none of them makes the console ask the terminal what it
//! answers itself (the mode 2026 query, the device attributes, the cursor place), and none ends the lost line: a program that prints three hundred numbered lines while its pane is
//! resized four times lost one or two of them in 12 of 50 runs with no flag and in 9, 12 and 18 of 40 with the passthrough, the win32 input mode and the quirk, a spread that a
//! slow minute of the machine makes as well. The numbers that were missing were always about 22 to 32 or about 80 to 93, and a line was never said twice. `display_tests` were not
//! run with a flag, since no flag is worth taking. Whether a build newer than this one takes any of them is a run of `matrix_tests` with the 0 of `open_console` changed.
//!
//! Pictures (the last rows of `matrix_tests`, with the flags at 0 and again at 8: the same): the console hands the terminal the OSC 1337 of iTerm2 whole and drops the APC of the kitty
//! graphics protocol and the DCS of a sixel, so a program that prints the first (`wezterm imgcat`, `chafa -f iterm`) shows a picture in a pane and one that prints the others (`icat`,
//! `chafa -f kitty`, `chafa -f sixels`) shows nothing; the question that such a program asks first (the kitty query) does not reach the terminal either, though the answer, typed, reaches
//! the program. A flag of 1, tried to see that a flag does reach the call, held the program back until the terminal told where its cursor is. What the console of this Windows drops is not
//! this program's to mend. The Windows Terminal that was looked at (1.25.3131.0, the one of the Store) has an `OpenConsole.exe` in its folder and no `conpty.dll`, so there was no ConPTY of its
//! own that a program could load, and none was tried.

#[cfg(any(windows, test))]
use std::collections::VecDeque;
#[cfg(any(windows, test))]
use std::ffi::OsStr;
#[cfg(any(windows, test))]
use std::sync::{Condvar, Mutex, MutexGuard};
#[cfg(any(windows, test))]
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{probe, probe_job, spawn, Process, WinPtyHandle};
/// The job that holds a pane's programs is the one that holds any group of programs that a caller keeps to itself (`os_process::guard_group`).
#[cfg(windows)]
pub(crate) use win::{assign_to_job, job_pids, job_runs, let_go_of_job, make_job, terminate_job};
#[cfg(any(windows, test))]
pub(crate) mod frames;
#[cfg(any(windows, test))]
mod launch;

#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
mod win_tests;
#[cfg(all(test, windows))]
pub(crate) mod screen;
#[cfg(all(test, windows))]
mod passthrough_tests;
#[cfg(all(test, windows))]
mod state_reports_tests;
#[cfg(all(test, windows))]
mod title_tests;
#[cfg(all(test, windows))]
mod keys_tests;
#[cfg(all(test, windows))]
mod console_keys_tests;
#[cfg(all(test, windows))]
mod procinfo_tests;
#[cfg(all(test, windows))]
mod typing_tests;
// What a program is given when a pane starts it: its words as arguments, the folder it works in, its code, and the starts that cannot be made.
#[cfg(all(test, windows))]
mod args_tests;
#[cfg(all(test, windows))]
mod display_tests;
#[cfg(all(test, windows))]
mod matrix_tests;
#[cfg(all(test, windows))]
mod resize_loss_tests;
// A right-aligned prompt and a table of box drawing in true colour, on a console that is resized (the grid's half of what a shell draws).
#[cfg(all(test, windows))]
mod right_prompt_tests;
#[cfg(all(test, windows))]
mod leak_tests;
// Programs that misbehave the way a terminal meets them (a flood, a reader that is held up, a window pulled about, a line of megabytes, the code pages of a Russian Windows).
#[cfg(all(test, windows))]
mod hunt_tests;

/// A lock that a thread that has died holds is used all the same: the queue is only ever left in a state that is whole.
#[cfg(any(windows, test))]
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// One argument of a command line, written as the C library of Windows reads it back (`CommandLineToArgvW`): a quote is kept by a backslash, and
/// the backslashes in front of a quote (or of the closing one) are doubled, which are the only ones that count. An argument that has nothing to
/// quote is written as it is, and an empty one is `""`.
#[cfg(any(windows, test))]
pub(crate) fn quote_argument(argument: &str, into: &mut String) {
    if !argument.is_empty() && !argument.contains([' ', '\t', '\n', '\u{b}', '"']) {
        into.push_str(argument);
        return;
    }
    into.push('"');
    let mut backslashes = 0;
    for letter in argument.chars() {
        match letter {
            '\\' => backslashes += 1,
            '"' => {
                into.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                into.push('"');
                backslashes = 0;
            }
            other => {
                into.extend(std::iter::repeat_n('\\', backslashes));
                into.push(other);
                backslashes = 0;
            }
        }
    }
    into.extend(std::iter::repeat_n('\\', backslashes * 2));
    into.push('"');
}

/// The command line of a program and its arguments, the one string that `CreateProcessW` takes: the program first, each word quoted as
/// `quote_argument` says.
#[cfg(any(windows, test))]
pub(crate) fn command_line(program: &str, arguments: &[String]) -> String {
    let mut line = String::new();
    quote_argument(program, &mut line);
    for argument in arguments {
        line.push(' ');
        quote_argument(argument, &mut line);
    }
    line
}

/// The 16-bit units of a string as Windows has them: what the system's own names are made of (an unpaired half of a pair stays, on Windows).
#[cfg(any(windows, test))]
pub(crate) fn wide(text: &OsStr) -> Vec<u16> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt as _;
        text.encode_wide().collect()
    }
    #[cfg(not(windows))]
    {
        text.to_string_lossy().encode_utf16().collect()
    }
}

/// The folders and variables of a program as one block of text, in the form that `CreateProcessW` takes with `CREATE_UNICODE_ENVIRONMENT`:
/// `NAME=value` and a NUL for each, then one more NUL. Windows compares names without regard to case, so a name that comes twice (whatever the
/// case) is there once and the LAST one wins, and the block is sorted by name without regard to case, as the system documents it must be (a
/// program that walks an unsorted block can miss a variable). A name starts at its first character, even when that is `=` (`=C:` is the folder
/// that a drive is at), and an empty value is a variable that is there.
#[cfg(any(windows, test))]
pub(crate) fn environment_block(variables: &[(Vec<u16>, Vec<u16>)]) -> Vec<u16> {
    fn folded(name: &[u16]) -> String {
        String::from_utf16_lossy(name).to_uppercase()
    }
    type Variable = (Vec<u16>, Vec<u16>);
    let mut kept: Vec<(String, &Variable)> = Vec::new();
    for pair in variables {
        let key = folded(&pair.0);
        match kept.iter_mut().find(|(have, _)| *have == key) {
            Some(slot) => slot.1 = pair,
            None => kept.push((key, pair)),
        }
    }
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    let mut block = Vec::new();
    for (_, (name, value)) in kept {
        block.extend_from_slice(name);
        block.push(u16::from(b'='));
        block.extend_from_slice(value);
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

/// The size of a console that `CreatePseudoConsole` accepts: columns and rows are each at least 1, and at most what a signed 16-bit number holds.
#[cfg(any(windows, test))]
pub(crate) fn console_size(cols: u16, rows: u16) -> (i16, i16) {
    (cols.clamp(1, i16::MAX as u16) as i16, rows.clamp(1, i16::MAX as u16) as i16)
}

/// The most that `Output` keeps for a reader that does not come: a program that prints more than this waits (its pipe fills), as it does on a
/// Unix when nobody reads its terminal.
#[cfg(any(windows, test))]
pub(crate) const MOST_KEPT: usize = 4 * 1024 * 1024;

/// What `Output` has seen so far: when the last bytes came, and whether the program's screen has ended (and, for a test, how many bytes came).
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    #[cfg(test)]
    pub total: u64,
    pub last: Option<Instant>,
    pub ended: bool,
}

#[cfg(any(windows, test))]
#[derive(Default)]
struct OutputState {
    chunks: VecDeque<Vec<u8>>,
    /// How much of the first chunk has been read.
    taken: usize,
    /// How many bytes are waiting.
    kept: usize,
    ended: bool,
    discarding: bool,
    #[cfg(test)]
    total: u64,
    last: Option<Instant>,
}

/// The screen of a pane on its way to the server: the thread that reads the console's output pipe puts what it reads here (`push`), and the
/// reader of the pane takes it (`read`), so that the pipe is read whether the server is ready or not.
#[cfg(any(windows, test))]
pub(crate) struct Output {
    state: Mutex<OutputState>,
    /// Told when bytes come or the screen ends: the readers wait on it.
    arrived: Condvar,
    /// Told when room is made or bytes are being thrown away: the thread that fills the queue waits on it.
    room: Condvar,
}

#[cfg(any(windows, test))]
impl Output {
    pub fn new() -> Output {
        Output { state: Mutex::new(OutputState::default()), arrived: Condvar::new(), room: Condvar::new() }
    }

    /// An output that has ended before it began: what a pane has when no program runs in it (a test's stand-in for `/dev/null`).
    #[cfg(test)]
    pub fn ended() -> Output {
        let output = Output::new();
        output.end();
        output
    }

    /// Puts bytes in the queue. A queue that is full (`MOST_KEPT`) holds the caller until a reader makes room, or until the queue is told to
    /// throw away what comes (`discard`), which is what makes a close that waits for the pipe to be read possible: the reading never stops.
    pub fn push(&self, bytes: &[u8]) {
        let mut state = lock(&self.state);
        while state.kept >= MOST_KEPT && !state.discarding && !state.ended {
            state = self.room.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        #[cfg(test)]
        {
            state.total += bytes.len() as u64;
        }
        state.last = Some(Instant::now());
        if state.discarding || state.ended {
            return;
        }
        state.kept += bytes.len();
        state.chunks.push_back(bytes.to_vec());
        self.arrived.notify_all();
    }

    /// The program's screen has ended: what is waiting is still read, and then every read says so (zero bytes).
    pub fn end(&self) {
        let mut state = lock(&self.state);
        state.ended = true;
        self.arrived.notify_all();
        self.room.notify_all();
    }

    /// Throws away what is waiting and what comes: the console is going, and no one will read it.
    pub fn discard(&self) {
        let mut state = lock(&self.state);
        state.discarding = true;
        state.chunks.clear();
        state.taken = 0;
        state.kept = 0;
        self.arrived.notify_all();
        self.room.notify_all();
    }

    /// Takes what is waiting, up to the room in `buffer`. It gives `Some(count)`, and a count of zero is the end of the screen. With a `wait`
    /// that runs out first it gives `None`; with none it waits for as long as it takes.
    pub fn read(&self, buffer: &mut [u8], wait: Option<Duration>) -> Option<usize> {
        if buffer.is_empty() {
            return Some(0);
        }
        let deadline = wait.map(|wait| Instant::now() + wait);
        let mut state = lock(&self.state);
        loop {
            if state.kept > 0 {
                // Through the guard once, so that the queue and the counts can be borrowed apart.
                let queue = &mut *state;
                let mut filled = 0;
                while filled < buffer.len() {
                    let taken = queue.taken;
                    let Some(front) = queue.chunks.front() else { break };
                    let count = (front.len() - taken).min(buffer.len() - filled);
                    buffer[filled..filled + count].copy_from_slice(&front[taken..taken + count]);
                    filled += count;
                    queue.kept -= count;
                    if taken + count == front.len() {
                        queue.chunks.pop_front();
                        queue.taken = 0;
                    } else {
                        queue.taken = taken + count;
                    }
                }
                self.room.notify_all();
                return Some(filled);
            }
            if state.ended || state.discarding {
                return Some(0);
            }
            match deadline {
                None => state = self.arrived.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner()),
                Some(at) => {
                    let now = Instant::now();
                    if now >= at {
                        return None;
                    }
                    state = self.arrived.wait_timeout(state, at - now).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
                }
            }
        }
    }

    pub fn seen(&self) -> Seen {
        let state = lock(&self.state);
        Seen {
            #[cfg(test)]
            total: state.total,
            last: state.last,
            ended: state.ended,
        }
    }
}

/// Waits for the last of a program's output to come, once the program has ended: until nothing has come for `quiet`, or `most` has passed
/// since the call, or the screen has ended. A program that has exited has printed what it printed, but the console host may still be handing
/// it over, and a console that is closed at once can lose the end of it.
#[cfg(any(windows, test))]
pub(crate) fn settle(output: &Output, quiet: Duration, most: Duration) {
    let began = Instant::now();
    loop {
        let seen = output.seen();
        let since = seen.last.map_or_else(|| began.elapsed(), |at| at.elapsed());
        if seen.ended || since >= quiet || began.elapsed() >= most {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until the program has begun to print and has then been quiet for `quiet`, but at most `limit` (or until the screen has ended): which
/// is when a shell has drawn its prompt and waits for a line. A console has no echo flag to look at, as a Unix terminal has.
#[cfg(any(windows, test))]
pub(crate) fn wait_for_first_output(output: &Output, quiet: Duration, limit: Duration) {
    let began = Instant::now();
    loop {
        let seen = output.seen();
        if seen.ended || seen.last.is_some_and(|at| at.elapsed() >= quiet) || began.elapsed() >= limit {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Runs `close` on a thread of its own and returns at once, whatever `close` waits for. (If no thread can be had the close is not made: a
/// handle that stays open is a smaller harm than the caller that waits for ever.)
#[cfg(any(windows, test))]
pub(crate) fn close_apart(name: &str, close: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.to_string()).spawn(close);
}
