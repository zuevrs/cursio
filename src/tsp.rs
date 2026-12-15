//! The Tern Surface Protocol (TSP), as far as a terminal that is not Tern speaks it.
//!
//! A program that knows it can (omp, when `TERM_PROGRAM` says `tern`) does not print its screen: it describes it as a tree
//! of nodes (`card`, `md`, `list`, `item`, `editor`...), in messages that travel in APC strings, `ESC _ tsp ; verb ; body
//! ESC \`, after asking the terminal what it can draw with a `hello`. This is the terminal's half of that conversation, for
//! a pane that was started for it (`tsp_agents` in the config): the messages are cut out of the bytes before the emulator
//! sees them, the hello is answered, every frame is acknowledged, and the document the frames build is kept. What a person does
//! in a window that draws the document is told back to the program in the messages that it reads (`events`).
//!
//! A program that has been answered stops printing: its transcript, its editor and its dialogs exist only as frames. So
//! what is not drawn natively cannot be left to the program, and a blank pane would be worse than a plain one: the
//! document is written as plain text into the pane's own screen (`Tsp::paint`), and the one thing that is drawn properly
//! is the Ask dialog, which is handed to the window as a small view model (`Ask`) with the keys that answer it.
//!
//! Nothing here knows of GPUI or of the server: bytes in, bytes out, so that all of it is tested as plain functions.

use crate::menu::Press;
use crate::pty::Size;
pub use crate::acp::plan::{Phase, Subagent, Todo, TodoStatus};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use unicode_width::UnicodeWidthChar as _;

pub mod blocks;
pub mod events;
pub mod panel;
pub mod transcript;

pub use events::Hears;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;
/// Whether a line typed into a new pane starts one of the agents that are to speak the protocol (`tsp_agents`): by the name
/// of the program it begins with, however that is spelled.
pub fn wanted(agents: &[String], line: Option<&str>) -> bool {
    let program = line.and_then(|line| line.split_whitespace().next()).map(crate::os_paths::last_part).unwrap_or("");
    !program.is_empty() && agents.iter().any(|name| name.eq_ignore_ascii_case(program))
}

/// What an APC string says first when it is for this protocol.
const PREFIX: &[u8] = b"tsp;";
/// The longest APC string that is taken in: Tern lets a longer one go, and so does this.
pub const STRING_LIMIT: usize = 262_144;
/// The largest body the program is asked to send in one message; it splits what is larger.
const APC_ASKED: usize = 65_536;
/// How many frames the program may have sent without an answer.
const CREDITS: u32 = 2;
/// The most that the pieces of one split message may come to.
const JOINED_LIMIT: usize = 24 << 20;
/// What a surface may hold, as the protocol says.
const MAX_NODES: usize = 200_000;
/// The longest text that a node may hold: an append is a copy of what is there, and a program that goes on appending would fill
/// the memory of the window, a frame at a time.
const MAX_TEXT: usize = 8 << 20;
/// What all the nodes of one surface may hold together, as `weigh` counts it. A node is held to `MAX_TEXT` and the nodes to `MAX_NODES`, and those two
/// together allowed two hundred thousand nodes of eight megabytes each: a program could fill the memory of the server and of every window that shows the pane,
/// a frame at a time.
pub(crate) const MAX_SURFACE: usize = 128 << 20;
/// What the operations of one frame may cost together, in bytes that they copy, look through or move (`Surface::charge`, `link`, `unlink`). The host does a
/// frame while it holds the pane's lock, and a frame of a hundred thousand operations that each looked through a text of eight megabytes held it for minutes.
/// It is a count of what the operations are charged and not a measure of time: a frame that spends all of it on the moves of the places of a list of a hundred
/// thousand rows ended in 0.1 to 0.2 s in the test program (`hostile_third_tests`). It is far more than a surface may hold, so that the frame that makes a
/// surface again from what it holds (`rebuild`) is always taken in, and more than a frame that is said as it is meant to be.
const FRAME_WORK: usize = 4 << 30;
/// The most parts that the body of one message may be made of: each `[`, `{` and `,` that is not in a text is one. The body is read to values that hold about
/// thirty bytes for each part (a hundred for each member of an object), and are copied once more to be told to the windows, while the pane's lock is held: a
/// frame of a quarter of a million operations of five parts each was five megabytes that held half a gigabyte. The number is above the sixty thousand parts of
/// a screen of 200 by 60 cells that is made as one node of five parts for each cell.
const MOST_PARTS: usize = 200_000;
/// What a node costs besides its words: the node, its place in the table and in its parent's list.
const NODE_WEIGHT: usize = 200;
/// The least that any operation costs: it is read, and its way up to the root is walked.
const OP_WORK: usize = 256;
/// What each place of a list of children costs when the list is looked through or its places are moved: a name, which is 24 bytes.
const LIST_WORK: usize = 24;
pub(crate) const MAX_DEPTH: usize = 64;
/// How deep the arrays and objects of a message's body may nest. JSON is read to 128 levels, and what a frame holds is told to a window inside more
/// of them (`Reply::Surface`, the news, the frame, its operations, a node and its properties: nine on the way to a property in a snapshot), so a body
/// that nests to 128 was taken here and then not read where it was sent on, and a window whose reading of one message fails is a window whose
/// conversation with the server is over, with every pane that it shows.
const MAX_NEST: usize = 100;
/// How many of the operations of one frame that fail are told to the program one by one, with the rest counted in one more message: a frame of a hundred
/// thousand that are not lists was nine megabytes of replies, to a program that may not read them.
const MOST_ERRORS_TOLD: usize = 50;

