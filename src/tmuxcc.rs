//! tmux's control mode (`tmux -C`, `tmux -CC`) as plain data: what tmux says on its output, what is sent to it, and what a
//! session looks like as these are heard. No process, no socket and no window is in here, so it builds headless and every
//! part is tested on its own, against streams recorded from a real tmux (`tests/fixtures/tmuxcc`).
//!
//! The conversation is lines. The client writes tmux commands on stdin, one per line. tmux writes, on stdout, the answer to
//! each command between `%begin TIME NUMBER FLAGS` and `%end` (or `%error`) with the same TIME and NUMBER, and notifications
//! (`%output`, `%window-add`, `%layout-change` ...) between those. A pane's bytes travel in `%output` with every byte
//! below a space, and the backslash, as `\ooo` in octal. `-CC` says the same with a DCS in front of the first line, `ESC \`
//! after the last, and `\r\n` for `\n`: both are read the same here.
//!
//! Everything that comes from tmux is untrusted: a window and a session are named by whoever wrote a program, and a
//! program in a pane can print any line it likes, `%end` among them. A line is read to its end, whatever it holds, within
//! bounds; a reply ends only at the `%end` that carries the number its `%begin` did.

// The window that shows a session is only built with the gui: without it, what only that window calls is not dead code.
#![cfg_attr(not(feature = "gui"), allow(dead_code))]

use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

/// The longest line that is kept whole. A longer one is let go of (its end is looked for, and nothing else is kept): no
/// tmux writes one, and a stream that does is not one to be listened to carefully.
pub const MAX_LINE: usize = 4 << 20;

/// The most that one reply keeps: the history of a pane is the largest thing asked for.
pub const MAX_REPLY: usize = 64 << 20;

/// How deep the cells of a layout may go: tmux nests as many as were split, and a hostile string must not nest a stack away.
const MAX_DEPTH: usize = 24;

/// How many panes one layout may have.
const MAX_PANES: usize = 512;

/// How many words that this build does not know are remembered, to say each once.
const MAX_UNKNOWN: usize = 64;

// ---- what comes out of tmux --------------------------------------------------------------------------------------

/// The answer to one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub time: u64,
    pub number: u64,
    /// 1 for a command that was typed on the control channel, 0 for one that tmux ran for itself (the `attach` that
    /// started the session is answered with an empty reply of 0).
    pub flags: u32,
    /// False for `%error`: the lines are then what went wrong.
    pub ok: bool,
    pub lines: Vec<Vec<u8>>,
    /// The reply was longer than `MAX_REPLY`, or a line of it longer than `MAX_LINE`: what is here is a part of it.
    pub cut: bool,
}

impl Reply {
    /// The lines as text, for what tmux says in words (a `list-windows -F`, an error).
    pub fn text(&self) -> Vec<String> {
        self.lines.iter().map(|line| String::from_utf8_lossy(line).into_owned()).collect()
    }
}

/// One thing tmux said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// What a pane printed, unescaped (`%output`, and `%extended-output` of a client that has flow control on).
    Output { pane: u32, data: Vec<u8> },
    /// The answer to a command.
    Reply(Reply),
    WindowAdd { window: u32 },
    /// A window is gone from the session (`%window-close`, and the `%unlinked-window-close` that tmux says of a window
    /// that was in no session any more: the same thing for a window that is in this session's model).
    WindowClose { window: u32 },
    WindowRenamed { window: u32, name: String },
    /// A window was laid out anew. `layout` has every pane, `visible` only what is shown (a zoomed window shows one),
    /// `flags` is the window's status flags (`*` current, `Z` zoomed ...). A tmux before 3.0 says the layout alone.
    LayoutChange { window: u32, layout: String, visible: Option<String>, flags: String },
    /// The pane that has the keyboard in a window changed.
    WindowPaneChanged { window: u32, pane: u32 },
    SessionChanged { session: u32, name: String },
    SessionRenamed { session: u32, name: String },
    /// The window that is in front in a session changed.
    SessionWindowChanged { session: u32, window: u32 },
    SessionsChanged,
    PaneModeChanged { pane: u32 },
    ClientSessionChanged { client: String, session: u32, name: String },
    ClientDetached { client: String },
    /// tmux paused a pane (flow control, `pause-after`): it says nothing more of it until it is told to continue.
    Pause { pane: u32 },
    Continue { pane: u32 },
    Subscription { name: String, value: String },
    /// What a `display-message` or an error of tmux's own says.
    Message { text: String },
    Exit { reason: Option<String> },
    /// A notification that is known and has nothing for this client (paste buffers, windows of other sessions).
    Other { word: String },
    /// A notification that this build does not know: it is let go of, and said once (`first`).
    Unknown { word: String, first: bool },
    /// A line outside any reply that is no notification: the start of what it was is kept.
    Junk { head: Vec<u8> },
    /// A line was longer than `MAX_LINE` and was let go of.
    Overlong { bytes: usize },
}

