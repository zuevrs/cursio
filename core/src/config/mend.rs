//! A saved layout that does not agree with itself, mended as it is read (b490, item t5 of `build107_rex_p1a_panes_focus_and_fade`).
//!
//! A layout file is written by a window, by an older build, by a newer one, by hand, and sometimes by a crash that cut it short. The tree of a tab names its
//! panes by number, and nothing in the file keeps the numbers honest: a split may name a pane that the server does not have, two leaves may name the same pane
//! (a move that was saved half-way, a copy that was pasted), the pane that has the keyboard or fills the tab may be one that is not in the tab at all. What the
//! window made of that was left to chance: a pane that is named twice was attached twice and drawn twice, with the same name for two boxes.
//!
//! `tab` puts a tab right before the window builds anything from it, by one rule: the first place that names a pane keeps it (in the order the file says, the
//! first child before the second, the tree before the floats, the first tab before the next), and a place that names a pane that is not there, or one that is
//! kept already, is left out, its space going to its neighbour as a closed pane's does. Every pane that is real stays, once. What was changed is counted, and the
//! window says it once (`LINE`). No window and no server are needed to read it: what exists is a question that the caller answers.

use super::{FloatState, NodeState, TabState};
use std::collections::{HashMap, HashSet};

/// The one line that a window says when it mended a layout. A draft: the words are the owner's to choose.
pub const LINE: &str = tr_const!("A saved layout named a pane that was missing or in two places. It is mended.");

/// What was put right, counted by what was wrong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mended {
    /// Places that named a pane that does not exist.
    pub gone: usize,
    /// Places that named a pane that an earlier place kept.
    pub twice: usize,
    /// A share of a split that was not a number.
    pub other: usize,
    /// A layout file that was cut short or could not be read whole, and what could be read of it was taken (the caller of `State::read_from` says so).
    pub file: usize,
}

impl Mended {
    pub fn count(self) -> usize {
        self.gone + self.twice + self.other + self.file
    }

    pub fn add(&mut self, other: Mended) {
        self.gone += other.gone;
        self.twice += other.twice;
        self.other += other.other;
        self.file += other.file;
    }
}

/// The count that a `State` carries from the reading of its file to the window that restores it: never written, and no difference between two states.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileMended(pub usize);

impl PartialEq for FileMended {
    fn eq(&self, _: &FileMended) -> bool {
        true
    }
}

/// Why the layout file could not be read at all, for the window that begins with no tabs because of it: set by the reading, never written, and no difference between two states. The
/// window says it once (`Workspace::restore`); the file is kept as it was (`NAME.bad`) either way. None where the file was read, or was not there to be read.
#[derive(Clone, Debug, Default)]
pub struct FileUnread(pub Option<String>);

impl PartialEq for FileUnread {
    fn eq(&self, _: &FileUnread) -> bool {
        true
    }
}

/// The tree with the places that name a pane that does not exist or that is kept already taken out. `used` is the panes that the places before this one
/// kept, and is given the ones this one keeps.
fn tree(node: &NodeState, exists: &dyn Fn(u32) -> bool, used: &mut HashSet<u32>, mended: &mut Mended) -> Option<NodeState> {
    match node {
        NodeState::Leaf { pane, cwd } => {
            if !exists(*pane) {
                mended.gone += 1;
                None
            } else if !used.insert(*pane) {
                mended.twice += 1;
                None
            } else {
                Some(NodeState::Leaf { pane: *pane, cwd: cwd.clone() })
            }
        }
        NodeState::Split { axis, ratio, first, second } => {
            let first = tree(first, exists, used, mended);
            let second = tree(second, exists, used, mended);
            match (first, second) {
                (Some(first), Some(second)) => {
                    // A share that is not a number cannot be laid out (a layout of it has no box for either pane); one that is out of range is
                    // held to the range by `Node::from_state`, as it always was, and is not told.
                    let ratio = if ratio.is_finite() {
                        *ratio
                    } else {
                        mended.other += 1;
                        0.5
                    };
                    Some(NodeState::Split { axis: *axis, ratio, first: Box::new(first), second: Box::new(second) })
                }
                (Some(only), None) | (None, Some(only)) => Some(only),
                (None, None) => None,
            }
        }
    }
}

