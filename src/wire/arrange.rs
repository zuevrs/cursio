//! What a program asks of a window about the panes it shows (`cursio pane split|focus|zoom|move|swap|resize|equalize|park|float`, `cursio tab rename|move|pin|unpin|reopen`, and the tools of `cursio mcp`
//! over them), and what the window answers.
//!
//! The arrangement of panes (the tabs, the splits, which pane is zoomed) is the window's: it is kept in the window's layout file and the session server does not
//! know it. So a command line cannot do the work itself. It says what it wants (`Request::Arrange`); the server looks at what only it can know (the pane is there, who
//! may arrange it) and offers the work to the windows that said they can carry it out (`Request::Arranges`), one at a time (`Reply::Arrange`); each answers
//! (`Request::ArrangeDone`) with what it did, what it would not do and why, or that the pane is not in a tab it shows. The caller is told the sum
//! (`Reply::Arranged`, or `Reply::Error` with the window's words).

use serde::{Deserialize, Serialize};

/// What the words of a refusal begin with where a rule held the work back (a person's setting, the power of an agent): the command line ends 5 for words that begin so (`control::exit_of`).
/// It is the protocol's own word and stays as it is whatever language the window speaks.
pub const REFUSED: &str = "refused: ";

/// A side of a pane: where a new pane is split off, and the edge of another pane that a moved pane is put against.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Left,
    Right,
    Up,
    Down,
}

impl Edge {
    /// The word of the command line and of the tools for this side.
    pub fn word(self) -> &'static str {
        match self {
            Edge::Left => "left",
            Edge::Right => "right",
            Edge::Up => "up",
            Edge::Down => "down",
        }
    }

    /// The side that a word names: `left`, `right`, `up` and `down`, and `above` and `below` for the last two. Anything else is none.
    pub fn parse(word: &str) -> Option<Edge> {
        match word.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Edge::Left),
            "right" => Some(Edge::Right),
            "up" | "above" => Some(Edge::Up),
            "down" | "below" => Some(Edge::Down),
            _ => None,
        }
    }
}

/// What `cursio pane zoom` asks: the pane made as large as its tab, put back, or the one that it is not now.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ZoomTo {
    On,
    Off,
    Toggle,
}

/// Where `cursio pane focus` sends the keyboard when it names a way and not a pane: to the pane after or before the one named in the order that the keys step through its tab (the tiles first, then the
/// floats), or to the pane that lies against one side of it.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Toward {
    Next,
    Previous,
    Side(Edge),
}

/// How `cursio pane resize` says a pane is made larger or smaller.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Resizing {
    /// The divider along the edge of the pane that faces `toward` goes that way by `steps` steps of a twentieth of the room of its split (what the keys that move a
    /// divider do, one press for each step); where the pane has no neighbour on that side, the divider of its opposite edge goes the same way and the pane gets smaller.
    Step { toward: Edge, steps: u32 },
    /// The pane is given `percent` per cent of the width (`wide`) or of the height of its tab.
    Share { wide: bool, percent: u32 },
}

/// Where `cursio pane move` puts a pane.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Goes {
    /// Against `edge` of another pane, in the tab that pane is in (the same tab or another).
    Beside { pane: u32, edge: Edge },
    /// Into a tab of its own.
    Alone,
}

/// What is asked of a window.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Arrange {
    /// A new pane against `edge` of `pane`, taking `share` per cent of the room of the two (a half where none is said). It runs `input` (a line, with its Return) where there is
    /// one, in `cwd` or else the folder of `pane`, and is called `name` where one is said.
    Split {
        pane: u32,
        edge: Edge,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        share: Option<u32>,
    },
    /// The keyboard goes to `pane`, and its tab comes to the front, when the person allowed that (`agents_may_focus`).
    Focus { pane: u32 },
    /// `pane` is made as large as its tab, or put back.
    Zoom { pane: u32, to: ZoomTo },
    /// `pane` goes where `goes` says.
    Move { pane: u32, goes: Goes },
    /// `pane` and `with` change places, in one tab or between two.
    Swap { pane: u32, with: u32 },
    /// `pane` is made larger or smaller.
    Resize { pane: u32, size: Resizing },
    /// The tab that holds `pane` is given `name`, or its own name back when there is none.
    RenameTab {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    // The verbs after these seven are read only by a server that says `arrange_more` (`Arrange::is_more`).
    /// Every split of the tab that holds `pane` is given an even share (what `Equalize panes` does for the tab in front).
    Equalize { pane: u32 },
    /// `pane` is put aside: it leaves its tab and keeps running among the parked panes (what `Park pane` does).
    Park { pane: u32 },
    /// `pane` floats over its tab (`on` true), goes back into its split (`on` false), or does the one that it does not now where none is said.
    Float {
        pane: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<bool>,
    },
    /// The tab that holds `pane` goes a place toward the start of the list of tabs (`edge` `Left` or `Up`) or toward its end (`Right` or `Down`).
    MoveTab { pane: u32, edge: Edge },
    /// The tab that holds `pane` is pinned (`on` true) or has its pin taken off.
    PinTab { pane: u32, on: bool },
    /// The tab that was closed last comes back. Only a person asks for this (`Arrange::persons_only`).
    ReopenTab,
    /// The keyboard goes to the pane that `toward` says from `pane`, and its tab comes to the front. Only a person asks for this (`Arrange::persons_only`).
    FocusToward { pane: u32, toward: Toward },
}