/// Whether `body` has no more than `most` parts, counted in one pass that knows where a text begins and ends. A body cannot have more parts than bytes, so one
/// that is no longer than `most` is not looked at.
fn parts_within(body: &[u8], most: usize) -> bool {
    if body.len() <= most {
        return true;
    }
    let (mut parts, mut in_text, mut escaped) = (0_usize, false, false);
    for byte in body {
        if in_text {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_text = false;
            }
            continue;
        }
        match byte {
            b'"' => in_text = true,
            b'[' | b'{' | b',' => {
                parts += 1;
                if parts > most {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// How deep `value` nests, found without recursion, so that no depth stops it.
fn nesting_of(value: &Value) -> usize {
    let (mut deepest, mut stack) = (0, vec![(value, 1_usize)]);
    while let Some((here, depth)) = stack.pop() {
        match here {
            Value::Array(items) => {
                deepest = deepest.max(depth);
                stack.extend(items.iter().map(|item| (item, depth + 1)));
            }
            Value::Object(fields) => {
                deepest = deepest.max(depth);
                stack.extend(fields.values().map(|item| (item, depth + 1)));
            }
            _ => {}
        }
    }
    deepest
}

/// The role of the overlay that is omp's Ask dialog in omp 18.6, in the layer.
pub const ASK_ROLE: &str = "omp.overlay.ask";
/// The role of the Ask dialog in omp 18.13.0: a `col` in the composer's place (the `dock`), with no overlay. The same dialog hidden is
/// `omp.editor.ask.hidden` (one row, Skip and Show) and the one that asks about a tool is `omp.editor.ask.approval` (other content): their
/// roles are not this one, and neither is the card.
pub(crate) const ASK_DOCK_ROLE: &str = "omp.editor.ask";

/// Whether `node` is the root of omp's Ask dialog, in either shape it has had. The window draws the dialog as a card, and the text
/// painter and the window's own dock and layer leave it out.
pub(crate) fn is_ask_root(node: &SurfaceNode) -> bool {
    matches!((node.kind.as_str(), node.role()), ("overlay", Some(ASK_ROLE)) | ("col", Some(ASK_DOCK_ROLE)))
}

/// What is said to the program is the kinds that `lines` can write, and no other: the program then describes what it
/// has that is richer (a model picker, a tool call, a settings page) with these, as it does for a terminal of less.
///
/// The last four (`button`, `table`, `select`, `switch`, read in `blocks`) were made for a plugin's own screen and are
/// drawn by the window like the rest; a pane's program may use them too, and a terminal that only has the text gets a line
/// for each (`[ Review ]`, `[x] Draft PRs`, `State: open v`, and the rows of a table).
///
/// Omp's published list has 52 kinds (`TSP_KINDS` of `src/tsp.ts` in the package `@oh-my-pi/pi-wire` of omp 19.4.8, 2026-12-07;
/// 18.13.0 had 43 of them, 18.16.0 had 45, 18.19.0 had 46 (`shell`), and `web`, `buttons`, `menu`, `doc`, `attachment` and `el` are the newest), and this claims 30 of them. The 22 that it does not are `math`,
/// `image`, `media`, `tree`, `json`, `shimmer`, `rate`, `picker`, `prefs`, `tool`, `checklist`, `agent`, `chart`, `meter`, `effort`, `shell`,
/// `web`, `attachment`, `buttons`, `menu`, `doc` and `el`: omp asks a terminal about a kind (`cx.supports`) and describes the same thing with the kinds it is told when the answer is no,
/// so a kind is claimed after the window draws it and not before (the six newest are read from omp's list alone: what omp sends in their place was not read). Of the four above,
/// `select` and `switch` are not omp's kinds at all (it never sends them: they are claimed for a plugin's screen); `button` was the same
/// until 18.16.0, which sends its own `button` nodes (a `text`, or only an `icon` and a `title`) to a terminal that claims it; and `table`
/// is omp's own kind too, with its own shape of columns and rows (`{ id, head }` and `{ id, cells }`), which `blocks` reads beside the
/// plugin's (`label` and lists of texts). `omp_kinds_tests` pins these lists to the code and to this doc.
pub(crate) const KINDS: &[&str] = &[
    "col", "row", "card", "section", "rule", "spacer", "text", "md", "code", "diff", "ansi", "kv", "badge", "kbd", "icon",
    "spinner", "elapsed", "progress", "list", "item", "tabs", "editor", "input", "status", "seg", "overlay", "toast", "rows",
    "button", "table", "select", "switch",
];

/// The verbs of the program that are read: a query, an open, a frame and a close.
const READ_VERBS: [char; 4] = ['q', 'o', 'f', 'x'];
/// The verbs of the program that are not read and not answered, whatever follows them, as the 22 kinds that are not claimed are not
/// drawn (`KINDS`): `t`, the palette (the program's own colours for a surface, which a window with a theme of its own does not take), `b`, a blob
/// (the bytes of an `image` or a `media`, kinds that are not claimed) and `s`, a stylesheet of the program (omp 19.4.5, the feature `styles`, which the
/// hello does not list). Any other letter is no verb of the protocol and goes the same way.
#[cfg(test)]
const UNREAD_VERBS: [char; 3] = ['b', 't', 's'];

// ---- messages --------------------------------------------------------------------------------

/// One message of the protocol: `verb ; [key=value ;]* body`, which is what an APC string says after `tsp;`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub verb: char,
    pub params: Vec<(String, String)>,
    /// Bytes and not text: a message that was split may be cut inside a character, and is whole only once joined.
    pub body: Vec<u8>,
}

impl Message {
    /// What follows `tsp;`. A segment after the verb is a parameter only when it is `key=value` (a key of letters,
    /// digits, `_` and `-`; a value of printable ASCII but `;`) and another `;` follows it: the first segment that is not
    /// one starts the body, so that a body with `;` and `=` in it stays whole.
    pub fn parse(raw: &[u8]) -> Option<Message> {
        let verb = *raw.first()?;
        if !verb.is_ascii_alphabetic() {
            return None;
        }
        let mut rest = match raw.get(1) {
            None => &raw[1..],
            Some(b';') => &raw[2..],
            Some(_) => return None,
        };
        let mut params = Vec::new();
        while let Some(end) = rest.iter().position(|&byte| byte == b';') {
            match param(&rest[..end]) {
                Some(found) => params.push(found),
                None => break,
            }
            rest = &rest[end + 1..];
        }
        Some(Message { verb: verb as char, params, body: rest.to_vec() })
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

fn param(segment: &[u8]) -> Option<(String, String)> {
    let at = segment.iter().position(|&byte| byte == b'=')?;
    let (key, value) = (&segment[..at], &segment[at + 1..]);
    let key_fits = !key.is_empty() && key.iter().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    let value_fits = value.iter().all(|byte| (0x21..=0x7e).contains(byte) && *byte != b';');
    (key_fits && value_fits)
        .then(|| (String::from_utf8_lossy(key).into_owned(), String::from_utf8_lossy(value).into_owned()))
}

/// Parses a structured agent event from an APC `cursio;<json>` payload (or an OSC
/// `777;notify;warp://cli-agent;<json>` payload).
pub fn parse_apc_cursio(payload: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(payload).ok()?.trim();
    let json_str = text
        .strip_prefix("cursio;")
        .or_else(|| text.strip_prefix("777;notify;warp://cli-agent;"))?;
    let value: Value = serde_json::from_str(json_str.trim()).ok()?;
    value.is_object().then_some(value)
}

/// What a message to the program looks like on the wire.
fn wire(verb: char, body: &Value) -> Vec<u8> {
    let mut out = format!("\x1b_tsp;{verb};").into_bytes();
    out.extend(serde_json::to_vec(body).unwrap_or_default());
    out.extend_from_slice(b"\x1b\\");
    out
}

fn error_event(sf: Option<&str>, s: Option<u64>, op: Option<usize>, msg: &str) -> Vec<u8> {
    let mut body = Map::new();
    body.insert("ev".into(), json!("error"));
    if let Some(sf) = sf {
        body.insert("sf".into(), json!(sf));
    }
    if let Some(s) = s {
        body.insert("s".into(), json!(s));
    }
    if let Some(op) = op {
        body.insert("op".into(), json!(op));
    }
    body.insert("msg".into(), json!(msg));
    wire('e', &Value::Object(body))
}

// ---- the scanner -----------------------------------------------------------------------------

/// What came out of the bytes of a pane.
#[derive(Debug, PartialEq, Eq)]
pub enum Piece {
    /// Output for the emulator, as it was written, in order.
    Bytes(Vec<u8>),
    Message(Message),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ground,
    /// After an escape, which is held back until it is known to be the start of an APC string or not.
    Escape,
    /// The first bytes of an APC string, compared with `tsp;`.
    Probe,
    /// An APC string that is another program's (kitty's graphics): let through, for the emulator to ignore.
    Through,
    ThroughEscape,
    /// A message of this protocol, being collected.
    Collect,
    CollectEscape,
    /// One that is too long to be of use.
    Skip,
    SkipEscape,
}

/// Cuts the messages of the protocol out of what a program prints, and leaves the rest as it was. The bytes come in pieces
/// cut anywhere, so it remembers where it was; and a program that never speaks the protocol costs a search for `ESC`,
/// as the scanner of notifications does (`osc`).
pub struct Filter {
    state: State,
    /// An escape (and an underscore) that are held back until it is known what they begin.
    held: Vec<u8>,
    body: Vec<u8>,
}

impl Default for Filter {
    fn default() -> Filter {
        Filter { state: State::Ground, held: Vec::new(), body: Vec::new() }
    }
}

#[derive(Default)]
struct Pieces(Vec<Piece>);

impl Pieces {
    fn bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        match self.0.last_mut() {
            Some(Piece::Bytes(last)) => last.extend_from_slice(bytes),
            _ => self.0.push(Piece::Bytes(bytes.to_vec())),
        }
    }
}

impl Filter {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Piece> {
        let mut out = Pieces::default();
        let mut at = 0;
        while at < bytes.len() {
            if self.state == State::Ground {
                // Nearly everything is text, which holds nothing of interest.
                match bytes[at..].iter().position(|&byte| byte == ESC) {
                    Some(offset) => {
                        out.bytes(&bytes[at..at + offset]);
                        self.held.clear();
                        self.held.push(ESC);
                        self.state = State::Escape;
                        at += offset + 1;
                    }
                    None => {
                        out.bytes(&bytes[at..]);
                        break;
                    }
                }
                continue;
            }
            let byte = bytes[at];
            at += 1;
            self.step(byte, &mut out);
        }
        out.0
    }

    fn begin(&mut self) {
        self.held.clear();
        self.held.extend_from_slice(&[ESC, b'_']);
        self.body.clear();
        self.state = State::Probe;
    }

    fn step(&mut self, byte: u8, out: &mut Pieces) {
        match self.state {
            State::Ground => match byte {
                ESC => {
                    self.held.clear();
                    self.held.push(ESC);
                    self.state = State::Escape;
                }
                _ => out.bytes(&[byte]),
            },
            State::Escape => match byte {
                b'_' => self.begin(),
                // The one held back was not the start of anything; this one may be.
                ESC => out.bytes(&[ESC]),
                _ => {
                    out.bytes(&self.held);
                    out.bytes(&[byte]);
                    self.held.clear();
                    self.state = State::Ground;
                }
            },
            State::Probe => {
                self.body.push(byte);
                let seen = self.body.len();
                if self.body[seen - 1] != PREFIX[seen - 1] {
                    let last = self.body.pop().unwrap_or(byte);
                    out.bytes(&self.held);
                    out.bytes(&self.body);
                    self.held.clear();
                    self.body.clear();
                    self.state = State::Through;
                    self.step(last, out);
                } else if seen == PREFIX.len() {
                    self.held.clear();
                    self.body.clear();
                    self.state = State::Collect;
                }
            }
            State::Through => {
                out.bytes(&[byte]);
                self.state = match byte {
                    BEL | CAN | SUB => State::Ground,
                    ESC => State::ThroughEscape,
                    _ => State::Through,
                };
            }
            State::ThroughEscape => {
                out.bytes(&[byte]);
                self.state = match byte {
                    ESC => State::ThroughEscape,
                    _ => State::Ground,
                };
            }
            State::Collect => match byte {
                BEL => self.finish(out),
                ESC => self.state = State::CollectEscape,
                CAN | SUB => {
                    self.body.clear();
                    self.state = State::Ground;
                }
                _ if self.body.len() >= STRING_LIMIT => {
                    self.body.clear();
                    self.state = State::Skip;
                }
                _ => self.body.push(byte),
            },
            State::CollectEscape => match byte {
                b'\\' => self.finish(out),
                b'_' => self.begin(),
                ESC => {
                    self.body.clear();
                    self.held.clear();
                    self.held.push(ESC);
                    self.state = State::Escape;
                }
                // The escape ended the message and began something else, which the emulator is to see.
                _ => {
                    self.body.clear();
                    out.bytes(&[ESC, byte]);
                    self.state = State::Ground;
                }
            },
            State::Skip => {
                self.state = match byte {
                    BEL | CAN | SUB => State::Ground,
                    ESC => State::SkipEscape,
                    _ => State::Skip,
                };
            }
            State::SkipEscape => match byte {
                b'\\' => self.state = State::Ground,
                b'_' => self.begin(),
                ESC => {
                    self.held.clear();
                    self.held.push(ESC);
                    self.state = State::Escape;
                }
                _ => {
                    out.bytes(&[ESC, byte]);
                    self.state = State::Ground;
                }
            },
        }
    }

    fn finish(&mut self, out: &mut Pieces) {
        let body = std::mem::take(&mut self.body);
        self.state = State::Ground;
        if let Some(message) = Message::parse(&body) {
            out.0.push(Piece::Message(message));
        }
    }
}

// ---- the document ----------------------------------------------------------------------------

pub use crate::tsp_cards::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Inline,
    Screen,
    Flow,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Inline => "inline",
            Mode::Screen => "screen",
            Mode::Flow => "flow",
        }
    }

    fn of(name: &str) -> Option<Mode> {
        match name {
            "inline" => Some(Mode::Inline),
            "screen" => Some(Mode::Screen),
            "flow" => Some(Mode::Flow),
            _ => None,
        }
    }
}

pub(crate) struct SurfaceNode {
    pub(crate) kind: String,
    pub(crate) props: Map<String, Value>,
    /// The ids of the nodes under this one, in the order they are shown. A `VecDeque`: a row that is taken out of a long list at its head (a log that keeps its last lines), or put in
    /// before its last row (what is said before the composer), moves the places on the shorter side of it only, where a `Vec` moved every place that came after it.
    pub(crate) children: VecDeque<String>,
    pub(crate) parent: Option<String>,
    /// When this node, or anything under it, last changed: the `clock` of its surface then. What a window draws from a node is
    /// made again only when this is not what it was.
    pub(crate) rev: u64,
}

impl SurfaceNode {
    pub(crate) fn role(&self) -> Option<&str> {
        self.props.get("role").and_then(Value::as_str)
    }

    pub(crate) fn hidden(&self) -> bool {
        self.props.get("hidden").and_then(Value::as_bool) == Some(true)
    }
}

/// One surface the program opened: the tree of nodes it has described, by id.
pub(crate) struct Surface {
    pub(crate) id: String,
    pub(crate) mode: Mode,
    /// Whether the program reads what is said to it. One that does not gets no acknowledgements.
    pub(crate) listen: bool,
    /// Which of the features that only a program applying the protocol's own events lists (`events::APPLIES`) the program listed in its
    /// query before it opened this surface.
    pub(crate) applies: Vec<String>,
    pub(crate) nodes: HashMap<String, SurfaceNode>,
    /// Counts the operations that were done (one for each), for `SurfaceNode::rev`.
    clock: u64,
    /// What the nodes hold in all, as `weigh` counts it: the sum that `MAX_SURFACE` bounds.
    held: usize,
    /// The deepest level that a node has been at (the root is level 0): never less than the deepest that there is, so that a move that cannot go past
    /// `MAX_DEPTH` is found so without a look through all that is under the node.
    deepest: usize,
    /// What the frame that is done now has cost so far (`charge`); `begin_frame` makes it nothing.
    work: usize,
}

/// About what a node holds, in bytes: its name, its kind, its text and the rest of what it says of itself, and `NODE_WEIGHT` for the places that hold them.
/// A text is counted by its length and no more of it is looked at.
fn weigh(id: &str, node: &SurfaceNode) -> usize {
    NODE_WEIGHT + id.len() + node.kind.len() + node.props.iter().map(|(key, value)| key.len() + weight_of(value)).sum::<usize>()
}

/// About what a value holds: its text and its keys, and a little for each place that holds them. What is said arrives within `MAX_NEST` levels.
fn weight_of(value: &Value) -> usize {
    match value {
        Value::String(text) => text.len() + 24,
        Value::Array(items) => 24 + items.iter().map(weight_of).sum::<usize>(),
        Value::Object(members) => 24 + members.iter().map(|(key, value)| key.len() + 24 + weight_of(value)).sum::<usize>(),
        _ => 24,
    }
}

/// Where `child` stands in `children`, looked for from both ends at once: a row that is near either end of a long list is found in the time of its distance
/// from that end, where a look from the head took all that came before it, for each row that was put in before the last one or taken out from the first.
/// With how many of the places it looked at, which is what the look cost.
fn place_of(children: &VecDeque<String>, child: &str) -> (Option<usize>, usize) {
    let (mut low, mut high) = (0, children.len());
    while low < high {
        if children[low] == child {
            return (Some(low), low + 1);
        }
        if children[high - 1] == child {
            return (Some(high - 1), children.len() - high + 1);
        }
        low += 1;
        high -= 1;
    }
    (None, children.len())
}

/// Where a cut of a text is, as bytes of it, when both ends of it are on the edge of a letter. The offsets of the protocol are in 16-bit units, and a letter of
/// four bytes is two of them, so an end that falls between its halves is none: the cut is then made on the units (`None`). Only as much of the text is looked
/// at as lies before the end of the cut, and a text that is all of one-byte letters is not walked at all.
fn bytes_of_cut(held: &str, at: usize, del: usize) -> Option<(usize, usize)> {
    cut_of(held, at, del).0
}

/// `bytes_of_cut`, and how many bytes of the text were walked to find it: none for a text of one-byte letters, and no more than the end of the cut for another.
/// The tests count them (`a_cut_of_a_text_walks_no_more_of_it_than_lies_before_the_end_of_the_cut`), since what a walk of six megabytes costs is for the memory
/// of the machine to say at the moment, and the bytes that it walks are not.
fn cut_of(held: &str, at: usize, del: usize) -> (Option<(usize, usize)>, usize) {
    if held.is_ascii() {
        let from = at.min(held.len());
        return (Some((from, from.saturating_add(del).min(held.len()))), 0);
    }
    let want_to = at.saturating_add(del);
    let (mut from, mut to) = (None, None);
    let (mut units, mut byte) = (0_usize, 0_usize);
    let bytes = held.as_bytes();
    // The text is whole letters, so the first byte of each says how many bytes it has and how many 16-bit units: one, but two for a letter of four bytes.
    while byte < bytes.len() {
        if from.is_none() && units >= at {
            from = Some((byte, units == at));
        }
        if to.is_none() && units >= want_to {
            to = Some((byte, units == want_to));
        }
        if from.is_some() && to.is_some() {
            break;
        }
        let (width, wide) = match bytes[byte] {
            0..=0x7f => (1, 1),
            0xc0..=0xdf => (2, 1),
            0xe0..=0xef => (3, 1),
            _ => (4, 2),
        };
        byte += width;
        units += wide;
    }
    let end = (held.len(), true);
    let (from, to) = (from.unwrap_or(end), to.unwrap_or(end));
    ((from.1 && to.1).then_some((from.0, to.0)), byte)
}

impl Surface {
    fn new(id: &str, mode: Mode, listen: bool) -> Surface {
        let root = SurfaceNode { kind: "surface".into(), props: Map::new(), children: VecDeque::new(), parent: None, rev: 0 };
        Surface { id: id.to_string(), mode, listen, applies: Vec::new(), nodes: HashMap::from([(id.to_string(), root)]), clock: 0, held: 0, deepest: 0, work: 0 }
    }

    /// A frame begins: what it may cost is all of `FRAME_WORK` again. Every place that does the operations of a frame says so first, the host that reads the
    /// program and the window that is told the same frame, so that a frame is taken in as far in one as in the other.
    pub(crate) fn begin_frame(&mut self) {
        self.work = 0;
    }

    /// What an operation costs is taken off what the frame may cost. The frame that has cost more than `FRAME_WORK` does no more, and says so for each
    /// operation that is left, which is not looked at.
    fn charge(&mut self, cost: usize) -> Result<(), String> {
        self.work = self.work.saturating_add(cost);
        if self.work > FRAME_WORK {
            return Err(format!("more than {FRAME_WORK} bytes of work in one frame"));
        }
        Ok(())
    }

    /// Makes room for a change of what the nodes hold, `more` put in and `less` taken out: one that takes the surface past `MAX_SURFACE` is refused and
    /// changes nothing, and one that puts in no more than it takes out never is.
    fn take_room(&mut self, more: usize, less: usize) -> Result<(), String> {
        let after = self.held.saturating_sub(less).saturating_add(more);
        if after > MAX_SURFACE && more > less {
            return Err(format!("a surface of more than {MAX_SURFACE} bytes"));
        }
        self.held = after;
        Ok(())
    }

    /// The level that a node is at: how many nodes are above it.
    fn level_of(&self, id: &str) -> usize {
        let (mut level, mut here) = (0, self.nodes.get(id).and_then(|node| node.parent.as_deref()));
        while let Some(above) = here {
            level += 1;
            if level > MAX_DEPTH {
                break;
            }
            here = self.nodes.get(above).and_then(|node| node.parent.as_deref());
        }
        level
    }

    /// Says that a node, and so everything it is under, changed just now.
    fn touch(&mut self, id: &str) {
        let mark = self.clock;
        let mut next = self.nodes.get_mut(id).map(|node| {
            node.rev = mark;
            node.parent.clone()
        });
        while let Some(Some(parent)) = next.take() {
            next = self.nodes.get_mut(&parent).map(|node| {
                node.rev = mark;
                node.parent.clone()
            });
        }
    }

    /// Does one operation of a frame.
    fn apply(&mut self, op: &Value) -> Result<(), String> {
        // A frame that has cost all that it may does no more: what is left of it is not read.
        if self.work > FRAME_WORK {
            return Err(format!("more than {FRAME_WORK} bytes of work in one frame"));
        }
        let op = op.as_array().ok_or("an operation that is not a list")?;
        let name = op.first().and_then(Value::as_str).ok_or("an operation without a name")?;
        self.clock += 1;
        self.charge(OP_WORK)?;
        let id = || op.get(1).and_then(Value::as_str).ok_or_else(|| format!("{name} without an id"));
        match name {
            "add" => {
                let parent = op.get(2).and_then(Value::as_str).ok_or("add without a parent")?;
                let before = op.get(3).and_then(Value::as_str);
                let node = op.get(4).ok_or("add without a node")?;
                self.add(parent, before, node, 0)?;
                self.touch(parent);
                Ok(())
            }
            "set" => {
                let id = id()?;
                let props = op.get(2).and_then(Value::as_object).ok_or("set without properties")?;
                let node = self.nodes.get(id).ok_or_else(|| format!("unknown node {id}"))?;
                // What the properties put in and what they take out, counted before anything is changed: a set that is refused changes nothing.
                let (mut more, mut less) = (0_usize, 0_usize);
                for (key, value) in props {
                    if let Some(old) = node.props.get(key) {
                        less += key.len() + weight_of(old);
                    }
                    if !value.is_null() {
                        more += key.len() + weight_of(value);
                    }
                }
                self.charge(more.saturating_add(less))?;
                self.take_room(more, less)?;
                let node = self.nodes.get_mut(id).ok_or_else(|| format!("unknown node {id}"))?;
                for (key, value) in props {
                    if value.is_null() {
                        node.props.remove(key);
                    } else {
                        node.props.insert(key.clone(), value.clone());
                    }
                }
                self.touch(id);
                Ok(())
            }
            "text" => {
                let id = id()?;
                let how = op.get(2).and_then(Value::as_str).ok_or("text without a mode")?;
                let text = op.get(3).and_then(Value::as_str).ok_or("text without text")?;
                let node = self.nodes.get(id).ok_or_else(|| format!("unknown node {id}"))?;
                let held = node.props.get("text").and_then(Value::as_str).unwrap_or("");
                let size = if how == "append" { held.len().saturating_add(text.len()) } else { text.len() };
                if size > MAX_TEXT {
                    return Err(format!("a text of more than {MAX_TEXT} bytes"));
                }
                let before = node.props.get("text").map_or(0, |value| 4 + weight_of(value));
                self.charge(text.len())?;
                self.take_room(4 + size + 24, before)?;
                let node = self.nodes.get_mut(id).ok_or_else(|| format!("unknown node {id}"))?;
                // An append is made where the text is: a program that streams a long answer a word at a time is not made to copy all of it for each word.
                match node.props.get_mut("text") {
                    Some(Value::String(kept)) if how == "append" => kept.push_str(text),
                    _ => {
                        node.props.insert("text".into(), Value::String(text.to_string()));
                    }
                }
                self.touch(id);
                Ok(())
            }
            "splice" => {
                let id = id()?;
                let at = op.get(2).and_then(Value::as_u64).ok_or("splice without a place")? as usize;
                let del = op.get(3).and_then(Value::as_u64).ok_or("splice without a length")? as usize;
                let text = op.get(4).and_then(Value::as_str).ok_or("splice without text")?;
                let node = self.nodes.get(id).ok_or_else(|| format!("unknown node {id}"))?;
                let held = node.props.get("text").and_then(Value::as_str).unwrap_or("");
                if held.len().saturating_add(text.len()) > MAX_TEXT {
                    return Err(format!("a text of more than {MAX_TEXT} bytes"));
                }
                let before = node.props.get("text").map_or(0, |value| 4 + weight_of(value));
                match bytes_of_cut(held, at, del) {
                    // The cut is made where the text is, as an append is: the text is not made a list of 16-bit units and a text again, with all of it copied
                    // three times for each edit.
                    Some((from, to)) => {
                        let (held_len, size) = (held.len(), held.len() - (to - from) + text.len());
                        self.charge(held_len.saturating_add(text.len()))?;
                        self.take_room(4 + size + 24, before)?;
                        let node = self.nodes.get_mut(id).ok_or_else(|| format!("unknown node {id}"))?;
                        match node.props.get_mut("text") {
                            Some(Value::String(kept)) => kept.replace_range(from..to, text),
                            _ => {
                                node.props.insert("text".into(), Value::String(text.to_string()));
                            }
                        }
                    }
                    // An end that falls between the two halves of a letter of four bytes: the half that is left is the replacement letter, and it is the units
                    // that are cut and joined.
                    None => {
                        let units: Vec<u16> = held.encode_utf16().collect();
                        let from = at.min(units.len());
                        let to = from.saturating_add(del).min(units.len());
                        let mut next = units[..from].to_vec();
                        next.extend(text.encode_utf16());
                        next.extend_from_slice(&units[to..]);
                        let next = String::from_utf16_lossy(&next);
                        self.charge(units.len().saturating_mul(4).saturating_add(text.len()))?;
                        self.take_room(4 + next.len() + 24, before)?;
                        let node = self.nodes.get_mut(id).ok_or_else(|| format!("unknown node {id}"))?;
                        node.props.insert("text".into(), Value::String(next));
                    }
                }
                self.touch(id);
                Ok(())
            }
            "move" => {
                let id = id()?;
                let parent = op.get(2).and_then(Value::as_str).ok_or("move without a parent")?;
                let before = op.get(3).and_then(Value::as_str);
                if !self.nodes.contains_key(id) || !self.nodes.contains_key(parent) {
                    return Err(format!("move of an unknown node {id}"));
                }
                let level = self.depth_under(parent, id)?;
                // What is under the node is no deeper than the deepest that any node has been: where that fits, it is not looked through for its own height,
                // which was the whole of it for each move, however flat.
                let below = self.deepest.saturating_sub(self.level_of(id));
                if level + below > MAX_DEPTH {
                    let mut seen = 0;
                    let span = self.span(id, &mut seen);
                    self.charge(seen.saturating_mul(LIST_WORK))?;
                    if level + span > MAX_DEPTH {
                        return Err(format!("deeper than {MAX_DEPTH} levels"));
                    }
                    self.deepest = self.deepest.max(level + span);
                } else {
                    self.deepest = self.deepest.max(level + below);
                }
                self.touch(id);
                self.unlink(id);
                self.link(parent, before, id);
                if let Some(node) = self.nodes.get_mut(id) {
                    node.parent = Some(parent.to_string());
                }
                self.touch(id);
                Ok(())
            }
            "del" => {
                let id = id()?;
                self.touch(id);
                self.remove(id);
                Ok(())
            }
            // The focus, a hint to settle, where to scroll to and a pause are for a terminal that draws more than this.
            _ => Ok(()),
        }
    }

    fn depth_under(&self, parent: &str, id: &str) -> Result<usize, String> {
        if id == self.id {
            return Err("cannot move the root".into());
        }
        let (mut depth, mut cur) = (0, Some(parent));
        while let Some(here) = cur {
            if here == id {
                return Err(format!("cannot place {id} inside itself"));
            }
            depth += 1;
            if depth > MAX_DEPTH {
                return Err(format!("deeper than {MAX_DEPTH} levels"));
            }
            cur = self.nodes.get(here).and_then(|node| node.parent.as_deref());
        }
        Ok(depth)
    }

    /// How many levels there are under a node, and how many nodes were looked at to tell (`seen`).
    fn span(&self, id: &str, seen: &mut usize) -> usize {
        *seen += 1;
        self.nodes.get(id).map_or(0, |node| node.children.iter().map(|c| 1 + self.span(c, seen)).max().unwrap_or(0))
    }

    fn add(&mut self, parent: &str, before: Option<&str>, node: &Value, depth: usize) -> Result<(), String> {
        if !self.nodes.contains_key(parent) {
            return Err(format!("unknown parent {parent}"));
        }
        let id = node.get("id").and_then(Value::as_str).ok_or("a node without an id")?;
        let level = self.depth_under(parent, id)?;
        if depth > MAX_DEPTH || level > MAX_DEPTH {
            return Err(format!("deeper than {MAX_DEPTH} levels"));
        }
        if self.nodes.len() >= MAX_NODES && !self.nodes.contains_key(id) {
            return Err(format!("more than {MAX_NODES} nodes"));
        }
        let kind = node.get("k").and_then(Value::as_str).unwrap_or("").to_string();
        let props = node.get("p").and_then(Value::as_object).cloned().unwrap_or_default();
        let rev = self.clock;
        let fresh = SurfaceNode { kind, props, children: VecDeque::new(), parent: Some(parent.to_string()), rev };
        let weight = weigh(id, &fresh);
        self.charge(weight)?;
        // A node that is put in again gives back what it held; the surface is not changed by a node that does not fit.
        let replaced = self.nodes.get(id).map_or(0, |old| weigh(id, old));
        if self.held.saturating_sub(replaced).saturating_add(weight) > MAX_SURFACE {
            return Err(format!("a surface of more than {MAX_SURFACE} bytes"));
        }
        self.remove(id);
        self.held = self.held.saturating_add(weight);
        self.deepest = self.deepest.max(level);
        self.nodes.insert(id.to_string(), fresh);
        self.link(parent, before, id);
        for child in node.get("c").and_then(Value::as_array).into_iter().flatten() {
            self.add(id, None, child, depth + 1)?;
        }
        Ok(())
    }

    /// Puts a node in a list of children, and counts what that cost (`work`): the places that were looked at for the one it goes before, and the places that
    /// moved, which are those on the shorter side of it (`VecDeque::insert`). What it cost is not refused: the operation that went over what a frame may cost is done,
    /// and the one after it is not.
    fn link(&mut self, parent: &str, before: Option<&str>, id: &str) {
        let mut cost = 0;
        if let Some(parent) = self.nodes.get_mut(parent) {
            let found = before.map(|before| place_of(&parent.children, before));
            cost += found.map_or(0, |found| found.1);
            match found.and_then(|found| found.0) {
                Some(at) => {
                    cost += at.min(parent.children.len() - at);
                    parent.children.insert(at, id.to_string());
                }
                None => parent.children.push_back(id.to_string()),
            }
        }
        self.work = self.work.saturating_add(cost.saturating_mul(LIST_WORK));
    }

    /// Takes a node out of the list that it is in, and counts what that cost, as `link` does.
    fn unlink(&mut self, id: &str) {
        let mut cost = 0;
        let parent = self.nodes.get(id).and_then(|node| node.parent.clone());
        if let Some(parent) = parent.and_then(|parent| self.nodes.get_mut(&parent)) {
            let (found, looked) = place_of(&parent.children, id);
            cost += looked;
            if let Some(at) = found {
                cost += at.min(parent.children.len() - at);
                parent.children.remove(at);
            }
        }
        self.work = self.work.saturating_add(cost.saturating_mul(LIST_WORK));
    }

    /// Takes a node and what is under it out, and gives back what they held.
    fn remove(&mut self, id: &str) {
        if id == self.id {
            return;
        }
        self.unlink(id);
        let mut gone = vec![id.to_string()];
        while let Some(next) = gone.pop() {
            if let Some(node) = self.nodes.remove(&next) {
                self.held = self.held.saturating_sub(weigh(&next, &node));
                gone.extend(node.children);
            }
        }
    }

    /// The nodes under one, parents before their children, in the order they are shown.
    pub(crate) fn walk<'a>(&'a self, id: &str, each: &mut dyn FnMut(&'a str, &'a SurfaceNode)) {
        let mut stack = vec![id];
        while let Some(next) = stack.pop() {
            let Some((key, node)) = self.nodes.get_key_value(next) else { continue };
            each(key, node);
            stack.extend(node.children.iter().rev().map(String::as_str));
        }
    }
}