/// The tab put right, and what was changed, or none when no pane of it is left (it is no tab; the window leaves it out as it always did). `exists` says
/// whether the server (or, for a layout that is made again with new shells, the layout itself) has a pane by that number; `used` is what the tabs before this
/// one kept, and is given what this one keeps. The pane with the keyboard and the pane that fills the tab are not looked at here: the window already falls back
/// to the first pane of the tab for one that is not in it (`Workspace::restore`, `layout::keep_zoom`), and that is no fault of the file worth a line.
pub fn tab(tab: &TabState, exists: &dyn Fn(u32) -> bool, used: &mut HashSet<u32>) -> Option<(TabState, Mended)> {
    let mut mended = Mended::default();
    let root = tree(&tab.root, exists, used, &mut mended)?;
    let mut floats: Vec<FloatState> = Vec::new();
    for float in &tab.floats {
        if !exists(float.pane) {
            mended.gone += 1;
        } else if !used.insert(float.pane) {
            mended.twice += 1;
        } else {
            floats.push(float.clone());
        }
    }
    Some((TabState { root, floats, ..tab.clone() }, mended))
}

/// Which pane stands in the place of each pane that the layout names and the server no longer holds. A pane that took another's place (`Request::ReplacePane`: a Thread where a shell stood, the
/// other screen of an agent, a restart) is told so by the server (`PaneInfo::replaced`), and a window that was cut short before it wrote the layout again names the old pane: without this its
/// place is left out as a missing pane and the new one comes back as a stray at the end of the row. `held` is the panes that the server has, each with the panes it says it replaced. The new
/// pane is put in the place of the first of the old ones that the layout names, and in no other: no pane is drawn twice. A pane that the layout names itself keeps its own place.
pub fn replaced_by(tabs: &[&TabState], held: &HashMap<u32, Vec<u32>>) -> HashMap<u32, u32> {
    let named: HashSet<u32> = tabs.iter().flat_map(|tab| tab.panes()).collect();
    // Which held pane took each pane that is gone: if two say they took one (a server that was mended by hand), the lower number, so that the answer does not follow the order of a map.
    let mut took: HashMap<u32, u32> = HashMap::new();
    for (&now, before) in held {
        for &gone in before.iter().filter(|gone| !held.contains_key(*gone)) {
            let kept = took.entry(gone).or_insert(now);
            *kept = (*kept).min(now);
        }
    }
    let mut standing: HashSet<u32> = HashSet::new();
    let mut put = HashMap::new();
    for pane in tabs.iter().flat_map(|tab| tab.panes()) {
        if let Some(&now) = took.get(&pane)
            && !named.contains(&now)
            && standing.insert(now)
        {
            put.insert(pane, now);
        }
    }
    put
}

/// The most places, counted from the end of a text, that `close_cut` tries to close at, and the biggest text it tries for: a layout is a few kilobytes,
/// and a cut that is not found in the last places is not found by looking at the rest of a text of megabytes.
const MOST_TRIES: usize = 64;
const MOST_BYTES: usize = 1 << 20;

/// A layout text that stops in the middle of a value (a crash or a full disk cut the write short) closed where it is whole: the text up to the last place
/// that ends a whole value (after a closed bracket, or before a comma), with the brackets that are open there closed. The part after that place is the
/// element that was being written, and it is left out. None when no place within the last `MOST_TRIES` makes JSON (the text is not a layout, or the cut is
/// in a place that nothing before it can be closed at), or when the text is too big to be tried.
pub fn close_cut(text: &str) -> Option<String> {
    if text.len() > MOST_BYTES || text.trim().is_empty() {
        return None;
    }
    // The places that may end the text, with the closing brackets that each needs; only the last ones are kept.
    let mut places: std::collections::VecDeque<(usize, String)> = std::collections::VecDeque::with_capacity(MOST_TRIES + 1);
    let mut open: Vec<char> = Vec::new();
    let (mut in_string, mut escaped) = (false, false);
    let closers = |open: &[char]| -> String { open.iter().rev().map(|bracket| if *bracket == '{' { '}' } else { ']' }).collect() };
    for (at, ch) in text.char_indices() {
        if in_string {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        let place = match ch {
            '"' => {
                in_string = true;
                continue;
            }
            '{' | '[' => {
                open.push(ch);
                continue;
            }
            '}' | ']' => {
                open.pop();
                Some(at + ch.len_utf8())
            }
            ',' => Some(at),
            _ => None,
        };
        if let Some(cut) = place {
            if places.len() == MOST_TRIES {
                places.pop_front();
            }
            places.push_back((cut, closers(&open)));
        }
    }
    places.iter().rev().find_map(|(cut, closers)| {
        let candidate = format!("{}{}", &text[..*cut], closers);
        serde_json::from_str::<serde_json::Value>(&candidate).ok().map(|_| candidate)
    })
}
