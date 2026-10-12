//! What programs say to the terminal with escape sequences, and the emulator
//! underneath ignores.
//!
//! Coding agents, and anything else that wants to be looked at, say so with
//! an operating system command: `ESC ] 9 ; text` (iTerm2), `ESC ] 777 ;
//! notify ; title ; body` (rxvt, Konsole, foot) or the kitty protocol,
//! `ESC ] 99 ; keys ; text`. They end with a bell or with `ESC \`.
//!
//! One of the `777` ones is not for the user: with the title
//! `warp://cli-agent` the body is a JSON report of how an agent is (a turn
//! begins, a permission is asked, it is done), which Warp made up and agents
//! speak to any terminal that says it can hear it, with
//! `WARP_CLI_AGENT_PROTOCOL_VERSION` in the environment of what runs in it.
//!
//! All of them are picked out of the bytes on the way in. The bytes arrive in
//! pieces cut anywhere, so the scanner remembers where it was.

use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::term::{Config, Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// What the emulator is set to, for a terminal that keeps `scrollback` lines: the window's, and the server's, which
/// reads the same bytes and answers what a program asks. Both follow the kitty keyboard protocol (the server
/// answers `CSI ? u`, and the window knows which flags are on, to tell the keys by them).
///
/// `osc52` is what a program may do with the clipboard. The window takes a program's write (when the person is
/// looking at it, and the setting lets it): a program only ever puts something there. The server lets a read
/// through to be answered with an empty clipboard, so a program that asks is not left waiting, and never sees what
/// the person copied.
pub fn emulator(scrollback: usize, osc52: Osc52) -> Config {
    Config { scrolling_history: scrollback, osc52, kitty_keyboard: true, ..Config::default() }
}

/// The answer to `CSI > q` (XTVERSION): what the terminal is, and which version. xterm made the question up and kitty,
/// foot and WezTerm answer in the same shape, `name(version)` in a device control string; a program matches on the
/// name to learn what it may use, instead of asking for each thing.
pub fn version_reply() -> String {
    format!("\x1bP>|Cursio({})\x1b\\", env!("CARGO_PKG_VERSION"))
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Ask {
    #[default]
    Ground,
    Escape,
    /// After `CSI`.
    Csi,
    /// After `CSI >`.
    Marked,
    /// After `CSI > 0`.
    Zero,
    /// In an operating system command.
    Osc,
    /// In one, after an Escape.
    OscEscape,
}

/// What the output holds that the emulator underneath does not act on, and where it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    /// `CSI > q`: what terminal is this?
    Version,
    /// `OSC 133 ; B`: the prompt ends here, and began `up` rows above (the line feeds since `OSC 133 ; A`).
    PromptEnd { up: u16 },
}

/// Finds what a program says that the emulator underneath does not act on, in order, with where each ends. The bytes
/// arrive in pieces cut anywhere, so it remembers where it was.
#[derive(Default)]
pub struct Taps {
    state: Ask,
    /// The first bytes of the operating system command that is being read: enough to tell `133;A` from the rest.
    command: [u8; 16],
    length: usize,
    /// The line feeds since a prompt began, while one has begun and not ended.
    prompt: Option<u16>,
    /// The prompt that began is the one that asks for the rest of a command (`k=s` or `k=c`), which is not marked.
    continuation: bool,
}

impl Taps {
    /// What was said in `bytes`, with the offset just after each.
    pub fn hear(&mut self, bytes: &[u8]) -> Vec<(usize, Tap)> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            if self.state == Ask::Ground {
                // Nearly everything is text, which says nothing; while a prompt is drawn its line feeds are counted.
                let counting = self.prompt.is_some();
                match bytes[at..].iter().position(|&byte| byte == ESC || (counting && byte == b'\n')) {
                    Some(offset) => {
                        at += offset;
                        if bytes[at] == b'\n' {
                            self.prompt = self.prompt.map(|lines| lines.saturating_add(1));
                        } else {
                            self.state = Ask::Escape;
                        }
                        at += 1;
                    }
                    None => break,
                }
                continue;
            }
            let byte = bytes[at];
            at += 1;
            self.state = match (self.state, byte) {
                (Ask::Osc, BEL) | (Ask::OscEscape, b'\\') => {
                    self.command_ends(at, &mut found);
                    Ask::Ground
                }
                (Ask::Osc, ESC) => Ask::OscEscape,
                (Ask::Osc | Ask::OscEscape, CAN | SUB) => Ask::Ground,
                (Ask::Osc, _) => {
                    if self.length < self.command.len() {
                        self.command[self.length] = byte;
                        self.length += 1;
                    }
                    Ask::Osc
                }
                (Ask::OscEscape, ESC) => Ask::OscEscape,
                (Ask::OscEscape, _) => Ask::Ground,
                (_, ESC) => Ask::Escape,
                (Ask::Escape, b'[') => Ask::Csi,
                (Ask::Escape, b']') => {
                    self.length = 0;
                    Ask::Osc
                }
                (Ask::Csi, b'>') => Ask::Marked,
                (Ask::Marked, b'0') => Ask::Zero,
                (Ask::Marked | Ask::Zero, b'q') => {
                    found.push((at, Tap::Version));
                    Ask::Ground
                }
                _ => Ask::Ground,
            };
        }
        found
    }

    /// An operating system command ended at `end`.
    fn command_ends(&mut self, end: usize, found: &mut Vec<(usize, Tap)>) {
        let command = &self.command[..self.length];
        let Some(rest) = command.strip_prefix(b"133;") else {
            return;
        };
        let (kind, rest) = (rest.first().copied(), rest.get(1..).unwrap_or_default());
        // `A` or `B` alone, or with what follows after a semicolon.
        if !rest.is_empty() && rest[0] != b';' {
            return;
        }
        match kind {
            Some(b'A') => {
                self.prompt = Some(0);
                self.continuation = rest.windows(3).any(|key| key == b"k=s" || key == b"k=c");
            }
            Some(b'B') => {
                if let Some(up) = self.prompt.take()
                    && !self.continuation
                {
                    found.push((end, Tap::PromptEnd { up }));
                }
            }
            _ => {}
        }
    }
}