impl Arrange {
    /// The panes that this is about, the one it is done to first: what the server looks for before any window is asked, and what an agent must have started (itself or its helpers) to be let arrange it.
    pub fn panes(&self) -> Vec<u32> {
        match self {
            Arrange::Split { pane, .. }
            | Arrange::Focus { pane }
            | Arrange::Zoom { pane, .. }
            | Arrange::Resize { pane, .. }
            | Arrange::RenameTab { pane, .. }
            | Arrange::Equalize { pane }
            | Arrange::Park { pane }
            | Arrange::Float { pane, .. }
            | Arrange::MoveTab { pane, .. }
            | Arrange::PinTab { pane, .. }
            | Arrange::FocusToward { pane, .. } => vec![*pane],
            Arrange::Move { pane, goes: Goes::Beside { pane: other, .. } } => vec![*pane, *other],
            Arrange::Move { pane, goes: Goes::Alone } => vec![*pane],
            Arrange::Swap { pane, with } => vec![*pane, *with],
            // The tab that was closed is not a pane that is there: nothing is looked for before a window is asked.
            Arrange::ReopenTab => Vec::new(),
        }
    }

    /// The word of the command line for this, as the answers and the refusals name it.
    pub fn verb(&self) -> &'static str {
        match self {
            Arrange::Split { .. } => "split",
            Arrange::Focus { .. } => "focus",
            Arrange::Zoom { .. } => "zoom",
            Arrange::Move { .. } => "move",
            Arrange::Swap { .. } => "swap",
            Arrange::Resize { .. } => "resize",
            Arrange::RenameTab { .. } => "rename",
            Arrange::Equalize { .. } => "equalize",
            Arrange::Park { .. } => "park",
            Arrange::Float { .. } => "float",
            Arrange::MoveTab { .. } => "tab move",
            Arrange::PinTab { on: true, .. } => "tab pin",
            Arrange::PinTab { on: false, .. } => "tab unpin",
            Arrange::ReopenTab => "tab reopen",
            Arrange::FocusToward { .. } => "focus",
        }
    }

    /// Whether this is one of the verbs that came after the first seven. A server that does not say `arrange_more` cannot read them, and a word that cannot be read ends the conversation with the one who sent it, so the
    /// command line asks for the word first (`control::arrange_verb`).
    pub fn is_more(&self) -> bool {
        matches!(
            self,
            Arrange::Equalize { .. }
                | Arrange::Park { .. }
                | Arrange::Float { .. }
                | Arrange::MoveTab { .. }
                | Arrange::PinTab { .. }
                | Arrange::ReopenTab
                | Arrange::FocusToward { .. }
        )
    }

    /// Why only a person may ask for this, where that is so: the words that follow `refused:` when an agent does. A tab that was closed was closed by the person, and a relative focus ends where the person is looking, which
    /// the server cannot judge before a window has said which pane it is (so an agent names the pane to give the keyboard to, and is held to its own family by `pane focus PANE`).
    pub fn persons_only(&self) -> Option<&'static str> {
        match self {
            Arrange::ReopenTab => Some("a tab that was closed was closed by the person, so only the person brings it back"),
            Arrange::FocusToward { .. } => Some("which pane lies next to another is for the person's eyes: an agent names the pane to give the keyboard to (cursio pane focus PANE)"),
            _ => None,
        }
    }
}

/// What a window says of a piece of work that it was offered (`Request::ArrangeDone`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// It was done (for a split that was only asked whether the tab has room: there is). `said` is what the caller is told of it, where there is something to tell.
    Done {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// The window would not do it, and why, in words for the caller. The words begin `refused:` where a rule held it back (a person's setting, the power of an agent), which the
    /// command line ends 5 for; they do not where it is a fact of the layout (no room, nothing there to move).
    Refused { why: String },
    /// The pane is in no tab of this window, so the next window may have it.
    Absent,
}