/// A reply that has begun and not ended.
#[derive(Debug)]
struct Block {
    time: u64,
    number: u64,
    flags: u32,
    lines: Vec<Vec<u8>>,
    bytes: usize,
    cut: bool,
}

/// Reads tmux's output, in whatever pieces it arrives, into events.
#[derive(Debug, Default)]
pub struct Parser {
    line: Vec<u8>,
    /// The line being read passed `MAX_LINE`: its bytes are counted and let go of until its end.
    overlong: Option<usize>,
    block: Option<Block>,
    unknown: HashSet<String>,
}

/// What a `%begin`, `%end` or `%error` line says.
fn guard(line: &[u8]) -> Option<(&'static str, u64, u64, u32)> {
    let (word, rest) = if let Some(rest) = line.strip_prefix(b"%begin ") {
        ("begin", rest)
    } else if let Some(rest) = line.strip_prefix(b"%end ") {
        ("end", rest)
    } else if let Some(rest) = line.strip_prefix(b"%error ") {
        ("error", rest)
    } else {
        return None;
    };
    let text = std::str::from_utf8(rest).ok()?;
    let mut numbers = text.split(' ');
    let time = numbers.next()?.parse().ok()?;
    let number = numbers.next()?.parse().ok()?;
    let flags = numbers.next().unwrap_or("0").parse().ok()?;
    Some((word, time, number, flags))
}

/// `%12`, `@3` and `$0` as the number they carry.
fn id_of(prefix: char, word: &str) -> Option<u32> {
    word.strip_prefix(prefix)?.parse().ok()
}

/// `%output %PANE DATA` and `%extended-output %PANE AGE ... : DATA`: the data is whatever follows, spaces and all.
fn output_of(rest: &[u8], extended: bool) -> Option<Event> {
    let space = rest.iter().position(|&byte| byte == b' ');
    let (pane, after) = match space {
        Some(at) => (&rest[..at], &rest[at + 1..]),
        None => (rest, &rest[rest.len()..]),
    };
    let pane = id_of('%', std::str::from_utf8(pane).ok()?)?;
    let data = if extended {
        let at = after.windows(3).position(|window| window == b" : ")?;
        &after[at + 3..]
    } else {
        after
    };
    Some(Event::Output { pane, data: unescape(data) })
}

impl Parser {
    pub fn new() -> Parser {
        Parser::default()
    }

    /// How many bytes are held for a line that has not ended (the tests look at it to see that a long line is cut).
    #[cfg(test)]
    pub fn buffered(&self) -> usize {
        self.line.len() + self.block.as_ref().map_or(0, |block| block.bytes)
    }

