//! The terminal of a program that has a screen of its own to run: keys as they
//! are pressed, a line to edit, and a list to choose from. What `cursio acp`
//! shows its conversation on; it knows nothing of what is said in it.
//!
//! On a Unix the terminal is a descriptor that is changed with `termios`. On Windows it is the console, changed with `SetConsoleMode` (`console`): its
//! keys are asked for as VT input, so that what a program reads of them is the bytes that a Unix terminal sends and the one `Decoder` below reads both.

#[cfg(any(windows, test))]
mod console;
#[cfg(windows)]
pub use console::{Heard, Keys};

#[cfg(unix)]
use std::sync::OnceLock;
#[cfg(any(not(windows), test))]
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};

use unicode_width::UnicodeWidthChar;

/// How the terminal was before the keys were made raw, for a signal handler
/// to be able to put it back.
#[cfg(unix)]
static BEFORE: OnceLock<(i32, libc::termios)> = OnceLock::new();

/// Whether the terminal is known to be gone: the other side of it is closed, which is what a hang-up says and what the end of the
/// keys says. Nothing is asked of a terminal after that, and there is nothing to put back on it. The kernel of macOS 26.5.1 went
/// down four times (a pointer-authentication failure in its EndpointSecurity driver, always with `tcsetattr` as the call, made by the
/// hang-up handler of `cursio acp`) when a pane's terminal was closed at the very time that the program on it put the terminal back.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
static GONE: AtomicBool = AtomicBool::new(false);

/// What a binary that does not ask a terminal that is gone anything has in it, for the e2e runner to look for before it lets an older one
/// start the programs of panes on a Mac whose kernel went down (the runner refuses a binary without it there).
pub const TTY_SAFE: &str = "cursio-tty-safe-1";

/// Says that the terminal is gone, so that it is not asked anything from now on. Safe to call from a signal handler.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub fn gone() {
    GONE.store(true, Ordering::SeqCst);
}

#[cfg(any(not(windows), test))]
#[cfg(unix)]
fn is_gone() -> bool {
    GONE.load(Ordering::SeqCst)
}

/// Puts the terminal back as it was, if it was changed and is still there. Safe to call from a
/// signal handler.
#[cfg(unix)]
pub fn restore_now() {
    if is_gone() {
        return;
    }
    if let Some((fd, saved)) = BEFORE.get() {
        // SAFETY: tcsetattr is async-signal-safe, and `saved` is not written
        // after it is set.
        unsafe {
            libc::tcsetattr(*fd, libc::TCSANOW, saved);
        }
    }
}

/// Puts the console back as it was when its keys were made raw last, if they were: what a program that was run at the console may have changed is undone
/// (a sign-in that was run there), and the keys are made raw again by `Raw::on`.
#[cfg(windows)]
pub fn restore_now() {
    console::restore_now();
}

/// The terminal's keys, raw: no echo, no line at a time, and Control-C is a
/// key like another. Put back as it was when this goes.
#[cfg(unix)]
pub struct Raw {
    fd: i32,
    saved: libc::termios,
}

/// The console's keys, raw as on a Unix terminal: no echo, no line at a time, Control-C a key like another, and VT input, so that a key that has a VT form
/// is read as its letters. The screen is asked to take escapes. Put back as it was when this goes.
#[cfg(windows)]
pub struct Raw {
    saved: console::Saved,
}

#[cfg(unix)]
impl Raw {
    /// `None` when the descriptor is not a terminal.
    pub fn on(fd: i32) -> Option<Raw> {
        // SAFETY: plain termios calls on a descriptor that is only read from
        // and written to by this process.
        unsafe {
            if libc::isatty(fd) == 0 {
                return None;
            }
            let mut mode: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd, &mut mode) != 0 {
                return None;
            }
            let saved = mode;
            mode.c_iflag &= !(libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON);
            // What is written still has its newlines turned into line ends.
            mode.c_lflag &= !(libc::ECHO | libc::ICANON | libc::IEXTEN | libc::ISIG);
            mode.c_cc[libc::VMIN] = 1;
            mode.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(fd, libc::TCSANOW, &mode) != 0 {
                return None;
            }
            let _ = BEFORE.set((fd, saved));
            Some(Raw { fd, saved })
        }
    }
}

#[cfg(unix)]
impl Drop for Raw {
    fn drop(&mut self) {
        if is_gone() {
            return;
        }
        // SAFETY: as in `on`.
        unsafe {
            libc::tcsetattr(self.fd, libc::TCSANOW, &self.saved);
        }
    }
}

#[cfg(windows)]
impl Raw {
    /// `None` when the descriptor is not a console (a pipe, a file), or the console would not change.
    pub fn on(fd: i32) -> Option<Raw> {
        console::make_raw(fd).map(|saved| Raw { saved })
    }
}

#[cfg(windows)]
impl Drop for Raw {
    fn drop(&mut self) {
        console::put_back(&self.saved);
    }
}

/// How wide the terminal is, in columns.
#[cfg(unix)]
pub fn columns(fd: i32) -> usize {
    if is_gone() {
        return 80;
    }
    // SAFETY: an ioctl that fills in a struct of our own.
    unsafe {
        let mut size: libc::winsize = std::mem::zeroed();
        if libc::ioctl(fd, libc::TIOCGWINSZ, &mut size) == 0 && size.ws_col > 0 {
            return usize::from(size.ws_col);
        }
    }
    80
}

#[cfg(unix)]
pub fn is_tty(fd: i32) -> bool {
    // SAFETY: asks about a descriptor.
    unsafe { libc::isatty(fd) != 0 }
}

/// How wide the console is, in columns: its window (`GetConsoleScreenBufferInfo`), and the 80 that a Unix gives where it cannot tell.
#[cfg(windows)]
pub fn columns(fd: i32) -> usize {
    console::columns(fd)
}