/// What the program has opened, and what it has said of it.
#[derive(Default)]
pub struct Doc {
    surfaces: Vec<Surface>,
    /// Counts what a window has applied (`apply_native`), so that what is drawn from the document is made again only when
    /// it has changed.
    rev: u64,
    /// Whether the program said, in its query, that it hears what a window that draws the document says back (`NATIVE`).
    structured: bool,
    /// How many surfaces have been opened in it, so that what is told of a window once for each surface is told again for a new one.
    opened: u64,
}

impl Doc {
    fn surface_mut(&mut self, id: &str) -> Option<&mut Surface> {
        self.surfaces.iter_mut().find(|surface| surface.id == id)
    }

    /// The surface that is shown: a full-screen one when there is one, and else the last the program opened.
    pub(crate) fn live(&self) -> Option<&Surface> {
        self.surfaces.iter().rev().find(|surface| surface.mode == Mode::Screen).or(self.surfaces.last())
    }

    /// Whether anything is open.
    pub fn is_open(&self) -> bool {
        !self.surfaces.is_empty()
    }

    fn open(&mut self, id: &str, mode: Mode, listen: bool, applies: Vec<String>) {
        // A new surface of a mode takes the place of the one of that mode that was open.
        self.surfaces.retain(|surface| surface.mode != mode && surface.id != id);
        let mut surface = Surface::new(id, mode, listen);
        surface.applies = applies;
        self.surfaces.push(surface);
        self.opened += 1;
    }

    fn close(&mut self, id: &str) {
        self.surfaces.retain(|surface| surface.id != id);
    }
}

// ---- the document, for a window that draws it ------------------------------------------------

/// What the server and a window that draws the document itself (`tsp_native`) say to each other. A window says it in its
/// greeting (`Request::Hello`); a program may list it among the `features` of its query to be told, with its hello, that the
/// window says back what it did (`Input`) and not only keys. A change that an older side would misread is a new number.
pub const NATIVE: &str = "tsp-native-1";

/// A surface as a window is told of it: how it was opened, and the operations that build what it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub id: String,
    pub mode: String,
    pub listen: bool,
    /// What the program said it applies of the protocol's own events (`events::APPLIES`), for the window to tell it what was done in
    /// those events. A window of an older build reads none of it, and a server of an older build says none: it is then told as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applies: Vec<String>,
    pub ops: Vec<Value>,
}

/// News of the document for a window that draws it. The window holds what the server holds by applying these in order, and
/// starts from a `Snapshot`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Native {
    /// Everything as it is now: what the window held is dropped. A window that looks at a pane for the first time is told
    /// this, and so is one that is back after its connection broke, which cannot know what it missed. Nothing in `surfaces`
    /// says the program has closed everything.
    Snapshot { structured: bool, surfaces: Vec<Opened> },
    /// The program opened a surface (`o`).
    Open(Opened),
    /// The operations of a frame (`f`), as the server was given them.
    Frame { sf: String, ops: Vec<Value> },
    /// The program closed a surface (`x`).
    Close { id: String },
    /// Whether the program hears what the window says back (see `NATIVE`).
    Structured(bool),
}

impl Surface {
    /// The operations that build this surface as it is, from nothing: its own properties, then one `add` for each node, a
    /// parent before its children, in the order they are shown. They are flat on purpose: a node with its children inside it
    /// is as deep in JSON as it is in the tree, and a tree at the deepest it may be would not be read back (serde_json stops
    /// at 128 levels).
    fn rebuild(&self) -> Vec<Value> {
        let mut ops = Vec::new();
        if let Some(root) = self.nodes.get(&self.id).filter(|root| !root.props.is_empty()) {
            ops.push(json!(["set", self.id, root.props]));
        }
        self.walk(&self.id, &mut |id, node| {
            if let Some(parent) = node.parent.as_deref().filter(|_| id != self.id) {
                ops.push(json!(["add", id, parent, null, { "id": id, "k": node.kind, "p": node.props }]));
            }
        });
        ops
    }
}

impl Doc {
    /// What is open, as a window that looks now is told of it.
    pub fn snapshot(&self) -> Vec<Opened> {
        self.surfaces
            .iter()
            .map(|surface| Opened {
                id: surface.id.clone(),
                mode: surface.mode.name().into(),
                listen: surface.listen,
                applies: surface.applies.clone(),
                ops: surface.rebuild(),
            })
            .collect()
    }

    /// Takes in what the server said, as the server did: what does not apply is left, as it was left there.
    pub fn apply_native(&mut self, news: &Native) {
        match news {
            Native::Snapshot { structured, surfaces } => {
                self.surfaces.clear();
                self.structured = *structured;
                for opened in surfaces {
                    self.restore(opened);
                }
            }
            Native::Open(opened) => self.restore(opened),
            Native::Frame { sf, ops } => {
                if let Some(surface) = self.surface_mut(sf) {
                    surface.begin_frame();
                    for op in ops {
                        let _ = surface.apply(op);
                    }
                }
            }
            Native::Close { id } => self.close(id),
            Native::Structured(on) => self.structured = *on,
        }
        self.rev = self.rev.wrapping_add(1);
    }

    fn restore(&mut self, opened: &Opened) {
        let Some(mode) = Mode::of(&opened.mode) else { return };
        self.open(&opened.id, mode, opened.listen, opened.applies.clone());
        if let Some(surface) = self.surface_mut(&opened.id) {
            surface.begin_frame();
            for op in &opened.ops {
                let _ = surface.apply(op);
            }
        }
    }

    /// Forgets all of it: the program is gone.
    pub fn clear(&mut self) {
        self.apply_native(&Native::Snapshot { structured: false, surfaces: Vec::new() });
    }

    /// How many pieces of news have been applied.
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// How many surfaces have been opened in this document, a window's snapshot of one included: it says that a surface is new.
    pub fn opened(&self) -> u64 {
        self.opened
    }

    /// Whether the program hears `NATIVE`'s messages; the window asks `hears`, which says the rest, so only a test reads this.
    #[cfg(test)]
    pub fn structured(&self) -> bool {
        self.structured
    }

    /// How the program of the surface that is shown is told what the person does there: as `NATIVE`'s messages when it listed that, as
    /// the protocol's own events (`events`) when it says it applies those, and else as the keys of its own screen. A plugin's panel is
    /// always told as `NATIVE` (the window decides that, for it has no program in a pane).
    pub fn hears(&self) -> Hears {
        if self.structured {
            Hears::Native
        } else if self.live().is_some_and(Surface::hears_events) {
            Hears::Protocol
        } else {
            Hears::Keys
        }
    }

    /// Whether the program of the surface that is shown listed `feature` (`edit`, `undo` or `send`) and reads what is said to it.
    pub fn applies(&self, feature: &str) -> bool {
        self.live().is_some_and(|surface| surface.applies_to(feature))
    }
}

/// What a window that draws the document says back to a program that said it hears it (`structured`): the shapes are this
/// build's (`tsp-native-1`), for the protocol's text says nothing of what a terminal sends of a pointer, a key or an edit.
/// Positions in a text are UTF-16 units, as in the `splice` operation.
///
/// It also travels between a window and the server, for a plugin's panel (`Request::PluginInput`): the shapes with a
/// `&'static str` in them cannot be derived for serde, so `panel::InputWire` stands in for it on the wire (`panel` has the
/// `Serialize` and `Deserialize` of `Input`).
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// A click on a node: what the node says that it does (`actions.click`), where in it, and with what button.
    Pointer { id: String, act: Option<String>, button: &'static str, x: f32, y: f32 },
    /// A key, as the window names it (`enter`, `escape`, `up`, `a`...), with the modifiers held and the text it types.
    Key { key: String, mods: Vec<&'static str>, text: Option<String> },
    /// What was written in a field: where, how much of what was there was taken out, what was put in, and the whole text.
    Edit { id: String, at: usize, removed: usize, inserted: String, text: String, cursor: usize, anchor: usize },
}

/// What `input` is, written as the message `e` the program reads, for the surface `sf`.
pub fn input_wire(sf: &str, input: &Input) -> Vec<u8> {
    wire('e', &input_body(sf, input))
}

/// The body of that message: also what a plugin is told of a click in its panel (`input { panel, input }`).
pub fn input_body(sf: &str, input: &Input) -> Value {
    match input {
        Input::Pointer { id, act, button, x, y } => {
            let mut body = json!({ "ev": "pointer", "sf": sf, "id": id, "btn": button, "x": x, "y": y });
            if let Some(act) = act {
                body["do"] = json!(act);
            }
            body
        }
        Input::Key { key, mods, text } => {
            let mut body = json!({ "ev": "key", "sf": sf, "key": key, "mods": mods });
            if let Some(text) = text {
                body["text"] = json!(text);
            }
            body
        }
        Input::Edit { id, at, removed, inserted, text, cursor, anchor } => json!({
            "ev": "edit", "sf": sf, "id": id, "at": at, "del": removed, "ins": inserted, "text": text, "cursor": cursor, "anchor": anchor,
        }),
    }
}

/// The keys that make what a program holds in a field (`old`, its caret `cursor` in UTF-16 units, or at the end) into `new`,
/// for a program that hears only keys: the caret goes to the end of what changed, what was there is taken out with
/// backspaces, and what is new is typed. A program that reads a line of keys cannot be told more.
pub fn edit_keys(old: &str, cursor: Option<usize>, new: &str) -> Vec<Press> {
    let (before, after): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let head = before.iter().zip(&after).take_while(|(a, b)| a == b).count();
    let tail = before[head..].iter().rev().zip(after[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (gone, put) = (&before[head..before.len() - tail], &after[head..after.len() - tail]);
    let here = match cursor {
        None => before.len(),
        Some(units) => {
            let mut at = 0usize;
            let mut seen = 0usize;
            for ch in &before {
                if seen >= units {
                    break;
                }
                seen += ch.len_utf16();
                at += 1;
            }
            at
        }
    };
    let end = before.len() - tail;
    let mut keys = Vec::new();
    keys.extend(std::iter::repeat_n(if end >= here { Press::Right } else { Press::Left }, end.abs_diff(here)));
    if !gone.is_empty() {
        keys.push(Press::Text("\x7f".repeat(gone.len())));
    }
    if !put.is_empty() {
        keys.push(Press::Text(put.iter().collect()));
    }
    keys
}

// ---- the terminal's side of the conversation -------------------------------------------------

/// What came of some output: what the emulator is to parse, and what the program is to be told.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fed {
    pub clean: Vec<u8>,
    /// In the order it is to be written: the replies to what was asked, what went wrong, and the acknowledgements.
    pub reply: Vec<u8>,
    /// What the document became, for the windows that draw it.
    pub native: Vec<Native>,
}

struct Joined {
    id: String,
    verb: char,
    params: Vec<(String, String)>,
    body: Vec<u8>,
}

/// One pane that speaks the protocol with its program.
pub struct Tsp {
    filter: Filter,
    joining: Option<Joined>,
    doc: Doc,
    size: Size,
    dark: bool,
    /// The rows as they were last written to the screen, to write only those that changed.
    shown: Vec<String>,
    painted: bool,
    dirty: bool,
    /// Whether the program listed `NATIVE` among its features: its hello then says that a window may be told.
    structured: bool,
    /// Which of the features that only a program applying the protocol's own events lists the program's query listed (`events::APPLIES`).
    applies: Vec<String>,
}

impl Tsp {
    pub fn new(size: Size, dark: bool) -> Tsp {
        Tsp {
            filter: Filter::default(),
            joining: None,
            doc: Doc::default(),
            size,
            dark,
            shown: Vec::new(),
            painted: false,
            dirty: false,
            structured: false,
            applies: Vec::new(),
        }
    }

    /// Whether the program has a surface open.
    pub fn is_live(&self) -> bool {
        self.doc.is_open()
    }

    /// Takes the messages out of what the program printed, answers them, and keeps what they say.
    pub fn feed(&mut self, bytes: &[u8]) -> Fed {
        let mut fed = Fed::default();
        // The highest frame of each surface that was applied: one acknowledgement covers the ones before it.
        let mut applied: Vec<(String, u64)> = Vec::new();
        for piece in self.filter.feed(bytes) {
            match piece {
                Piece::Bytes(bytes) => fed.clean.extend_from_slice(&bytes),
                Piece::Message(message) => {
                    if let Some(whole) = self.join(message, &mut fed.reply) {
                        self.hear(whole, &mut fed.reply, &mut applied, &mut fed.native);
                    }
                }
            }
        }
        for (sf, s) in applied {
            fed.reply.extend(wire('e', &json!({ "ev": "ack", "sf": sf, "s": s })));
        }
        fed
    }

    /// Puts the pieces of a message that was split back together, byte by byte. A split that is broken off by any other
    /// message is dropped, and the program is told.
    fn join(&mut self, message: Message, reply: &mut Vec<u8>) -> Option<Message> {
        let chunk = message.param("c").map(str::to_string);
        let more = message.param("m") == Some("1");
        let dropped = |open: &Joined, why: &str| {
            error_event(None, None, None, &format!("chunked {} message c={} dropped: {why}", open.verb, open.id))
        };
        match (chunk, self.joining.take()) {
            (None, None) => Some(message),
            (None, Some(open)) => {
                reply.extend(dropped(&open, "interrupted"));
                Some(message)
            }
            (Some(id), Some(mut open)) if open.id == id && open.verb == message.verb => {
                open.body.extend_from_slice(&message.body);
                if open.body.len() > JOINED_LIMIT {
                    reply.extend(dropped(&open, &format!("over {JOINED_LIMIT} bytes")));
                    None
                } else if more {
                    self.joining = Some(open);
                    None
                } else {
                    Some(Message { verb: open.verb, params: open.params, body: open.body })
                }
            }
            (Some(id), previous) => {
                if let Some(open) = previous {
                    reply.extend(dropped(&open, "interrupted"));
                }
                if more {
                    self.joining = Some(Joined { id, verb: message.verb, params: message.params, body: message.body });
                    None
                } else {
                    Some(message)
                }
            }
        }
    }

    fn hear(&mut self, message: Message, reply: &mut Vec<u8>, applied: &mut Vec<(String, u64)>, news: &mut Vec<Native>) {
        let verb = message.verb;
        // What is not read is dropped and the program is not told so, as the protocol says of what a terminal does not know.
        if !READ_VERBS.contains(&verb) {
            return;
        }
        if !parts_within(&message.body, MOST_PARTS) {
            reply.extend(error_event(None, None, None, &format!("malformed {verb} body: more than {MOST_PARTS} parts")));
            return;
        }
        let body: Value = match serde_json::from_slice(&message.body) {
            Ok(body) => body,
            Err(error) => {
                reply.extend(error_event(None, None, None, &format!("malformed {verb} body: {error}")));
                return;
            }
        };
        if nesting_of(&body) > MAX_NEST {
            reply.extend(error_event(None, None, None, &format!("malformed {verb} body: nested deeper than {MAX_NEST} levels")));
            return;
        }
        match verb {
            'q' => self.query(&body, reply, news),
            'o' => self.open(&body, reply, news),
            'f' => self.frame(&body, reply, applied, news),
            _ => {
                if let Some(id) = body.get("id").and_then(Value::as_str) {
                    self.doc.close(id);
                    self.dirty = true;
                    news.push(Native::Close { id: id.to_string() });
                }
            }
        }
    }

    fn query(&mut self, body: &Value, reply: &mut Vec<u8>, news: &mut Vec<Native>) {
        // The only other question, which blobs are held, gets no answer, as for a terminal that holds none.
        if body.get("q").and_then(Value::as_str) != Some("hello") {
            return;
        }
        // A query that does not speak version 1 gets no reply at all, which the program reads as no protocol.
        let speaks = body.get("v").and_then(Value::as_array).is_some_and(|all| all.iter().any(|v| v.as_u64() == Some(1)));
        if !speaks {
            return;
        }
        let structured = body.get("features").and_then(Value::as_array).is_some_and(|all| all.iter().any(|f| f.as_str() == Some(NATIVE)));
        if structured != self.structured {
            self.structured = structured;
            news.push(Native::Structured(structured));
        }
        // What a surface opened from now on is told its person did (`events`): the protocol's own events, for a program that lists them.
        self.applies = events::applies_of(body.get("features"));
        reply.extend(wire('r', &hello(self.size, self.dark, structured)));
    }

    fn open(&mut self, body: &Value, reply: &mut Vec<u8>, news: &mut Vec<Native>) {
        let Some(id) = body.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()) else {
            reply.extend(error_event(None, None, None, "o without an id"));
            return;
        };
        let mode = match body.get("mode").and_then(Value::as_str).unwrap_or("inline") {
            "inline" => Mode::Inline,
            "screen" => Mode::Screen,
            "flow" => Mode::Flow,
            other => {
                reply.extend(error_event(Some(id), None, None, &format!("unknown mode {other}")));
                return;
            }
        };
        let listen = body.get("listen").and_then(Value::as_bool).unwrap_or(true);
        if body.get("adopt").and_then(Value::as_bool) == Some(true) {
            // Nothing of a closed surface is kept, so the program is told to begin a new one.
            if listen {
                reply.extend(wire('e', &json!({ "ev": "gone", "ids": [id] })));
            }
            return;
        }
        self.doc.open(id, mode, listen, self.applies.clone());
        self.dirty = true;
        news.push(Native::Open(Opened { id: id.to_string(), mode: mode.name().into(), listen, applies: self.applies.clone(), ops: Vec::new() }));
    }

    fn frame(&mut self, body: &Value, reply: &mut Vec<u8>, applied: &mut Vec<(String, u64)>, news: &mut Vec<Native>) {
        let (Some(sf), Some(s), Some(ops)) = (
            body.get("sf").and_then(Value::as_str),
            body.get("s").and_then(Value::as_u64),
            body.get("ops").and_then(Value::as_array),
        ) else {
            reply.extend(error_event(None, None, None, "malformed f body: no surface, number or operations"));
            return;
        };
        let Some(surface) = self.doc.surface_mut(sf) else {
            reply.extend(error_event(Some(sf), Some(s), None, "unknown surface"));
            return;
        };
        let mut failed = 0_usize;
        surface.begin_frame();
        for (at, op) in ops.iter().enumerate() {
            if let Err(why) = surface.apply(op) {
                failed += 1;
                if failed <= MOST_ERRORS_TOLD {
                    reply.extend(error_event(Some(sf), Some(s), Some(at), &why));
                }
            }
        }
        if failed > MOST_ERRORS_TOLD {
            reply.extend(error_event(Some(sf), Some(s), None, &format!("{} more operations failed and are not listed", failed - MOST_ERRORS_TOLD)));
        }
        self.dirty = true;
        news.push(Native::Frame { sf: sf.to_string(), ops: ops.clone() });
        if surface.listen {
            match applied.iter_mut().find(|(seen, _)| seen == sf) {
                Some((_, highest)) => *highest = (*highest).max(s),
                None => applied.push((sf.to_string(), s)),
            }
        }
    }

    /// The pane changed size: what the program is to be told, and the screen is written again.
    pub fn resize(&mut self, size: Size) -> Vec<u8> {
        if size == self.size {
            return Vec::new();
        }
        self.size = size;
        self.shown.clear();
        self.dirty = true;
        let mut told = Vec::new();
        for surface in self.doc.surfaces.iter().filter(|surface| surface.listen) {
            let body = json!({ "ev": "resize", "sf": surface.id, "cols": size.cols, "cell": { "w": size.cell_w, "h": size.cell_h } });
            told.extend(wire('e', &body));
        }
        told
    }

    /// The program is gone without closing its surface (it was killed): what it said is forgotten, and a program that
    /// starts in the pane next is asked again.
    pub fn reset(&mut self) {
        *self = Tsp::new(self.size, self.dark);
    }

    /// The document as it is, for a window that looks at the pane now (`Native::Snapshot`).
    pub fn snapshot(&self) -> Native {
        Native::Snapshot { structured: self.structured, surfaces: self.doc.snapshot() }
    }

    /// The Ask dialog the program has open, for a window to draw.
    pub fn ask(&self) -> Option<Ask> {
        ask_of(self.doc.live()?)
    }

    /// What is to be written to the screen so that it shows the document, when it has changed: only the rows that are not
    /// as they were. When the program has closed its surface, the screen is left as it is and the cursor goes below it,
    /// where the shell's prompt will be.
    pub fn paint(&mut self) -> Vec<u8> {
        if !self.dirty {
            return Vec::new();
        }
        self.dirty = false;
        let (cols, rows) = (self.size.cols.max(1) as usize, self.size.rows.max(1) as usize);
        let Some(lines) = screen(self.doc.live(), cols, rows) else {
            if !self.painted {
                return Vec::new();
            }
            self.painted = false;
            self.shown.clear();
            return format!("\x1b[?25h\x1b[{rows};1H\r\n").into_bytes();
        };
        if self.painted && lines == self.shown {
            return Vec::new();
        }
        let mut out = String::from("\x1b[?2026h");
        if !self.painted {
            // What the shell had written is not part of the program's screen; the cursor is the program's to draw.
            out.push_str("\x1b[?25l\x1b[2J");
            self.painted = true;
            self.shown.clear();
        }
        for (at, line) in lines.iter().enumerate() {
            if self.shown.get(at) != Some(line) {
                out.push_str(&format!("\x1b[{};1H{line}\x1b[0m\x1b[K", at + 1));
            }
        }
        out.push_str("\x1b[?2026l");
        self.shown = lines;
        out.into_bytes()
    }
}

/// What a terminal says of itself when it is asked. `kinds` is what `lines` can write: the program falls back, per kind, on
/// what it can describe with these.
fn hello(size: Size, dark: bool, structured: bool) -> Value {
    json!({
        "r": "hello",
        "v": 1,
        "term": "cursio",
        "ver": env!("CARGO_PKG_VERSION"),
        "kinds": KINDS,
        // What is not claimed is not done. These `features` are the terminal's own: `NATIVE`, and only when the program asked for it.
        // Omp sends its `scroll` op to a terminal that lists `scroll`, and nothing here scrolls a node for a program, so it is not
        // listed. `edit`, `undo` and `send` are the program's to list, in its query, to say that it applies those events (`TspEvent` of
        // omp's `pi-wire/src/tsp.ts`); the window tells it them (`events`), so there is nothing of them to claim here.
        "features": if structured { json!([NATIVE]) } else { json!([]) },
        "apc": APC_ASKED,
        "credits": CREDITS,
        "cols": size.cols,
        "cell": { "w": size.cell_w, "h": size.cell_h },
        "dark": dark,
        // `reduceMotion` and `hour12` are left out: this answers in the server, which has no window and no system to ask, and a false
        // that was said was taken as a fact. A window says whether it moves with the event `motion` when it draws a surface
        // (`events::motion`), and nothing in this build reads the system's clock, so `hour12` is not said (it is optional, as it
        // is for the older terminals of omp's own doc).
    })
}

// ---- the Ask dialog --------------------------------------------------------------------------

/// One tab of the dialog, for each question and the page that sums them up.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskTab {
    pub label: String,
    pub active: bool,
}

