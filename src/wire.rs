//! What the window and the session server say to each other, over a unix
//! socket.
//!
//! A frame is a kind byte, a little-endian length, and the payload. Control
//! messages are JSON: they are rare and easy to look at when something goes
//! wrong. What a program prints and what is typed travel as raw bytes with a
//! pane number in front, since that is where all the traffic is.

use serde::{Deserialize, Serialize};
use std::io::{self, Read};

/// Bumped whenever the conversation changes, so that a window never talks to a
/// server that was started by another build.
pub const VERSION: u32 = 2;

/// A frame bigger than this is a bug or an attack, not a terminal.
const MAX_FRAME: usize = 512 << 20;

const CONTROL: u8 = 0;
const INPUT: u8 = 1;
const OUTPUT: u8 = 2;
const SNAPSHOT: u8 = 3;

/// What a coding agent says it is doing in its pane. Said by the agent
/// itself (through a hook, or `cursio status`), which is better than guessing
/// from how long its output has been quiet.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AgentState {
    /// At work: nothing is wanted of the user.
    Working,
    /// Stopped for the user: a question, a permission.
    Waiting,
    /// Has done what it was asked, and is ready for the next thing.
    Done,
    /// Stopped because something went wrong.
    Error,
}

impl AgentState {
    pub fn word(self) -> &'static str {
        match self {
            AgentState::Working => "working",
            AgentState::Waiting => "waiting",
            AgentState::Done => "done",
            AgentState::Error => "error",
        }
    }

    /// What a person or a script would call it.
    pub fn parse(word: &str) -> Option<AgentState> {
        Some(match word.trim().to_ascii_lowercase().as_str() {
            "working" | "busy" | "running" | "run" | "start" => AgentState::Working,
            "waiting" | "wait" | "input" | "ask" | "asking" | "blocked" => AgentState::Waiting,
            "done" | "idle" | "ready" | "finished" | "ok" => AgentState::Done,
            "error" | "failed" | "fail" | "failure" => AgentState::Error,
            _ => return None,
        })
    }
}

/// An agent's word on how it is, as the server keeps it for the pane.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PaneStatus {
    pub state: AgentState,
    /// What it asks, or what it did, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Counts the times the server was told: a second "done" is news too.
    #[serde(default)]
    pub serial: u64,
    /// What it was asked: the user's last words to it, kept for as long as it
    /// runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// What it did lately, a step or three, oldest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    /// What it is called, when it says: the program in the pane may be only
    /// the one that talks to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// The longest message kept: it is shown in a banner and a header.
pub const MAX_MESSAGE: usize = 160;

/// The longest name an agent gives itself.
pub const MAX_AGENT: usize = 40;

/// The longest task kept: it is shown on a card, and may wrap.
pub const MAX_TASK: usize = 240;

/// Text as it is kept: one line, without control characters, short.
fn tidy(text: &str, most: usize) -> Option<String> {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return None;
    }
    if flat.chars().count() <= most {
        return Some(flat);
    }
    let mut cut: String = flat.chars().take(most - 1).collect();
    cut.push('\u{2026}');
    Some(cut)
}

/// A message as it is kept: one line, without control characters, short.
/// The longest name a pane is given.
pub const MAX_NAME: usize = 40;

/// A name for a pane: one short word or two, with nothing in it that could
/// not be typed on a command line, or that would be taken for a number (a
/// pane's number asks for the pane too).
pub fn tidy_name(name: &str) -> Option<String> {
    let name: String = name
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join("-");
    let name: String = name.chars().take(MAX_NAME).collect();
    (!name.is_empty() && name.parse::<u32>().is_err()).then_some(name)
}

/// What an agent calls itself, as it is kept: a few words.
pub fn tidy_name_of_agent(text: &str) -> Option<String> {
    tidy(text, MAX_AGENT)
}

pub fn tidy_message(text: &str) -> Option<String> {
    tidy(text, MAX_MESSAGE)
}

/// What the user asked, as it is kept.
pub fn tidy_task(text: &str) -> Option<String> {
    tidy(text, MAX_TASK)
}