/// Whether a descriptor is a Windows console, which `GetConsoleMode` says: it fails for a pipe, a file and nothing.
#[cfg(windows)]
pub fn is_tty(fd: i32) -> bool {
    console::is_console(fd)
}

/// Asks the terminal to say where text was pasted from where it was typed.
pub const PASTE_ON: &str = "\x1b[?2004h";
pub const PASTE_OFF: &str = "\x1b[?2004l";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Esc,
    /// Control and a letter: `Ctrl('c')`.
    Ctrl(char),
    /// Alt and a letter: `Alt('b')`; `Alt('\x7f')` is Alt and Backspace.
    Alt(char),
    /// Text that was pasted, which is not to be taken for typing.
    Paste(String),
    /// What a window that shows the conversation in its own way says: the
    /// JSON of an `ESC ] 7701 ; … BEL` (see `chat`). It is not a key, and
    /// comes this way for it comes where the keys come.
    Chat(String),
}

/// Bytes from a terminal, made into keys. Pieces of a key that arrive apart
/// are put together, and so is a paste.
#[derive(Default)]
pub struct Decoder {
    pending: Vec<u8>,
    paste: Option<Vec<u8>>,
}

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Key> {
        self.pending.extend_from_slice(bytes);
        let mut keys = Vec::new();
        loop {
            if let Some(text) = &mut self.paste {
                // Everything up to the end of the paste is the paste.
                match find(&self.pending, PASTE_END) {
                    Some(at) => {
                        text.extend_from_slice(&self.pending[..at]);
                        let text = String::from_utf8_lossy(text).into_owned();
                        self.pending.drain(..at + PASTE_END.len());
                        self.paste = None;
                        keys.push(Key::Paste(text));
                        continue;
                    }
                    None => {
                        // What could be the start of the end stays.
                        let keep = (1..PASTE_END.len())
                            .rev()
                            .find(|&n| self.pending.ends_with(&PASTE_END[..n]))
                            .unwrap_or(0);
                        let take = self.pending.len() - keep;
                        text.extend_from_slice(&self.pending[..take]);
                        self.pending.drain(..take);
                        break;
                    }
                }
            }
            match one(&self.pending) {
                Step::Need => break,
                Step::PasteStart(used) => {
                    self.pending.drain(..used);
                    self.paste = Some(Vec::new());
                }
                Step::Key(key, used) => {
                    self.pending.drain(..used);
                    keys.extend(key);
                }
            }
        }
        keys
    }

    /// Nothing more came, so a lone Escape was the Escape key.
    pub fn quiet(&mut self) -> Vec<Key> {
        // A pause in a paste is a slow paste: the Escape that it holds is the start of the end of it or the text's own, and what comes next says which.
        if self.paste.is_some() {
            return Vec::new();
        }
        if self.pending == b"\x1b" {
            self.pending.clear();
            return vec![Key::Esc];
        }
        // Alt and `]`, and not the start of a command that is on its way.
        if self.pending == b"\x1b]" {
            self.pending.clear();
            return vec![Key::Alt(']')];
        }
        Vec::new()
    }

    /// Whether a key is half there.
    pub fn waiting(&self) -> bool {
        !self.pending.is_empty() && self.paste.is_none()
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

enum Step {
    /// More bytes are needed to tell.
    Need,
    PasteStart(usize),
    Key(Option<Key>, usize),
}

fn one(bytes: &[u8]) -> Step {
    let Some(&first) = bytes.first() else {
        return Step::Need;
    };
    match first {
        0x1b => escape(bytes),
        b'\r' | b'\n' => Step::Key(Some(Key::Enter), 1),
        b'\t' => Step::Key(Some(Key::Tab), 1),
        0x7f | 0x08 => Step::Key(Some(Key::Backspace), 1),
        0x00 => Step::Key(None, 1),
        1..=26 => Step::Key(Some(Key::Ctrl((b'a' + first - 1) as char)), 1),
        28..=31 => Step::Key(None, 1),
        _ => {
            let width = match first {
                0x00..=0x7f => 1,
                0xc0..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf7 => 4,
                // A byte in the middle of a letter, with no start: dropped.
                _ => return Step::Key(None, 1),
            };
            if bytes.len() < width {
                return Step::Need;
            }
            match std::str::from_utf8(&bytes[..width]).ok().and_then(|text| text.chars().next()) {
                Some(ch) => Step::Key(Some(Key::Char(ch)), width),
                None => Step::Key(None, 1),
            }
        }
    }
}

/// The longest of what a window says to the program, which is a message to
/// the agent, and may be a long one.
pub(crate) const MOST_SAID: usize = 256 * 1024;

fn escape(bytes: &[u8]) -> Step {
    if bytes.len() == 1 {
        return Step::Need;
    }
    match bytes[1] {
        b']' => {
            // An operating system command. Only the window's words are of
            // use; the rest (a reply to a question of the terminal's) is
            // let go of.
            let body = &bytes[2..];
            // Whichever of the two ends comes first is the end: a command that the string terminator ended is not ended again by a bell that was typed after it.
            let bell = body.iter().position(|&byte| byte == 0x07).map(|at| (at, at + 1));
            let terminator = find(body, b"\x1b\\").map(|at| (at, at + 2));
            let end = [bell, terminator].into_iter().flatten().min_by_key(|(at, _)| *at);
            match end {
                Some((at, used)) => {
                    let command = String::from_utf8_lossy(&body[..at]);
                    let key = command
                        .strip_prefix(concat!("7701", ";"))
                        .map(|json| Key::Chat(json.to_string()));
                    Step::Key(key, 2 + used)
                }
                None if bytes.len() > MOST_SAID => Step::Key(None, bytes.len()),
                None => Step::Need,
            }
        }
        b'[' => {
            // A control sequence ends with a letter or a tilde.
            let Some(end) = bytes[2..].iter().position(|byte| (0x40..=0x7e).contains(byte)) else {
                return if bytes.len() > 16 { Step::Key(None, bytes.len()) } else { Step::Need };
            };
            let used = end + 3;
            let body = &bytes[2..used - 1];
            if bytes[..used] == *PASTE_START {
                return Step::PasteStart(used);
            }
            let key = match (body, bytes[used - 1]) {
                (_, b'A') => Some(Key::Up),
                (_, b'B') => Some(Key::Down),
                (_, b'C') => Some(Key::Right),
                (_, b'D') => Some(Key::Left),
                (_, b'H') => Some(Key::Home),
                (_, b'F') => Some(Key::End),
                (b"1" | b"7", b'~') => Some(Key::Home),
                (b"4" | b"8", b'~') => Some(Key::End),
                (b"3", b'~') => Some(Key::Delete),
                _ => None,
            };
            Step::Key(key, used)
        }
        b'O' => {
            let Some(&letter) = bytes.get(2) else {
                return Step::Need;
            };
            let key = match letter {
                b'A' => Some(Key::Up),
                b'B' => Some(Key::Down),
                b'C' => Some(Key::Right),
                b'D' => Some(Key::Left),
                b'H' => Some(Key::Home),
                b'F' => Some(Key::End),
                _ => None,
            };
            Step::Key(key, 3)
        }
        0x1b => Step::Key(Some(Key::Esc), 1),
        0x7f => Step::Key(Some(Key::Alt('\x7f')), 2),
        other if other.is_ascii_graphic() => Step::Key(Some(Key::Alt(other as char)), 2),
        _ => Step::Key(Some(Key::Esc), 1),
    }
}

// ---- a line to edit --------------------------------------------------------------

/// What an edit came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Edit {
    /// Nothing that shows.
    Same,
    /// The line looks different.
    Changed,
    /// Enter: this is what was written.
    Submit(String),
    /// Control-C with nothing to clear.
    Interrupt,
    /// Control-D with nothing to delete.
    End,
}