/// One answer to choose.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskOption {
    pub label: String,
    pub detail: Option<String>,
    /// The program's own mark on it: `Recommended`.
    pub mark: Option<String>,
    /// Ticked, in a question that takes more than one answer.
    pub checked: bool,
    /// The answer in words of the user's own, which Enter asks for.
    pub other: bool,
    /// Optional wire value for `OSC 7770` `Command::Answer` when distinct from `label`.
    #[serde(default)]
    pub value: Option<String>,
}

/// One button of the dialog, and the key that is the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskAction {
    pub label: String,
    /// What the program calls it: `submit`, `note`, `cancel`.
    pub act: String,
    pub keys: Option<String>,
}

/// What omp's Ask dialog says, read off its description for a window to draw. The keys that answer it are made from this
/// and not from where it is clicked: what moves the cursor is the program's, and the dialog is its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// Identifier of an `OSC 7770` ask, sent back in `Command::Answer { id, value }`.
    #[serde(default)]
    pub id: Option<String>,
    /// Kind of an `OSC 7770` ask (`Select`, `Confirm`, `Input`).
    #[serde(default)]
    pub kind: Option<AskKind>,
    /// Placeholder for free-text input asks.
    #[serde(default)]
    pub placeholder: Option<String>,
    /// Whether free-text reply is accepted alongside options.
    #[serde(default)]
    pub other: bool,
    pub tabs: Vec<AskTab>,
    pub question: String,
    /// Whether the answers are boxes to tick (Space) and not one to pick (Enter).
    pub multi: bool,
    pub options: Vec<AskOption>,
    /// The row the program's cursor is on.
    pub cursor: Option<usize>,
    /// On the page that sums the answers up: each question and what it was answered.
    pub review: Vec<(String, String)>,
    /// What the dialog says beside the review (how many are unanswered).
    pub warning: Option<String>,
    /// What shows of the answer that the cursor is on.
    pub preview: Option<String>,
    pub actions: Vec<AskAction>,
    pub countdown: Option<String>,
}

impl Ask {
    /// Whether this ask accepts a free-text reply.
    pub fn is_free_text(&self) -> bool {
        self.kind == Some(AskKind::Input) || self.other || self.options.iter().any(|opt| opt.other)
    }

    /// Resolves the wire value for option index `option`.
    pub fn answer_value(&self, option: usize) -> Option<String> {
        if self.kind == Some(AskKind::Confirm) && self.options.is_empty() {
            return match option {
                0 => Some("yes".to_string()),
                1 => Some("no".to_string()),
                _ => None,
            };
        }
        self.options.get(option).map(|opt| opt.value.clone().unwrap_or_else(|| opt.label.clone()))
    }

    /// The press sequence that answers this ask with free-text `text`.
    pub fn reply_press(&self, text: &str) -> Vec<Press> {
        if let Some(id) = &self.id {
            vec![Press::Text(Command::Answer { id: id.clone(), value: text.to_string() }.to_osc())]
        } else {
            vec![Press::Text(text.to_string()), Press::Enter]
        }
    }

    /// The keys that answer with a row: the arrows to it from where the cursor is, and then Space to tick it when the
    /// answers are boxes, and Enter to pick it otherwise (and to ask for the user's words on the row for them).
    pub fn pick(&self, option: usize) -> Vec<Press> {
        if let Some(id) = &self.id {
            let Some(value) = self.answer_value(option) else { return Vec::new() };
            return vec![Press::Text(Command::Answer { id: id.clone(), value }.to_osc())];
        }
        let Some(row) = self.options.get(option) else { return Vec::new() };
        let from = self.cursor.unwrap_or(0);
        let mut keys = if option >= from { vec![Press::Down; option - from] } else { vec![Press::Up; from - option] };
        keys.push(if self.multi && !row.other { Press::Text(" ".to_string()) } else { Press::Enter });
        keys
    }

    /// The keys of a button: Enter does what Submit does, Escape what Skip does, `n` what Note does.
    pub fn act(&self, act: &str) -> Vec<Press> {
        if let Some(id) = &self.id {
            return match act {
                "submit" | "yes" => {
                    let value = self.answer_value(0).unwrap_or_else(|| "yes".to_string());
                    vec![Press::Text(Command::Answer { id: id.clone(), value }.to_osc())]
                }
                "cancel" | "no" => {
                    let value = self.answer_value(1).unwrap_or_else(|| "no".to_string());
                    vec![Press::Text(Command::Answer { id: id.clone(), value }.to_osc())]
                }
                _ => Vec::new(),
            };
        }
        match act {
            "submit" => vec![Press::Enter],
            "cancel" => vec![Press::Escape],
            "note" => vec![Press::Text("n".to_string())],
            _ => Vec::new(),
        }
    }

    /// The keys that go to another tab: Tab and Shift-Tab, as the dialog says in its hint.
    pub fn tab(&self, to: usize) -> Vec<Press> {
        let Some(from) = self.tabs.iter().position(|tab| tab.active) else { return Vec::new() };
        if to >= from {
            vec![Press::Text("\t".to_string()); to - from]
        } else {
            vec![Press::Text("\x1b[Z".to_string()); from - to]
        }
    }

    /// What the rail's card shows for this dialog (`select` as a list or boxes, `confirm` and the review page as Submit / Cancel).
    pub fn menu(&self) -> Option<crate::menu::Menu> {
        let question = (!self.question.is_empty()).then(|| self.question.clone());
        match self.kind {
            Some(AskKind::Input) => {
                let options = self.options.iter().map(|row| row.label.clone()).collect();
                return Some(crate::menu::Menu {
                    kind: crate::menu::Kind::Text,
                    question,
                    options,
                    cursor: None,
                    more: false,
                });
            }
            Some(AskKind::Confirm) => {
                let options = if self.options.is_empty() {
                    vec!["Yes".to_string(), "No".to_string()]
                } else {
                    self.options.iter().map(|row| row.label.clone()).collect()
                };
                return Some(crate::menu::Menu {
                    kind: crate::menu::Kind::YesNo,
                    question,
                    options,
                    cursor: Some(self.cursor.unwrap_or(0)),
                    more: false,
                });
            }
            _ => {}
        }
        let more = self.tabs.iter().rposition(|tab| tab.active).is_some_and(|at| at + 1 < self.tabs.len());
        if !self.options.is_empty() {
            if self.multi {
                let mut options: Vec<String> = self
                    .options
                    .iter()
                    .map(|row| if row.other { row.label.clone() } else { format!("[{}] {}", if row.checked { "x" } else { " " }, row.label) })
                    .collect();
                options.push(if more { "Next" } else { "Send" }.to_string());
                return Some(crate::menu::Menu { kind: crate::menu::Kind::Boxes, question, options, cursor: Some(self.cursor.unwrap_or(0)), more });
            }
            let options = self.options.iter().map(|row| row.label.clone()).collect();
            return Some(crate::menu::Menu { kind: crate::menu::Kind::List, question, options, cursor: Some(self.cursor.unwrap_or(0)), more });
        }
        let has_act = self.actions.iter().any(|action| matches!(action.act.as_str(), "submit" | "cancel"));
        if self.question.is_empty() && self.review.is_empty() && self.warning.is_none() && !has_act {
            return None;
        }
        let head = if !self.question.is_empty() {
            self.question.clone()
        } else {
            self.warning.clone().unwrap_or_else(|| "Submit answers".to_string())
        };
        let answers: Vec<String> = self.review.iter().map(|(k, v)| format!("{}: {v}", k.trim())).collect();
        let question = if answers.is_empty() { head } else { format!("{head}: {}", answers.join("; ")) };
        let label_of = |act: &str, fallback: &str| {
            self.actions
                .iter()
                .find(|action| action.act == act && !action.label.is_empty())
                .map(|action| action.label.clone())
                .unwrap_or_else(|| fallback.to_string())
        };
        Some(crate::menu::Menu {
            kind: crate::menu::Kind::Confirm,
            question: Some(question),
            options: vec![label_of("submit", "Submit"), label_of("cancel", "Cancel")],
            cursor: None,
            more: false,
        })
    }

    /// The keys that a choice on the rail's card sends: through `pick` for a row of `select`, and through `act` for `confirm`
    /// and the button at the foot of a list of boxes, so the card and the pane's own dialog use the same path.
    pub fn answer(&self, option: usize) -> Vec<Press> {
        if self.id.is_some() {
            return self.pick(option);
        }
        if !self.options.is_empty() {
            if self.multi && option == self.options.len() {
                self.act("submit")
            } else {
                self.pick(option)
            }
        } else {
            match option {
                0 => self.act("submit"),
                1 => self.act("cancel"),
                _ => Vec::new(),
            }
        }
    }
}

/// Text without what could act as a command on a screen, and without the glyphs of an icon font, which a font of the
/// user's is not likely to have.
fn scrub(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_control() && !is_private_use(*ch)).collect()
}

fn is_private_use(ch: char) -> bool {
    matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
}

/// The words of a text that is a string or a list of styled runs.
fn plain(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => scrub(text),
        Some(Value::Array(spans)) => spans
            .iter()
            .filter(|span| !span.get("s").and_then(Value::as_str).is_some_and(|s| s.split_whitespace().any(|t| t == "hide")))
            .filter_map(|span| span.get("t").and_then(Value::as_str))
            .map(scrub)
            .collect(),
        _ => String::new(),
    }
}

/// The number beside the bar of a progress, in whole per cent: the nearest, but never `100%` before the bar is full (`0.996` is `99%`, since the bar is not), and never under nothing or
/// over the whole. The window and the plain lines of a surface say it with this one function, so that a bar and its words cannot differ.
pub(crate) fn progress_percent(value: f32) -> String {
    let whole = if value >= 1.0 { 100 } else { ((value.max(0.0) * 100.0).round() as u32).min(99) };
    format!("{whole}%")
}