    /// Takes what tmux wrote, as it came, and gives the events it completes.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            match rest.iter().position(|&byte| byte == b'\n') {
                Some(at) => {
                    self.take(&rest[..at]);
                    self.end_line(&mut events);
                    rest = &rest[at + 1..];
                }
                None => {
                    self.take(rest);
                    break;
                }
            }
        }
        events
    }

    /// Adds to the line being read, within the bound.
    fn take(&mut self, piece: &[u8]) {
        if let Some(seen) = &mut self.overlong {
            *seen += piece.len();
            return;
        }
        if self.line.len() + piece.len() > MAX_LINE {
            self.overlong = Some(self.line.len() + piece.len());
            self.line = Vec::new();
            return;
        }
        self.line.extend_from_slice(piece);
    }

    fn end_line(&mut self, events: &mut Vec<Event>) {
        if let Some(bytes) = self.overlong.take() {
            match &mut self.block {
                Some(block) => block.cut = true,
                None => events.push(Event::Overlong { bytes }),
            }
            self.line.clear();
            return;
        }
        let mut line = std::mem::take(&mut self.line);
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if let Some(block) = &mut self.block {
            if let Some((word, time, number, _)) = guard(&line)
                && word != "begin"
                && (time, number) == (block.time, block.number)
            {
                let block = self.block.take().expect("it is in a block");
                events.push(Event::Reply(Reply {
                    time: block.time,
                    number: block.number,
                    flags: block.flags,
                    ok: word == "end",
                    lines: block.lines,
                    cut: block.cut,
                }));
                return;
            }
            if block.bytes + line.len() + 1 > MAX_REPLY {
                block.cut = true;
            } else {
                block.bytes += line.len() + 1;
                block.lines.push(line);
            }
            return;
        }
        // Only the control-control form has these: the DCS before the first line and the string terminator after the last.
        if let Some(rest) = line.strip_prefix(b"\x1bP1000p") {
            line = rest.to_vec();
        }
        if line == b"\x1b\\" || line.is_empty() {
            return;
        }
        if let Some((word, time, number, flags)) = guard(&line) {
            if word == "begin" {
                self.block = Some(Block { time, number, flags, lines: Vec::new(), bytes: 0, cut: false });
            } else {
                events.push(Event::Junk { head: line.into_iter().take(80).collect() });
            }
            return;
        }
        if line.first() != Some(&b'%') {
            events.push(Event::Junk { head: line.into_iter().take(80).collect() });
            return;
        }
        events.push(self.notification(&line));
    }

    fn notification(&mut self, line: &[u8]) -> Event {
        let junk = |line: &[u8]| Event::Junk { head: line.iter().copied().take(80).collect() };
        if let Some(rest) = line.strip_prefix(b"%output ") {
            return output_of(rest, false).unwrap_or_else(|| junk(line));
        }
        if let Some(rest) = line.strip_prefix(b"%extended-output ") {
            return output_of(rest, true).unwrap_or_else(|| junk(line));
        }
        let text = String::from_utf8_lossy(line);
        let text: &str = &text;
        let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
        let mut args = rest.split(' ');
        let first = args.next().unwrap_or("");
        let second = args.next().unwrap_or("");
        // What follows the first `n` words, whole: a name has spaces in it.
        let after = |n: usize| -> String {
            let mut at = 0;
            for _ in 0..n {
                match rest[at..].find(' ') {
                    Some(space) => at += space + 1,
                    None => return String::new(),
                }
            }
            rest[at..].to_string()
        };
        let event = match word {
            "%window-add" => id_of('@', first).map(|window| Event::WindowAdd { window }),
            "%window-close" | "%unlinked-window-close" => id_of('@', first).map(|window| Event::WindowClose { window }),
            "%window-renamed" | "%unlinked-window-renamed" => {
                id_of('@', first).map(|window| Event::WindowRenamed { window, name: unvis(&after(1)) })
            }
            "%layout-change" => id_of('@', first).filter(|_| !second.is_empty()).map(|window| Event::LayoutChange {
                window,
                layout: second.to_string(),
                visible: args.next().map(str::to_string),
                flags: args.next().unwrap_or("").to_string(),
            }),
            "%window-pane-changed" => match (id_of('@', first), id_of('%', second)) {
                (Some(window), Some(pane)) => Some(Event::WindowPaneChanged { window, pane }),
                _ => None,
            },
            "%session-changed" => id_of('$', first).map(|session| Event::SessionChanged { session, name: unvis(&after(1)) }),
            "%session-renamed" => id_of('$', first).map(|session| Event::SessionRenamed { session, name: unvis(&after(1)) }),
            "%session-window-changed" => match (id_of('$', first), id_of('@', second)) {
                (Some(session), Some(window)) => Some(Event::SessionWindowChanged { session, window }),
                _ => None,
            },
            "%sessions-changed" => Some(Event::SessionsChanged),
            "%pane-mode-changed" => id_of('%', first).map(|pane| Event::PaneModeChanged { pane }),
            "%client-session-changed" => id_of('$', second).map(|session| Event::ClientSessionChanged {
                client: first.to_string(),
                session,
                name: after(2),
            }),
            "%client-detached" => Some(Event::ClientDetached { client: first.to_string() }),
            "%pause" => id_of('%', first).map(|pane| Event::Pause { pane }),
            "%continue" => id_of('%', first).map(|pane| Event::Continue { pane }),
            "%subscription-changed" => {
                let value = rest.split_once(" : ").map(|(_, value)| value.to_string()).unwrap_or_default();
                Some(Event::Subscription { name: first.to_string(), value })
            }
            "%message" => Some(Event::Message { text: rest.to_string() }),
            "%exit" => Some(Event::Exit { reason: (!rest.is_empty()).then(|| rest.to_string()) }),
            "%unlinked-window-add" | "%paste-buffer-changed" | "%paste-buffer-deleted" | "%config-error" => {
                Some(Event::Other { word: word.to_string() })
            }
            _ => {
                let first_time = self.unknown.len() < MAX_UNKNOWN && self.unknown.insert(word.to_string());
                return Event::Unknown { word: word.chars().take(40).collect(), first: first_time };
            }
        };
        event.unwrap_or_else(|| junk(line))
    }
}

/// What tmux means by the bytes of a pane that it escaped: `\ooo` is the byte of that octal number, whatever else is
/// there is itself. A backslash that does not begin three octal digits is kept (tmux never writes one).
pub fn unescape(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut at = 0;
    while at < data.len() {
        let byte = data[at];
        if byte == b'\\'
            && let Some(digits) = data.get(at + 1..at + 4)
            && digits.iter().all(|digit| (b'0'..=b'7').contains(digit))
            && digits[0] <= b'3'
        {
            out.push((digits[0] - b'0') << 6 | (digits[1] - b'0') << 3 | (digits[2] - b'0'));
            at += 4;
            continue;
        }
        out.push(byte);
        at += 1;
    }
    out
}