/// A line of text with a cursor in it, the way a shell lets one write: what
/// was typed before comes back with the arrows.
#[derive(Default)]
pub struct Line {
    text: Vec<char>,
    cursor: usize,
    history: Vec<String>,
    /// Which of the history is shown, if one is, and what was being written.
    recall: Option<(usize, Vec<char>)>,
}

impl Line {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    #[cfg(test)]
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn apply(&mut self, key: &Key) -> Edit {
        match key {
            Key::Enter => {
                let said: String = self.text.iter().collect();
                // A line of nothing, or of nothing but blanks, is no line to send: a bare Return does nothing here, so a prompt with no words never
                // comes from the keyboard (it comes from a first prompt given blank, or from a message whose words are blank and whose files are gone).
                if said.trim().is_empty() {
                    return Edit::Same;
                }
                if self.history.last() != Some(&said) {
                    self.history.push(said.clone());
                }
                self.text.clear();
                self.cursor = 0;
                self.recall = None;
                Edit::Submit(said)
            }
            Key::Char(ch) => {
                self.insert(&[*ch]);
                Edit::Changed
            }
            Key::Paste(text) => {
                let clean: Vec<char> = text
                    .replace("\r\n", "\n")
                    .replace('\r', "\n")
                    .chars()
                    .filter(|ch| *ch == '\n' || !ch.is_control())
                    .collect();
                if clean.is_empty() {
                    return Edit::Same;
                }
                self.insert(&clean);
                Edit::Changed
            }
            Key::Backspace if self.cursor > 0 => {
                self.recall = None;
                let start = self.cluster_before(self.cursor);
                self.text.drain(start..self.cursor);
                self.cursor = start;
                Edit::Changed
            }
            Key::Delete | Key::Ctrl('d') if self.cursor < self.text.len() => {
                self.recall = None;
                let end = self.cluster_after(self.cursor);
                self.text.drain(self.cursor..end);
                Edit::Changed
            }
            Key::Ctrl('d') if self.text.is_empty() => Edit::End,
            Key::Ctrl('c') => {
                if self.text.is_empty() {
                    Edit::Interrupt
                } else {
                    self.text.clear();
                    self.cursor = 0;
                    self.recall = None;
                    Edit::Changed
                }
            }
            Key::Left | Key::Ctrl('b') if self.cursor > 0 => {
                self.cursor = self.cluster_before(self.cursor);
                Edit::Changed
            }
            Key::Right | Key::Ctrl('f') if self.cursor < self.text.len() => {
                self.cursor = self.cluster_after(self.cursor);
                Edit::Changed
            }
            Key::Home | Key::Ctrl('a') if self.cursor > 0 => {
                self.cursor = 0;
                Edit::Changed
            }
            Key::End | Key::Ctrl('e') if self.cursor < self.text.len() => {
                self.cursor = self.text.len();
                Edit::Changed
            }
            Key::Ctrl('u') if self.cursor > 0 => {
                self.recall = None;
                self.text.drain(..self.cursor);
                self.cursor = 0;
                Edit::Changed
            }
            Key::Ctrl('k') if self.cursor < self.text.len() => {
                self.recall = None;
                self.text.truncate(self.cursor);
                Edit::Changed
            }
            Key::Ctrl('w') | Key::Alt('\x7f') if self.cursor > 0 => {
                self.recall = None;
                let start = self.word_start();
                self.text.drain(start..self.cursor);
                self.cursor = start;
                Edit::Changed
            }
            Key::Alt('b') if self.cursor > 0 => {
                self.cursor = self.word_start();
                Edit::Changed
            }
            Key::Alt('f') if self.cursor < self.text.len() => {
                let mut at = self.cursor;
                while at < self.text.len() && self.text[at].is_whitespace() {
                    at += 1;
                }
                while at < self.text.len() && !self.text[at].is_whitespace() {
                    at += 1;
                }
                self.cursor = at;
                Edit::Changed
            }
            Key::Up => self.older(),
            Key::Down => self.newer(),
            _ => Edit::Same,
        }
    }