/// Gives the emulator what a program printed, in pieces that end where something the emulator does not act on does, and
/// does what is due at each. A program asks for the version, and then for its device attributes, which the emulator
/// does answer, and reads on until that second answer comes: so the answer to the first (put among the emulator's own
/// replies in `replies`, which are sent in order, if there is anyone to answer) has to come before it. And where a
/// prompt ends, the row the cursor is on is marked (see `marks`), which can only be done where the cursor has come to.
pub fn advance<L: EventListener>(
    parser: &mut Processor<StdSyncHandler>,
    term: &mut Term<L>,
    taps: &mut Taps,
    replies: Option<&dyn EventListener>,
    bytes: &[u8],
) {
    let mut from = 0;
    for (end, tap) in taps.hear(bytes) {
        parser.advance(term, &bytes[from..end]);
        from = end;
        match tap {
            Tap::Version => {
                if let Some(replies) = replies {
                    replies.send_event(PtyEvent::PtyWrite(version_reply()));
                }
            }
            // Under a held update the bytes have not been acted on yet, and the cursor is not where the prompt ended.
            Tap::PromptEnd { up } => {
                if parser.sync_bytes_count() == 0 {
                    crate::marks::tag(term, up);
                }
            }
        }
    }
    parser.advance(term, &bytes[from..]);
}

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// A command longer than this is not a notification.
const LIMIT: usize = 4096;
/// A report of an agent may say what a tool is about to be given, which is
/// as long as a file may be; what is longer is not looked at.
pub const REPORT_LIMIT: usize = 64 * 1024;
/// What is shown of a title, and of the text.
const TITLE_LEN: usize = 80;
const BODY_LEN: usize = 240;
/// The title of a `777` notification that is an agent's report.
const REPORT_TITLE: &str = "warp://cli-agent";

/// What a program asked to be told to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: Option<String>,
    pub body: String,
}

/// What was said in the output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Something for the user to be told.
    Notice(Notice),
    /// An agent's report of how it is: the JSON it was said in.
    Report(String),
    /// What `cursio acp` says of the conversation, for a window that shows it
    /// in its own way: the JSON it was said in (see `chat`).
    Chat(String),
}

#[derive(Clone, Copy, Default)]
enum State {
    /// Plain output.
    #[default]
    Ground,
    /// After an escape.
    Escape,
    /// Inside an operating system command, collecting it.
    Command,
    /// An escape inside one: the end of it, or the start of something else.
    CommandEscape,
    /// Inside one that is too long to be of use.
    Skip,
    SkipEscape,
}