/// The same the other way: what tmux writes of a pane's bytes. Only the tests and the stand-ins of tests need it.
#[cfg(test)]
pub fn escape(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for &byte in data {
        if byte < b' ' || byte == b'\\' {
            out.extend_from_slice(format!("\\{byte:03o}").as_bytes());
        } else {
            out.push(byte);
        }
    }
    out
}

// ---- commands waiting for their answers ----------------------------------------------------------------------------

/// The commands that were sent and have not been answered, each with what to do with its answer. tmux answers in the
/// order it was asked, so the first reply that is for us is the first command in the queue; its number is tmux's own
/// count of everything it runs, and says nothing of ours.
#[derive(Debug)]
pub struct Pending<T> {
    queue: VecDeque<T>,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Pending { queue: VecDeque::new() }
    }
}

impl<T> Pending<T> {
    pub fn push(&mut self, tag: T) {
        self.queue.push_back(tag);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// The command that a reply is the answer to. A reply with flags 0 is no answer to what was typed here (the attach
    /// that began the session is answered that way): it is nobody's.
    pub fn answered(&mut self, reply: &Reply) -> Option<T> {
        if reply.flags == 0 {
            return None;
        }
        self.queue.pop_front()
    }
}

// ---- layouts ---------------------------------------------------------------------------------------------------------

/// One cell of a window's layout: a pane, or a split into cells.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Pane { id: u32, cols: u16, rows: u16, x: u16, y: u16 },
    /// `side_by_side` is tmux's `{a,b}` (one left of the other), else `[a,b]` (one above the other).
    Split { side_by_side: bool, cols: u16, rows: u16, x: u16, y: u16, cells: Vec<Cell> },
}

impl Cell {
    pub fn size(&self) -> (u16, u16) {
        match self {
            Cell::Pane { cols, rows, .. } | Cell::Split { cols, rows, .. } => (*cols, *rows),
        }
    }

    /// The panes, in the order tmux lists them.
    pub fn panes(&self) -> Vec<(u32, u16, u16)> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<(u32, u16, u16)>) {
        match self {
            Cell::Pane { id, cols, rows, .. } => out.push((*id, *cols, *rows)),
            Cell::Split { cells, .. } => cells.iter().for_each(|cell| cell.collect(out)),
        }
    }
}

/// What is wrong with a layout string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError(pub &'static str);

/// tmux's checksum of a layout body: a 16-bit rotate and add, over the bytes.
pub fn checksum(body: &str) -> u16 {
    let mut sum: u16 = 0;
    for &byte in body.as_bytes() {
        sum = sum.rotate_right(1).wrapping_add(u16::from(byte));
    }
    sum
}

struct Reading<'a> {
    text: &'a [u8],
    at: usize,
    panes: usize,
}

impl Reading<'_> {
    fn number(&mut self) -> Result<u16, LayoutError> {
        let start = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()
            .and_then(|digits| digits.parse().ok())
            .ok_or(LayoutError("a number was expected"))
    }

    /// A pane's own number, which a long-lived tmux counts past 65535.
    fn pane_number(&mut self) -> Result<u32, LayoutError> {
        let start = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()
            .and_then(|digits| digits.parse().ok())
            .ok_or(LayoutError("a pane number was expected"))
    }

    fn expect(&mut self, byte: u8) -> Result<(), LayoutError> {
        if self.text.get(self.at) == Some(&byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(LayoutError("a separator was expected"))
        }
    }

    fn cell(&mut self, depth: usize) -> Result<Cell, LayoutError> {
        if depth > MAX_DEPTH {
            return Err(LayoutError("nested too deep"));
        }
        let cols = self.number()?;
        self.expect(b'x')?;
        let rows = self.number()?;
        self.expect(b',')?;
        let x = self.number()?;
        self.expect(b',')?;
        let y = self.number()?;
        match self.text.get(self.at) {
            Some(b',') => {
                self.at += 1;
                let id = self.pane_number()?;
                self.panes += 1;
                if self.panes > MAX_PANES {
                    return Err(LayoutError("too many panes"));
                }
                Ok(Cell::Pane { id, cols, rows, x, y })
            }
            Some(&open @ (b'{' | b'[')) => {
                self.at += 1;
                let close = if open == b'{' { b'}' } else { b']' };
                let mut cells = vec![self.cell(depth + 1)?];
                while self.text.get(self.at) == Some(&b',') {
                    self.at += 1;
                    cells.push(self.cell(depth + 1)?);
                }
                self.expect(close)?;
                Ok(Cell::Split { side_by_side: open == b'{', cols, rows, x, y, cells })
            }
            _ => Err(LayoutError("a pane or a split was expected")),
        }
    }
}