fn some_text(text: String) -> Option<String> {
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The root of the Ask dialog that the surface holds, where omp puts it: in the layer (omp 18.6) or in the dock (18.13.0). The transcript
/// is not looked through: a line of it that names the role is the program's words and no dialog, and it is the longest part of a surface.
fn ask_root(surface: &Surface) -> Option<&str> {
    ["layer", "dock"].into_iter().find_map(|region| {
        let mut found = None;
        surface.walk(region, &mut |id, node| {
            if found.is_none() && is_ask_root(node) && !node.hidden() {
                found = Some(id);
            }
        });
        found
    })
}

fn ask_of(surface: &Surface) -> Option<Ask> {
    let overlay = ask_root(surface)?;
    let mut ask = Ask::default();
    let mut selected: Option<String> = None;
    let mut rows: Vec<&str> = Vec::new();
    // What is inside a button was read with the button: its label is not a warning.
    let mut inside: HashSet<&str> = HashSet::new();
    surface.walk(overlay, &mut |id, node| {
        if inside.contains(id) {
            return;
        }
        let p = &node.props;
        match (node.role(), node.kind.as_str()) {
            (Some("omp.ask.questions"), _) => {
                let active = p.get("active").and_then(Value::as_str);
                for item in p.get("items").and_then(Value::as_array).into_iter().flatten() {
                    ask.tabs.push(AskTab {
                        label: plain(item.get("label")),
                        active: item.get("id").and_then(Value::as_str) == active,
                    });
                }
            }
            (Some("omp.ask.question"), _) => ask.question = plain(p.get("text")),
            (Some("omp.ask.options"), _) => selected = p.get("selected").and_then(Value::as_str).map(str::to_string),
            (Some("omp.ask.option" | "omp.ask.check" | "omp.ask.other" | "omp.ask.other.check"), _) => {
                let role = node.role();
                ask.multi |= matches!(role, Some("omp.ask.check" | "omp.ask.other.check"));
                rows.push(id);
                ask.options.push(AskOption {
                    label: plain(p.get("label")),
                    detail: some_text(plain(p.get("detail"))),
                    mark: some_text(plain(p.get("value"))),
                    checked: p.get("icon").and_then(Value::as_str) == Some("check"),
                    other: matches!(role, Some("omp.ask.other" | "omp.ask.other.check")),
                    value: None,
                });
            }
            (Some("omp.btn"), _) => {
                let mut label = String::new();
                let mut keys = None;
                surface.walk(id, &mut |inner_id, inner| {
                    inside.insert(inner_id);
                    match inner.kind.as_str() {
                        "text" if label.is_empty() => label = plain(inner.props.get("text").or(inner.props.get("spans"))),
                        "kbd" => {
                            let all: Vec<&str> =
                                inner.props.get("keys").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                            keys = some_text(all.join("+"));
                        }
                        _ => {}
                    }
                });
                let act = p.get("actions").and_then(|a| a.get("click")).and_then(Value::as_str).unwrap_or("");
                ask.actions.push(AskAction { label, act: act.to_string(), keys });
            }
            // The review page: what is unanswered (18.13.0 gives it a role, 18.6 left it bare) and each answer as a pair.
            (None | Some("omp.ask.answers"), "kv") => {
                for item in p.get("items").and_then(Value::as_array).into_iter().flatten() {
                    ask.review.push((plain(item.get("k")), plain(item.get("v"))));
                }
            }
            (None | Some("omp.ask.preview"), "md") => ask.preview = some_text(plain(p.get("text"))),
            (Some("omp.ask.notice"), _) => ask.warning = some_text(plain(p.get("text").or(p.get("spans")))),
            (None, "text") if ask.question.is_empty() => ask.warning = some_text(plain(p.get("text").or(p.get("spans")))),
            (None, "meter") => ask.countdown = some_text(plain(p.get("label"))),
            (None, "elapsed") => {
                ask.countdown = p.get("age").and_then(Value::as_u64).map(|age| format!("{}s", age / 1000));
            }
            _ => {}
        }
    });
    // The program says which row the cursor is on by the key of the row, which the node's id ends with.
    ask.cursor = selected.and_then(|key| {
        rows.iter().position(|id| {
            *id == key || id.ends_with(&format!("/{key}")) || id.ends_with(&format!(".{key}")) || id.ends_with(&format!(":{key}"))
        })
    });
    Some(ask)
}

// ---- the document as text --------------------------------------------------------------------

/// The most bytes of numbers that a colour may carry to the screen: a longer one is let go whole, as any sequence that asks for more than a screen has use for.
const MOST_SGR: usize = 64;

/// A token of text on its way to the screen: a character, or a colour that is kept apart from the width of what it paints.
enum Tok {
    Sgr(String),
    Ch(char),
}

/// Reads text for the screen: the colours it asks for are kept, and every other escape, and every control, is let go of,
/// so that what a program says cannot act on the terminal. Where a sequence ends is for `escapes` to say, so a title, a device string or a
/// sequence that was cut off goes whole and none of its bytes is printed as words; a colour with more numbers than a screen has use for goes whole too.
fn tokens(text: &str) -> Vec<Tok> {
    use crate::escapes::{pieces, sgr_params, Piece};
    let mut out = Vec::new();
    for piece in pieces(text) {
        match piece {
            Piece::Sequence(sequence) => {
                if let Some(params) = sgr_params(sequence).filter(|params| params.len() <= MOST_SGR) {
                    out.push(Tok::Sgr(format!("\x1b[{params}m")));
                }
            }
            Piece::Text(words) => {
                for ch in words.chars() {
                    match ch {
                        '\t' => out.extend([Tok::Ch(' '), Tok::Ch(' '), Tok::Ch(' '), Tok::Ch(' ')]),
                        ch if ch.is_control() || is_private_use(ch) => {}
                        ch => out.push(Tok::Ch(ch)),
                    }
                }
            }
        }
    }
    out
}

fn width_of(token: &Tok) -> usize {
    match token {
        Tok::Ch(ch) => ch.width().unwrap_or(0),
        Tok::Sgr(_) => 0,
    }
}

/// Breaks a line to the width of the screen, at a space when there is one in reach, and carries its colours over to the
/// next.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let toks = tokens(text);
    let cols = cols.max(1);
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let (mut from, mut width, mut space) = (0usize, 0usize, None::<usize>);
    let mut at = 0;
    while at < toks.len() {
        if let Tok::Ch(ch) = &toks[at] {
            let w = ch.width().unwrap_or(0);
            if width + w > cols && width > 0 {
                // A space that does not fit is the break itself.
                if *ch == ' ' {
                    cuts.push((from, at));
                    (from, width, space) = (at + 1, 0, None);
                    at += 1;
                    continue;
                }
                match space {
                    Some(gap) if gap > from => {
                        cuts.push((from, gap));
                        from = gap + 1;
                    }
                    _ => {
                        cuts.push((from, at));
                        from = at;
                    }
                }
                width = toks[from..at].iter().map(width_of).sum();
                space = (from..at).rev().find(|&k| matches!(&toks[k], Tok::Ch(' ')));
                continue;
            }
            width += w;
            if *ch == ' ' {
                space = Some(at);
            }
        }
        at += 1;
    }
    if from < toks.len() || cuts.is_empty() {
        cuts.push((from, toks.len()));
    }
    let mut carried = String::new();
    cuts.into_iter()
        .map(|(from, to)| {
            let mut line = carried.clone();
            for token in &toks[from..to] {
                match token {
                    Tok::Ch(ch) => line.push(*ch),
                    Tok::Sgr(code) => {
                        line.push_str(code);
                        if code == "\x1b[m" || code == "\x1b[0m" {
                            carried.clear();
                        } else {
                            carried.push_str(code);
                        }
                    }
                }
            }
            if !carried.is_empty() || line.contains('\x1b') {
                line.push_str("\x1b[0m");
            }
            line
        })
        .collect()
}

/// The colours the program's style words stand for.
fn style(words: &str) -> Option<String> {
    let codes: Vec<&str> = words
        .split_whitespace()
        .filter_map(|word| match word {
            "muted" | "dim" => Some("2"),
            "strong" | "key" => Some("1"),
            "em" => Some("3"),
            "accent" | "info" | "link" => Some("36"),
            "success" | "ins" => Some("32"),
            "warning" | "mark" => Some("33"),
            "error" | "del" => Some("31"),
            _ => None,
        })
        .collect();
    (!codes.is_empty()).then(|| format!("\x1b[{}m", codes.join(";")))
}

fn painted(text: &str, words: &str) -> String {
    match style(words) {
        Some(open) if !text.is_empty() => format!("{open}{text}\x1b[0m"),
        _ => text.to_string(),
    }
}

/// Text that is a string or a list of styled runs, with the colours for the screen.
fn rich(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(spans)) => spans
            .iter()
            .filter_map(|span| {
                let words = span.get("s").and_then(Value::as_str).unwrap_or("");
                if words.split_whitespace().any(|word| word == "hide") {
                    return None;
                }
                Some(painted(span.get("t").and_then(Value::as_str)?, words))
            })
            .collect(),
        _ => String::new(),
    }
}

#[cfg(test)]
thread_local! {
    /// How many nodes `Layout::lines` has laid out on this thread. What a paint costs is a visit of each node of the surface, and the tests count the visits and do
    /// not time them: the same paint costs a busy machine two or three times what it costs a quiet one.
    static LAID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Layout<'a> {
    surface: &'a Surface,
    cols: usize,
}

impl Layout<'_> {
    fn region(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(node) = self.surface.nodes.get(id) {
            for child in &node.children {
                self.lines(child, &mut out);
            }
        }
        out
    }

    fn put(&self, text: &str, out: &mut Vec<String>) {
        if !text.trim().is_empty() {
            out.extend(wrap(text, self.cols));
        }
    }

    fn indented(&self, id: &str, out: &mut Vec<String>) {
        let mut inner = Vec::new();
        self.lines(id, &mut inner);
        out.extend(inner.into_iter().map(|line| format!("  {line}")));
    }

    /// The text of a node that is one line of words.
    fn inline(&self, id: &str) -> String {
        let Some(node) = self.surface.nodes.get(id) else { return String::new() };
        if node.hidden() {
            return String::new();
        }
        let p = &node.props;
        let joined = |this: &Self| {
            node.children.iter().map(|child| this.inline(child)).filter(|text| !text.is_empty()).collect::<Vec<_>>().join("  ")
        };
        match node.kind.as_str() {
            "text" | "seg" | "toast" => rich(p.get("spans").or(p.get("text"))),
            "badge" => p.get("text").and_then(Value::as_str).map(|text| format!("[{text}]")).unwrap_or_default(),
            "kbd" => {
                p.get("keys").and_then(Value::as_array).map(|k| k.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("+")).unwrap_or_default()
            }
            "spinner" => format!("... {}", rich(p.get("label"))).trim_end().to_string(),
            "elapsed" => p.get("age").and_then(Value::as_u64).map(|age| format!("{}s", age / 1000)).unwrap_or_default(),
            "progress" => {
                let label = rich(p.get("label"));
                match p.get("value").and_then(Value::as_f64) {
                    Some(value) => format!("{label} {}", progress_percent(value as f32)).trim().to_string(),
                    None => label,
                }
            }
            "tabs" => {
                let active = p.get("active").and_then(Value::as_str);
                p.get("items")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|item| {
                        let label = rich(item.get("label"));
                        if item.get("id").and_then(Value::as_str) == active { format!("[{label}]") } else { label }
                    })
                    .collect::<Vec<_>>()
                    .join("  ")
            }
            "item" => self.item(id, None),
            "button" => format!("[ {} ]", blocks::Button::of(node).label),
            "switch" => {
                let switch = blocks::Switch::of(node);
                format!("[{}] {}", if switch.on { "x" } else { " " }, switch.label)
            }
            "select" => {
                let select = blocks::Select::of(node);
                let shown = select.shown().unwrap_or(&select.placeholder).to_string();
                format!("{}{shown} v", match rich(p.get("label")) { label if label.is_empty() => label, label => format!("{label}: ") })
            }
            "icon" | "spacer" | "rule" => String::new(),
            _ => joined(self),
        }
    }

    /// A table as lines of words: the head, then a line for each row, with the cells of a column set under each other.
    fn table(&self, node: &SurfaceNode, out: &mut Vec<String>) {
        let table = blocks::Table::of(node, &|row| blocks::row_cells(self.surface, row));
        let rows: Vec<Vec<String>> = table
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| match cell {
                        blocks::Cell::Text(text) => text.clone(),
                        blocks::Cell::Node(id) => self.inline(id),
                    })
                    .collect()
            })
            .collect();
        let heads: Vec<String> = table.cols.iter().map(|col| col.label.clone()).collect();
        let words = |text: &str| text.chars().map(|ch| ch.width().unwrap_or(0)).sum::<usize>();
        let width: Vec<usize> = (0..table.cols.len())
            .map(|at| rows.iter().chain(std::iter::once(&heads)).filter_map(|row| row.get(at)).map(|cell| words(cell)).max().unwrap_or(0))
            .collect();
        let set = |row: &[String]| {
            let line: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(at, cell)| {
                    let room = width.get(at).copied().unwrap_or(0).saturating_sub(words(cell));
                    match table.cols.get(at).map(|col| col.align) {
                        Some(blocks::Align::End) => format!("{}{cell}", " ".repeat(room)),
                        _ => format!("{cell}{}", " ".repeat(room)),
                    }
                })
                .collect();
            line.join("  ").trim_end().to_string()
        };
        if table.has_head() {
            self.put(&painted(&set(&heads), "dim"), out);
        }
        for row in &rows {
            self.put(&set(row), out);
        }
        if table.cut > 0 {
            self.put(&painted(&format!("{} more rows", table.cut), "dim"), out);
        }
    }

    /// A row of a list: the mark of the cursor, a tick, what it says, and what is said beside it.
    fn item(&self, id: &str, selected: Option<&str>) -> String {
        let Some(node) = self.surface.nodes.get(id) else { return String::new() };
        let p = &node.props;
        let here = selected.is_some_and(|key| id == key || id.ends_with(&format!("/{key}")) || id.ends_with(&format!(".{key}")));
        let mut line = String::from(if here { "\u{25b8} " } else { "  " });
        if p.get("icon").and_then(Value::as_str) == Some("check") {
            line.push_str("\u{2713} ");
        }
        line.push_str(&rich(p.get("label")));
        for (key, words) in [("detail", "dim"), ("value", "accent")] {
            let more = rich(p.get(key));
            if !more.is_empty() {
                line.push_str(&format!("  {}", painted(&more, words)));
            }
        }
        line
    }

    fn lines(&self, id: &str, out: &mut Vec<String>) {
        #[cfg(test)]
        LAID.with(|laid| laid.set(laid.get() + 1));
        let Some(node) = self.surface.nodes.get(id) else { return };
        if node.hidden() {
            return;
        }
        let p = &node.props;
        match node.kind.as_str() {
            // The Ask dialog is drawn by the window, whichever of its two shapes the program describes.
            _ if is_ask_root(node) => {}
            "text" | "badge" | "kbd" | "spinner" | "elapsed" | "progress" | "seg" | "toast" | "row" | "status" | "tabs" | "button"
            | "switch" | "select" => self.put(&self.inline(id), out),
            "table" => self.table(node, out),
            "md" => {
                for line in p.get("text").and_then(Value::as_str).unwrap_or("").split('\n') {
                    out.extend(wrap(line, self.cols));
                }
            }
            "code" => {
                if let Some(path) = p.get("path").and_then(Value::as_str) {
                    self.put(&painted(path, "dim"), out);
                }
                for line in p.get("text").and_then(Value::as_str).unwrap_or("").split('\n') {
                    out.extend(wrap(line, self.cols));
                }
            }
            "ansi" => {
                for line in p.get("text").and_then(Value::as_str).unwrap_or("").split('\n') {
                    out.extend(wrap(line.trim_end_matches('\r'), self.cols));
                }
            }
            "rows" => {
                for line in p.get("lines").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    out.extend(wrap(line, self.cols));
                }
            }
            "diff" => {
                for line in p.get("text").and_then(Value::as_str).unwrap_or("").split('\n') {
                    let words = match line.chars().next() {
                        Some('+') => "success",
                        Some('-') => "error",
                        Some('@') => "info",
                        _ => "",
                    };
                    out.extend(wrap(&painted(line, words), self.cols));
                }
            }
            "card" | "section" | "tool" | "agent" => {
                self.put(&painted(&rich(p.get("head")), "strong"), out);
                for child in &node.children {
                    self.indented(child, out);
                }
            }
            "list" => {
                let selected = p.get("selected").and_then(Value::as_str);
                for child in &node.children {
                    let line = self.item(child, selected);
                    self.put(&line, out);
                }
            }
            "item" => self.put(&self.item(id, None), out),
            "kv" => {
                for item in p.get("items").and_then(Value::as_array).into_iter().flatten() {
                    self.put(&format!("{}: {}", painted(&rich(item.get("k")), "dim"), rich(item.get("v"))), out);
                }
            }
            "rule" => {
                let label = rich(p.get("label"));
                let bar = "\u{2500}".repeat(self.cols.saturating_sub(label.chars().count() + 1).max(2));
                self.put(&painted(&if label.is_empty() { bar } else { format!("{bar} {label}") }, "dim"), out);
            }
            "spacer" => {
                if p.get("grow").is_none() {
                    out.push(String::new());
                }
            }
            "editor" | "input" => self.editor(node, out),
            "overlay" => {
                self.put(&painted(&rich(p.get("head")), "strong"), out);
                for child in &node.children {
                    self.lines(child, out);
                }
            }
            _ => {
                if let Some(text) = p.get("text").and_then(Value::as_str) {
                    self.put(text, out);
                }
                for child in &node.children {
                    self.lines(child, out);
                }
            }
        }
    }

    /// The text being written, with the caret drawn as the program says where it is (a UTF-16 offset).
    fn editor(&self, node: &SurfaceNode, out: &mut Vec<String>) {
        let p = &node.props;
        let prompt = rich(p.get("prompt"));
        let text = p.get("text").and_then(Value::as_str).unwrap_or("");
        let caret = |ch: &str| format!("\x1b[7m{ch}\x1b[27m");
        if text.is_empty() {
            let hint = painted(p.get("placeholder").and_then(Value::as_str).unwrap_or(""), "dim");
            out.extend(wrap(&format!("{prompt}{}{hint}", caret(" ")), self.cols));
            return;
        }
        let cursor = p.get("cursor").and_then(Value::as_u64).map(|at| at as usize);
        let mut start = 0usize;
        for (number, line) in text.split('\n').enumerate() {
            let length = line.encode_utf16().count();
            let lead = if number == 0 { prompt.clone() } else { String::new() };
            let shown = match cursor.filter(|at| (start..=start + length).contains(at)) {
                Some(at) => {
                    let (mut before, mut after, mut units) = (String::new(), String::new(), 0usize);
                    let mut under = String::from(" ");
                    let mut at_caret = false;
                    for ch in line.chars() {
                        if units < at - start {
                            before.push(ch);
                        } else if !at_caret {
                            under = ch.to_string();
                            at_caret = true;
                        } else {
                            after.push(ch);
                        }
                        units += ch.len_utf16();
                    }
                    format!("{lead}{before}{}{after}", caret(&under))
                }
                None => format!("{lead}{line}"),
            };
            out.extend(wrap(&shown, self.cols));
            start += length + 1;
        }
    }
}

/// The rows of the pane that show a surface: the transcript at the top, from its end when there is more of it than room,
/// and what the program docks (the editor, the status line) at the bottom.
fn screen(surface: Option<&Surface>, cols: usize, rows: usize) -> Option<Vec<String>> {
    let surface = surface?;
    let layout = Layout { surface, cols };
    let mut top = layout.region("main");
    top.extend(layout.region("layer"));
    let mut dock = layout.region("dock");
    if !dock.is_empty() {
        dock.insert(0, painted(&"\u{2500}".repeat(cols), "dim"));
    }
    if dock.len() > rows / 2 {
        dock.drain(..dock.len() - rows / 2);
    }
    let room = rows - dock.len();
    if top.len() > room {
        top.drain(..top.len() - room);
    }
    top.resize(room, String::new());
    top.extend(dock);
    Some(top)
}

/// Flattens `omp` / TSP todo phases into the steps of a `chat::Item::Plan`, in phase and task order.
/// `InProgress` maps to `StepStatus::Doing`, `Completed` and `Abandoned` to `StepStatus::Done`, and
/// `Pending` and `Blocked` to `StepStatus::Pending` (matching `omp`'s `todoStatusMap`).
pub fn phases_to_plan(phases: &[Phase]) -> Vec<crate::chat::Step> {
    let mut steps = Vec::new();
    for phase in phases {
        for task in &phase.tasks {
            let what = task.content.trim();
            if what.is_empty() {
                continue;
            }
            let status = match task.status {
                TodoStatus::InProgress => crate::chat::StepStatus::Doing,
                TodoStatus::Completed | TodoStatus::Abandoned => crate::chat::StepStatus::Done,
                TodoStatus::Pending | TodoStatus::Blocked => crate::chat::StepStatus::Pending,
            };
            steps.push(crate::chat::Step { what: what.to_string(), status });
            if steps.len() >= crate::acp::plan::MOST_TASKS {
                return steps;
            }
        }
    }
    steps
}