pub struct Scanner {
    state: State,
    command: Vec<u8>,
    /// A notification of the kitty protocol, which may come in pieces.
    kitty: Option<(String, String)>,
    /// How long a command may be.
    limit: usize,
}

impl Default for Scanner {
    fn default() -> Scanner {
        Scanner::with_limit(LIMIT)
    }
}

impl Scanner {
    /// A scanner that takes commands up to so long.
    pub fn with_limit(limit: usize) -> Scanner {
        Scanner { state: State::default(), command: Vec::new(), kitty: None, limit }
    }

    /// Looks through output for requests to tell the user something, which
    /// are handed back in order. What agents report is not one.
    #[cfg(test)]
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Notice> {
        self.hear(bytes)
            .into_iter()
            .filter_map(|heard| match heard {
                Heard::Notice(notice) => Some(notice),
                Heard::Report(_) | Heard::Chat(_) => None,
            })
            .collect()
    }

    /// Looks through output for everything that was said in it, in order.
    pub fn hear(&mut self, bytes: &[u8]) -> Vec<Heard> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            if matches!(self.state, State::Ground) {
                // Nearly everything is text, which holds nothing of interest.
                match bytes[at..].iter().position(|&byte| byte == ESC) {
                    Some(offset) => {
                        at += offset + 1;
                        self.state = State::Escape;
                    }
                    None => break,
                }
                continue;
            }
            let byte = bytes[at];
            at += 1;
            self.step(byte, &mut found);
        }
        found
    }

    fn step(&mut self, byte: u8, found: &mut Vec<Heard>) {
        self.state = match (self.state, byte) {
            (State::Ground, ESC) => State::Escape,
            (State::Ground, _) => State::Ground,

            (State::Escape, b']') => self.begin(),
            (State::Escape, ESC) => State::Escape,
            (State::Escape, _) => State::Ground,

            (State::Command, BEL) => self.finish(found),
            (State::Command, ESC) => State::CommandEscape,
            (State::Command, CAN | SUB) => State::Ground,
            (State::Command, _) => {
                if self.command.len() >= self.limit {
                    self.command.clear();
                    State::Skip
                } else {
                    self.command.push(byte);
                    State::Command
                }
            }

            (State::CommandEscape, b'\\') => self.finish(found),
            (State::CommandEscape, b']') => self.begin(),
            (State::CommandEscape, ESC) => State::Escape,
            (State::CommandEscape, _) => State::Ground,

            (State::Skip, BEL | CAN | SUB) => State::Ground,
            (State::Skip, ESC) => State::SkipEscape,
            (State::Skip, _) => State::Skip,

            (State::SkipEscape, b'\\') => State::Ground,
            (State::SkipEscape, b']') => self.begin(),
            (State::SkipEscape, ESC) => State::Escape,
            (State::SkipEscape, _) => State::Ground,
        };
    }

    fn begin(&mut self) -> State {
        self.command.clear();
        State::Command
    }

    fn finish(&mut self, found: &mut Vec<Heard>) -> State {
        let text = String::from_utf8_lossy(&self.command).into_owned();
        self.command.clear();
        if let Some(heard) = self.parse(&text) {
            found.push(heard);
        }
        State::Ground
    }

    fn parse(&mut self, command: &str) -> Option<Heard> {
        let (code, rest) = command.split_once(';')?;
        match code {
            "9" => iterm(rest).map(Heard::Notice),
            "777" => match report(rest) {
                Some(Some(body)) => Some(Heard::Report(body.to_string())),
                // It says it is a report and has none: not to be shown either.
                Some(None) => None,
                None => rxvt(rest).map(Heard::Notice),
            },
            "99" => self.kitty(rest).map(Heard::Notice),
            crate::chat::EVENT_CODE => Some(Heard::Chat(rest.to_string())),
            _ => None,
        }
    }

    fn kitty(&mut self, rest: &str) -> Option<Notice> {
        let (keys, payload) = rest.split_once(';')?;
        let mut done = true;
        let mut kind = "title";
        let mut encoded = false;
        for key in keys.split(':') {
            match key.split_once('=') {
                Some(("d", "0")) => done = false,
                Some(("p", value)) => kind = value,
                Some(("e", "1")) => encoded = true,
                _ => {}
            }
        }
        // Text that is not plain, and what is not text, is not shown.
        if encoded || !matches!(kind, "title" | "body") {
            self.kitty = None;
            return None;
        }
        let (title, body) = self.kitty.get_or_insert_with(Default::default);
        let part = if kind == "title" { title } else { body };
        if part.len() < LIMIT {
            part.push_str(payload);
        }
        if !done {
            return None;
        }
        let (title, body) = self.kitty.take()?;
        let (title, body) = (clean(&title, TITLE_LEN), clean(&body, BODY_LEN));
        match (title.is_empty(), body.is_empty()) {
            (true, true) => None,
            (false, true) => Some(Notice {
                title: None,
                body: clean(&title, BODY_LEN),
            }),
            (true, false) => Some(Notice { title: None, body }),
            (false, false) => Some(Notice {
                title: Some(title),
                body,
            }),
        }
    }
}