    fn insert(&mut self, chars: &[char]) {
        self.recall = None;
        for (offset, ch) in chars.iter().enumerate() {
            self.text.insert(self.cursor + offset, *ch);
        }
        self.cursor += chars.len();
    }

    /// Where the cluster that ends at `at` begins, in chars. A letter with its accents, an emoji with its skin or the parts that are joined to it, a flag,
    /// are each one place for the cursor and one thing for a key to take back, as each is one thing to the person who typed it (`graphemes`: nothing that a
    /// person reads is torn).
    fn cluster_before(&self, at: usize) -> usize {
        use unicode_segmentation::UnicodeSegmentation as _;
        let text: String = self.text.iter().collect();
        let mut start = 0;
        for cluster in text.graphemes(true) {
            let end = start + cluster.chars().count();
            if at <= end {
                return start;
            }
            start = end;
        }
        at.saturating_sub(1)
    }

    /// Where the cluster that `at` is in ends, in chars: the end of the line when `at` is past the last of them.
    fn cluster_after(&self, at: usize) -> usize {
        use unicode_segmentation::UnicodeSegmentation as _;
        let text: String = self.text.iter().collect();
        let mut end = 0;
        for cluster in text.graphemes(true) {
            end += cluster.chars().count();
            if at < end {
                return end;
            }
        }
        self.text.len()
    }

    fn word_start(&self) -> usize {
        let mut at = self.cursor;
        while at > 0 && self.text[at - 1].is_whitespace() {
            at -= 1;
        }
        while at > 0 && !self.text[at - 1].is_whitespace() {
            at -= 1;
        }
        at
    }

    fn older(&mut self) -> Edit {
        let next = match &self.recall {
            Some((at, _)) if *at > 0 => *at - 1,
            Some(_) => return Edit::Same,
            None if self.history.is_empty() => return Edit::Same,
            None => self.history.len() - 1,
        };
        let keep = match self.recall.take() {
            Some((_, keep)) => keep,
            None => std::mem::take(&mut self.text),
        };
        self.text = self.history[next].chars().collect();
        self.cursor = self.text.len();
        self.recall = Some((next, keep));
        Edit::Changed
    }

    fn newer(&mut self) -> Edit {
        let Some((at, keep)) = self.recall.take() else {
            return Edit::Same;
        };
        if at + 1 < self.history.len() {
            self.text = self.history[at + 1].chars().collect();
            self.recall = Some((at + 1, keep));
        } else {
            self.text = keep;
        }
        self.cursor = self.text.len();
        Edit::Changed
    }

    /// What to show of a line whose letters are not to be seen (a password), in `room` columns: a dot for each letter, the column the cursor is
    /// at among them, and the line slides under the cursor as `view` does. The letters themselves are never read.
    pub fn dots(&self, room: usize) -> (String, usize) {
        let room = room.max(4);
        let start = (self.cursor + 1).saturating_sub(room);
        let end = self.text.len().min(start + room.saturating_sub(1)).max(self.cursor);
        ("\u{2022}".repeat(end - start), self.cursor - start)
    }

    /// What to show of the line in `room` columns, and the column the cursor
    /// is at in it: a line longer than that slides under the cursor. A
    /// newline in it shows as a mark.
    pub fn view(&self, room: usize) -> (String, usize) {
        let room = room.max(4);
        let shown: Vec<char> = self.text.iter().map(|ch| if *ch == '\n' { '\u{23ce}' } else { *ch }).collect();
        let width = |chars: &[char]| -> usize { chars.iter().map(|ch| ch.width().unwrap_or(0)).sum() };
        // Start so that the cursor, and a column after it, are in the room. The columns are counted back from the cursor, so that a line that was
        // pasted whole (an agent's default of tens of thousands of letters) is looked at in the time of a short one and not in the time of its square.
        let mut start = self.cursor;
        let mut used = 0;
        while start > 0 {
            let step = shown[start - 1].width().unwrap_or(0);
            if used + step + 1 > room {
                break;
            }
            used += step;
            start -= 1;
        }
        let mut end = start;
        let mut used = 0;
        while end < shown.len() {
            let step = shown[end].width().unwrap_or(0);
            if used + step > room.saturating_sub(1) && end > self.cursor {
                break;
            }
            used += step;
            end += 1;
        }
        (shown[start..end].iter().collect(), width(&shown[start..self.cursor]))
    }
}

/// How many columns a text takes.
#[cfg(test)]
pub fn cells(text: &str) -> usize {
    text.chars().map(|ch| ch.width().unwrap_or(0)).sum()
}

// ---- a list to choose from ---------------------------------------------------------

/// What choosing came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    Option(usize),
    /// Escape, or Control-C.
    Dismissed,
    /// What was written, where a line of text is what is asked for.
    Text(String),
}

/// What a `Choice` asks for.
enum Asks {
    /// One of the rows.
    One,
    /// Any of the rows: they are marked and unmarked, and the last row sends them.
    Some(Vec<bool>),
    /// A line of text, in the place of rows.
    Text(Line),
}

/// A numbered list with a cursor, as the agents of the terminal draw theirs:
/// something else that reads a screen (the rail's card) can then answer it
/// with the keys that answer any of them. It can also be a list in which any
/// number are marked, or a line of text to write.
pub struct Choice {
    pub question: String,
    pub options: Vec<String>,
    pub cursor: usize,
    asks: Asks,
    /// Something that shows differently now than when it was last drawn.
    changed: bool,
    /// The line of text that is asked for is a secret: what is typed is drawn as dots.
    masked: bool,
}

impl Choice {
    pub fn new(question: String, options: Vec<String>) -> Choice {
        Choice { question, options, cursor: 0, asks: Asks::One, changed: false, masked: false }
    }