/// Starting a new pane.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Spawn {
    pub pane: u32,
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    pub cwd: Option<String>,
    /// Typed into the shell as soon as it is up: how an agent is started.
    pub input: Option<String>,
    pub scrollback: usize,
}

/// Panes that no window asked for are numbered from here, far above the
/// ones the windows count up from, so that the two never meet.
pub const LAUNCHED_FROM: u32 = 1 << 20;

/// Starting a pane for something that has no window to do it from (`cursio
/// spawn`, a rig): the server picks the pane's number, and every window that
/// is open is told of the pane that has appeared.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Launch {
    pub cwd: Option<String>,
    /// What the pane is called, to be asked for by that name.
    pub name: Option<String>,
    /// Typed into the shell as soon as it is up: how an agent is started.
    pub input: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Request {
    Hello { version: u32 },
    Spawn(Spawn),
    /// A new pane that no window asked for: answered with `Launched`.
    Launch(Launch),
    /// What is in a pane: its screen when `lines` is 0, and else that many
    /// of the last lines, with what has scrolled off. Answered with `Text`.
    /// With `marked`, the buttons on it are marked (see `menu::PICKED`); a
    /// server that does not know of it answers the plain text.
    Read {
        pane: u32,
        lines: usize,
        #[serde(default)]
        marked: bool,
    },
    /// Gives a pane a name, or takes it away.
    Rename { pane: u32, name: Option<String> },
    /// Says something to the program in a pane, as pasting does it; with
    /// `enter` it is ended with Return, a moment later.
    Say { pane: u32, text: String, enter: bool },
    /// Presses keys in a pane one after another, by their names (`enter`,
    /// `ctrl-c`, `down`): what the program receives depends on its modes.
    Keys { pane: u32, keys: Vec<String> },
    /// Start receiving a pane's output, beginning with its whole screen.
    /// A size of zero means "keep the pane as it is".
    Attach {
        pane: u32,
        cols: u16,
        rows: u16,
        cell_w: u16,
        cell_h: u16,
    },
    Detach { pane: u32 },
    Resize {
        pane: u32,
        cols: u16,
        rows: u16,
        cell_w: u16,
        cell_h: u16,
    },
    /// End a pane: its program gets a hang-up and the pane is forgotten.
    Close { pane: u32 },
    /// The window's colours, which programs may ask for.
    Palette { colors: Vec<[u8; 3]> },
    List,
    /// An agent in a pane says how it is; no state is it saying it is not
    /// anything in particular any more.
    Status {
        pane: u32,
        state: Option<AgentState>,
        message: Option<String>,
        /// What it was asked, when it was told just now: a new turn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<String>,
        /// One step it took, to be added to the ones the server keeps.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activity: Option<String>,
        /// What it is called, kept for as long as it says something.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
    },
    /// End the server and everything it runs.
    Shutdown,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PaneInfo {
    pub id: u32,
    pub pid: u32,
    pub cols: u16,
    pub rows: u16,
    pub scrollback: usize,
    /// What is in the foreground of the pane, and where.
    pub process: String,
    pub cwd: Option<String>,
    pub title: Option<String>,
    /// The exit code, once the program has ended.
    pub exited: Option<i32>,
    /// What an agent in it said last, while it is still the program there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<PaneStatus>,
    /// What it was named, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum Reply {
    Welcome {
        version: u32,
        server_id: u64,
        pid: u32,
        panes: Vec<PaneInfo>,
    },
    Panes(Vec<PaneInfo>),
    Info {
        pane: u32,
        process: String,
        cwd: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<PaneStatus>,
    },
    Exited { pane: u32, code: i32 },
    Error { pane: Option<u32>, message: String },
    /// What was asked was done: the answer to a request that has no other.
    Ok,
    /// The answer to `Launch`.
    Launched { pane: u32 },
    /// The answer to `Read`.
    Text { pane: u32, text: String },
    /// A pane that no window asked for has started: told to every window.
    Appeared(PaneInfo),
    /// A pane was given a name, or lost it: told to every window.
    Named { pane: u32, name: Option<String> },
    /// A pane was closed: told to every window.
    Gone { pane: u32 },
}

fn frame(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let len: usize = parts.iter().map(|part| part.len()).sum();
    let mut out = Vec::with_capacity(5 + len);
    out.push(kind);
    out.extend_from_slice(&(len as u32).to_le_bytes());
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

pub fn control<T: Serialize>(message: &T) -> Vec<u8> {
    let json = serde_json::to_vec(message).unwrap_or_default();
    frame(CONTROL, &[&json])
}

pub fn input(pane: u32, data: &[u8]) -> Vec<u8> {
    frame(INPUT, &[&pane.to_le_bytes(), data])
}

pub fn output(pane: u32, data: &[u8]) -> Vec<u8> {
    frame(OUTPUT, &[&pane.to_le_bytes(), data])
}

pub fn snapshot(pane: u32, cols: u16, rows: u16, data: &[u8]) -> Vec<u8> {
    frame(
        SNAPSHOT,
        &[
            &pane.to_le_bytes(),
            &cols.to_le_bytes(),
            &rows.to_le_bytes(),
            data,
        ],
    )
}

/// A frame as read from the socket, before anyone has looked inside it.
pub struct Raw {
    kind: u8,
    payload: Vec<u8>,
}

pub fn read_raw(reader: &mut impl Read) -> io::Result<Raw> {
    let mut header = [0_u8; 5];
    reader.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut payload = vec![0_u8; len];
    reader.read_exact(&mut payload)?;
    Ok(Raw {
        kind: header[0],
        payload,
    })
}

/// What the server reads.
pub enum Incoming {
    Request(Request),
    Input { pane: u32, data: Vec<u8> },
}

impl Raw {
    pub fn into_incoming(self) -> io::Result<Incoming> {
        match self.kind {
            CONTROL => serde_json::from_slice(&self.payload)
                .map(Incoming::Request)
                .map_err(bad),
            INPUT => {
                let (pane, data) = split_pane(self.payload)?;
                Ok(Incoming::Input { pane, data })
            }
            _ => Err(bad("unexpected frame")),
        }
    }

    pub fn into_outgoing(self) -> io::Result<Outgoing> {
        match self.kind {
            CONTROL => serde_json::from_slice(&self.payload)
                .map(Outgoing::Reply)
                .map_err(bad),
            OUTPUT => {
                let (pane, data) = split_pane(self.payload)?;
                Ok(Outgoing::Output { pane, data })
            }
            SNAPSHOT => {
                let payload = self.payload;
                if payload.len() < 8 {
                    return Err(bad("short snapshot"));
                }
                Ok(Outgoing::Snapshot {
                    pane: u32::from_le_bytes(payload[0..4].try_into().unwrap()),
                    cols: u16::from_le_bytes(payload[4..6].try_into().unwrap()),
                    rows: u16::from_le_bytes(payload[6..8].try_into().unwrap()),
                    data: payload[8..].to_vec(),
                })
            }
            _ => Err(bad("unexpected frame")),
        }
    }
}

/// What the window reads. One at a time, and passed on at once: the size of
/// the largest is not worth a box for every reply.
#[allow(clippy::large_enum_variant)]
pub enum Outgoing {
    Reply(Reply),
    Output { pane: u32, data: Vec<u8> },
    Snapshot {
        pane: u32,
        cols: u16,
        rows: u16,
        data: Vec<u8>,
    },
}

fn split_pane(mut payload: Vec<u8>) -> io::Result<(u32, Vec<u8>)> {
    if payload.len() < 4 {
        return Err(bad("short frame"));
    }
    let pane = u32::from_le_bytes(payload[0..4].try_into().unwrap());
    payload.drain(..4);
    Ok((pane, payload))
}

fn bad(error: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_messages_round_trip() {
        let request = Request::Spawn(Spawn {
            pane: 4,
            cols: 100,
            rows: 30,
            cell_w: 8,
            cell_h: 17,
            cwd: Some("/tmp".into()),
            input: Some("claude\r".into()),
            scrollback: 10_000,
        });
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap()
        else {
            panic!("not a request");
        };
        assert_eq!(read, request);
    }

    #[test]
    fn data_frames_keep_every_byte() {
        let bytes: Vec<u8> = (0..=255).collect();
        let frame = input(9, &bytes);
        let Incoming::Input { pane, data } =
            read_raw(&mut &frame[..]).unwrap().into_incoming().unwrap()
        else {
            panic!("not input");
        };
        assert_eq!((pane, data), (9, bytes.clone()));

        let frame = snapshot(3, 120, 40, &bytes);
        let Outgoing::Snapshot { pane, cols, rows, data } =
            read_raw(&mut &frame[..]).unwrap().into_outgoing().unwrap()
        else {
            panic!("not a snapshot");
        };
        assert_eq!((pane, cols, rows, data), (3, 120, 40, bytes));
    }

    #[test]
    fn frames_follow_each_other_on_one_stream() {
        let mut stream = output(1, b"a");
        stream.extend(output(2, b"bc"));
        stream.extend(control(&Reply::Exited { pane: 2, code: 1 }));
        let mut reader = &stream[..];
        let first = read_raw(&mut reader).unwrap().into_outgoing().unwrap();
        assert!(matches!(first, Outgoing::Output { pane: 1, .. }));
        let second = read_raw(&mut reader).unwrap().into_outgoing().unwrap();
        assert!(matches!(second, Outgoing::Output { pane: 2, .. }));
        let third = read_raw(&mut reader).unwrap().into_outgoing().unwrap();
        assert!(matches!(third, Outgoing::Reply(Reply::Exited { pane: 2, code: 1 })));
        assert!(read_raw(&mut reader).is_err());
    }

    #[test]
    fn a_status_travels_and_old_messages_without_one_still_read() {
        let status = PaneStatus {
            state: AgentState::Waiting,
            message: Some("needs a permission".into()),
            serial: 7,
            task: Some("fix the build".into()),
            activity: Some("Ran cargo test".into()),
            agent: Some("Gemini".into()),
        };
        let reply = Reply::Info {
            pane: 3,
            process: "claude".into(),
            cwd: None,
            status: Some(status.clone()),
        };
        let bytes = control(&reply);
        let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else {
            panic!("not a reply");
        };
        assert_eq!(read, reply);
        assert!(String::from_utf8_lossy(&bytes).contains(r#""state":"waiting""#));

        // What a server of the build before this one sends.
        let old = br#"{"Info":{"pane":3,"process":"zsh","cwd":null}}"#;
        let read: Reply = serde_json::from_slice(old).unwrap();
        assert_eq!(
            read,
            Reply::Info { pane: 3, process: "zsh".into(), cwd: None, status: None }
        );
        let old = br#"{"id":1,"pid":2,"cols":80,"rows":24,"scrollback":100,"process":"zsh","cwd":null,"title":null,"exited":null}"#;
        let info: PaneInfo = serde_json::from_slice(old).unwrap();
        assert_eq!(info.status, None);
        // A status that says nothing of the task or the steps.
        let old = br#"{"state":"working","serial":3}"#;
        let read: PaneStatus = serde_json::from_slice(old).unwrap();
        assert_eq!((read.task, read.activity, read.agent), (None, None, None));
        // And one that has no such thing is not sent with them.
        let bytes = control(&Request::Status {
            pane: 1,
            state: Some(AgentState::Working),
            message: None,
            task: None,
            activity: None,
            agent: None,
        });
        assert!(!String::from_utf8_lossy(&bytes).contains("task"));
        assert!(!String::from_utf8_lossy(&bytes).contains("agent"));

        let request = Request::Status {
            pane: 3,
            state: Some(AgentState::Done),
            message: None,
            task: None,
            activity: None,
            agent: Some("Claude".into()),
        };
        let bytes = control(&request);
        let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else {
            panic!("not a request");
        };
        assert_eq!(read, request);
    }

    #[test]
    fn the_control_requests_and_their_answers_round_trip() {
        let requests = [
            Request::Launch(Launch {
                cwd: Some("/tmp".into()),
                name: Some("review".into()),
                input: Some("claude\r".into()),
            }),
            Request::Read { pane: 5, lines: 40, marked: false },
            Request::Read { pane: 5, lines: 0, marked: true },
            Request::Rename { pane: 5, name: Some("build".into()) },
            Request::Rename { pane: 5, name: None },
            Request::Say { pane: 2, text: "run the tests".into(), enter: true },
            Request::Keys { pane: 2, keys: vec!["down".into(), "enter".into()] },
        ];
        for request in requests {
            let bytes = control(&request);
            let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else {
                panic!("not a request");
            };
            assert_eq!(read, request);
        }
        let info = PaneInfo {
            id: 1 << 20,
            pid: 9,
            cols: 100,
            rows: 30,
            scrollback: 100,
            process: "zsh".into(),
            cwd: None,
            title: None,
            exited: None,
            status: None,
            name: Some("review".into()),
        };
        let replies = [
            Reply::Launched { pane: 7 },
            Reply::Text { pane: 7, text: "$ ls\nfile\n".into() },
            Reply::Appeared(info.clone()),
            Reply::Named { pane: 7, name: None },
            Reply::Gone { pane: 7 },
            Reply::Panes(vec![info]),
        ];
        for reply in replies {
            let bytes = control(&reply);
            let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else {
                panic!("not a reply");
            };
            assert_eq!(read, reply);
        }
        // A server of the build before this one never said a name.
        let old = br#"{"id":1,"pid":2,"cols":80,"rows":24,"scrollback":100,"process":"zsh","cwd":null,"title":null,"exited":null}"#;
        let info: PaneInfo = serde_json::from_slice(old).unwrap();
        assert_eq!(info.name, None);
    }

    #[test]
    fn states_are_known_by_the_words_people_use() {
        assert_eq!(AgentState::parse("working"), Some(AgentState::Working));
        assert_eq!(AgentState::parse(" Busy "), Some(AgentState::Working));
        assert_eq!(AgentState::parse("input"), Some(AgentState::Waiting));
        assert_eq!(AgentState::parse("idle"), Some(AgentState::Done));
        assert_eq!(AgentState::parse("FAILED"), Some(AgentState::Error));
        assert_eq!(AgentState::parse("sleepy"), None);
        for state in [AgentState::Working, AgentState::Waiting, AgentState::Done, AgentState::Error] {
            assert_eq!(AgentState::parse(state.word()), Some(state));
        }
    }

    #[test]
    fn a_name_is_one_short_word() {
        assert_eq!(tidy_name("  review  "), Some("review".into()));
        assert_eq!(tidy_name("two words\there"), Some("two-words-here".into()));
        assert_eq!(tidy_name("rig/seat"), Some("rig/seat".into()));
        assert_eq!(tidy_name(""), None);
        assert_eq!(tidy_name(" \n "), None);
        // A number asks for a pane by its number.
        assert_eq!(tidy_name("12"), None);
        assert_eq!(tidy_name("12a"), Some("12a".into()));
        assert_eq!(tidy_name(&"n".repeat(100)).unwrap().chars().count(), MAX_NAME);
    }

    #[test]
    fn a_message_is_one_short_line() {
        assert_eq!(tidy_message("  needs\n a \x1b[31mpermission\t "), Some("needs a [31mpermission".into()));
        assert_eq!(tidy_message(" \n\t "), None);
        let long = "word ".repeat(100);
        let kept = tidy_message(&long).unwrap();
        assert_eq!(kept.chars().count(), MAX_MESSAGE);
        assert!(kept.ends_with('\u{2026}'));
        // Not cut in the middle of a character.
        let wide = "\u{4e16}".repeat(300);
        assert_eq!(tidy_message(&wide).unwrap().chars().count(), MAX_MESSAGE);
    }

    #[test]
    fn a_huge_length_is_refused() {
        let header = [0_u8, 255, 255, 255, 255];
        assert!(read_raw(&mut &header[..]).is_err());
    }
}
