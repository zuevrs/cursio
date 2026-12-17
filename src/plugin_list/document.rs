//! What a plugin answers with when it gives the list of Threads at the side or a section of the Board: a document of groups, rows and lines of text, in a bounded form that the window draws itself.
//!
//! The document is data. A plugin names a Thread by the id that it was given (`snapshot`), and the window draws that Thread's own dot, its title and its state as the list does; what the plugin adds
//! is the order, the groups with their names, a quieter line of its own words under a title, a short badge and a tone for the badge. Nothing in it can be a button, a command, a path, a picture, a
//! link or a place that a key goes to: what a press on a row does, what the keys do and what the foot of the list is are the window's. It has three kinds of line:
//!
//! - `{ group = "id", title = "Words", folded = false, items = { ... } }`: a heading over lines, that a person can fold. The id is the plugin's own, and the window remembers the fold by it.
//! - `{ thread = "t12", pane = "p3", title = "Words", note = "Words", badge = "2m", tone = "warn", items = { { thread = "t14" } } }`: a Thread. `pane` names the pane that a press brings to the front
//!   (the exact jump), `items` are Threads that stand under this one as a stack (helpers under a Manager, say), and `title`, `note` and `badge` are the plugin's words in place of the window's own.
//! - `{ text = "Words", tone = "good" }`: a line of words that nothing opens, for a note such as `Nothing waits`.
//!
//! What is refused and what is only left out. A document that is not made as the guide says (a line that is none of the three kinds, a word where a table goes, a tone that is not one of the six, two
//! groups of one id, more than `MOST_NODES` lines or `MOST_DEPTH` levels) is refused whole, with the words that say where, because it is a plugin that was written wrong and the person is better
//! served by the window's own list and a line that says why. What is only left out is what goes stale in the moment between the question and the draw: a Thread that the window does not know (it was
//! closed), one that the document names twice, a pane that the Thread does not have, a group that has no line left. The Thread that a stale line had as its parent keeps its stack, which is drawn
//! where its parent stood.

use std::collections::HashSet;

use serde_json::{Map, Value as Json};

use super::snapshot::Known;
use crate::plugin_proto::{Tone, shown};

/// The most lines of a document (groups, Threads and texts, with the Threads of a stack).
pub const MOST_NODES: usize = 600;
/// The most levels of groups and stacks.
pub const MOST_DEPTH: usize = 4;
/// The most bytes of the id of a group.
pub const ID_BYTES: usize = 64;
/// The most letters of each of the words that a document gives.
pub const GROUP_LETTERS: usize = 80;
pub const TITLE_LETTERS: usize = 120;
pub const NOTE_LETTERS: usize = 160;
pub const BADGE_LETTERS: usize = 12;
pub const TEXT_LETTERS: usize = 200;

/// The six tones that a badge or a text may have, as the words say them.
pub const TONES: &str = "neutral, accent, good, warn, bad, info";

/// A Thread of the document.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub thread: String,
    /// The pane that a press brings to the front, when the Thread has it.
    pub pane: Option<String>,
    pub title: Option<String>,
    pub note: Option<String>,
    pub badge: Option<String>,
    pub tone: Tone,
    /// The Threads that stand under this one.
    pub items: Vec<Row>,
}

/// A line of the document.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Group { id: String, title: String, folded: bool, items: Vec<Node> },
    Thread(Row),
    Text { text: String, tone: Tone },
}

/// A document that was taken.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub items: Vec<Node>,
    /// What the plugin says where no Thread is left of its answer.
    pub empty: Option<String>,
    /// How many Threads of the answer were left out for being stale or named twice.
    pub left_out: u32,
}

/// One line of the document as it stands drawn, top to bottom, with the folds laid over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line<'a> {
    /// `depth` is how many groups it stands in.
    Group { id: &'a str, title: &'a str, folded: bool, depth: u8, count: usize },
    /// `depth` is how many groups the Thread stands in, `stack` how many Threads it stands under (none for the head of a stack).
    Thread { row: &'a Row, depth: u8, stack: u8 },
    Text { text: &'a str, tone: Tone, depth: u8 },
}

/// The Thread that a line of the list puts the keys on, and the pane it brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub thread: String,
    pub pane: Option<String>,
}