    /// A list in which any of `options` are marked; one more row, `send`, sends what is marked.
    pub fn some(question: String, mut options: Vec<String>, send: String) -> Choice {
        let marks = vec![false; options.len()];
        options.push(send);
        Choice { question, options, cursor: 0, asks: Asks::Some(marks), changed: false, masked: false }
    }

    /// The rows that are marked from the start, where the list is one to mark in: a place that is no row of it marks nothing, and the cursor stays
    /// where it was.
    pub fn marked_at(mut self, rows: &[usize]) -> Choice {
        if let Asks::Some(marks) = &mut self.asks {
            for &row in rows {
                if let Some(mark) = marks.get_mut(row) {
                    *mark = true;
                }
            }
        }
        self
    }

    /// A line of text to write, in the place of a list.
    pub fn text(question: String) -> Choice {
        Choice { question, options: Vec::new(), cursor: 0, asks: Asks::Text(Line::default()), changed: false, masked: false }
    }

    /// A line of text to write that is a secret: the screen draws a dot for each letter and never the letters.
    pub fn secret(question: String) -> Choice {
        Choice { masked: true, ..Choice::text(question) }
    }

    /// Whether it is a line of text that is asked for.
    pub fn is_text(&self) -> bool {
        matches!(self.asks, Asks::Text(_))
    }

    /// Which rows are marked, where the list is one to mark in (without the row that sends them).
    pub fn marked(&self) -> Option<&[bool]> {
        match &self.asks {
            Asks::Some(marks) => Some(marks),
            _ => None,
        }
    }

    /// Whether what is shown is not what was last drawn; taking it says that it is drawn now.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The lines of the list, from the question (which may be of more than one line) to the hint.
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self.question.lines().map(str::to_string).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines.extend(self.option_lines());
        lines.push(self.hint());
        lines
    }

    fn option_lines(&self) -> Vec<String> {
        self.options
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let mark = if at == self.cursor { "\u{276f}" } else { " " };
                let ticked = match &self.asks {
                    Asks::Some(marks) => match marks.get(at) {
                        Some(true) => "[x] ",
                        Some(false) => "[ ] ",
                        None => "",
                    },
                    _ => "",
                };
                format!(" {mark} {}. {ticked}{name}", at + 1)
            })
            .collect()
    }

    fn hint(&self) -> String {
        match &self.asks {
            Asks::One => "   \u{2191}/\u{2193} to select \u{b7} Enter to confirm \u{b7} Esc to cancel".to_string(),
            Asks::Some(_) => {
                "   \u{2191}/\u{2193} to select \u{b7} Enter marks or unmarks \u{b7} the last row sends \u{b7} Esc to cancel"
                    .to_string()
            }
            Asks::Text(_) => "   Type the answer \u{b7} Enter to send \u{b7} Esc to cancel".to_string(),
        }
    }

    pub fn apply(&mut self, key: &Key) -> Option<Picked> {
        if let Asks::Text(line) = &mut self.asks {
            return match key {
                Key::Esc | Key::Ctrl('c') => Some(Picked::Dismissed),
                key => match line.apply(key) {
                    Edit::Submit(text) => Some(Picked::Text(text)),
                    Edit::Changed => {
                        self.changed = true;
                        None
                    }
                    _ => None,
                },
            };
        }
        match key {
            Key::Up | Key::Ctrl('p') | Key::Char('k') => {
                let before = self.cursor;
                self.cursor = self.cursor.saturating_sub(1);
                self.changed |= self.cursor != before;
                None
            }
            Key::Down | Key::Ctrl('n') | Key::Char('j') => {
                let before = self.cursor;
                self.cursor = (self.cursor + 1).min(self.options.len().saturating_sub(1));
                self.changed |= self.cursor != before;
                None
            }
            Key::Enter | Key::Char(' ') if matches!(key, Key::Enter) || matches!(self.asks, Asks::Some(_)) => {
                self.choose(self.cursor)
            }
            Key::Char(digit) if digit.is_ascii_digit() => {
                let number = digit.to_digit(10)? as usize;
                if number >= 1 && number <= self.options.len() {
                    self.cursor = number - 1;
                    self.choose(number - 1)
                } else {
                    None
                }
            }
            Key::Esc | Key::Ctrl('c') => Some(Picked::Dismissed),
            _ => None,
        }
    }

    /// A row is chosen: it is the answer, or it is marked, or unmarked, when it is a list to mark in.
    fn choose(&mut self, at: usize) -> Option<Picked> {
        // A row that is not there (a list that has none, a cursor that was put past the last) is not chosen: it names nothing for the one that asked to answer.
        if at >= self.options.len() {
            return None;
        }
        match &mut self.asks {
            Asks::Some(marks) if at < marks.len() => {
                marks[at] = !marks[at];
                self.changed = true;
                None
            }
            _ => Some(Picked::Option(at)),
        }
    }

    /// What to write to draw the options again, over where they were: the
    /// cursor is on the line below the hint. For a line of text, that line is
    /// where the text is, as far as `room` columns of it can be.
    pub fn redraw(&self, room: usize) -> String {
        if let Asks::Text(line) = &self.asks {
            let (shown, column) = if self.masked { line.dots(room.saturating_sub(4)) } else { line.view(room.saturating_sub(4)) };
            return format!("\r\x1b[K   \u{203a} {shown}\r\x1b[{}C", column + 5);
        }
        let mut out = format!("\x1b[{}A\r", self.options.len() + 1);
        for line in self.option_lines() {
            out.push_str("\x1b[K");
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("\x1b[K");
        out.push_str(&self.hint());
        out.push('\n');
        out
    }

    /// What to write to take the whole list off the screen.
    pub fn erase(&self) -> String {
        let more = self.question.lines().count().max(1) - 1;
        format!("\x1b[{}A\r\x1b[J", self.options.len() + 2 + more)
    }
}