/// `9;text`. The same number is also what ConEmu uses for its own commands
/// (a progress bar, a working directory), which are not messages.
fn iterm(rest: &str) -> Option<Notice> {
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && (digits == rest.len() || rest.as_bytes()[digits] == b';') {
        return None;
    }
    let body = clean(rest, BODY_LEN);
    (!body.is_empty()).then_some(Notice { title: None, body })
}

/// `777;notify;warp://cli-agent;body`: the body, when there is one. `None`
/// when it is not one of these.
fn report(rest: &str) -> Option<Option<&str>> {
    let rest = rest.strip_prefix("notify;")?.strip_prefix(REPORT_TITLE)?;
    match rest.strip_prefix(';') {
        Some(body) => Some((!body.trim().is_empty()).then_some(body)),
        None if rest.is_empty() => Some(None),
        // A longer title that merely begins so.
        None => None,
    }
}

/// `777;notify;title;body`.
fn rxvt(rest: &str) -> Option<Notice> {
    let rest = rest.strip_prefix("notify;")?;
    let (title, body) = match rest.split_once(';') {
        Some((title, body)) => (clean(title, TITLE_LEN), clean(body, BODY_LEN)),
        None => (String::new(), clean(rest, BODY_LEN)),
    };
    match (title.is_empty(), body.is_empty()) {
        (true, true) => None,
        (false, true) => Some(Notice {
            title: None,
            body: title,
        }),
        (true, false) => Some(Notice { title: None, body }),
        (false, false) => Some(Notice {
            title: Some(title),
            body,
        }),
    }
}