impl Doc {
    /// The lines as they are drawn. `folded` says, for the id of a group and what the document gave as its fold, whether it is folded now: the window's memory of what a person pressed.
    pub fn lines<'a>(&'a self, folded: &dyn Fn(&str, bool) -> bool) -> Vec<Line<'a>> {
        let mut out = Vec::new();
        for node in &self.items {
            push_node(node, 0, folded, &mut out);
        }
        out
    }

    /// The Threads in the order that they are drawn, once each, the ones behind a folded group left out: where the keys go.
    pub fn stops(&self, folded: &dyn Fn(&str, bool) -> bool) -> Vec<Stop> {
        self.lines(folded)
            .into_iter()
            .filter_map(|line| match line {
                Line::Thread { row, .. } => Some(Stop { thread: row.thread.clone(), pane: row.pane.clone() }),
                _ => None,
            })
            .collect()
    }

    /// Every Thread that the document names, folded or not.
    pub fn threads(&self) -> Vec<&str> {
        fn walk<'a>(nodes: &'a [Node], out: &mut Vec<&'a str>) {
            for node in nodes {
                match node {
                    Node::Group { items, .. } => walk(items, out),
                    Node::Thread(row) => rows(std::slice::from_ref(row), out),
                    Node::Text { .. } => {}
                }
            }
        }
        fn rows<'a>(list: &'a [Row], out: &mut Vec<&'a str>) {
            for row in list {
                out.push(&row.thread);
                rows(&row.items, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.items, &mut out);
        out
    }

    /// Whether the document draws nothing that a press opens.
    pub fn is_empty(&self) -> bool {
        self.threads().is_empty()
    }

    /// The document with only the Threads that `keep` says yes to, for a window that leaves some of its Threads out of the list (a project that the strip's scope does not show, the words typed in the
    /// foot) or has lost them since the question. A Thread that is left out takes its stack's place: the Threads under it are drawn where it stood. A group with nothing left in it is gone, and so are the lines
    /// of words when `text` is false (a search that keeps nothing says no `Nothing waits`).
    pub fn narrowed(&self, keep: &dyn Fn(&str) -> bool, text: bool) -> Doc {
        Doc { items: narrow_nodes(&self.items, keep, text), empty: self.empty.clone(), left_out: self.left_out }
    }
}

fn narrow_nodes(nodes: &[Node], keep: &dyn Fn(&str) -> bool, text: bool) -> Vec<Node> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            Node::Group { id, title, folded, items } => {
                let items = narrow_nodes(items, keep, text);
                if !items.is_empty() {
                    out.push(Node::Group { id: id.clone(), title: title.clone(), folded: *folded, items });
                }
            }
            Node::Thread(row) => out.extend(narrow_row(row, keep).into_iter().map(Node::Thread)),
            Node::Text { text: words, tone } => {
                if text {
                    out.push(Node::Text { text: words.clone(), tone: *tone });
                }
            }
        }
    }
    out
}

fn narrow_row(row: &Row, keep: &dyn Fn(&str) -> bool) -> Vec<Row> {
    let under: Vec<Row> = row.items.iter().flat_map(|item| narrow_row(item, keep)).collect();
    if keep(&row.thread) { vec![Row { items: under, ..row.clone() }] } else { under }
}

fn push_node<'a>(node: &'a Node, depth: u8, folded: &dyn Fn(&str, bool) -> bool, out: &mut Vec<Line<'a>>) {
    match node {
        Node::Group { id, title, folded: said, items } => {
            let shut = folded(id, *said);
            let mut count = 0;
            for item in items {
                count += threads_in(item);
            }
            out.push(Line::Group { id, title, folded: shut, depth, count });
            if !shut {
                for item in items {
                    push_node(item, depth + 1, folded, out);
                }
            }
        }
        Node::Thread(row) => push_row(row, depth, 0, out),
        Node::Text { text, tone } => out.push(Line::Text { text, tone: *tone, depth }),
    }
}