#[cfg(test)]
mod edges_tests;
#[cfg(test)]
mod cluster_edit_tests;
#[cfg(test)]
mod return_tests;
#[cfg(test)]
mod said_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(bytes: &[u8]) -> Vec<Key> {
        Decoder::default().feed(bytes)
    }

    /// A pseudo-terminal of the test's own: its two descriptors, the master first.
    #[cfg(unix)]
    fn pseudo_terminal() -> (i32, i32) {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: openpty fills in two descriptors, which the test closes.
        let made = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        assert_eq!(made, 0, "no pseudo-terminal to try with");
        (master, slave)
    }

    #[cfg(unix)]
    fn is_canonical(fd: i32) -> bool {
        // SAFETY: reads the settings of an open terminal into a value of our own.
        unsafe {
            let mut mode: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(fd, &mut mode), 0);
            mode.c_lflag & libc::ICANON != 0
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_terminal_is_put_back_unless_it_is_gone() {
        // Both halves are in one test: what is gone stays gone for the whole process.
        let (master, slave) = pseudo_terminal();
        assert!(is_canonical(slave), "a new terminal takes a line at a time");
        let raw = Raw::on(slave).expect("a pseudo-terminal is a terminal");
        assert!(!is_canonical(slave), "the keys are raw");
        restore_now();
        assert!(is_canonical(slave), "the handler puts it back");
        drop(raw);
        assert!(is_canonical(slave), "and so does the guard");
        // SAFETY: the descriptors are the test's own.
        unsafe {
            libc::close(slave);
            libc::close(master);
        }

        // Once it is gone it is asked nothing: not by the handler of a hang-up, not by the guard, not for its size. The kernel of
        // macOS 26.5.1 could not take a question to a terminal whose other side was being closed.
        let (master, slave) = pseudo_terminal();
        let raw = Raw::on(slave).expect("a pseudo-terminal is a terminal");
        assert!(!is_canonical(slave));
        gone();
        restore_now();
        assert!(!is_canonical(slave), "nothing is put back on a terminal that is gone");
        drop(raw);
        assert!(!is_canonical(slave), "the guard puts nothing back either");
        assert_eq!(columns(slave), 80, "and its size is not asked for");
        // SAFETY: the descriptors are the test's own.
        unsafe {
            libc::close(slave);
            libc::close(master);
        }
    }

    #[test]
    fn letters_and_controls_are_keys() {
        assert_eq!(keys(b"ab"), [Key::Char('a'), Key::Char('b')]);
        assert_eq!(keys(b"\r"), [Key::Enter]);
        assert_eq!(keys(&[0x03]), [Key::Ctrl('c')]);
        assert_eq!(keys(&[0x04]), [Key::Ctrl('d')]);
        assert_eq!(keys(&[0x7f]), [Key::Backspace]);
        assert_eq!(keys("привет".as_bytes()).len(), 6);
        assert_eq!(keys("я".as_bytes()), [Key::Char('я')]);
    }

    #[test]
    fn arrows_come_both_ways() {
        assert_eq!(keys(b"\x1b[A\x1b[B\x1b[C\x1b[D"), [Key::Up, Key::Down, Key::Right, Key::Left]);
        assert_eq!(keys(b"\x1bOA\x1bOB"), [Key::Up, Key::Down]);
        assert_eq!(keys(b"\x1b[3~"), [Key::Delete]);
        assert_eq!(keys(b"\x1b[H\x1b[F"), [Key::Home, Key::End]);
        assert_eq!(keys(b"\x1bb"), [Key::Alt('b')]);
    }

    #[test]
    fn a_key_in_two_pieces_is_one_key() {
        let mut decoder = Decoder::default();
        assert_eq!(decoder.feed(b"\x1b"), []);
        assert!(decoder.waiting());
        assert_eq!(decoder.feed(b"[A"), [Key::Up]);
        // A letter cut in half.
        let bytes = "я".as_bytes();
        assert_eq!(decoder.feed(&bytes[..1]), []);
        assert_eq!(decoder.feed(&bytes[1..]), [Key::Char('я')]);
        // And a lone Escape is one when nothing comes after it.
        assert_eq!(decoder.feed(b"\x1b"), []);
        assert_eq!(decoder.quiet(), [Key::Esc]);
        assert!(!decoder.waiting());
    }

    #[test]
    fn what_is_pasted_is_not_what_is_typed() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.feed(b"\x1b[200~one\ntwo \x1b[A three\x1b[201~x"),
            [Key::Paste("one\ntwo \x1b[A three".to_string()), Key::Char('x')]
        );
        // A paste that arrives in pieces, with its end cut in half.
        assert_eq!(decoder.feed(b"\x1b[200~ab"), []);
        assert_eq!(decoder.feed(b"cd\x1b[20"), []);
        assert_eq!(decoder.feed(b"1~"), [Key::Paste("abcd".to_string())]);
    }

    fn type_in(line: &mut Line, text: &str) {
        for ch in text.chars() {
            line.apply(&Key::Char(ch));
        }
    }

    #[test]
    fn a_line_is_written_and_sent() {
        let mut line = Line::default();
        type_in(&mut line, "helo");
        line.apply(&Key::Left);
        line.apply(&Key::Char('l'));
        assert_eq!(line.text(), "hello");
        line.apply(&Key::End);
        line.apply(&Key::Backspace);
        assert_eq!(line.text(), "hell");
        assert_eq!(line.apply(&Key::Enter), Edit::Submit("hell".to_string()));
        assert!(line.is_empty());
        // Nothing to send is not sent.
        type_in(&mut line, "   ");
        assert_eq!(line.apply(&Key::Enter), Edit::Same);
    }

    #[test]
    fn the_line_has_the_shortcuts_of_a_shell() {
        let mut line = Line::default();
        type_in(&mut line, "one two three");
        line.apply(&Key::Ctrl('w'));
        assert_eq!(line.text(), "one two ");
        line.apply(&Key::Alt('b'));
        line.apply(&Key::Ctrl('k'));
        assert_eq!(line.text(), "one ");
        line.apply(&Key::Ctrl('a'));
        line.apply(&Key::Ctrl('k'));
        assert_eq!(line.text(), "");
        type_in(&mut line, "abc");
        line.apply(&Key::Ctrl('u'));
        assert_eq!(line.text(), "");
        // Control-C clears what is there, and then is an interrupt; so is
        // Control-D an end only when there is nothing to delete.
        type_in(&mut line, "x");
        assert_eq!(line.apply(&Key::Ctrl('c')), Edit::Changed);
        assert_eq!(line.apply(&Key::Ctrl('c')), Edit::Interrupt);
        type_in(&mut line, "x");
        assert_eq!(line.apply(&Key::Ctrl('d')), Edit::Same);
        line.apply(&Key::Left);
        assert_eq!(line.apply(&Key::Ctrl('d')), Edit::Changed);
        assert_eq!(line.apply(&Key::Ctrl('d')), Edit::End);
    }

    #[test]
    fn what_was_sent_comes_back_with_the_arrows() {
        let mut line = Line::default();
        for said in ["first", "second"] {
            type_in(&mut line, said);
            line.apply(&Key::Enter);
        }
        type_in(&mut line, "draft");
        assert_eq!(line.apply(&Key::Up), Edit::Changed);
        assert_eq!(line.text(), "second");
        line.apply(&Key::Up);
        assert_eq!(line.text(), "first");
        assert_eq!(line.apply(&Key::Up), Edit::Same);
        line.apply(&Key::Down);
        assert_eq!(line.text(), "second");
        line.apply(&Key::Down);
        assert_eq!(line.text(), "draft");
    }

    #[test]
    fn a_paste_may_have_lines_and_a_view_marks_them() {
        let mut line = Line::default();
        line.apply(&Key::Paste("a\r\nb\u{7}c".to_string()));
        assert_eq!(line.text(), "a\nbc");
        let (shown, cursor) = line.view(40);
        assert_eq!(shown, "a\u{23ce}bc");
        assert_eq!(cursor, 4);
        assert_eq!(line.apply(&Key::Enter), Edit::Submit("a\nbc".to_string()));
    }

    #[test]
    fn a_long_line_slides_under_the_cursor() {
        let mut line = Line::default();
        type_in(&mut line, &"x".repeat(30));
        type_in(&mut line, "end");
        let (shown, cursor) = line.view(10);
        assert!(shown.ends_with("end"), "{shown}");
        assert!(cursor < 10, "{cursor}");
        assert!(cells(&shown) <= 10);
        line.apply(&Key::Home);
        let (shown, cursor) = line.view(10);
        assert!(shown.starts_with("xxx"));
        assert_eq!(cursor, 0);
        // Letters of another script are one column each.
        let mut line = Line::default();
        type_in(&mut line, "привет");
        assert_eq!(line.view(40), ("привет".to_string(), 6));
    }

    #[test]
    fn a_choice_is_made_with_the_arrows_or_a_number() {
        let mut choice = Choice::new("Allow it?".into(), vec!["Once".into(), "Always".into(), "No".into()]);
        assert_eq!(choice.apply(&Key::Down), None);
        assert_eq!(choice.cursor, 1);
        assert_eq!(choice.apply(&Key::Down), None);
        assert_eq!(choice.apply(&Key::Down), None);
        assert_eq!(choice.cursor, 2);
        assert_eq!(choice.apply(&Key::Up), None);
        assert_eq!(choice.apply(&Key::Enter), Some(Picked::Option(1)));
        assert_eq!(choice.apply(&Key::Char('3')), Some(Picked::Option(2)));
        assert_eq!(choice.apply(&Key::Char('4')), None);
        assert_eq!(choice.apply(&Key::Char('0')), None);
        assert_eq!(choice.apply(&Key::Esc), Some(Picked::Dismissed));
        assert_eq!(choice.apply(&Key::Ctrl('c')), Some(Picked::Dismissed));
    }

    #[test]
    fn a_choice_is_read_off_the_screen_as_the_agents_ones_are() {
        let mut choice = Choice::new("Allow \u{201c}cargo test\u{201d}?".into(), vec!["Allow once".into(), "Reject".into()]);
        choice.apply(&Key::Down);
        let screen = choice.lines().join("\n");
        let menu = crate::menu::find(&screen).expect("the rail can read it");
        assert_eq!(menu.kind, crate::menu::Kind::List);
        assert_eq!(menu.question.as_deref(), Some("Allow \u{201c}cargo test\u{201d}?"));
        assert_eq!(menu.options, ["Allow once", "Reject"]);
        assert_eq!(menu.cursor, Some(1));
        // And what the rail presses to choose the first one is understood.
        let keys = crate::menu::answer(&menu, 0);
        let mut again = Choice::new(choice.question.clone(), choice.options.clone());
        again.cursor = 1;
        let mut got = None;
        for press in keys {
            let bytes = press.bytes(false);
            for key in Decoder::default().feed(&bytes) {
                got = again.apply(&key).or(got);
            }
        }
        assert_eq!(got, Some(Picked::Option(0)));
    }

    #[test]
    fn a_choice_redraws_over_itself() {
        let choice = Choice::new("Q?".into(), vec!["A".into(), "B".into()]);
        assert!(choice.redraw(80).starts_with("\x1b[3A\r"));
        assert!(choice.erase().starts_with("\x1b[4A"));
        assert_eq!(choice.lines().len(), 4);
    }

    #[test]
    fn a_question_of_more_lines_is_erased_with_all_of_them() {
        let choice = Choice::new("Q?\nwhat it is about".into(), vec!["A".into(), "B".into()]);
        assert_eq!(choice.lines().len(), 5);
        // Two options, the hint, and the line under it, and two lines of the question.
        assert!(choice.erase().starts_with("\x1b[5A"), "{:?}", choice.erase());
    }

    fn press(choice: &mut Choice, keys: &[Key]) -> Option<Picked> {
        let mut got = None;
        for key in keys {
            got = choice.apply(key).or(got);
        }
        got
    }

    #[test]
    fn a_list_to_mark_in_marks_and_unmarks_and_the_last_row_sends() {
        let mut choice = Choice::some("Which?".into(), vec!["Docs".into(), "Tests".into()], "Send".into());
        assert_eq!(choice.options.len(), 3);
        assert!(!choice.take_changed());
        // Enter marks the row the cursor is on, a digit marks that row, and neither answers.
        assert_eq!(press(&mut choice, &[Key::Enter]), None);
        assert!(choice.take_changed());
        assert_eq!(press(&mut choice, &[Key::Char('2')]), None);
        assert_eq!(choice.marked(), Some(&[true, true][..]));
        assert_eq!(press(&mut choice, &[Key::Char('2')]), None);
        assert_eq!(choice.marked(), Some(&[true, false][..]));
        // Space marks too.
        assert_eq!(press(&mut choice, &[Key::Char(' ')]), None);
        assert_eq!(choice.marked(), Some(&[true, true][..]));
        let shown = choice.lines().join("\n");
        assert!(shown.contains("1. [x] Docs") && shown.contains("2. [x] Tests") && shown.contains("3. Send"), "{shown}");
        // The row that sends is what answers.
        assert_eq!(press(&mut choice, &[Key::Char('3')]), Some(Picked::Option(2)));
        assert_eq!(press(&mut choice, &[Key::Up, Key::Enter]), None, "Enter on the second row marks it");
        assert_eq!(press(&mut choice, &[Key::Esc]), Some(Picked::Dismissed));
        // The rail reads it as it reads any list, and presses the number of a row.
        let menu = crate::menu::find(&choice.lines().join("\n")).expect("the rail can read it");
        assert_eq!(menu.options.len(), 3, "{:?}", menu.options);
    }

    #[test]
    fn a_line_of_text_is_written_where_a_list_would_be() {
        let mut choice = Choice::text("Name?".into());
        assert!(choice.is_text());
        assert_eq!(choice.lines().len(), 2);
        assert!(choice.erase().starts_with("\x1b[2A"));
        for ch in "ab".chars() {
            assert_eq!(choice.apply(&Key::Char(ch)), None);
        }
        assert!(choice.take_changed());
        // Digits and letters that move a list are only letters here.
        assert_eq!(press(&mut choice, &[Key::Char('1'), Key::Char('j')]), None);
        assert!(choice.redraw(40).contains("ab1j"), "{:?}", choice.redraw(40));
        assert_eq!(choice.apply(&Key::Enter), Some(Picked::Text("ab1j".to_string())));
        // Nothing written is not sent; Escape lets go.
        assert_eq!(choice.apply(&Key::Enter), None);
        assert_eq!(choice.apply(&Key::Esc), Some(Picked::Dismissed));
        // A paste is words.
        assert_eq!(choice.apply(&Key::Paste("one two".to_string())), None);
        assert_eq!(choice.apply(&Key::Enter), Some(Picked::Text("one two".to_string())));
    }

    #[test]
    fn what_a_window_says_is_a_key_that_is_not_one_and_comes_whole() {
        let json = r#"{"t":"say","text":"a; b \u001b[A \n"}"#;
        let mut decoder = Decoder::default();
        for end in ["\x07", "\x1b\\"] {
            let bytes = format!("a\x1b]7701;{json}{end}b");
            assert_eq!(
                decoder.feed(bytes.as_bytes()),
                [Key::Char('a'), Key::Chat(json.to_string()), Key::Char('b')]
            );
        }
        // In pieces, cut anywhere.
        let bytes = format!("\x1b]7701;{json}\x07x");
        let mut keys = Vec::new();
        for byte in bytes.bytes() {
            keys.extend(decoder.feed(&[byte]));
        }
        assert_eq!(keys, [Key::Chat(json.to_string()), Key::Char('x')]);
        // A command of another kind is let go of, and what follows is not lost.
        assert_eq!(decoder.feed(b"\x1b]11;rgb:0000/0000/0000\x07y"), [Key::Char('y')]);
        // Alt and `]` typed are what they were, once nothing more comes.
        assert_eq!(decoder.feed(b"\x1b]"), []);
        assert_eq!(decoder.quiet(), [Key::Alt(']')]);
        // A command that never ends is not kept for ever.
        let mut endless = b"\x1b]7701;".to_vec();
        endless.extend(std::iter::repeat_n(b'x', MOST_SAID + 10));
        assert_eq!(decoder.feed(&endless), []);
        assert_eq!(decoder.feed(b"z"), [Key::Char('z')]);
    }
}

/// Only a Windows build runs this; it compiles away on the other systems. What the console does when it is made raw, and when keys are read from it, is tried
/// in a pseudo-console of its own (`os_conpty::console_keys_tests`): this test does not change the console of the person who runs the tests.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use std::io::IsTerminal as _;

    #[test]
    fn a_descriptor_is_a_console_when_the_standard_library_says_it_is_a_terminal_and_one_that_is_not_there_is_none() {
        assert_eq!(is_tty(0), std::io::stdin().is_terminal());
        assert_eq!(is_tty(1), std::io::stdout().is_terminal());
        assert_eq!(is_tty(2), std::io::stderr().is_terminal());
        assert!(!is_tty(3) && !is_tty(-1), "only the three standard descriptors have a console");
        assert!(Raw::on(3).is_none());
        assert!(columns(1) >= 1);
        assert_eq!(columns(3), 80, "the width of what is not a console is the 80 that a Unix says where it cannot tell");
    }
}