/// A layout as tmux writes it: four hex digits of checksum, a comma, the cells. It is refused when the checksum does
/// not match what follows it, as tmux refuses it.
pub fn parse_layout(text: &str) -> Result<Cell, LayoutError> {
    let (sum, body) = text.split_once(',').ok_or(LayoutError("no checksum"))?;
    if sum.len() != 4 || u16::from_str_radix(sum, 16).ok() != Some(checksum(body)) {
        return Err(LayoutError("the checksum does not match"));
    }
    parse_cells(body)
}

/// The cells alone, without a checksum.
pub fn parse_cells(body: &str) -> Result<Cell, LayoutError> {
    let mut reading = Reading { text: body.as_bytes(), at: 0, panes: 0 };
    let cell = reading.cell(0)?;
    if reading.at != body.len() {
        return Err(LayoutError("something follows the layout"));
    }
    Ok(cell)
}

#[cfg(test)]
fn write_cells(cell: &Cell, out: &mut String) {
    use std::fmt::Write as _;
    match cell {
        Cell::Pane { id, cols, rows, x, y } => {
            let _ = write!(out, "{cols}x{rows},{x},{y},{id}");
        }
        Cell::Split { side_by_side, cols, rows, x, y, cells } => {
            let _ = write!(out, "{cols}x{rows},{x},{y}");
            out.push(if *side_by_side { '{' } else { '[' });
            for (n, cell) in cells.iter().enumerate() {
                if n > 0 {
                    out.push(',');
                }
                write_cells(cell, out);
            }
            out.push(if *side_by_side { '}' } else { ']' });
        }
    }
}

/// The layout as `select-layout` takes it, checksum in front (what the tests write to see that the parser reads it back).
#[cfg(test)]
pub fn format_layout(cell: &Cell) -> String {
    let mut body = String::new();
    write_cells(cell, &mut body);
    format!("{:04x},{body}", checksum(&body))
}