fn push_row<'a>(row: &'a Row, depth: u8, stack: u8, out: &mut Vec<Line<'a>>) {
    out.push(Line::Thread { row, depth, stack });
    for item in &row.items {
        push_row(item, depth, stack + 1, out);
    }
}

fn threads_in(node: &Node) -> usize {
    fn count(row: &Row) -> usize {
        1 + row.items.iter().map(count).sum::<usize>()
    }
    match node {
        Node::Group { items, .. } => items.iter().map(threads_in).sum(),
        Node::Thread(one) => count(one),
        Node::Text { .. } => 0,
    }
}

/// The document that `value` says, with the Threads and panes that it names held to what `known` was told. A document that is not made as the guide says is refused with the words that say where.
pub fn parse(value: &Json, known: &Known) -> Result<Doc, String> {
    let mut reader = Reader { known, nodes: 0, threads: HashSet::new(), groups: HashSet::new(), left_out: 0 };
    let (list, empty) = match value {
        Json::Array(list) => (list.as_slice(), None),
        Json::Object(fields) => {
            let list = match fields.get("items") {
                None | Some(Json::Null) => &[][..],
                Some(Json::Array(list)) => list.as_slice(),
                Some(_) => return Err("`items` is not a list of lines".to_string()),
            };
            let empty = match fields.get("empty") {
                None | Some(Json::Null) => None,
                Some(Json::String(words)) => Some(shown(words, TEXT_LETTERS)).filter(|words| !words.is_empty()),
                Some(_) => return Err("`empty` is not words".to_string()),
            };
            (list, empty)
        }
        Json::Null => (&[][..], None),
        _ => return Err("the answer is not a table of lines".to_string()),
    };
    let items = reader.nodes(list, 0, "the answer")?;
    Ok(Doc { items, empty, left_out: reader.left_out })
}

struct Reader<'a> {
    known: &'a Known,
    nodes: usize,
    threads: HashSet<String>,
    groups: HashSet<String>,
    left_out: u32,
}