/// Token and cost totals reported by `omp` / TSP (`UsageReport`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageReport {
    #[serde(default, alias = "inputTokens", alias = "input")]
    pub input_tokens: u64,
    #[serde(default, alias = "outputTokens", alias = "output")]
    pub output_tokens: u64,
    #[serde(default, alias = "cacheReadTokens", alias = "cacheRead", alias = "cachedReadTokens")]
    pub cache_read_tokens: u64,
    #[serde(default, alias = "cacheWriteTokens", alias = "cacheWrite", alias = "cachedWriteTokens")]
    pub cache_write_tokens: u64,
    #[serde(default, alias = "totalTokens", alias = "total", alias = "tokens")]
    pub total_tokens: u64,
    #[serde(default, alias = "costUsd", alias = "totalCost")]
    pub cost_usd: Option<f64>,
    #[serde(default, alias = "contextWindow", alias = "size")]
    pub context_window: u64,
}

impl UsageReport {
    /// Total tokens consumed: `total_tokens` when positive, else the sum of input, output, and cache tokens.
    pub fn used_tokens(&self) -> u64 {
        if self.total_tokens > 0 {
            self.total_tokens
        } else {
            self.input_tokens
                .saturating_add(self.output_tokens)
                .saturating_add(self.cache_read_tokens)
                .saturating_add(self.cache_write_tokens)
        }
    }

    /// Parses a `UsageReport` from an `omp` / TSP usage JSON object (`usage`, `task_done`, or `_meta.usage`).
    pub fn of_value(value: &Value) -> Option<UsageReport> {
        let source = value
            .get("usage")
            .or_else(|| value.get("_meta").and_then(|meta| meta.get("usage")))
            .unwrap_or(value);
        let obj = source.as_object()?;
        let num = |keys: &[&str]| -> Option<u64> {
            keys.iter().find_map(|key| {
                let v = obj.get(*key)?;
                v.as_u64().or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
            })
        };
        let input_tokens = num(&["input_tokens", "inputTokens", "input", "prompt_tokens", "promptTokens"]).unwrap_or(0);
        let output_tokens = num(&["output_tokens", "outputTokens", "output", "completion_tokens", "completionTokens"]).unwrap_or(0);
        // Only add separate-cache read fields (`cacheRead`, `cache_read_tokens`, `cache_read_input_tokens`) to `input_tokens`;
        // OpenAI / Codex `cached_tokens` / `cachedTokens` are already a subset of `input_tokens` / `prompt_tokens`.
        let cache_read_tokens = num(&[
            "cache_read_tokens",
            "cacheReadTokens",
            "cacheRead",
            "cachedReadTokens",
            "cache_read_input_tokens",
            "cacheReadInputTokens",
            "cache_read",
        ])
        .unwrap_or(0);
        let cache_write_tokens = num(&[
            "cache_write_tokens",
            "cacheWriteTokens",
            "cacheWrite",
            "cachedWriteTokens",
            "cache_creation_input_tokens",
            "cacheCreationInputTokens",
            "cache_write",
        ])
        .unwrap_or(0);
        let total_tokens = num(&["total_tokens", "totalTokens", "total", "tokens"]).unwrap_or(0);
        let context_window = num(&["context_window", "contextWindow", "size"])
            .or_else(|| {
                value
                    .get("contextWindow")
                    .or_else(|| value.get("context_window"))
                    .or_else(|| value.get("size"))
                    .and_then(|v| v.as_u64().or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64)))
            })
            .unwrap_or(0);
        let cost_usd = ["cost_usd", "costUsd", "totalCost"]
            .iter()
            .find_map(|key| obj.get(*key).or_else(|| value.get(*key)).and_then(Value::as_f64).filter(|f| f.is_finite() && *f >= 0.0))
            .or_else(|| {
                let cost = obj.get("cost").or_else(|| value.get("cost"))?;
                if let Some(amount) = cost.as_f64().filter(|f| f.is_finite() && *f >= 0.0) {
                    return Some(amount);
                }
                if let Some(total) = cost.get("total").and_then(Value::as_f64).filter(|f| f.is_finite() && *f >= 0.0) {
                    return Some(total);
                }
                let amount = cost.get("amount")?.as_f64().filter(|f| f.is_finite() && *f >= 0.0)?;
                let currency = cost.get("currency")?.as_str()?.trim();
                (currency.eq_ignore_ascii_case("USD") || currency == "$").then_some(amount)
            });
        let has_tokens = input_tokens > 0 || output_tokens > 0 || cache_read_tokens > 0 || cache_write_tokens > 0 || total_tokens > 0;
        if !has_tokens && cost_usd.is_none() {
            return None;
        }
        Some(UsageReport {
            input_tokens,
            output_tokens,
            cache_read_tokens,
            cache_write_tokens,
            total_tokens,
            cost_usd,
            context_window,
        })
    }

    /// Converts this report into a `chat::Event::Usage` event for the chat header.
    pub fn to_chat_usage(&self) -> Option<crate::chat::Event> {
        let used = self.used_tokens();
        let cost = self
            .cost_usd
            .filter(|amount| amount.is_finite() && *amount >= 0.0)
            .map(|amount| crate::chat::Cost { amount, currency: "USD".to_string() });
        if used == 0 && self.context_window == 0 && cost.is_none() {
            return None;
        }
        Some(crate::chat::Event::Usage { used, size: self.context_window, cost })
    }
}

/// Structured session events emitted by `omp` / TSP (`todo_state`, `todo_reminder`, `todo_auto_clear`, `subagent_progress`, `task_done`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    TodoState {
        #[serde(default)]
        phases: Vec<Phase>,
    },
    TodoReminder {
        #[serde(default)]
        todos: Vec<Todo>,
    },
    TodoAutoClear,
    SubagentProgress {
        #[serde(default)]
        subagents: Vec<Subagent>,
    },
    TaskDone {
        #[serde(default)]
        usage: Option<UsageReport>,
    },
}