/// A name as a person gave it. tmux writes the name of a window or a session through `strvis`: no control character is
/// left in it and a backslash is two (`a\b` is kept as `a\\b`, a tab as `\t`, a byte it cannot show as `\ooo`). Here that is
/// undone, so that a name that goes out and comes back is the same.
pub fn unvis(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            let octal = bytes
                .get(at + 1..at + 4)
                .filter(|digits| digits[0] <= b'3' && digits.iter().all(|digit| (b'0'..=b'7').contains(digit)))
                .map(|digits| digits.iter().fold(0_u8, |sum, digit| sum.wrapping_mul(8).wrapping_add(digit - b'0')));
            let plain = match bytes.get(at + 1) {
                Some(b'\\') => Some(b'\\'),
                Some(b'n') => Some(b'\n'),
                Some(b'r') => Some(b'\r'),
                Some(b't') => Some(b'\t'),
                _ => None,
            };
            if let Some(byte) = octal {
                out.push(byte);
                at += 4;
                continue;
            }
            if let Some(byte) = plain {
                out.push(byte);
                at += 2;
                continue;
            }
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---- what the commands say ---------------------------------------------------------------------------------------------

/// What is sent to tmux. Every argument that a person or tmux named is put through `quote` (tmux's own parser reads the
/// line) and, where tmux takes it for a format, `format_text`.
pub mod cmd {
    /// An argument as one word of tmux's command language: in double quotes, with what the parser reads inside them made
    /// harmless (`\`, `"`, `$`) and every control character written as an escape, so that nothing in it can end the
    /// line, the word or the command. A NUL cannot be in a C string and is left out.
    pub fn quote(arg: &str) -> String {
        let mut out = String::with_capacity(arg.len() + 2);
        out.push('"');
        for c in arg.chars() {
            match c {
                '\\' | '"' | '$' => {
                    out.push('\\');
                    out.push(c);
                }
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\0' => {}
                c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\{:03o}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    /// Text that tmux will expand as a format (the name of a window, a folder to start in) so that it is itself: `#` is
    /// what begins `#(shell command)` and `#{variable}`, and `##` is a `#`.
    pub fn format_text(text: &str) -> String {
        text.replace('#', "##")
    }

    /// A word for a name or a folder: made literal, and quoted.
    fn literal(text: &str) -> String {
        quote(&format_text(text))
    }

    pub fn list_windows() -> String {
        "list-windows -F '#{window_id}\t#{window_index}\t#{window_active}\t#{window_layout}\t#{window_name}'".into()
    }

    pub fn list_panes() -> String {
        "list-panes -s -F '#{pane_id}\t#{window_id}\t#{pane_active}'".into()
    }

    /// What is needed to draw a pane that was already in use: where its cursor is, how long its history is, and the modes a
    /// program set on it before this client came.
    pub fn pane_state(pane: u32) -> String {
        format!(
            "display-message -p -t %{pane} '#{{history_size}}\t#{{cursor_x}}\t#{{cursor_y}}\t#{{cursor_flag}}\t\
             #{{keypad_cursor_flag}}\t#{{mouse_standard_flag}}\t#{{mouse_button_flag}}\t#{{mouse_any_flag}}\t#{{mouse_sgr_flag}}'"
        )
    }

    /// The screen of a pane as it is, escapes kept, one line for each row.
    pub fn capture_screen(pane: u32) -> String {
        format!("capture-pane -p -e -t %{pane}")
    }

    /// The last `lines` of what has scrolled off a pane, wrapped lines joined, escapes kept.
    pub fn capture_history(pane: u32, lines: usize) -> String {
        format!("capture-pane -p -e -J -S -{} -E -1 -t %{pane}", lines.max(1))
    }

    pub fn new_window(cwd: Option<&str>) -> String {
        match cwd {
            Some(dir) => format!("new-window -c {}", literal(dir)),
            None => "new-window".into(),
        }
    }

    pub fn split_window(pane: u32, side_by_side: bool, cwd: Option<&str>) -> String {
        let way = if side_by_side { "-h" } else { "-v" };
        match cwd {
            Some(dir) => format!("split-window {way} -t %{pane} -c {}", literal(dir)),
            None => format!("split-window {way} -t %{pane}"),
        }
    }

    pub fn kill_pane(pane: u32) -> String {
        format!("kill-pane -t %{pane}")
    }

    pub fn kill_window(window: u32) -> String {
        format!("kill-window -t @{window}")
    }

    pub fn rename_window(window: u32, name: &str) -> String {
        format!("rename-window -t @{window} {}", literal(name))
    }

    pub fn select_window(window: u32) -> String {
        format!("select-window -t @{window}")
    }

    pub fn select_pane(pane: u32) -> String {
        format!("select-pane -t %{pane}")
    }

    pub fn resize_pane(pane: u32, cols: Option<u16>, rows: Option<u16>) -> String {
        let mut line = format!("resize-pane -t %{pane}");
        if let Some(cols) = cols {
            line.push_str(&format!(" -x {cols}"));
        }
        if let Some(rows) = rows {
            line.push_str(&format!(" -y {rows}"));
        }
        line
    }

    /// How big this client is, which is how big tmux lays its windows out.
    pub fn client_size(cols: u16, rows: u16) -> String {
        format!("refresh-client -C {}x{}", cols.max(2), rows.max(1))
    }

    /// Flow control: tmux stops sending a pane that this client is too slow for, and says `%pause`.
    pub fn pause_after(seconds: u32) -> String {
        format!("refresh-client -f pause-after={seconds}")
    }

    pub fn resume_pane(pane: u32) -> String {
        format!("refresh-client -A %{pane}:continue")
    }

    pub fn detach() -> String {
        "detach-client".into()
    }

    /// Typed bytes, as keys: each byte is a hexadecimal key, so that nothing in them is read as a name, a quote or the
    /// end of the line. Cut into lines of at most `PER_LINE` bytes, so that a paste does not make one that is endless.
    pub fn send_keys(pane: u32, bytes: &[u8]) -> Vec<String> {
        bytes
            .chunks(PER_LINE)
            .map(|chunk| {
                let mut line = format!("send-keys -H -t %{pane}");
                for byte in chunk {
                    line.push_str(&format!(" {byte:02x}"));
                }
                line
            })
            .collect()
    }

    /// The most bytes one `send-keys` line carries.
    pub const PER_LINE: usize = 256;
}

// ---- what a window and a session look like -------------------------------------------------------------------------------

/// A tmux window as the person at Cursio is shown it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    pub id: u32,
    pub index: u32,
    pub name: String,
    pub active_pane: Option<u32>,
    pub zoomed: bool,
    /// What the window shows: every pane, or the one that is zoomed.
    pub layout: Option<Cell>,
    /// Every pane the window has, shown or not.
    pub panes: Vec<u32>,
}

/// What a window of Cursio is told of an attached session, whenever it changes: the whole of it, so that what is lost on
/// the way (a connection that dropped) is mended by the next.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The number the server gave the attachment.
    pub link: u32,
    pub session: String,
    /// The window in front.
    pub active: Option<u32>,
    pub windows: Vec<WindowState>,
    /// The attachment is over, and why: the windows stay read-only for a moment and then are gone.
    pub ended: Option<String>,
}

/// What Cursio asks of a tmux session, from a window or the command line.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Attach {
    /// A session by name, or `$N` by number; none is the one tmux would pick (the latest used).
    pub target: Option<String>,
    /// `tmux -L`: the socket name of the server, none for the default one.
    pub socket: Option<String>,
    /// How big the windows of this client are laid out, in cells.
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    /// How much history of each pane is brought along.
    pub scrollback: usize,
}

/// What a person does to an attached session.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Op {
    NewWindow { cwd: Option<String> },
    Split { pane: u32, side_by_side: bool, cwd: Option<String> },
    KillWindow { window: u32 },
    KillPane { pane: u32 },
    Rename { window: u32, name: String },
    SelectWindow { window: u32 },
    SelectPane { pane: u32 },
    Resize { pane: u32, cols: Option<u16>, rows: Option<u16> },
    /// The room for panes changed.
    Size { cols: u16, rows: u16 },
    /// Let go of the session, which stays where it is.
    Detach,
}

