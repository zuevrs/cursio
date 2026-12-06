//! What a program asks of a window about the panes it shows (`cursio pane split|focus|zoom|move|swap|resize`, `cursio tab rename`, and the tools of `cursio mcp`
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
}

impl Arrange {
    /// The panes that this is about, the one it is done to first: what the server looks for before any window is asked, and what an agent must have started (itself or its helpers) to be let arrange it.
    pub fn panes(&self) -> Vec<u32> {
        match self {
            Arrange::Split { pane, .. } | Arrange::Focus { pane } | Arrange::Zoom { pane, .. } | Arrange::Resize { pane, .. } | Arrange::RenameTab { pane, .. } => vec![*pane],
            Arrange::Move { pane, goes: Goes::Beside { pane: other, .. } } => vec![*pane, *other],
            Arrange::Move { pane, goes: Goes::Alone } => vec![*pane],
            Arrange::Swap { pane, with } => vec![*pane, *with],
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