impl Reader<'_> {
    fn count(&mut self, place: &str) -> Result<(), String> {
        self.nodes += 1;
        if self.nodes > MOST_NODES {
            return Err(format!("{place} has more than {MOST_NODES} lines"));
        }
        Ok(())
    }

    fn nodes(&mut self, list: &[Json], depth: usize, place: &str) -> Result<Vec<Node>, String> {
        let mut out = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let here = format!("line {} of {place}", at + 1);
            self.count(&here)?;
            let Json::Object(fields) = item else { return Err(format!("{here} is not a table")) };
            let kinds = ["group", "thread", "text"].iter().filter(|key| fields.contains_key(**key)).count();
            if kinds != 1 {
                return Err(format!("{here} must be a `group`, a `thread` or a `text`, and one of them"));
            }
            if fields.contains_key("group") {
                if depth + 1 >= MOST_DEPTH {
                    return Err(format!("{here} is a group more than {MOST_DEPTH} levels down"));
                }
                if let Some(group) = self.group(fields, depth, &here)? {
                    out.push(group);
                }
            } else if fields.contains_key("thread") {
                for row in self.row(fields, depth, &here)? {
                    out.push(Node::Thread(row));
                }
            } else {
                let text = words(fields, "text", TEXT_LETTERS, &here)?.unwrap_or_default();
                if !text.is_empty() {
                    out.push(Node::Text { text, tone: tone(fields, &here)? });
                }
            }
        }
        Ok(out)
    }

    fn group(&mut self, fields: &Map<String, Json>, depth: usize, here: &str) -> Result<Option<Node>, String> {
        let id = match fields.get("group") {
            Some(Json::String(id)) if !id.is_empty() && id.len() <= ID_BYTES && !id.chars().any(char::is_control) => id.clone(),
            _ => return Err(format!("{here}: `group` is the id of the group, some text of at most {ID_BYTES} bytes")),
        };
        if !self.groups.insert(id.clone()) {
            return Err(format!("{here}: two groups are called `{}`", shown(&id, 40)));
        }
        let title = words(fields, "title", GROUP_LETTERS, here)?.filter(|title| !title.is_empty()).unwrap_or_else(|| shown(&id, GROUP_LETTERS));
        let folded = match fields.get("folded") {
            None | Some(Json::Null) => false,
            Some(Json::Bool(folded)) => *folded,
            Some(_) => return Err(format!("{here}: `folded` is true or false")),
        };
        let items = match fields.get("items") {
            None | Some(Json::Null) => Vec::new(),
            Some(Json::Array(list)) => self.nodes(list, depth + 1, &format!("group `{}`", shown(&id, 40)))?,
            Some(_) => return Err(format!("{here}: `items` is a list of lines")),
        };
        // A heading with nothing under it says nothing: the Threads that it had are gone, or it never had one.
        Ok((!items.is_empty()).then_some(Node::Group { id, title, folded, items }))
    }

    /// The rows that one line says: the Thread's own, with its stack under it, or, where the Thread is stale or named before, only the rows of its stack, which take its place.
    fn row(&mut self, fields: &Map<String, Json>, depth: usize, here: &str) -> Result<Vec<Row>, String> {
        let thread = match fields.get("thread") {
            Some(Json::String(id)) if !id.is_empty() && id.len() <= ID_BYTES => id.clone(),
            _ => return Err(format!("{here}: `thread` is the id of a Thread, as the plugin was given it")),
        };
        let pane = match fields.get("pane") {
            None | Some(Json::Null) => None,
            Some(Json::String(pane)) => Some(pane.clone()),
            Some(_) => return Err(format!("{here}: `pane` is the id of a pane, as the plugin was given it")),
        };
        let title = words(fields, "title", TITLE_LETTERS, here)?.filter(|words| !words.is_empty());
        let note = words(fields, "note", NOTE_LETTERS, here)?.filter(|words| !words.is_empty());
        let badge = match fields.get("badge") {
            Some(Json::Number(number)) => Some(shown(&number.to_string(), BADGE_LETTERS)),
            _ => words(fields, "badge", BADGE_LETTERS, here)?,
        }
        .filter(|words| !words.is_empty());
        let tone = tone(fields, here)?;
        let items = match fields.get("items") {
            None | Some(Json::Null) => Vec::new(),
            Some(Json::Array(list)) => {
                if depth + 1 >= MOST_DEPTH {
                    return Err(format!("{here}: a stack more than {MOST_DEPTH} levels down"));
                }
                let mut stacked = Vec::new();
                for (at, item) in list.iter().enumerate() {
                    let inner = format!("line {} of the stack under `{}`", at + 1, shown(&thread, 40));
                    self.count(&inner)?;
                    let Json::Object(fields) = item else { return Err(format!("{inner} is not a table")) };
                    if !fields.contains_key("thread") || fields.contains_key("group") || fields.contains_key("text") {
                        return Err(format!("{inner} must be a `thread`: only Threads stand in a stack"));
                    }
                    stacked.extend(self.row(fields, depth + 1, &inner)?);
                }
                stacked
            }
            Some(_) => return Err(format!("{here}: `items` is a list of Threads")),
        };
        if !self.known.has_thread(&thread) || !self.threads.insert(thread.clone()) {
            self.left_out += 1;
            return Ok(items);
        }
        let pane = pane.filter(|pane| self.known.has_pane(&thread, pane));
        Ok(vec![Row { thread, pane, title, note, badge, tone, items }])
    }
}

/// The words under `key`, made fit for a line of the window (`plugin_proto::shown`) and cut to `most` letters; none where the key is not there.
fn words(fields: &Map<String, Json>, key: &str, most: usize, here: &str) -> Result<Option<String>, String> {
    match fields.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(text)) => Ok(Some(shown(text, most))),
        Some(_) => Err(format!("{here}: `{key}` is words")),
    }
}

fn tone(fields: &Map<String, Json>, here: &str) -> Result<Tone, String> {
    match fields.get("tone") {
        None | Some(Json::Null) => Ok(Tone::Neutral),
        Some(word) => serde_json::from_value(word.clone()).map_err(|_| format!("{here}: `tone` is one of {TONES}")),
    }
}