impl Op {
    /// The line that does it.
    pub fn line(&self) -> String {
        match self {
            Op::NewWindow { cwd } => cmd::new_window(cwd.as_deref()),
            Op::Split { pane, side_by_side, cwd } => cmd::split_window(*pane, *side_by_side, cwd.as_deref()),
            Op::KillWindow { window } => cmd::kill_window(*window),
            Op::KillPane { pane } => cmd::kill_pane(*pane),
            Op::Rename { window, name } => cmd::rename_window(*window, name),
            Op::SelectWindow { window } => cmd::select_window(*window),
            Op::SelectPane { pane } => cmd::select_pane(*pane),
            Op::Resize { pane, cols, rows } => cmd::resize_pane(*pane, *cols, *rows),
            Op::Size { cols, rows } => cmd::client_size(*cols, *rows),
            Op::Detach => cmd::detach(),
        }
    }
}

/// A session of tmux, as `list-sessions` tells it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: u32,
    pub name: String,
    pub windows: u32,
    pub attached: u32,
}

/// What `list-sessions -F` is asked for: tab-separated, the name last.
pub const LIST_SESSIONS: &str = "#{session_id}\t#{session_windows}\t#{session_attached}\t#{session_name}";

/// The rows of what `LIST_SESSIONS` gave; what does not read is left out.
pub fn read_sessions(text: &str) -> Vec<SessionRow> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(4, '\t');
            let id = id_of('$', fields.next()?)?;
            Some(SessionRow {
                id,
                windows: fields.next()?.parse().ok()?,
                attached: fields.next()?.parse().ok()?,
                name: unvis(fields.next()?),
            })
        })
        .collect()
}

/// One window of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Win {
    pub id: u32,
    pub index: Option<u32>,
    pub name: String,
    pub layout: Option<Cell>,
    /// The layout of what is shown, when that is not all of it (a zoomed pane).
    pub visible: Option<Cell>,
    pub active_pane: Option<u32>,
    pub zoomed: bool,
}

/// A session as it is heard: its windows, and which is in front.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub session: Option<(u32, String)>,
    pub windows: Vec<Win>,
    pub active: Option<u32>,
}

impl Model {
    fn window(&mut self, id: u32) -> Option<&mut Win> {
        self.windows.iter_mut().find(|window| window.id == id)
    }