impl SessionEvent {
    /// Converts a TSP session event into the corresponding `chat::Event` when applicable.
    pub fn to_chat_event(&self) -> Option<crate::chat::Event> {
        match self {
            SessionEvent::TodoState { phases } => Some(crate::chat::Event::Plan { steps: phases_to_plan(phases) }),
            SessionEvent::TodoReminder { todos } => {
                let phases = if todos.is_empty() {
                    Vec::new()
                } else {
                    vec![Phase { name: "Todos".to_string(), tasks: todos.clone() }]
                };
                Some(crate::chat::Event::Plan { steps: phases_to_plan(&phases) })
            }
            SessionEvent::TodoAutoClear => Some(crate::chat::Event::Plan { steps: Vec::new() }),
            SessionEvent::SubagentProgress { subagents } => Some(crate::chat::Event::Subagents { items: subagents.clone() }),
            SessionEvent::TaskDone { usage } => usage.as_ref().and_then(UsageReport::to_chat_usage),
        }
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod escapes_tests;
#[cfg(test)]
mod omp_fixtures;
#[cfg(test)]
mod ask_roles_tests;
#[cfg(test)]
mod omp_events_tests;
#[cfg(test)]
mod omp_kinds_tests;
#[cfg(test)]
mod omp_verbs_tests;
#[cfg(test)]
mod omp_motion_tests;
#[cfg(test)]
mod hostile_second_tests;
#[cfg(test)]
mod omp_table_tests;
#[cfg(test)]
mod omp_theme_tests;
#[cfg(test)]
mod hostile_third_tests;
// The pictures of a plugin's document (`panel::news_with_pictures`, b2696).
#[cfg(test)]
mod panel_pictures_tests;
// A program that ends inside an APC string.
#[cfg(test)]
mod program_ends_tests;
// The number of a progress, in the plain lines of a surface.
#[cfg(test)]
mod progress_lines_tests;
#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { cols: 60, rows: 12, cell_w: 8, cell_h: 17 };

    fn apc(verb: char, body: &str) -> Vec<u8> {
        format!("\x1b_tsp;{verb};{body}\x1b\\").into_bytes()
    }

    fn texts(pieces: &[Piece]) -> String {
        pieces
            .iter()
            .map(|piece| match piece {
                Piece::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
                Piece::Message(message) => format!("<{}:{}>", message.verb, String::from_utf8_lossy(&message.body)),
            })
            .collect()
    }

    fn all_at_once(bytes: &[u8]) -> String {
        texts(&Filter::default().feed(bytes))
    }

    /// What the program would read: the events, one per APC string.
    fn events(reply: &[u8]) -> Vec<Value> {
        String::from_utf8_lossy(reply)
            .split("\x1b\\")
            .filter(|part| !part.is_empty())
            .map(|part| {
                let body = part.strip_prefix("\x1b_tsp;").expect("every reply is a message");
                serde_json::from_str(&body[2..]).expect("with a body in JSON")
            })
            .collect()
    }

    fn feed(tsp: &mut Tsp, verb: char, body: Value) -> Fed {
        tsp.feed(&apc(verb, &body.to_string()))
    }

    fn open_with(tsp: &mut Tsp, root: Value) {
        feed(tsp, 'o', json!({ "id": "s:1", "mode": "inline", "title": "omp", "role": "omp.session" }));
        feed(tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": [["add", "layer", "s:1", null, { "id": "layer", "k": "col" }], root] }));
    }

    #[test]
    fn a_message_is_cut_out_and_the_text_around_it_is_left_as_it_was() {
        let mut bytes = b"before ".to_vec();
        bytes.extend(apc('f', r#"{"sf":"s:1","s":1,"ops":[]}"#));
        bytes.extend(b" after\r\n");
        assert_eq!(all_at_once(&bytes), r#"before <f:{"sf":"s:1","s":1,"ops":[]}> after"#.to_string() + "\r\n");
    }

    #[test]
    fn a_message_cut_in_two_anywhere_is_still_one() {
        let mut bytes = b"a\x1b[31mred\x1b[0m".to_vec();
        bytes.extend(apc('f', r#"{"sf":"s:1","s":2,"ops":[["text","t","append","✓ done — “quoted”"]]}"#));
        bytes.extend(b"tail");
        let whole = all_at_once(&bytes);
        assert!(whole.contains("<f:{") && whole.ends_with("tail"));
        for cut in 0..bytes.len() {
            let mut filter = Filter::default();
            let mut pieces = filter.feed(&bytes[..cut]);
            pieces.extend(filter.feed(&bytes[cut..]));
            // The pieces of plain bytes are the same bytes however they were cut.
            assert_eq!(texts(&pieces), whole, "cut at {cut}");
        }
    }

    #[test]
    fn a_message_ends_at_the_string_terminator_and_at_a_bell() {
        let bytes = b"x\x1b_tsp;q;{\"q\":\"hello\"}\x07y\x1b_tsp;x;{\"id\":\"s\"}\x1b\\z";
        assert_eq!(all_at_once(bytes), "x<q:{\"q\":\"hello\"}>y<x:{\"id\":\"s\"}>z");
    }

    #[test]
    fn an_escape_inside_a_message_ends_it_and_begins_what_it_begins() {
        // The program broke off, and went on with a colour: the emulator is to see the colour.
        let bytes = b"a\x1b_tsp;f;{\"sf\"\x1b[31mred";
        assert_eq!(all_at_once(bytes), "a\x1b[31mred");
        // A message cancelled with CAN is gone, and the text after it is text.
        assert_eq!(all_at_once(b"a\x1b_tsp;f;{\x18b"), "ab");
        // Two escapes in a row: the first was nothing.
        assert_eq!(all_at_once(b"a\x1b\x1b[1mb"), "a\x1b\x1b[1mb");
    }

    #[test]
    fn what_is_too_long_is_let_go_of_and_the_text_after_it_is_text() {
        let mut bytes = b"\x1b_tsp;f;".to_vec();
        bytes.extend(std::iter::repeat_n(b'a', STRING_LIMIT + 10));
        bytes.extend(b"\x1b\\after");
        let mut filter = Filter::default();
        let pieces = filter.feed(&bytes);
        assert_eq!(texts(&pieces), "after");
        // The same when it comes in pieces.
        let mut filter = Filter::default();
        let mut found = Vec::new();
        for part in bytes.chunks(1000) {
            found.extend(filter.feed(part));
        }
        assert_eq!(texts(&found), "after");
    }

    #[test]
    fn another_programs_apc_string_goes_through_untouched() {
        let kitty = b"x\x1b_Gf=100,a=T;iVBOR\x1b\\y".to_vec();
        assert_eq!(Filter::default().feed(&kitty), vec![Piece::Bytes(kitty.clone())]);
        for cut in 0..kitty.len() {
            let mut filter = Filter::default();
            let mut found = filter.feed(&kitty[..cut]);
            found.extend(filter.feed(&kitty[cut..]));
            assert_eq!(texts(&found).as_bytes(), &kitty[..], "cut at {cut}");
        }
        // One that ends where `tsp;` would have started.
        assert_eq!(all_at_once(b"\x1b_ts\x1b\\z"), "\x1b_ts\x1b\\z");
    }

    #[test]
    fn parameters_are_told_from_a_body_that_has_semicolons_and_equals_in_it() {
        let message = Message::parse(b"f;c=k7;m=1;{\"a\":\"x=1;y\"}").unwrap();
        assert_eq!((message.verb, message.param("c"), message.param("m")), ('f', Some("k7"), Some("1")));
        assert_eq!(message.body, b"{\"a\":\"x=1;y\"}");
        // The first segment that is not a parameter starts the body, whatever follows.
        let plain = Message::parse(b"q;{\"q\":\"hello\"};c=1;x").unwrap();
        assert_eq!((plain.params.len(), plain.body.as_slice()), (0, &b"{\"q\":\"hello\"};c=1;x"[..]));
        // A segment with no `;` after it is the body.
        assert_eq!(Message::parse(b"b;id=ab").unwrap().body, b"id=ab");
        assert!(Message::parse(b"").is_none() && Message::parse(b"1;x").is_none() && Message::parse(b"fx;").is_none());
    }

    /// What a window holds after it was told `news`, in order.
    fn window_of(news: &[Native]) -> Doc {
        let mut window = Doc::default();
        for one in news {
            window.apply_native(one);
        }
        window
    }

    fn drawn(tsp: &mut Tsp) -> Vec<Native> {
        let mut told = feed(tsp, 'o', json!({ "id": "s:1", "mode": "screen" })).native;
        told.extend(
            feed(tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": [
                ["add", "main", "s:1", null, { "id": "main", "k": "col", "c": [
                    { "id": "t1", "k": "text", "p": { "text": "one" } },
                    { "id": "t2", "k": "text", "p": { "text": "two" } },
                ] }],
                ["add", "dock", "s:1", null, { "id": "dock", "k": "col" }],
            ] }))
            .native,
        );
        told
    }

    #[test]
    fn a_window_that_starts_from_a_snapshot_and_takes_the_changes_holds_what_the_server_holds() {
        let mut tsp = Tsp::new(SIZE, true);
        let told = drawn(&mut tsp);
        // A window that looks now starts from the snapshot; one that was there from the first word has all of what was said.
        let mut late = window_of(&[tsp.snapshot()]);
        let mut early = window_of(&told);
        let changes = [
            json!({ "sf": "s:1", "s": 2, "ops": [["text", "t1", "append", " more"], ["add", "t3", "main", "t2", { "id": "t3", "k": "badge", "p": { "text": "new" } }]] }),
            json!({ "sf": "s:1", "s": 3, "ops": [["move", "t2", "dock", null], ["set", "t1", { "tone": "accent" }], ["del", "t3"]] }),
            json!({ "sf": "s:1", "s": 4, "ops": [["splice", "t2", 1, 1, "WO"], ["add", "e", "dock", null, { "id": "e", "k": "editor", "p": { "text": "typed", "cursor": 5 } }]] }),
        ];
        for body in changes {
            for news in feed(&mut tsp, 'f', body).native {
                late.apply_native(&news);
                early.apply_native(&news);
            }
        }
        assert_eq!(late.snapshot(), tsp.doc.snapshot());
        assert_eq!(early.snapshot(), tsp.doc.snapshot());
        // Each window got the revision of each piece of news, so that what is drawn from it is made again when it changed.
        assert!(late.rev() >= 4 && early.rev() > late.rev());
        // The things the changes did are in it: text appended, a node moved out of the transcript, one deleted.
        let live = late.live().expect("a surface is open");
        let prop = |id: &str, name: &str| live.nodes.get(id).and_then(|node| node.props.get(name)).and_then(Value::as_str).map(str::to_string);
        assert_eq!(prop("t1", "text").as_deref(), Some("one more"));
        assert_eq!(prop("t2", "text").as_deref(), Some("tWOo"));
        assert_eq!(live.nodes["main"].children, ["t1"]);
        assert_eq!(live.nodes["dock"].children, ["t2", "e"]);
        assert!(!live.nodes.contains_key("t3"));
    }

    #[test]
    fn a_window_that_looks_late_or_again_is_told_all_of_it_and_what_it_held_is_dropped() {
        let mut tsp = Tsp::new(SIZE, true);
        drawn(&mut tsp);
        // A window that was there before the connection broke holds something older, and something that is gone now.
        let mut back = Doc::default();
        back.apply_native(&Native::Open(Opened { id: "old".into(), mode: "inline".into(), listen: true, applies: Vec::new(), ops: Vec::new() }));
        back.apply_native(&Native::Frame { sf: "old".into(), ops: vec![json!(["add", "x", "old", null, { "id": "x", "k": "text", "p": { "text": "stale" } }])] });
        back.apply_native(&tsp.snapshot());
        assert_eq!(back.snapshot(), tsp.doc.snapshot());
        assert!(back.live().is_some_and(|surface| surface.id == "s:1" && surface.mode == Mode::Screen));
        // The program closed its surface while the window was away: an empty snapshot says so.
        assert!(feed(&mut tsp, 'x', json!({ "id": "s:1" })).native == [Native::Close { id: "s:1".into() }]);
        back.apply_native(&tsp.snapshot());
        assert!(!back.is_open() && back.live().is_none());
        // And when the program is gone without closing it, the server forgets and the window with it.
        drawn(&mut tsp);
        tsp.reset();
        let mut window = window_of(&[tsp.snapshot()]);
        assert!(!window.is_open());
        window.apply_native(&Native::Open(Opened { id: "z".into(), mode: "flow".into(), listen: false, applies: Vec::new(), ops: Vec::new() }));
        window.clear();
        assert!(!window.is_open());
    }

    #[test]
    fn a_surface_opened_in_a_mode_takes_the_place_of_the_one_there_and_the_window_does_the_same() {
        let mut tsp = Tsp::new(SIZE, true);
        let mut told = drawn(&mut tsp);
        told.extend(feed(&mut tsp, 'o', json!({ "id": "s:2", "mode": "screen" })).native);
        told.extend(feed(&mut tsp, 'o', json!({ "id": "s:3", "mode": "inline" })).native);
        let window = window_of(&told);
        assert_eq!(window.snapshot(), tsp.doc.snapshot());
        assert_eq!(window.snapshot().iter().map(|opened| opened.id.as_str()).collect::<Vec<_>>(), ["s:2", "s:3"]);
        assert_eq!(window_of(&[tsp.snapshot()]).snapshot(), window.snapshot());
        // A surface that is adopted is not opened, and an operation for one that is not open is not forwarded.
        assert!(feed(&mut tsp, 'o', json!({ "id": "s:9", "adopt": true })).native.is_empty());
        assert!(feed(&mut tsp, 'f', json!({ "sf": "nope", "s": 1, "ops": [] })).native.is_empty());
    }

    #[test]
    fn a_tree_as_deep_as_it_may_be_and_a_text_as_long_as_it_may_be_travel_in_a_snapshot() {
        let mut tsp = Tsp::new(SIZE, true);
        let mut told = feed(&mut tsp, 'o', json!({ "id": "s:1", "mode": "screen" })).native;
        // `MAX_DEPTH` levels under the surface, each added under the one before it (a program cannot nest them in one
        // message either: JSON stops at 128 levels).
        let last = format!("n{}", MAX_DEPTH - 1);
        let ops: Vec<Value> = (0..MAX_DEPTH)
            .map(|level| {
                let (id, parent) = (format!("n{level}"), if level == 0 { "s:1".to_string() } else { format!("n{}", level - 1) });
                json!(["add", id, parent, null, { "id": id, "k": if level + 1 == MAX_DEPTH { "md" } else { "col" } }])
            })
            .collect();
        told.extend(feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": ops })).native);
        assert_eq!(tsp.doc.live().map(|surface| surface.nodes.len()), Some(MAX_DEPTH + 1));
        // One level more is refused, and the window is told the frame as the server was, and refuses it too.
        let deeper = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": [["add", "x", last, null, { "id": "x", "k": "text" }]] }));
        assert!(events(&deeper.reply).iter().any(|event| event["ev"] == "error"));
        told.extend(deeper.native);
        // The deepest holds the most that a text may: sent as a program sends what is larger than one string, in pieces.
        let whole = json!({ "sf": "s:1", "s": 3, "ops": [["text", last, "set", "x".repeat(MAX_TEXT)]] }).to_string();
        let pieces: Vec<&[u8]> = whole.as_bytes().chunks(100_000).collect();
        for (at, piece) in pieces.iter().enumerate() {
            let more = if at + 1 < pieces.len() { "m=1;" } else { "" };
            let mut bytes = format!("\x1b_tsp;f;c=big;{more}").into_bytes();
            bytes.extend_from_slice(piece);
            bytes.extend_from_slice(b"\x1b\\");
            let fed = tsp.feed(&bytes);
            assert!(fed.reply.is_empty() || events(&fed.reply).iter().all(|event| event["ev"] == "ack"));
            told.extend(fed.native);
        }
        let text_of = |doc: &Doc| doc.live().and_then(|surface| surface.nodes.get(&last)).and_then(|node| node.props.get("text")).and_then(Value::as_str).map(str::len);
        assert_eq!(text_of(&tsp.doc), Some(MAX_TEXT));
        // A window that looks now, and one that was told all along, hold it, to the byte.
        let late = window_of(&[tsp.snapshot()]);
        assert_eq!((late.live().map(|surface| surface.nodes.len()), text_of(&late)), (Some(MAX_DEPTH + 1), Some(MAX_TEXT)));
        assert_eq!(late.snapshot(), tsp.doc.snapshot());
        assert_eq!(window_of(&told).snapshot(), tsp.doc.snapshot());
        // The snapshot is a message like the rest: it goes through the wire and comes back whole.
        let sent = serde_json::to_string(&tsp.snapshot()).unwrap();
        assert_eq!(serde_json::from_str::<Native>(&sent).unwrap(), tsp.snapshot());
        // One more byte is refused by the server, as it is by every window.
        let over = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 4, "ops": [["text", last, "append", "y"]] }));
        assert!(events(&over.reply).iter().any(|event| event["ev"] == "error"));
        assert_eq!(text_of(&tsp.doc), Some(MAX_TEXT));
    }

    #[test]
    fn a_program_is_told_that_a_window_says_more_than_keys_only_when_it_asked_to_be() {
        let mut tsp = Tsp::new(SIZE, true);
        // Omp's own query lists what it can do for a terminal that edits, and the reply is what it always was.
        let plain = feed(&mut tsp, 'q', json!({ "q": "hello", "v": [1], "features": ["edit", "undo", "send"] }));
        assert_eq!(events(&plain.reply)[0]["features"], json!([]));
        assert!(plain.native.is_empty() && matches!(tsp.snapshot(), Native::Snapshot { structured: false, .. }));
        let asked = feed(&mut tsp, 'q', json!({ "q": "hello", "v": [1], "features": ["edit", NATIVE] }));
        assert_eq!(events(&asked.reply)[0]["features"], json!([NATIVE]));
        assert_eq!(asked.native, [Native::Structured(true)]);
        assert!(matches!(tsp.snapshot(), Native::Snapshot { structured: true, .. }));
        assert!(window_of(&[tsp.snapshot()]).structured() && window_of(&asked.native).structured());
    }

    #[test]
    fn what_a_window_says_back_is_a_message_the_program_reads() {
        let pointer = Input::Pointer { id: "i1".into(), act: Some("pick".into()), button: "left", x: 3.0, y: 4.5 };
        assert_eq!(events(&input_wire("s:1", &pointer))[0], json!({ "ev": "pointer", "sf": "s:1", "id": "i1", "btn": "left", "x": 3.0, "y": 4.5, "do": "pick" }));
        let bare = Input::Pointer { id: "i2".into(), act: None, button: "right", x: 0.0, y: 0.0 };
        assert!(events(&input_wire("s:1", &bare))[0].get("do").is_none());
        let key = Input::Key { key: "enter".into(), mods: vec!["shift"], text: None };
        assert_eq!(events(&input_wire("s:1", &key))[0], json!({ "ev": "key", "sf": "s:1", "key": "enter", "mods": ["shift"] }));
        let typed = Input::Key { key: "a".into(), mods: Vec::new(), text: Some("a".into()) };
        assert_eq!(events(&input_wire("s:1", &typed))[0]["text"], json!("a"));
        let edit = Input::Edit { id: "e".into(), at: 2, removed: 1, inserted: "xy".into(), text: "abxyd".into(), cursor: 4, anchor: 4 };
        assert_eq!(
            events(&input_wire("s:1", &edit))[0],
            json!({ "ev": "edit", "sf": "s:1", "id": "e", "at": 2, "del": 1, "ins": "xy", "text": "abxyd", "cursor": 4, "anchor": 4 })
        );
        // A message in a string of its own, in the form the program reads every other.
        let bytes = input_wire("s:1", &key);
        assert!(bytes.starts_with(b"\x1b_tsp;e;{") && bytes.ends_with(b"\x1b\\"));
    }

    #[test]
    fn what_was_written_in_a_field_is_told_to_a_program_that_hears_keys_as_keys() {
        let typed = |text: &str| Press::Text(text.to_string());
        // At the end: what is typed.
        assert_eq!(edit_keys("ab", None, "abc"), vec![typed("c")]);
        // In the middle, the caret at the end: back to there, and typed.
        assert_eq!(edit_keys("ac", None, "abc"), vec![Press::Left, typed("b")]);
        // Taken out: a backspace each.
        assert_eq!(edit_keys("abc", Some(3), "ab"), vec![typed("\x7f")]);
        assert_eq!(edit_keys("abc", Some(1), "bc"), vec![typed("\x7f")]);
        // A word replaced: the caret after it, what was there taken out, the new word typed.
        assert_eq!(edit_keys("hello world", Some(11), "hello there"), vec![typed(&"\x7f".repeat(5)), typed("there")]);
        // The program's caret is told in UTF-16 units and the moves are of characters: an emoji is two units and one move.
        assert_eq!(edit_keys("\u{1f600}!", Some(2), "\u{1f600}x!"), vec![typed("x")]);
        assert_eq!(edit_keys("\u{1f600}!", Some(3), "\u{1f600}x!"), vec![Press::Left, typed("x")]);
        // Nothing changed, nothing to say.
        assert!(edit_keys("same", Some(4), "same").is_empty());
        // A caret to the right of where the change is goes right first.
        assert_eq!(edit_keys("abc", Some(0), "abXc"), vec![Press::Right, Press::Right, typed("X")]);
    }

    #[test]
    fn the_hello_is_answered_with_what_is_drawn_and_before_anything_else() {
        let mut tsp = Tsp::new(SIZE, true);
        let mut bytes = apc('q', r#"{"q":"hello","v":[1],"app":"omp","ver":"14.2.0","features":["edit","undo","send"]}"#);
        bytes.extend(b"\x1b[c");
        let fed = tsp.feed(&bytes);
        // The device attributes query is left for the emulator to answer, after this reply.
        assert_eq!(fed.clean, b"\x1b[c");
        let reply = String::from_utf8_lossy(&fed.reply).into_owned();
        assert!(reply.starts_with("\x1b_tsp;r;{") && reply.ends_with("}\x1b\\"), "{reply}");
        let body = &events(&fed.reply)[0];
        assert_eq!((body["r"].as_str(), body["v"].as_u64(), body["apc"].as_u64(), body["credits"].as_u64()), (Some("hello"), Some(1), Some(65_536), Some(2)));
        assert_eq!((body["cols"].as_u64(), body["cell"]["w"].as_u64(), body["dark"].as_bool()), (Some(60), Some(8), Some(true)));
        let kinds: Vec<&str> = body["kinds"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(kinds.contains(&"overlay") && kinds.contains(&"list") && kinds.contains(&"rows"));
        // What is not drawn is not claimed: the program describes a picker and a tool call with the rest. A button, a table, a choice
        // and a switch are drawn (a plugin's panel needs them), and so they are claimed.
        assert!(["picker", "tool", "prefs", "meter", "checklist", "image"].iter().all(|kind| !kinds.contains(kind)));
        assert!(["button", "table", "select", "switch"].iter().all(|kind| kinds.contains(kind)));
        assert_eq!(body["features"], json!([]));
    }

    #[test]
    fn a_query_that_does_not_speak_version_one_gets_no_reply_and_nor_does_another_question() {
        let mut tsp = Tsp::new(SIZE, true);
        assert!(feed(&mut tsp, 'q', json!({ "q": "hello", "v": [2, 3] })).reply.is_empty());
        assert!(feed(&mut tsp, 'q', json!({ "q": "blobs", "ids": ["ab"] })).reply.is_empty());
        let bad = tsp.feed(&apc('q', "{not json"));
        assert!(events(&bad.reply)[0]["msg"].as_str().unwrap().starts_with("malformed q body"));
    }

    #[test]
    fn one_acknowledgement_covers_the_frames_of_a_read_and_each_read_has_its_own() {
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        let mut two = apc('f', r#"{"sf":"s:1","s":1,"ops":[["add","main","s:1",null,{"id":"main","k":"col"}]]}"#);
        two.extend(apc('f', r#"{"sf":"s:1","s":2,"ops":[]}"#));
        assert_eq!(events(&tsp.feed(&two).reply), vec![json!({ "ev": "ack", "sf": "s:1", "s": 2 })]);
        let next = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3, "ops": [] }));
        assert_eq!(events(&next.reply), vec![json!({ "ev": "ack", "sf": "s:1", "s": 3 })]);
        // Frames of two surfaces are acknowledged each.
        feed(&mut tsp, 'o', json!({ "id": "s:2", "mode": "screen" }));
        let mut both = apc('f', r#"{"sf":"s:1","s":4,"ops":[]}"#);
        both.extend(apc('f', r#"{"sf":"s:2","s":1,"ops":[]}"#));
        let acks = events(&tsp.feed(&both).reply);
        assert_eq!(acks, vec![json!({ "ev": "ack", "sf": "s:1", "s": 4 }), json!({ "ev": "ack", "sf": "s:2", "s": 1 })]);
    }

    #[test]
    fn a_frame_for_a_surface_that_is_not_open_is_an_error_and_a_surface_that_does_not_listen_is_not_acknowledged() {
        let mut tsp = Tsp::new(SIZE, true);
        let said = events(&feed(&mut tsp, 'f', json!({ "sf": "nope", "s": 7, "ops": [] })).reply);
        assert_eq!((said[0]["ev"].as_str(), said[0]["sf"].as_str(), said[0]["s"].as_u64()), (Some("error"), Some("nope"), Some(7)));
        feed(&mut tsp, 'o', json!({ "id": "quiet", "mode": "flow", "listen": false }));
        assert!(feed(&mut tsp, 'f', json!({ "sf": "quiet", "s": 1, "ops": [] })).reply.is_empty());
        // An operation that cannot be done is told, with its place, and the ones after it are done.
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        let ops = json!([["set", "ghost", { "a": 1 }], ["add", "main", "s:1", null, { "id": "main", "k": "col" }]]);
        let said = events(&feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": ops })).reply);
        assert_eq!((said[0]["op"].as_u64(), said[1]["ev"].as_str()), (Some(0), Some("ack")));
        assert!(tsp.doc.live().unwrap().nodes.contains_key("main"));
        // An adopted surface is one that nothing was kept of: the program is told to open another.
        let gone = events(&feed(&mut tsp, 'o', json!({ "id": "s:1", "adopt": true })).reply);
        assert_eq!(gone, vec![json!({ "ev": "gone", "ids": ["s:1"] })]);
    }

    #[test]
    fn pieces_of_a_split_message_are_joined_byte_by_byte_even_inside_a_character() {
        let body = r#"{"sf":"s:1","s":1,"ops":[["add","main","s:1",null,{"id":"main","k":"col","c":[{"id":"t","k":"text","p":{"text":"✓ é"}}]}]]}"#.as_bytes();
        let cut = body.iter().position(|&b| b == 0xe2).unwrap() + 1;
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        let mut first = b"\x1b_tsp;f;c=k7;m=1;".to_vec();
        first.extend(&body[..cut]);
        first.extend(b"\x1b\\\x1b_tsp;f;c=k7;");
        first.extend(&body[cut..]);
        first.extend(b"\x1b\\");
        let acked = events(&tsp.feed(&first).reply);
        assert_eq!(acked, vec![json!({ "ev": "ack", "sf": "s:1", "s": 1 })]);
        assert_eq!(tsp.doc.live().unwrap().nodes["t"].props["text"], json!("✓ é"));
        // Another message in the middle drops what was begun, and is dealt with on its own.
        let mut broken = b"\x1b_tsp;f;c=k8;m=1;{\"sf\"\x1b\\".to_vec();
        broken.extend(apc('f', r#"{"sf":"s:1","s":2,"ops":[]}"#));
        let said = events(&tsp.feed(&broken).reply);
        assert_eq!(said[0]["msg"], json!("chunked f message c=k8 dropped: interrupted"));
        assert_eq!(said[1]["ev"], json!("ack"));
    }

    fn tree(surface: &Surface, id: &str) -> String {
        let node = &surface.nodes[id];
        let kids: Vec<String> = node.children.iter().map(|child| tree(surface, child)).collect();
        if kids.is_empty() { id.to_string() } else { format!("{id}({})", kids.join(" ")) }
    }

    #[test]
    fn the_operations_of_a_frame_change_the_document_as_the_protocol_says() {
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        let ops = json!([
            ["add", "main", "s:1", null, { "id": "main", "k": "col", "c": [
                { "id": "a", "k": "text", "p": { "text": "one" } },
                { "id": "c", "k": "card", "c": [{ "id": "c1", "k": "md", "p": { "text": "x" } }] }] }],
            ["add", "b", "main", "c", { "id": "b", "k": "text", "p": { "text": "two" } }],
            ["set", "a", { "text": "ONE", "tone": "accent" }],
            ["text", "c1", "append", " y"],
            ["splice", "a", 1, 1, "😀"],
        ]);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": ops }));
        let surface = tsp.doc.live().unwrap();
        assert_eq!(tree(surface, "s:1"), "s:1(main(a b c(c1)))");
        assert_eq!(surface.nodes["c1"].props["text"], json!("x y"));
        // The offsets are UTF-16 units, as the protocol says.
        assert_eq!(surface.nodes["a"].props["text"], json!("O😀E"));
        let more = json!([["set", "a", { "tone": null }], ["move", "a", "c", null], ["text", "c1", "replace", "z"], ["del", "b"], ["focus", "a"]]);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": more }));
        let surface = tsp.doc.live().unwrap();
        assert_eq!(tree(surface, "s:1"), "s:1(main(c(c1 a)))");
        assert!(!surface.nodes["a"].props.contains_key("tone") && !surface.nodes.contains_key("b"));
        assert_eq!(surface.nodes["c1"].props["text"], json!("z"));
        // Closing takes the surface, and what was drawn is left where the shell's prompt will not be on it.
        feed(&mut tsp, 'x', json!({ "id": "s:1", "keep": true }));
        assert!(!tsp.is_live());
    }

    /// What omp's Ask dialog describes for `/askdemo two` (two questions and a review page), as `ask-dialog.ts` builds it
    /// in `describe()`: an overlay anchored at the bottom with the tabs, the question, the list of answers and the action
    /// bar. Written from that code, not recorded from a run.
    fn ask_overlay(active: &str, selected: &str) -> Value {
        let item = |key: &str, label: &str, role: &str, detail: Option<&str>, recommended: bool, checked: bool| {
            let mut p = json!({ "label": [{ "t": label }], "role": role });
            if let Some(detail) = detail {
                p["detail"] = json!([{ "t": detail, "s": "muted" }]);
            }
            if recommended {
                p["value"] = json!([{ "t": "Recommended", "s": "accent" }]);
            }
            if checked {
                p["icon"] = json!("check");
                p["tone"] = json!("success");
            }
            json!({ "id": format!("ov-ask.q0/{key}"), "k": "item", "p": p })
        };
        let button = |id: &str, label: &str, act: &str, keys: &str| {
            json!({ "id": id, "k": "row", "p": { "role": "omp.btn", "gap": "xs", "actions": { "click": act } }, "c": [
                { "id": format!("{id}.l"), "k": "text", "p": { "text": label } },
                { "id": format!("{id}.k"), "k": "kbd", "p": { "keys": [keys] } }] })
        };
        json!({ "id": "ov-ask", "k": "overlay", "p": { "role": ASK_ROLE, "anchor": "bottom", "size": "md", "modal": true }, "c": [
          { "id": "ov-ask.sheet", "k": "col", "p": { "gap": "md" }, "c": [
            { "id": "ov-ask.head", "k": "row", "p": { "role": "omp.ask.head" }, "c": [
              { "id": "ov-ask.tabs", "k": "tabs", "p": { "role": "omp.ask.questions", "active": active, "items": [
                { "id": "0", "label": "Mode" }, { "id": "1", "label": "Parts" }, { "id": "submit", "label": "Review" }] } }] },
            { "id": "ov-ask.question", "k": "md", "p": { "role": "omp.ask.question", "text": "How should the work be done?" } },
            { "id": "ov-ask.q0", "k": "list", "p": { "role": "omp.ask.options", "selected": selected }, "c": [
              item("o:review", "Review", "omp.ask.option", Some("Look at the last commits"), true, false),
              item("o:ship", "Ship", "omp.ask.option", Some("Cut a release"), false, false),
              item("o:wait", "Wait", "omp.ask.option", None, false, false),
              item("other", "Other", "omp.ask.other", Some("Type your own answer"), false, false)] },
            { "id": "ov-ask.actions", "k": "row", "p": { "role": "omp.actions" }, "c": [
              { "id": "ov-ask.sp", "k": "spacer", "p": { "grow": 1 } },
              button("ov-ask.note", "Note", "note", "n"),
              button("ov-ask.skip", "Skip", "cancel", "esc"),
              button("ov-ask.next", "Next", "submit", "enter")] }] }] })
    }

    #[test]
    fn a_recorded_ask_dialog_becomes_what_a_window_draws_and_the_keys_that_answer_it() {
        let mut tsp = Tsp::new(SIZE, true);
        assert_eq!(tsp.ask(), None);
        let layer = json!({ "id": "layer", "k": "col", "c": [ask_overlay("0", "o:review")] });
        feed(&mut tsp, 'o', json!({ "id": "s:1", "mode": "inline", "role": "omp.session" }));
        let ops = json!([["add", "layer", "s:1", null, layer]]);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": ops }));
        let ask = tsp.ask().expect("a dialog is open");
        assert_eq!(ask.question, "How should the work be done?");
        assert_eq!(ask.tabs.iter().map(|tab| (tab.label.as_str(), tab.active)).collect::<Vec<_>>(), [("Mode", true), ("Parts", false), ("Review", false)]);
        assert_eq!(ask.options.len(), 4);
        assert_eq!((ask.options[0].label.as_str(), ask.options[0].mark.as_deref()), ("Review", Some("Recommended")));
        assert_eq!(ask.options[1].detail.as_deref(), Some("Cut a release"));
        assert!(ask.options[3].other && !ask.multi);
        assert_eq!(ask.cursor, Some(0));
        assert_eq!(
            ask.actions.iter().map(|a| (a.label.as_str(), a.act.as_str(), a.keys.as_deref())).collect::<Vec<_>>(),
            [("Note", "note", Some("n")), ("Skip", "cancel", Some("esc")), ("Next", "submit", Some("enter"))]
        );
        // A row is the arrows to it and Enter; the way back is up.
        assert_eq!(ask.pick(2), [Press::Down, Press::Down, Press::Enter]);
        assert_eq!(ask.act("cancel"), [Press::Escape]);
        assert_eq!(ask.act("submit"), [Press::Enter]);
        assert_eq!(ask.tab(2), [Press::Text("\t".into()), Press::Text("\t".into())]);
        // The program moves its cursor with a `set` on the list, and the model follows.
        let moved = json!([["set", "ov-ask.q0", { "selected": "o:wait" }], ["set", "ov-ask.q0/o:ship", { "icon": "check" }]]);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": moved }));
        let ask = tsp.ask().unwrap();
        assert_eq!(ask.cursor, Some(2));
        assert!(ask.options[1].checked);
        assert_eq!(ask.pick(0), [Press::Up, Press::Up, Press::Enter]);
        // The dialog that is closed is gone from the model.
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3, "ops": [["del", "ov-ask"]] }));
        assert_eq!(tsp.ask(), None);
    }

    #[test]
    fn a_question_of_boxes_ticks_with_space_and_the_review_page_lists_the_answers() {
        let mut ask = Ask { multi: true, cursor: Some(1), ..Ask::default() };
        ask.options = vec![AskOption::default(), AskOption::default(), AskOption { other: true, ..AskOption::default() }];
        assert_eq!(ask.pick(0), [Press::Up, Press::Text(" ".into())]);
        assert_eq!(ask.pick(1), [Press::Text(" ".into())]);
        // The row for the user's own words is asked for with Enter, boxes or not.
        assert_eq!(ask.pick(2), [Press::Down, Press::Enter]);
        assert_eq!(ask.pick(9), Vec::<Press>::new());

        let review = json!({ "id": "layer", "k": "col", "c": [{ "id": "ov", "k": "overlay", "p": { "role": ASK_ROLE }, "c": [
            { "id": "w", "k": "text", "p": { "spans": [{ "t": "1 unanswered question; enter still submits.", "s": "warning" }] } },
            { "id": "kv", "k": "kv", "p": { "items": [
                { "k": "1. Mode", "v": [{ "t": "Review" }] }, { "k": "2. Parts", "v": [{ "t": "unanswered", "s": "warning" }] }] } },
            { "id": "bar", "k": "row", "p": { "role": "omp.actions" }, "c": [
                { "id": "sub", "k": "row", "p": { "role": "omp.btn", "actions": { "click": "submit" } }, "c": [{ "id": "l", "k": "text", "p": { "text": "Submit" } }] }] }] }] });
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": [["add", "layer", "s:1", null, review]] }));
        let ask = tsp.ask().unwrap();
        assert_eq!(ask.review, [("1. Mode".to_string(), "Review".to_string()), ("2. Parts".to_string(), "unanswered".to_string())]);
        assert_eq!(ask.warning.as_deref(), Some("1 unanswered question; enter still submits."));
        assert_eq!(ask.actions[0].label, "Submit");
        assert!(ask.options.is_empty());
    }

    #[test]
    fn the_document_is_written_as_text_with_the_ask_dialog_left_to_the_window() {
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        let main = json!({ "id": "main", "k": "col", "c": [
            { "id": "u", "k": "md", "p": { "text": "what is in this folder?" } },
            { "id": "k", "k": "card", "p": { "head": [{ "t": "Bash", "s": "strong" }, { "t": "  ls" }] }, "c": [
                { "id": "o", "k": "ansi", "p": { "text": "\u{1b}[32mCargo.toml\u{1b}[0m\nsrc\n\u{1b}]52;c;AAAA\u{7}\u{1b}[2Jnotes" } }] }] });
        let dock = json!({ "id": "dock", "k": "col", "c": [
            { "id": "ed", "k": "editor", "p": { "text": "héllo", "cursor": 2, "prompt": "> " } },
            { "id": "bar", "k": "status", "c": [{ "id": "g", "k": "seg", "p": { "text": "main" } }, { "id": "m", "k": "seg", "p": { "text": "gpt" } }] }] });
        let layer = json!({ "id": "layer", "k": "col", "c": [ask_overlay("0", "o:review")] });
        let ops = json!([["add", "main", "s:1", null, main], ["add", "dock", "s:1", null, dock], ["add", "layer", "s:1", null, layer]]);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": ops }));
        let out = String::from_utf8(tsp.paint()).unwrap();
        // Everything the document says shows, and the dialog does not: it is the window's.
        for wanted in ["what is in this folder?", "Bash", "Cargo.toml", "src", "notes", "main  gpt", "h\u{e9}\u{1b}[7ml\u{1b}[27mlo"] {
            assert!(out.contains(wanted), "{wanted:?} is not in {out:?}");
        }
        assert!(!out.contains("How should the work be done?") && !out.contains("Recommended"));
        // What the program said cannot act on the terminal: no clipboard, no erasing, only colours.
        assert!(!out.contains("]52") && !out.contains("[2Jnotes") && out.contains("\u{1b}[32mCargo.toml"));
        // The editor and the status line are at the bottom, under a rule, and the rest is above.
        let rows: Vec<&str> = out.split("\u{1b}[").filter(|part| part.contains(";1H")).collect();
        assert_eq!(rows.len(), SIZE.rows as usize);
        assert!(rows[rows.len() - 1].contains("main  gpt") && rows[rows.len() - 2].contains("h\u{e9}"));
        // Painting again with nothing changed writes nothing; a changed row is the only one written.
        assert!(tsp.paint().is_empty());
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": [["text", "u", "replace", "and in src?"]] }));
        let again = String::from_utf8(tsp.paint()).unwrap();
        assert_eq!(again.matches(";1H").count(), 1, "{again:?}");
        assert!(again.contains("and in src?"));
        // When the program closes its surface the cursor goes below what was drawn, and is shown again.
        feed(&mut tsp, 'x', json!({ "id": "s:1" }));
        assert_eq!(String::from_utf8(tsp.paint()).unwrap(), "\u{1b}[?25h\u{1b}[12;1H\r\n");
        assert!(tsp.paint().is_empty());
    }

    #[test]
    fn an_agent_is_wanted_by_the_name_of_the_program_that_the_line_starts() {
        let agents = vec!["omp".to_string()];
        assert!(wanted(&agents, Some("omp\r")) && wanted(&agents, Some("/opt/bin/OMP --resume x\r")));
        assert!(!wanted(&agents, Some("ompx\r")) && !wanted(&agents, Some("claude\r")) && !wanted(&agents, None) && !wanted(&[], Some("omp\r")));
    }

    #[test]
    fn the_caret_is_where_the_program_counts_it_in_utf_16_units() {
        let mut tsp = Tsp::new(SIZE, true);
        // An emoji is two units, so 3 is the b; 4 is the end of the line, which is a blank cell; 5 is the next line.
        let editor = json!({ "id": "ed", "k": "editor", "p": { "text": "a\u{1f600}b\nc", "cursor": 3 } });
        open_with(&mut tsp, json!(["add", "dock", "s:1", null, { "id": "dock", "k": "col", "c": [editor] }]));
        let caret = |tsp: &mut Tsp, at: u32, s: u32| {
            feed(tsp, 'f', json!({ "sf": "s:1", "s": s, "ops": [["set", "ed", { "cursor": at }]] }));
            String::from_utf8(tsp.paint()).unwrap()
        };
        assert!(String::from_utf8(tsp.paint()).unwrap().contains("a\u{1f600}\u{1b}[7mb\u{1b}[27m"));
        assert!(caret(&mut tsp, 4, 2).contains("a\u{1f600}b\u{1b}[7m \u{1b}[27m"));
        assert!(caret(&mut tsp, 5, 3).contains("\u{1b}[7mc\u{1b}[27m"));
    }

    #[test]
    fn long_text_is_broken_at_a_space_keeps_its_colours_and_never_passes_the_width() {
        let lines = wrap("\u{1b}[31mone two three four five\u{1b}[0m end", 9);
        let plain: Vec<String> = lines.iter().map(|line| tokens(line).iter().filter_map(|t| match t { Tok::Ch(c) => Some(*c), _ => None }).collect()).collect();
        assert_eq!(plain, ["one two", "three", "four five", "end"]);
        assert!(lines[1].starts_with("\u{1b}[31m") && lines[1].ends_with("\u{1b}[0m"), "the colour carries to the next line");
        // A word longer than the line is broken where it must be; wide characters count for two.
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("\u{4e2d}\u{6587}\u{5b57}", 4), ["\u{4e2d}\u{6587}", "\u{5b57}"]);
        assert_eq!(wrap("", 5), [""]);
        // The glyphs of an icon font are not drawn: a screen has not the font.
        assert_eq!(wrap("a\u{e0a0}b\u{f0001}c", 9), ["abc"]);
    }

    #[test]
    fn a_resize_tells_the_program_and_writes_the_screen_again() {
        let mut tsp = Tsp::new(SIZE, true);
        assert!(tsp.resize(SIZE).is_empty());
        feed(&mut tsp, 'o', json!({ "id": "s:1" }));
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": [["add", "main", "s:1", null, { "id": "main", "k": "col", "c": [{ "id": "t", "k": "text", "p": { "text": "hello" } }] }]] }));
        assert!(!tsp.paint().is_empty());
        assert!(tsp.paint().is_empty());
        let told = events(&tsp.resize(Size { cols: 80, ..SIZE }));
        assert_eq!(told, vec![json!({ "ev": "resize", "sf": "s:1", "cols": 80, "cell": { "w": 8, "h": 17 } })]);
        assert!(String::from_utf8(tsp.paint()).unwrap().contains("hello"));
    }

    #[test]
    fn the_card_menu_and_answers_for_omp_dialog_follow_the_panes_own_dialog() {
        let mut tsp = Tsp::new(SIZE, true);
        open_with(&mut tsp, json!(["add", "ov-ask", "layer", null, ask_overlay("0", "o:review")]));
        let select = tsp.ask().unwrap();
        let menu = select.menu().expect("select dialog gives a card menu");
        assert_eq!(menu.kind, crate::menu::Kind::List);
        assert_eq!(menu.question.as_deref(), Some("How should the work be done?"));
        assert_eq!(menu.options, ["Review", "Ship", "Wait", "Other"]);
        assert_eq!((menu.cursor, menu.more), (Some(0), true));
        for at in 0..select.options.len() {
            assert_eq!(select.answer(at), select.pick(at));
        }

        let boxes = Ask {
            question: "Which parts?".into(),
            multi: true,
            cursor: Some(1),
            options: vec![
                AskOption { label: "Tests".into(), ..AskOption::default() },
                AskOption { label: "Lints".into(), checked: true, ..AskOption::default() },
                AskOption { label: "Other (type your own)".into(), other: true, ..AskOption::default() },
            ],
            ..Ask::default()
        };
        let menu = boxes.menu().expect("multi select gives boxes");
        assert_eq!(menu.kind, crate::menu::Kind::Boxes);
        assert_eq!(menu.options, ["[ ] Tests", "[x] Lints", "Other (type your own)", "Send"]);
        assert_eq!(boxes.answer(0), boxes.pick(0));
        assert_eq!(boxes.answer(3), boxes.act("submit"));

        let confirm = Ask {
            warning: Some("1 unanswered question; enter still submits.".into()),
            review: vec![("1. Mode".into(), "Review".into()), ("2. Parts".into(), "unanswered".into())],
            actions: vec![
                AskAction { label: "Submit".into(), act: "submit".into(), keys: Some("enter".into()) },
                AskAction { label: "Skip".into(), act: "cancel".into(), keys: Some("esc".into()) },
            ],
            ..Ask::default()
        };
        let menu = confirm.menu().expect("confirm dialog gives a card menu");
        assert_eq!(menu.kind, crate::menu::Kind::Confirm);
        assert_eq!(menu.question.as_deref(), Some("1 unanswered question; enter still submits.: 1. Mode: Review; 2. Parts: unanswered"));
        assert_eq!(menu.options, ["Submit", "Skip"]);
        assert_eq!(confirm.answer(0), confirm.act("submit"));
        assert_eq!(confirm.answer(1), confirm.act("cancel"));
    }

    #[test]
    fn a_node_moved_into_itself_or_a_child_is_refused_with_an_error() {
        let mut tsp = Tsp::new(SIZE, true);
        open_with(&mut tsp, json!(["add", "main", "s:1", null, { "id": "main", "k": "col", "c": [{ "id": "a", "k": "text", "p": { "text": "ok" } }] }]));
        for bad in [json!(["move", "main", "main", null]), json!(["move", "main", "a", null]), json!(["move", "s:1", "main", null])] {
            let reply = events(&feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": [bad] })).reply);
            assert_eq!(reply[0]["ev"], "error");
        }
        assert!(String::from_utf8(tsp.paint()).unwrap().contains("ok"));
    }

    #[test]
    fn phases_to_plan_flattens_phases_and_maps_todo_statuses_to_step_statuses() {
        let phases = crate::acp::plan::phases_of(&json!([
            {"id": "p1", "name": "Setup", "tasks": [
                {"id": "t1", "content": "Read the spec", "status": "completed"},
                {"id": "t2", "content": "Write the parser", "status": "in_progress"},
            ]},
            {"id": "p2", "name": "Ship", "tasks": [
                {"id": "t3", "content": "Get a review", "status": "blocked", "blocker": "CI"},
                {"id": "t4", "content": "Old approach", "status": "abandoned"},
                {"id": "t5", "content": "Cut a release", "status": "pending"},
            ]},
        ]))
        .expect("phases");
        let steps = phases_to_plan(&phases);
        assert_eq!(
            steps,
            vec![
                crate::chat::Step { what: "Read the spec".into(), status: crate::chat::StepStatus::Done },
                crate::chat::Step { what: "Write the parser".into(), status: crate::chat::StepStatus::Doing },
                crate::chat::Step { what: "Get a review".into(), status: crate::chat::StepStatus::Pending },
                crate::chat::Step { what: "Old approach".into(), status: crate::chat::StepStatus::Done },
                crate::chat::Step { what: "Cut a release".into(), status: crate::chat::StepStatus::Pending },
            ]
        );
    }

    #[test]
    fn usage_report_and_task_done_event_map_tokens_and_cost_to_chat_usage() {
        let raw = json!({
            "type": "task_done",
            "usage": {
                "input_tokens": 12_000,
                "output_tokens": 3_400,
                "cache_read_tokens": 2_600,
                "cost_usd": 0.042,
                "context_window": 200_000
            }
        });
        let report = UsageReport::of_value(&raw).expect("usage report");
        assert_eq!(report.used_tokens(), 18_000);
        assert_eq!(report.cost_usd, Some(0.042));
        assert_eq!(
            report.to_chat_usage(),
            Some(crate::chat::Event::Usage {
                used: 18_000,
                size: 200_000,
                cost: Some(crate::chat::Cost { amount: 0.042, currency: "USD".into() }),
            })
        );
        let ev: SessionEvent = serde_json::from_value(raw).expect("task_done event");
        assert_eq!(
            ev.to_chat_event(),
            Some(crate::chat::Event::Usage {
                used: 18_000,
                size: 200_000,
                cost: Some(crate::chat::Cost { amount: 0.042, currency: "USD".into() }),
            })
        );
    }
}