/// One line of printable text of a sensible length.
fn clean(text: &str, limit: usize) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        return flat;
    }
    let mut short: String = flat.chars().take(limit.saturating_sub(1)).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(bytes: &[u8]) -> Vec<Notice> {
        Scanner::default().feed(bytes)
    }

    fn body(text: &str) -> Notice {
        Notice {
            title: None,
            body: text.to_string(),
        }
    }

    #[test]
    fn a_plain_message_ends_with_a_bell_or_a_string_terminator() {
        assert_eq!(scan(b"\x1b]9;build done\x07"), vec![body("build done")]);
        assert_eq!(scan(b"\x1b]9;build done\x1b\\"), vec![body("build done")]);
    }

    #[test]
    fn text_around_it_is_left_alone() {
        let found = scan(b"hello \x1b[31mred\x1b[0m\r\n\x1b]9;ready\x07more\r\n");
        assert_eq!(found, vec![body("ready")]);
    }

    #[test]
    fn it_is_found_when_the_bytes_come_one_at_a_time() {
        let mut scanner = Scanner::default();
        let mut found = Vec::new();
        for byte in b"x\x1b]777;notify;Claude;Needs approval\x1b\\y\x1b]9;two\x07" {
            found.extend(scanner.feed(&[*byte]));
        }
        assert_eq!(
            found,
            vec![
                Notice {
                    title: Some("Claude".into()),
                    body: "Needs approval".into()
                },
                body("two"),
            ]
        );
    }

    #[test]
    fn rxvt_style_may_leave_out_either_part() {
        assert_eq!(
            scan(b"\x1b]777;notify;Title;Text\x07"),
            vec![Notice {
                title: Some("Title".into()),
                body: "Text".into()
            }]
        );
        assert_eq!(scan(b"\x1b]777;notify;Only\x07"), vec![body("Only")]);
        assert_eq!(scan(b"\x1b]777;notify;;Text\x07"), vec![body("Text")]);
        assert_eq!(scan(b"\x1b]777;notify;;\x07"), vec![]);
        // Other things said with 777 are not notifications.
        assert_eq!(scan(b"\x1b]777;preexec\x07"), vec![]);
    }

    #[test]
    fn conemu_commands_that_share_the_number_are_not_messages() {
        assert_eq!(scan(b"\x1b]9;4;1;50\x07"), vec![]);
        assert_eq!(scan(b"\x1b]9;9;/Users/me\x07"), vec![]);
        assert_eq!(scan(b"\x1b]9;4\x07"), vec![]);
        // Text that merely starts with a number is.
        assert_eq!(scan(b"\x1b]9;3 tests failed\x07"), vec![body("3 tests failed")]);
    }

    #[test]
    fn other_commands_pass_unnoticed() {
        // Title, colours, hyperlinks, the clipboard, the working directory.
        assert_eq!(scan(b"\x1b]0;a title\x07\x1b]8;;https://x.y\x07\x1b]7;file:///tmp\x07"), vec![]);
        assert_eq!(scan(b"\x1b]52;c;aGk=\x07\x1b]11;?\x07"), vec![]);
    }

    #[test]
    fn what_is_shown_is_one_line_of_sensible_length() {
        assert_eq!(scan(b"\x1b]9;  two\tlines\r\nof   text \x07"), vec![body("two lines of text")]);
        assert_eq!(scan("\x1b]9;готово ✅\x07".as_bytes()), vec![body("готово ✅")]);
        let long = format!("\x1b]9;{}\x07", "a".repeat(1000));
        let found = scan(long.as_bytes());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].body.chars().count(), BODY_LEN);
        assert!(found[0].body.ends_with('…'));
        assert_eq!(scan(b"\x1b]9;\x07"), vec![]);
        assert_eq!(scan(b"\x1b]9;   \x07"), vec![]);
    }

    #[test]
    fn a_command_that_never_ends_is_dropped_and_what_follows_is_not_lost() {
        let mut bytes = b"\x1b]9;".to_vec();
        bytes.extend(std::iter::repeat_n(b'x', LIMIT * 3));
        bytes.extend(b"\x07\x1b]9;after\x07");
        assert_eq!(scan(&bytes), vec![body("after")]);
    }

    #[test]
    fn an_aborted_command_gives_nothing() {
        assert_eq!(scan(b"\x1b]9;half\x18text\x07"), vec![]);
        // A new escape inside it starts something else.
        assert_eq!(scan(b"\x1b]9;half\x1b[0mtext\x07"), vec![]);
        assert_eq!(scan(b"\x1b]9;half\x1b]9;whole\x07"), vec![body("whole")]);
    }

    #[test]
    fn a_stray_escape_does_not_confuse_it() {
        assert_eq!(scan(b"\x1b\x1b\x1b]9;ok\x07"), vec![body("ok")]);
        assert_eq!(scan(b"\x1b[?25l\x1b]9;ok\x07"), vec![body("ok")]);
        assert_eq!(scan(b"\x1b"), vec![]);
    }

    #[test]
    fn kitty_notifications_come_whole_or_in_pieces() {
        assert_eq!(scan(b"\x1b]99;;Hello\x1b\\"), vec![body("Hello")]);
        assert_eq!(
            scan(b"\x1b]99;i=1:d=0:p=title;Build\x1b\\\x1b]99;i=1:p=body;passed\x1b\\"),
            vec![Notice {
                title: Some("Build".into()),
                body: "passed".into()
            }]
        );
        // Not text, or not plain.
        assert_eq!(scan(b"\x1b]99;i=1:p=close;\x1b\\"), vec![]);
        assert_eq!(scan(b"\x1b]99;e=1;SGVsbG8=\x1b\\"), vec![]);
    }

    fn hear(bytes: &[u8]) -> Vec<Heard> {
        Scanner::with_limit(REPORT_LIMIT).hear(bytes)
    }

    fn said(json: &str, end: &[u8]) -> Vec<u8> {
        let mut bytes = b"\x1b]777;notify;warp://cli-agent;".to_vec();
        bytes.extend(json.as_bytes());
        bytes.extend(end);
        bytes
    }

    #[test]
    fn an_agents_report_is_told_apart_from_a_message_for_the_user() {
        let json = r#"{"v":1,"agent":"omp","event":"stop","response":"a; b"}"#;
        for end in [&b"\x07"[..], &b"\x1b\\"[..]] {
            let bytes = said(json, end);
            // Nobody is to be shown it...
            assert_eq!(scan(&bytes), vec![]);
            // ...and whoever listens for what agents say has it whole, with the
            // semicolon that is in it.
            assert_eq!(hear(&bytes), vec![Heard::Report(json.to_string())]);
        }
        // Text around it, and a message of the usual kind beside it.
        let mut bytes = b"hi\r\n\x1b]9;built\x07".to_vec();
        bytes.extend(said(json, b"\x07"));
        bytes.extend(b"\r\nbye");
        assert_eq!(scan(&bytes), vec![body("built")]);
        assert_eq!(hear(&bytes), vec![Heard::Notice(body("built")), Heard::Report(json.to_string())]);
    }

    #[test]
    fn a_report_comes_in_pieces_like_the_rest() {
        let json = r#"{"event":"prompt_submit","query":"fix it"}"#;
        let bytes = said(json, b"\x07");
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        let mut heard = Vec::new();
        for byte in &bytes {
            heard.extend(scanner.hear(&[*byte]));
        }
        assert_eq!(heard, vec![Heard::Report(json.to_string())]);
    }

    #[test]
    fn what_merely_begins_like_a_report_is_a_message_and_a_report_with_nothing_is_nothing() {
        assert_eq!(
            scan(b"\x1b]777;notify;warp://cli-agent-two;text\x07"),
            vec![Notice { title: Some("warp://cli-agent-two".into()), body: "text".into() }]
        );
        assert_eq!(hear(b"\x1b]777;notify;warp://cli-agent\x07"), vec![]);
        assert_eq!(hear(b"\x1b]777;notify;warp://cli-agent;\x07"), vec![]);
        assert_eq!(hear(b"\x1b]777;notify;warp://cli-agent;  \x07"), vec![]);
        assert_eq!(scan(b"\x1b]777;notify;warp://cli-agent;\x07"), vec![]);
    }

    #[test]
    fn a_long_report_is_for_the_scanner_that_was_told_to_take_it() {
        let json = format!(r#"{{"event":"permission_request","tool_input":{{"command":"{}"}}}}"#, "x".repeat(10_000));
        let bytes = said(&json, b"\x07");
        // One that is made for messages drops it, and goes on.
        let mut notices = Scanner::default();
        let mut more = bytes.clone();
        more.extend(b"\x1b]9;after\x07");
        assert_eq!(notices.hear(&more), vec![Heard::Notice(body("after"))]);
        assert_eq!(hear(&bytes), vec![Heard::Report(json)]);
    }

    #[test]
    fn plenty_of_output_is_scanned_quickly() {
        let line = b"\x1b[38;5;196mhello world, this is output\x1b[0m\r\n";
        let bytes: Vec<u8> = line.iter().cycle().take(8 * 1024 * 1024).copied().collect();
        let started = std::time::Instant::now();
        let mut scanner = Scanner::default();
        assert!(scanner.feed(&bytes).is_empty());
        // Debug builds are slow; what matters is that it is not absurd.
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
    }

    #[test]
    fn what_a_conversation_says_for_a_window_is_heard_by_the_window_alone() {
        let json = r#"{"t":"said","text":"a; b\n```rust\nfn main() {}\n```","fresh":false}"#;
        let mut bytes = b"before\r\n".to_vec();
        bytes.extend(format!("\x1b]7700;{json}\x07").bytes());
        bytes.extend(format!("\x1b]7700;{json}\x1b\\").bytes());
        bytes.extend(b"\x1b]9;built\x07after");
        // Nobody is shown it, and the notice beside it is not lost.
        assert_eq!(scan(&bytes), vec![body("built")]);
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        assert_eq!(
            scanner.hear(&bytes),
            vec![Heard::Chat(json.to_string()), Heard::Chat(json.to_string()), Heard::Notice(body("built"))]
        );
        // It comes in pieces like the rest.
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        let mut heard = Vec::new();
        for byte in &bytes {
            heard.extend(scanner.hear(&[*byte]));
        }
        assert_eq!(heard.len(), 3, "{heard:?}");
    }

    // ---- what the emulator is set to ----------------------------------------

    use alacritty_terminal::grid::Dimensions;
    use alacritty_terminal::term::TermMode;
    use std::sync::{Arc, Mutex};

    struct Size;
    impl Dimensions for Size {
        fn total_lines(&self) -> usize {
            24
        }
        fn screen_lines(&self) -> usize {
            24
        }
        fn columns(&self) -> usize {
            80
        }
    }

    #[derive(Clone, Default)]
    struct Recorder(Arc<Mutex<Vec<PtyEvent>>>);
    impl EventListener for Recorder {
        fn send_event(&self, event: PtyEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    /// An emulator, set as the window and the server set theirs, that has been given `bytes`, and what it had to say.
    fn run(osc52: Osc52, bytes: &[u8]) -> (Term<Recorder>, Vec<PtyEvent>) {
        let events = Recorder::default();
        let mut term = Term::new(emulator(100, osc52), &Size, events.clone());
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes);
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        (term, said)
    }

    /// What goes back to the program: the replies, and an empty clipboard for a program that asked for it.
    fn back(events: &[PtyEvent]) -> String {
        events
            .iter()
            .filter_map(|event| match event {
                PtyEvent::PtyWrite(text) => Some(text.clone()),
                PtyEvent::ClipboardLoad(_, format) => Some(format("")),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_program_is_told_which_kitty_keyboard_flags_are_on() {
        // Nothing asked for yet; the query is answered all the same, which is how a program learns it may ask.
        assert_eq!(back(&run(Osc52::OnlyCopy, b"\x1b[?u").1), "\x1b[?0u");
        // Pushed, stacked, and taken off again.
        let (term, said) = run(Osc52::OnlyCopy, b"\x1b[>1u\x1b[?u\x1b[>11u\x1b[?u\x1b[<u\x1b[?u\x1b[<u\x1b[?u");
        assert_eq!(back(&said), "\x1b[?1u\x1b[?11u\x1b[?1u\x1b[?0u");
        assert!(!term.mode().intersects(TermMode::KITTY_KEYBOARD_PROTOCOL));
    }

    #[test]
    fn a_program_can_set_the_kitty_flags_instead_of_stacking_them() {
        // All of them are replaced, the ones named are added, the ones named are taken away. The core keeps what was set
        // in the screen's mode, which is what the keys are told by, and does not touch the stack that a query is
        // answered from: so it is the mode that is looked at.
        let after = |bytes: &[u8]| run(Osc52::OnlyCopy, bytes).0.mode().intersection(TermMode::KITTY_KEYBOARD_PROTOCOL);
        assert_eq!(after(b"\x1b[=8;1u"), TermMode::REPORT_ALL_KEYS_AS_ESC);
        assert_eq!(after(b"\x1b[=8;1u\x1b[=1;2u"), TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::DISAMBIGUATE_ESC_CODES);
        assert_eq!(after(b"\x1b[=9;1u\x1b[=8;3u"), TermMode::DISAMBIGUATE_ESC_CODES);
    }

    #[test]
    fn the_main_screen_and_the_alternate_one_keep_their_own_kitty_flags() {
        // A shell asked for one thing, and an editor on the alternate screen for another; leaving the editor puts the
        // shell's back.
        let (_, said) = run(Osc52::OnlyCopy, b"\x1b[>1u\x1b[?1049h\x1b[?u\x1b[>2u\x1b[?u\x1b[?1049l\x1b[?u");
        assert_eq!(back(&said), "\x1b[?0u\x1b[?2u\x1b[?1u");
    }

    fn heard(bytes: &[u8]) -> Vec<(usize, Tap)> {
        Taps::default().hear(bytes)
    }

    #[test]
    fn the_version_question_is_found_whole_or_in_pieces_and_only_that_one() {
        let mut taps = Taps::default();
        assert_eq!(taps.hear(b"ab\x1b[>qcd\x1b[>0q"), vec![(6, Tap::Version), (13, Tap::Version)]);
        // The other questions that look alike are not it.
        assert_eq!(taps.hear(b"\x1b[>1q\x1b[?q\x1b[>c\x1b[ q\x1b>q\x1b[>00q\x1b[0q"), vec![]);
        let mut taps = Taps::default();
        let mut ends = Vec::new();
        for byte in b"x\x1b[>0qy" {
            ends.extend(taps.hear(&[*byte]));
        }
        assert_eq!(ends, vec![(1, Tap::Version)]);
    }

    #[test]
    fn the_end_of_a_prompt_is_found_with_how_many_rows_it_took() {
        // One line: `A`, text, `B`. Two: a line feed between them, as the pty gives it.
        let one = b"\x1b]133;A\x07$ \x1b]133;B\x07";
        assert_eq!(heard(one), vec![(one.len(), Tap::PromptEnd { up: 0 })]);
        let two = b"\x1b]133;A\x07~/proj\r\n$ \x1b]133;B\x07";
        assert_eq!(heard(two), vec![(two.len(), Tap::PromptEnd { up: 1 })]);
        // Either end of a command, with what follows after a semicolon, and in pieces cut anywhere.
        let bytes = b"out\n\x1b]133;D;0\x1b\\\x1b]133;A;cl=m;aid=1\x1b\\a\nb\nc\n\x1b]133;B\x1b\\$ ";
        let mut taps = Taps::default();
        let mut found = Vec::new();
        for byte in bytes {
            found.extend(taps.hear(&[*byte]).into_iter().map(|(_, tap)| tap));
        }
        assert_eq!(found, vec![Tap::PromptEnd { up: 3 }]);
        // The line feeds before the prompt, and after it, are not its rows.
        let found: Vec<Tap> = heard(b"\n\n\x1b]133;A\x07\n\x1b]133;B\x07\n\n").into_iter().map(|(_, tap)| tap).collect();
        assert_eq!(found, vec![Tap::PromptEnd { up: 1 }]);
    }

    #[test]
    fn what_is_not_the_end_of_a_prompt_is_not_found() {
        // The prompt that asks for the rest of a command.
        assert_eq!(heard(b"\x1b]133;A;k=s\x07> \x1b]133;B\x07"), vec![]);
        assert_eq!(heard(b"\x1b]133;A;k=c\x07> \x1b]133;B\x07"), vec![]);
        // The end of one that did not begin, other commands that begin alike, and commands that were cancelled.
        assert_eq!(heard(b"\x1b]133;B\x07"), vec![]);
        assert_eq!(heard(b"\x1b]133;A\x07\x1b]133;C\x07\x1b]133;D;0\x07\x1b]1330;B\x07\x1b]133;Bx\x07"), vec![]);
        assert_eq!(heard(b"\x1b]133;A\x07\x1b]133;B\x18\x07"), vec![]);
        // Nor what is only text.
        assert_eq!(heard(b"\x1b]133;A\x07 ]133;B\x07"), vec![]);
        assert_eq!(heard(b"plenty of output \n\n\x1b[31m red \x1b[0m"), vec![]);
    }

    #[test]
    fn the_version_is_answered_in_xterms_shape_and_before_the_device_attributes_that_follow_it() {
        let reply = version_reply();
        assert!(reply.starts_with("\x1bP>|Cursio(") && reply.ends_with(")\x1b\\"), "{reply:?}");

        let events = Recorder::default();
        let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"text\x1b[>q\x1b[c");
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        assert_eq!(back(&said), format!("{reply}\x1b[?6c"));

        // The same when the question is cut in two, and the other way round it is the other way round.
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"\x1b[>");
        assert!(events.0.lock().unwrap().is_empty());
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"0q\x1b[c");
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        assert_eq!(back(&said), format!("{reply}\x1b[?6c"));
        advance(&mut parser, &mut term, &mut taps, Some(&events), b"\x1b[c\x1b[>q");
        let said = std::mem::take(&mut *events.0.lock().unwrap());
        assert_eq!(back(&said), format!("\x1b[?6c{reply}"));

        // Nobody to answer (the window: the server does), and nothing is said.
        advance(&mut parser, &mut term, &mut taps, None, b"\x1b[>q");
        assert!(events.0.lock().unwrap().is_empty());
    }

    #[test]
    fn a_program_can_put_text_on_the_clipboard_and_the_window_is_told() {
        let (_, said) = run(Osc52::OnlyCopy, b"\x1b]52;c;aGk=\x07");
        assert!(said.iter().any(|event| matches!(event, PtyEvent::ClipboardStore(_, text) if text == "hi")), "{said:?}");
    }

    #[test]
    fn a_program_that_asks_for_the_clipboard_is_answered_with_an_empty_one_and_only_by_the_server() {
        // The window's emulator does not let it through at all.
        let (_, said) = run(Osc52::OnlyCopy, b"\x1b]52;c;?\x07");
        assert!(said.is_empty(), "{said:?}");
        // The server's does, and what goes back is empty, whatever is on the clipboard.
        let (_, said) = run(Osc52::CopyPaste, b"\x1b]52;c;?\x07");
        assert_eq!(back(&said), "\x1b]52;c;\x07");
        let (_, said) = run(Osc52::CopyPaste, b"\x1b]52;p;?\x1b\\");
        assert_eq!(back(&said), "\x1b]52;p;\x1b\\");
    }
}