    /// Takes what tmux said. Whether it changed anything that is shown.
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::SessionChanged { session, name } => {
                let changed = self.session.as_ref() != Some(&(*session, name.clone()));
                if changed {
                    // Another session: what was known of the one before is no longer so.
                    if self.session.as_ref().is_some_and(|(id, _)| id != session) {
                        self.windows.clear();
                        self.active = None;
                    }
                    self.session = Some((*session, name.clone()));
                }
                changed
            }
            Event::SessionRenamed { session, name } => match &mut self.session {
                Some((id, own)) if id == session && own != name => {
                    *own = name.clone();
                    true
                }
                _ => false,
            },
            Event::WindowAdd { window } => {
                if self.windows.iter().any(|known| known.id == *window) {
                    return false;
                }
                self.windows.push(Win {
                    id: *window,
                    index: None,
                    name: String::new(),
                    layout: None,
                    visible: None,
                    active_pane: None,
                    zoomed: false,
                });
                true
            }
            Event::WindowClose { window } => {
                let before = self.windows.len();
                self.windows.retain(|known| known.id != *window);
                if self.active == Some(*window) {
                    self.active = None;
                }
                self.windows.len() != before
            }
            Event::WindowRenamed { window, name } => match self.window(*window) {
                Some(known) if known.name != *name => {
                    known.name = name.clone();
                    true
                }
                _ => false,
            },
            Event::LayoutChange { window, layout, visible, flags } => {
                let Ok(full) = parse_layout(layout) else {
                    return false;
                };
                let zoomed = flags.contains('Z');
                let shown = match visible {
                    Some(text) if zoomed => parse_layout(text).ok(),
                    _ => None,
                };
                // A window that was not heard of (its `%window-add` came before the first look at the session, or was lost) is
                // one now: tmux says a layout only of the windows of the session.
                if self.window(*window).is_none() {
                    self.windows.push(Win { id: *window, index: None, name: String::new(), layout: None, visible: None, active_pane: None, zoomed: false });
                }
                let known = self.window(*window).expect("it was just added");
                let changed = known.layout.as_ref() != Some(&full) || known.visible != shown || known.zoomed != zoomed;
                known.layout = Some(full);
                known.visible = shown;
                known.zoomed = zoomed;
                changed
            }
            Event::WindowPaneChanged { window, pane } => match self.window(*window) {
                Some(known) if known.active_pane != Some(*pane) => {
                    known.active_pane = Some(*pane);
                    true
                }
                _ => false,
            },
            Event::SessionWindowChanged { session, window } => {
                if self.session.as_ref().is_some_and(|(id, _)| id == session) && self.active != Some(*window) {
                    self.active = Some(*window);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// What `list-windows` gave (`cmd::list_windows`): the windows there are, in their places, as they are now. What the
    /// session said of a window before is kept where the answer does not say otherwise.
    pub fn load_windows(&mut self, lines: &[String]) -> bool {
        let before = self.clone();
        let mut windows = Vec::new();
        let mut active = None;
        for line in lines {
            let mut fields = line.splitn(5, '\t');
            let (Some(id), Some(index), Some(in_front), Some(layout), Some(name)) =
                (fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Some(id) = id_of('@', id) else { continue };
            let mut window = self.windows.iter().find(|known| known.id == id).cloned().unwrap_or(Win {
                id,
                index: None,
                name: String::new(),
                layout: None,
                visible: None,
                active_pane: None,
                zoomed: false,
            });
            window.index = index.parse().ok();
            window.name = unvis(name);
            if let Ok(cell) = parse_layout(layout) {
                // A zoomed window shows one pane: its full layout is not what this says, and `%layout-change` tells it.
                if !window.zoomed {
                    window.layout = Some(cell);
                }
            }
            if in_front == "1" {
                active = Some(id);
            }
            windows.push(window);
        }
        windows.sort_by_key(|window| (window.index.unwrap_or(u32::MAX), window.id));
        self.windows = windows;
        if active.is_some() {
            self.active = active;
        }
        *self != before
    }

    /// What `list-panes -s` gave (`cmd::list_panes`): which pane has the keyboard in each window.
    pub fn load_panes(&mut self, lines: &[String]) -> bool {
        let mut changed = false;
        for line in lines {
            let mut fields = line.split('\t');
            let (Some(pane), Some(window), Some(active)) = (fields.next(), fields.next(), fields.next()) else {
                continue;
            };
            let (Some(pane), Some(window)) = (id_of('%', pane), id_of('@', window)) else {
                continue;
            };
            if active == "1"
                && let Some(known) = self.window(window)
                && known.active_pane != Some(pane)
            {
                known.active_pane = Some(pane);
                changed = true;
            }
        }
        changed
    }

    /// Every pane of every window, with the size the layout gives it.
    pub fn panes(&self) -> Vec<(u32, u32, u16, u16)> {
        let mut out = Vec::new();
        for window in &self.windows {
            if let Some(layout) = &window.layout {
                for (pane, cols, rows) in layout.panes() {
                    out.push((window.id, pane, cols, rows));
                }
            }
        }
        out
    }

    /// What a window of Cursio is told.
    pub fn state(&self, link: u32, ended: Option<String>) -> State {
        State {
            link,
            session: self.session.as_ref().map(|(_, name)| name.clone()).unwrap_or_default(),
            active: self.active,
            windows: self
                .windows
                .iter()
                .enumerate()
                .map(|(n, window)| WindowState {
                    id: window.id,
                    index: window.index.unwrap_or(n as u32),
                    name: window.name.clone(),
                    active_pane: window.active_pane,
                    zoomed: window.zoomed,
                    layout: window.visible.clone().or_else(|| window.layout.clone()),
                    panes: window.layout.as_ref().map(|layout| layout.panes().into_iter().map(|(id, ..)| id).collect()).unwrap_or_default(),
                })
                .collect(),
            ended,
        }
    }
}

// ---- how the window's panes are named ------------------------------------------------------------------------------------

/// Where the numbers of the panes of tmux start, far above the ones that windows and the command line count up from
/// (`wire::LAUNCHED_FROM` is 1 << 20): a pane of tmux has the number `TMUX_FROM + link * TMUX_SPAN + tmux's own`.
pub const TMUX_FROM: u32 = 1 << 30;

/// How many panes one attachment may number: a tmux that has made more than that starts again at its first.
pub const TMUX_SPAN: u32 = 1 << 20;

/// The number a pane of tmux has in Cursio.
pub fn cursio_pane(link: u32, pane: u32) -> u32 {
    TMUX_FROM + (link % 1024) * TMUX_SPAN + pane % TMUX_SPAN
}

/// Which attachment and which pane of tmux a number of Cursio's is, if it is one of them.
pub fn tmux_pane(id: u32) -> Option<(u32, u32)> {
    let offset = id.checked_sub(TMUX_FROM)?;
    Some((offset / TMUX_SPAN, offset % TMUX_SPAN))
}

#[cfg(test)]
mod tests;
