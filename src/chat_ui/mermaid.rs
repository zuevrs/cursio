//! Mermaid text drawn as a picture: flowcharts (`graph`, `flowchart`), state diagrams and sequence diagrams. The text is read here, the boxes are
//! laid out here (in ranks, with the lines that cross kept few), and what comes out is SVG, which the window sets as an image and a person can
//! save as a file. Nothing in it knows the window, so it is read and tested alone. What is not one of these (a class diagram, a chart of
//! time) is said to be so, and the block stays the source that it is.
//!
//! What the text can make is bounded (`MOST_NODES`, `MOST_EDGES`, `MOST_SOURCE`), and no text panics it: what cannot be read is left out.

use std::collections::HashMap;
use std::fmt::Write as _;

/// The most bytes of source that are read, the most boxes of a flowchart and the most lines between them: a diagram of more is not a
/// picture that is read, and its layout is not worth its time.
const MOST_SOURCE: usize = 64 * 1024;
const MOST_NODES: usize = 80;
const MOST_EDGES: usize = 160;
/// The most people in a sequence diagram, and the most things that happen in it.
const MOST_ACTORS: usize = 14;
const MOST_EVENTS: usize = 200;

/// The colours that a drawing is made in, each as `#rrggbb`: they come from the theme of the window, so that a picture is of its pane.
#[derive(Clone, Debug, PartialEq)]
pub struct Colors {
    /// Words.
    pub text: String,
    /// Words that are said quietly (the label of a line, a note).
    pub dim: String,
    /// Lines between boxes.
    pub line: String,
    /// What a box is filled with, and the colour of its edge.
    pub fill: String,
    pub stroke: String,
    /// What the picture stands on: a label of a line is set on it so that the line goes behind the words.
    pub ground: String,
    /// What a group of boxes is tinted with.
    pub frame: String,
}

/// A drawing: the SVG (which says its own size), what it is called and how many boxes (or people) and lines it has.
#[derive(Clone, Debug)]
pub struct Drawing {
    pub svg: String,
    pub kind: &'static str,
    pub nodes: usize,
    pub edges: usize,
}

/// Why there is no drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// A kind of diagram that is not drawn here, by the name that the text gave it.
    Unsupported(String),
    /// There is nothing in it.
    Empty,
    /// There is more in it than is drawn.
    TooBig,
}

impl Failure {
    /// What the card says in its head, in a few words.
    pub fn words(&self) -> String {
        match self {
            Failure::Unsupported(name) => tr_f!("No preview for a {name} yet", name = name),
            Failure::Empty => tr!("Nothing to draw").to_string(),
            Failure::TooBig => tr!("Too big to draw").to_string(),
        }
    }
}

// ---- reading -----------------------------------------------------------------------------------------------------------

/// The lines of a diagram that say something: no comment (`%% ...`, which is also where `%%{init: ...}%%` stands), no front matter between
/// two lines of dashes, no blank line. Each line has its spaces trimmed.
fn lines_of(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut front = false;
    for (at, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if at == 0 && line == "---" {
            front = true;
            continue;
        }
        if front {
            if line == "---" {
                front = false;
            }
            continue;
        }
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        out.push(line.to_string());
    }
    out
}

/// What kind of diagram the text says it is, in words for a head: `flowchart`, `sequence diagram`, `state diagram`, and for the kinds that are
/// not drawn here what they are called. `None` where it says nothing.
pub fn kind_of(source: &str) -> Option<String> {
    let mut end = source.len().min(MOST_SOURCE);
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    let lines = lines_of(&source[..end]);
    let word = lines.first()?.split_whitespace().next()?.to_ascii_lowercase();
    Some(
        match word.as_str() {
            "graph" | "flowchart" | "flowchart-elk" => tr!("flowchart"),
            "sequencediagram" => tr!("sequence diagram"),
            "statediagram" | "statediagram-v2" => tr!("state diagram"),
            "classdiagram" | "classdiagram-v2" => tr!("class diagram"),
            "erdiagram" => tr!("ER diagram"),
            "gantt" => tr!("Gantt chart"),
            "pie" => tr!("pie chart"),
            "journey" => tr!("user journey"),
            "gitgraph" => tr!("git graph"),
            "mindmap" => tr!("mind map"),
            "timeline" => tr!("timeline"),
            "quadrantchart" => tr!("quadrant chart"),
            "requirementdiagram" => tr!("requirement diagram"),
            "c4context" | "c4container" | "c4component" | "c4dynamic" | "c4deployment" => tr!("C4 diagram"),
            "sankey-beta" => tr!("Sankey diagram"),
            "xychart-beta" => tr!("chart"),
            "block-beta" => tr!("block diagram"),
            "architecture-beta" => tr!("architecture diagram"),
            "packet-beta" => tr!("packet diagram"),
            "kanban" => tr!("kanban board"),
            _ => tr!("diagram"),
        }
        .to_string(),
    )
}

/// The picture of a diagram, or why there is none.
pub fn draw(source: &str, colors: &Colors) -> Result<Drawing, Failure> {
    if source.len() > MOST_SOURCE {
        return Err(Failure::TooBig);
    }
    let lines = lines_of(source);
    let Some(first) = lines.first() else { return Err(Failure::Empty) };
    let mut words = first.split_whitespace();
    let word = words.next().unwrap_or_default().to_ascii_lowercase();
    match word.as_str() {
        "graph" | "flowchart" | "flowchart-elk" => {
            let dir = words.next().map_or(Dir::Down, Dir::from_word);
            let flow = read_flow(&lines[1..], dir, false)?;
            Ok(flow.draw(colors, "flowchart"))
        }
        "statediagram" | "statediagram-v2" => {
            let flow = read_flow(&lines[1..], Dir::Down, true)?;
            Ok(flow.draw(colors, "state diagram"))
        }
        "sequencediagram" => sequence(&lines[1..], colors),
        _ => Err(Failure::Unsupported(kind_of(source).unwrap_or_else(|| tr!("diagram").to_string()))),
    }
}

// ---- words ------------------------------------------------------------------------------------------------------------

/// How wide a glyph is at the size that the pictures are set in, near enough to size a box by.
fn glyph_width(ch: char) -> f32 {
    match ch {
        'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | '`' => 3.6,
        ' ' => 3.8,
        'f' | 't' | 'r' | 'I' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '-' => 5.0,
        'm' | 'w' | 'M' | 'W' => 11.0,
        c if c.is_ascii_uppercase() => 8.6,
        c if c.is_ascii_digit() => 7.2,
        c if c.is_ascii() => 7.0,
        c if (c as u32) >= 0x2E80 => 13.0,
        _ => 7.4,
    }
}

/// How wide a line of words is.
pub fn text_width(text: &str) -> f32 {
    text.chars().map(glyph_width).sum()
}

/// The most characters of a label that are kept, and the most lines.
const MOST_LABEL: usize = 160;
const MOST_LINES: usize = 7;
/// Where a line of a label is broken, in characters, and where a line that is said in a sequence diagram is: a person's words stretch the
/// space between the lifelines, so they are let run longer than the words in a box.
const WRAP: usize = 26;
const SAY: usize = 56;

/// The words of a box or of a line between boxes.
fn plain_label(raw: &str) -> String {
    clean_label(raw, WRAP)
}

/// The words that are said in a sequence diagram.
fn speech(raw: &str) -> String {
    clean_label(raw, SAY)
}

/// The tags that a label may have, which are not words: a break is a line, the others are left out. A few entities are what they stand for.
fn clean_label(raw: &str, wrap_at: usize) -> String {
    let mut out = String::new();
    let mut rest = raw.trim();
    // Quotes round the whole of it are not part of it, and a backtick is how Markdown strings are told.
    if rest.len() >= 2 && rest.starts_with('"') && rest.ends_with('"') {
        rest = &rest[1..rest.len() - 1];
    }
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // A tag has no more than 23 characters between its brackets, so the `>` is looked for no further: a label of `<` run together was read to its end from each of them, the square of its size.
        if chars[i] == '<'
            && let Some(close) = chars[i..].iter().take(25).position(|ch| *ch == '>')
        {
            let tag: String = chars[i + 1..i + close].iter().collect::<String>().trim().to_ascii_lowercase();
            if tag == "br" || tag == "br/" || tag == "br /" {
                out.push('\n');
            }
            i += close + 1;
            continue;
        }
        if chars[i] == '&' || chars[i] == '#' {
            let tail: String = chars[i..chars.len().min(i + 8)].iter().collect();
            let table = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&'), ("&quot;", '"'), ("#quot;", '"'), ("#35;", '#'), ("&#35;", '#'), ("&nbsp;", ' ')];
            if let Some((name, ch)) = table.iter().find(|(name, _)| tail.starts_with(name)) {
                out.push(*ch);
                i += name.chars().count();
                continue;
            }
        }
        if chars[i] == '`' {
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    let out: String = out.chars().filter(|ch| !ch.is_control() || *ch == '\n').collect();
    wrap(&out, wrap_at)
}

/// Words broken into lines of about `width` characters at their spaces, with a line left as it is when it has none, and no more than
/// `MOST_LINES` lines of no more than `MOST_LABEL` characters in all.
fn wrap(text: &str, width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut used = 0;
    'all: for line in text.split('\n') {
        let mut current = String::new();
        for word in line.split_whitespace() {
            if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
            used += word.chars().count() + 1;
            if used > MOST_LABEL {
                current.push('\u{2026}');
                lines.push(current);
                break 'all;
            }
        }
        lines.push(current);
    }
    lines.truncate(MOST_LINES);
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

/// Words that are safe to put in SVG.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // A control, and the two letters that XML does not have (`U+FFFE`, `U+FFFF`): one of them anywhere makes the whole picture unreadable.
            c if (c.is_control() && c != '\n') || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

/// A colour that a diagram names (`#f9f`, `#ff99cc`), when it is one: nothing else is let into the picture's attributes.
fn hex_colour(word: &str) -> Option<String> {
    let word = word.trim();
    let digits = word.strip_prefix('#')?;
    (matches!(digits.len(), 3 | 4 | 6 | 8) && digits.chars().all(|ch| ch.is_ascii_hexdigit())).then(|| word.to_string())
}

/// The lines of some words as the lines of text of an SVG, centred on `(x, y)`.
fn svg_lines(out: &mut String, text: &str, x: f32, y: f32, fill: &str, anchor: &str, bold: bool) {
    let lines: Vec<&str> = text.split('\n').collect();
    let first = y - (lines.len() as f32 - 1.0) * LINE_H / 2.0 + 4.6;
    let _ = write!(out, r#"<text x="{x:.1}" y="{first:.1}" text-anchor="{anchor}" fill="{fill}"{}>"#, if bold { r#" font-weight="600""# } else { "" });
    for (at, line) in lines.iter().enumerate() {
        if at == 0 {
            let _ = write!(out, r#"<tspan x="{x:.1}">{}</tspan>"#, escape(line));
        } else {
            let _ = write!(out, r#"<tspan x="{x:.1}" dy="{LINE_H}">{}</tspan>"#, escape(line));
        }
    }
    out.push_str("</text>");
}

const FONT: f32 = 13.0;
const LINE_H: f32 = 17.0;
const MARGIN: f32 = 20.0;

/// The head of every drawing: the size, the font (the one that the window carries with it, so that boxes are as wide as their words), and
/// the heads of lines.
fn svg_head(width: f32, height: f32, colors: &Colors) -> String {
    let line = &colors.line;
    format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0}" height="{h:.0}" viewBox="0 0 {w:.0} {h:.0}" font-family="IBM Plex Sans, Helvetica, Arial, sans-serif" font-size="{f}">"#,
            r#"<defs>"#,
            r#"<marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="{c}"/></marker>"#,
            r#"<marker id="arrow-back" viewBox="0 0 10 10" refX="1" refY="5" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" orient="auto"><path d="M10,0 L0,5 L10,10 z" fill="{c}"/></marker>"#,
            r#"<marker id="cross" viewBox="0 0 10 10" refX="8" refY="5" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" orient="auto"><path d="M1,1 L9,9 M9,1 L1,9" stroke="{c}" stroke-width="1.8" fill="none"/></marker>"#,
            r#"<marker id="dot" viewBox="0 0 10 10" refX="8" refY="5" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" orient="auto"><circle cx="5" cy="5" r="4" fill="{c}"/></marker>"#,
            r#"<marker id="open" viewBox="0 0 10 10" refX="9" refY="5" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" orient="auto"><path d="M1,1 L9,5 L1,9" stroke="{c}" stroke-width="1.6" fill="none"/></marker>"#,
            r#"</defs>"#,
        ),
        w = width,
        h = height,
        f = FONT,
        c = line,
    )
}

// ---- flowcharts --------------------------------------------------------------------------------------------------------

/// Which way a flowchart runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dir {
    Down,
    Up,
    Right,
    Left,
}

impl Dir {
    fn from_word(word: &str) -> Dir {
        match word.trim_end_matches(';').to_ascii_uppercase().as_str() {
            "BT" => Dir::Up,
            "LR" => Dir::Right,
            "RL" => Dir::Left,
            _ => Dir::Down,
        }
    }

    fn across(self) -> bool {
        matches!(self, Dir::Right | Dir::Left)
    }
}

/// The shape of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Rect,
    Round,
    Stadium,
    Subroutine,
    Cylinder,
    Circle,
    Diamond,
    Hexagon,
    Slant,
    Flag,
    /// The start of a state diagram, and its end.
    Start,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stroke {
    Solid,
    Dotted,
    Thick,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tip {
    None,
    Arrow,
    Cross,
    Dot,
}

/// How a box was dressed by its own line (`style A fill:#f9f`) or by its class (`classDef`).
#[derive(Clone, Debug, Default, PartialEq)]
struct Dress {
    fill: Option<String>,
    stroke: Option<String>,
    ink: Option<String>,
}

#[derive(Clone, Debug)]
struct Node {
    label: String,
    shape: Shape,
    dress: Dress,
}

#[derive(Clone, Debug)]
struct Edge {
    from: usize,
    to: usize,
    label: String,
    stroke: Stroke,
    head: Tip,
    tail: Tip,
}

#[derive(Clone, Debug)]
struct Group {
    title: String,
    members: Vec<usize>,
    parent: Option<usize>,
}

/// What a flowchart or a state diagram says: boxes, the lines between them, and the groups that boxes stand in.
#[derive(Clone, Debug)]
struct Flow {
    dir: Dir,
    nodes: Vec<Node>,
    index: HashMap<String, usize>,
    edges: Vec<Edge>,
    groups: Vec<Group>,
}

/// A cursor over the characters of one statement.
struct Scan {
    chars: Vec<char>,
    at: usize,
}

impl Scan {
    fn new(text: &str) -> Scan {
        Scan { chars: text.chars().collect(), at: 0 }
    }

    fn done(&self) -> bool {
        self.at >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn starts(&self, word: &str) -> bool {
        word.chars().enumerate().all(|(n, ch)| self.chars.get(self.at + n) == Some(&ch))
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// The text up to the first place where `close` stands (outside quotes), and after it. `None` when it is not closed.
    fn until(&mut self, close: &str) -> Option<String> {
        let mut quoted = false;
        let mut at = self.at;
        while at < self.chars.len() {
            if self.chars[at] == '"' {
                quoted = !quoted;
            }
            if !quoted && close.chars().enumerate().all(|(n, ch)| self.chars.get(at + n) == Some(&ch)) {
                let text: String = self.chars[self.at..at].iter().collect();
                self.at = at + close.chars().count();
                return Some(text);
            }
            at += 1;
        }
        None
    }
}

/// The shapes that a box can open with, and what closes each: `A[text]`, `A(text)`, `A([text])`, `A((text))`, `A{text}` ...
const OPENERS: [(&str, &str, Shape); 14] = [
    ("(((", ")))", Shape::Circle),
    ("((", "))", Shape::Circle),
    ("([", "])", Shape::Stadium),
    ("[(", ")]", Shape::Cylinder),
    ("[[", "]]", Shape::Subroutine),
    ("{{", "}}", Shape::Hexagon),
    ("[/", "/]", Shape::Slant),
    ("[\\", "\\]", Shape::Slant),
    ("[/", "\\]", Shape::Slant),
    ("[\\", "/]", Shape::Slant),
    ("(", ")", Shape::Round),
    ("{", "}", Shape::Diamond),
    (">", "]", Shape::Flag),
    ("[", "]", Shape::Rect),
];

impl Flow {
    fn node(&mut self, id: &str, shape: Option<(Shape, String)>) -> Option<usize> {
        let at = match self.index.get(id) {
            Some(at) => *at,
            None => {
                if self.nodes.len() >= MOST_NODES {
                    return None;
                }
                self.nodes.push(Node { label: plain_label(id), shape: Shape::Rect, dress: Dress::default() });
                self.index.insert(id.to_string(), self.nodes.len() - 1);
                self.nodes.len() - 1
            }
        };
        if let Some((shape, label)) = shape {
            self.nodes[at].shape = shape;
            let label = plain_label(&label);
            if !label.is_empty() {
                self.nodes[at].label = label;
            }
        }
        Some(at)
    }

    /// A box and where it stands: in the group that is open, and in the groups that group stands in.
    fn stand(&mut self, node: usize, open: &[usize]) {
        for group in open {
            if !self.groups[*group].members.contains(&node) {
                self.groups[*group].members.push(node);
            }
        }
    }
}

/// What a flowchart or a state diagram says, read from its lines (without the first, which names the kind).
fn read_flow(lines: &[String], dir: Dir, states: bool) -> Result<Flow, Failure> {
    let mut flow = Flow { dir, nodes: Vec::new(), index: HashMap::new(), edges: Vec::new(), groups: Vec::new() };
    let mut classes: HashMap<String, Dress> = HashMap::new();
    let mut classed: Vec<(usize, String)> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut too_big = false;
    for line in lines.iter().take(MOST_EDGES * 4) {
        for statement in split_statements(line) {
            let statement = statement.trim();
            if statement.is_empty() {
                continue;
            }
            let word = statement.split_whitespace().next().unwrap_or_default();
            match word {
                "subgraph" => {
                    let rest = statement[word.len()..].trim();
                    let (id, title) = match rest.find('[') {
                        Some(at) if rest.ends_with(']') => (rest[..at].trim().to_string(), rest[at + 1..rest.len() - 1].to_string()),
                        _ => (rest.split_whitespace().next().unwrap_or_default().to_string(), rest.to_string()),
                    };
                    let title = plain_label(if title.trim().is_empty() { &id } else { &title });
                    flow.groups.push(Group { title, members: Vec::new(), parent: open.last().copied() });
                    open.push(flow.groups.len() - 1);
                }
                "end" if !states => {
                    open.pop();
                }
                "}" if states => {
                    open.pop();
                }
                "direction" | "linkStyle" | "click" | "accTitle" | "accDescr" | "title" | "note" | "Note" | "--" | "---" => {}
                "classDef" => {
                    let mut parts = statement[word.len()..].trim().splitn(2, char::is_whitespace);
                    let (names, props) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                    let dress = dress_of(props);
                    for name in names.split(',') {
                        classes.insert(name.trim().to_string(), dress.clone());
                    }
                }
                "class" => {
                    let mut parts = statement[word.len()..].trim().splitn(2, char::is_whitespace);
                    let (ids, name) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default().trim());
                    for id in ids.split(',') {
                        if let Some(at) = flow.index.get(id.trim()) {
                            classed.push((*at, name.to_string()));
                        }
                    }
                }
                "style" => {
                    let mut parts = statement[word.len()..].trim().splitn(2, char::is_whitespace);
                    let (id, props) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                    if let Some(at) = flow.index.get(id.trim()).copied() {
                        let dress = dress_of(props);
                        flow.nodes[at].dress = dress;
                    }
                }
                _ if states => state_statement(statement, &mut flow, &mut open, &mut too_big),
                _ => {
                    if !chain(statement, &mut flow, &open, &mut classed) {
                        too_big |= flow.nodes.len() >= MOST_NODES || flow.edges.len() >= MOST_EDGES;
                    }
                }
            }
        }
    }
    for (at, name) in classed {
        if let Some(dress) = classes.get(&name) {
            let node = &mut flow.nodes[at];
            node.dress.fill = node.dress.fill.take().or_else(|| dress.fill.clone());
            node.dress.stroke = node.dress.stroke.take().or_else(|| dress.stroke.clone());
            node.dress.ink = node.dress.ink.take().or_else(|| dress.ink.clone());
        }
    }
    if flow.nodes.is_empty() {
        return Err(if too_big { Failure::TooBig } else { Failure::Empty });
    }
    if too_big || flow.nodes.len() > MOST_NODES || flow.edges.len() > MOST_EDGES {
        return Err(Failure::TooBig);
    }
    Ok(flow)
}

/// The statements of a line: it may hold several, apart by `;`, which a quotation or a bracket does not end.
fn split_statements(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut depth) = (false, 0_i32);
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            '[' | '(' | '{' if !quoted => depth += 1,
            ']' | ')' | '}' if !quoted => depth = (depth - 1).max(0),
            ';' if !quoted && depth == 0 => {
                out.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }
    out.push(current);
    out
}

/// The colours that `fill:#f9f,stroke:#333,color:#fff` names.
fn dress_of(props: &str) -> Dress {
    let mut dress = Dress::default();
    for prop in props.split(',') {
        let Some((key, value)) = prop.split_once(':') else { continue };
        let value = hex_colour(value);
        match key.trim() {
            "fill" => dress.fill = value,
            "stroke" => dress.stroke = value,
            "color" => dress.ink = value,
            _ => {}
        }
    }
    dress
}

/// A line of boxes and what joins them: `A --> B --> C`, `A & B --> C`, `A -->|yes| B`. Whether it was all made.
fn chain(statement: &str, flow: &mut Flow, open: &[usize], classed: &mut Vec<(usize, String)>) -> bool {
    let mut scan = Scan::new(statement);
    let Some(mut before) = node_group(&mut scan, flow, open, classed) else { return false };
    let mut all = true;
    loop {
        scan.skip_space();
        if scan.done() {
            break;
        }
        let Some((stroke, head, tail, label)) = edge(&mut scan) else { break };
        let Some(after) = node_group(&mut scan, flow, open, classed) else { return false };
        for from in &before {
            for to in &after {
                if flow.edges.len() >= MOST_EDGES {
                    all = false;
                    continue;
                }
                flow.edges.push(Edge { from: *from, to: *to, label: label.clone(), stroke, head, tail });
            }
        }
        before = after;
    }
    all
}

/// Boxes joined by `&`: they are all on the same side of a line.
fn node_group(scan: &mut Scan, flow: &mut Flow, open: &[usize], classed: &mut Vec<(usize, String)>) -> Option<Vec<usize>> {
    let mut out = vec![node_of(scan, flow, open, classed)?];
    loop {
        scan.skip_space();
        if scan.peek() == Some('&') {
            scan.at += 1;
            out.push(node_of(scan, flow, open, classed)?);
        } else {
            return Some(out);
        }
    }
}

/// One box: its id, and what it is called and shaped like if the statement says (`A[Start]`), and its class (`A:::done`).
fn node_of(scan: &mut Scan, flow: &mut Flow, open: &[usize], classed: &mut Vec<(usize, String)>) -> Option<usize> {
    scan.skip_space();
    let begin = scan.at;
    while scan.peek().is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.' && scan.at > begin && scan.chars.get(scan.at + 1).is_some_and(|next| next.is_alphanumeric())) {
        scan.at += 1;
    }
    if scan.at == begin {
        return None;
    }
    let id: String = scan.chars[begin..scan.at].iter().collect();
    let mut shape = None;
    for (opener, closer, kind) in OPENERS {
        if scan.starts(opener) {
            let saved = scan.at;
            scan.at += opener.chars().count();
            match scan.until(closer) {
                Some(text) => {
                    shape = Some((kind, text));
                    break;
                }
                None => scan.at = saved,
            }
        }
    }
    let at = flow.node(&id, shape)?;
    flow.stand(at, open);
    if scan.starts(":::") {
        scan.at += 3;
        let begin = scan.at;
        while scan.peek().is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-') {
            scan.at += 1;
        }
        classed.push((at, scan.chars[begin..scan.at].iter().collect()));
    }
    Some(at)
}

/// What joins two boxes, read at the cursor: `-->`, `---`, `-.->`, `==>`, `--x`, `--o`, `<-->`, `~~~`, with its words either after it
/// (`-->|yes|`) or inside it (`-- yes -->`).
fn edge(scan: &mut Scan) -> Option<(Stroke, Tip, Tip, String)> {
    scan.skip_space();
    let tail = if scan.peek() == Some('<') {
        scan.at += 1;
        Tip::Arrow
    } else {
        Tip::None
    };
    let first = scan.peek()?;
    let (stroke, head, mut label) = if scan.starts("~~~") {
        while scan.peek() == Some('~') {
            scan.at += 1;
        }
        (Stroke::Hidden, Tip::None, String::new())
    } else if scan.starts("-.") {
        scan.at += 2;
        let mut inside = String::new();
        // `-.->` and `-.-` have no words; `-. words .->` has them between its two halves.
        if !scan.starts("-") && !scan.starts(".") {
            let begin = scan.at;
            let mut at = scan.at;
            while at < scan.chars.len() && !(scan.chars[at] == '.' && scan.chars.get(at + 1) == Some(&'-')) {
                at += 1;
            }
            if at >= scan.chars.len() {
                return None;
            }
            inside = scan.chars[begin..at].iter().collect();
            scan.at = at;
        }
        while scan.peek() == Some('.') {
            scan.at += 1;
        }
        if scan.peek() != Some('-') {
            return None;
        }
        scan.at += 1;
        (Stroke::Dotted, tip_of(scan), inside)
    } else if first == '-' || first == '=' {
        let run = scan.chars[scan.at..].iter().take_while(|ch| **ch == first).count();
        if run < 2 {
            return None;
        }
        scan.at += run;
        let stroke = if first == '=' { Stroke::Thick } else { Stroke::Solid };
        let mut inside = String::new();
        if run == 2 && scan.peek().is_some_and(char::is_whitespace) {
            // `-- words -->`: the words, then a second run of the same mark.
            let begin = scan.at;
            let mut at = scan.at;
            while at < scan.chars.len() && !(scan.chars[at] == first && scan.chars.get(at + 1) == Some(&first)) {
                at += 1;
            }
            if at >= scan.chars.len() {
                return None;
            }
            inside = scan.chars[begin..at].iter().collect();
            scan.at = at;
            while scan.peek() == Some(first) {
                scan.at += 1;
            }
        }
        (stroke, tip_of(scan), inside)
    } else {
        return None;
    };
    scan.skip_space();
    if scan.peek() == Some('|') {
        scan.at += 1;
        if let Some(words) = scan.until("|") {
            label = words;
        }
    }
    Some((stroke, head, tail, plain_label(&label)))
}

/// What is at the end of a line: an arrow head, a cross, a ring, or nothing. A letter is only that when it stands alone (`--o B`, not `--oB`).
fn tip_of(scan: &mut Scan) -> Tip {
    match scan.peek() {
        Some('>') => {
            scan.at += 1;
            Tip::Arrow
        }
        Some(ch @ ('x' | 'o')) if scan.chars.get(scan.at + 1).is_none_or(|next| next.is_whitespace() || *next == '|') => {
            scan.at += 1;
            if ch == 'x' { Tip::Cross } else { Tip::Dot }
        }
        _ => Tip::None,
    }
}

/// One statement of a state diagram, made into boxes and lines of a flow: `A --> B : words`, `[*] --> A`, `state "Words" as A`, `A : words`,
/// `state X {` (a group) and `}`.
fn state_statement(statement: &str, flow: &mut Flow, open: &mut Vec<usize>, too_big: &mut bool) {
    let state = |flow: &mut Flow, open: &[usize], name: &str, entering: bool| -> Option<usize> {
        let name = name.trim();
        if name == "[*]" {
            let (id, shape) = if entering { ("[*] end", Shape::Stop) } else { ("[*] start", Shape::Start) };
            let at = flow.node(id, Some((shape, String::new())))?;
            flow.nodes[at].label = String::new();
            flow.stand(at, open);
            return Some(at);
        }
        let id = name.trim_matches('"');
        if id.is_empty() {
            return None;
        }
        let known = flow.index.contains_key(id);
        let at = flow.node(id, if known { None } else { Some((Shape::Round, id.to_string())) })?;
        flow.stand(at, open);
        Some(at)
    };
    if let Some((left, right)) = statement.split_once("-->") {
        let (right, label) = match right.split_once(':') {
            Some((right, label)) => (right, plain_label(label)),
            None => (right, String::new()),
        };
        let (Some(from), Some(to)) = (state(flow, open, left, false), state(flow, open, right, true)) else {
            *too_big |= flow.nodes.len() >= MOST_NODES;
            return;
        };
        if flow.edges.len() >= MOST_EDGES {
            *too_big = true;
            return;
        }
        flow.edges.push(Edge { from, to, label, stroke: Stroke::Solid, head: Tip::Arrow, tail: Tip::None });
    } else if let Some(rest) = statement.strip_prefix("state ") {
        let rest = rest.trim();
        if let Some(name) = rest.strip_suffix('{') {
            // A state that holds states: a group, and a box of its own is not made.
            let name = name.trim().trim_matches('"');
            flow.groups.push(Group { title: plain_label(name), members: Vec::new(), parent: open.last().copied() });
            open.push(flow.groups.len() - 1);
        } else if let Some((long, id)) = rest.split_once(" as ") {
            let long = long.trim().trim_matches('"').to_string();
            if let Some(at) = flow.node(id.trim(), Some((Shape::Round, long))) {
                flow.stand(at, open);
            }
        } else if let Some((id, marker)) = rest.split_once("<<") {
            let shape = if marker.starts_with("choice") { Shape::Diamond } else { Shape::Rect };
            if let Some(at) = flow.node(id.trim(), Some((shape, if shape == Shape::Diamond { String::new() } else { id.trim().to_string() }))) {
                flow.nodes[at].label = if shape == Shape::Diamond { String::new() } else { flow.nodes[at].label.clone() };
                flow.stand(at, open);
            }
        } else if let Some((id, words)) = rest.split_once(':') {
            if let Some(at) = flow.node(id.trim(), Some((Shape::Round, words.trim().to_string()))) {
                flow.stand(at, open);
            }
        } else if let Some(at) = flow.node(rest.trim_matches('"'), Some((Shape::Round, rest.trim_matches('"').to_string()))) {
            flow.stand(at, open);
        }
    } else if let Some((id, words)) = statement.split_once(':') {
        // `A : words` adds a line to what the state says.
        let id = id.trim();
        if !id.is_empty() && !id.contains(char::is_whitespace) {
            let known = flow.index.contains_key(id);
            if let Some(at) = flow.node(id, if known { None } else { Some((Shape::Round, id.to_string())) }) {
                let node = &mut flow.nodes[at];
                node.label = if node.label == plain_label(id) { plain_label(words) } else { format!("{}\n{}", node.label, plain_label(words)) };
                flow.stand(at, open);
            }
        }
    }
}

// ---- layout -----------------------------------------------------------------------------------------------------------

const PAD_X: f32 = 16.0;
const PAD_Y: f32 = 9.0;
/// What is between two boxes of a rank, and between two ranks; a line that goes through a rank keeps this much from the boxes beside it.
const NODE_GAP: f32 = 34.0;
const RANK_GAP: f32 = 52.0;
const LANE_GAP: f32 = 10.0;

/// How big a box is (width, height): its words and room round them, then what its shape needs.
fn box_size(label: &str, shape: Shape) -> (f32, f32) {
    let lines: Vec<&str> = label.split('\n').collect();
    let words = lines.iter().map(|line| text_width(line)).fold(0.0, f32::max);
    let tall = lines.len().max(1) as f32 * LINE_H;
    let (mut w, mut h) = ((words + 2.0 * PAD_X).max(48.0), (tall + 2.0 * PAD_Y).max(34.0));
    match shape {
        Shape::Rect | Shape::Round => {}
        Shape::Stadium => w += h * 0.5,
        Shape::Subroutine => w += 18.0,
        Shape::Cylinder => h += 14.0,
        Shape::Slant | Shape::Flag => w += 22.0,
        Shape::Hexagon => w += h * 0.6,
        Shape::Circle => {
            let across = ((words + 12.0).powi(2) + (tall + 6.0).powi(2)).sqrt() + 4.0;
            (w, h) = (across.max(44.0), across.max(44.0));
        }
        Shape::Diamond => {
            w = (2.0 * (words + 16.0)).max(54.0);
            h = (2.0 * (tall + 8.0)).max(44.0);
            if label.is_empty() {
                (w, h) = (30.0, 30.0);
            }
        }
        Shape::Start => (w, h) = (18.0, 18.0),
        Shape::Stop => (w, h) = (24.0, 24.0),
    }
    (w, h)
}

/// A place in a rank: a box, or the place that a line that is longer than one rank keeps for itself in a rank that it goes through.
#[derive(Clone, Debug)]
struct Vert {
    node: Option<usize>,
    rank: usize,
    /// How far the box reaches along the way the chart runs, and across it.
    main_len: f32,
    cross_len: f32,
    main: f32,
    cross: f32,
}

/// A line between two of the things that are laid out, and whether it has words: they take room between the ranks.
#[derive(Clone, Copy, Debug)]
struct Link {
    from: usize,
    to: usize,
    words: bool,
}

/// What the layers made: the places (the first are the things that were given, in their order) and the places that each line passes from the
/// thing it leaves to the thing it reaches.
struct Layers {
    verts: Vec<Vert>,
    chains: Vec<Vec<usize>>,
}

/// Things in ranks, in an order that has few crossings, each at a place. A thing is how far it reaches along the way the chart runs, and
/// across it. A line that closes a cycle is ranked the other way round, so that all the rest can go one way, and is drawn as it was.
fn layer(things: &[(f32, f32)], links: &[Link]) -> Layers {
    let count = things.len();
    // forward[e] is (low, high, back): the thing that is ranked above, the one below, and whether the line goes from the one below.
    let mut forward: Vec<Option<(usize, usize, bool)>> = vec![None; links.len()];
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (at, link) in links.iter().enumerate() {
        if link.from != link.to {
            out[link.from].push(at);
        }
    }
    let mut state = vec![0_u8; count];
    for start in 0..count {
        if state[start] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some((node, next)) = stack.last().copied() {
            if next < out[node].len() {
                stack.last_mut().expect("stack has the node").1 += 1;
                let e = out[node][next];
                let to = links[e].to;
                match state[to] {
                    0 => {
                        forward[e] = Some((node, to, false));
                        state[to] = 1;
                        stack.push((to, 0));
                    }
                    1 => forward[e] = Some((to, node, true)),
                    _ => forward[e] = Some((node, to, false)),
                }
            } else {
                state[node] = 2;
                stack.pop();
            }
        }
    }
    // Ranks: a thing is one below the lowest of those that lead to it.
    let mut rank = vec![0_usize; count];
    let mut indegree = vec![0_usize; count];
    let mut leads: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (from, to, _) in forward.iter().flatten() {
        leads[*from].push(*to);
        indegree[*to] += 1;
    }
    let mut ready: Vec<usize> = (0..count).filter(|node| indegree[*node] == 0).collect();
    let mut head = 0;
    while head < ready.len() {
        let node = ready[head];
        head += 1;
        for to in leads[node].clone() {
            rank[to] = rank[to].max(rank[node] + 1);
            indegree[to] -= 1;
            if indegree[to] == 0 {
                ready.push(to);
            }
        }
    }
    let mut verts: Vec<Vert> = things
        .iter()
        .enumerate()
        .map(|(at, (main_len, cross_len))| Vert { node: Some(at), rank: rank[at], main_len: *main_len, cross_len: *cross_len, main: 0.0, cross: 0.0 })
        .collect();
    // A line that is longer than one rank passes through a place in each rank between.
    let mut chains: Vec<Vec<usize>> = vec![Vec::new(); links.len()];
    let mut up: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    let mut down: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    for (e, way) in forward.iter().enumerate() {
        let Some((low, high, back)) = *way else { continue };
        let mut chain = vec![low];
        for between in rank[low] + 1..rank[high] {
            verts.push(Vert { node: None, rank: between, main_len: 0.0, cross_len: 6.0, main: 0.0, cross: 0.0 });
            up.push(Vec::new());
            down.push(Vec::new());
            chain.push(verts.len() - 1);
        }
        chain.push(high);
        for pair in chain.windows(2) {
            down[pair[0]].push(pair[1]);
            up[pair[1]].push(pair[0]);
        }
        if back {
            chain.reverse();
        }
        chains[e] = chain;
    }
    let ranks_total = rank.iter().copied().max().unwrap_or(0) + 1;
    let mut ranks: Vec<Vec<usize>> = vec![Vec::new(); ranks_total];
    for (at, vert) in verts.iter().enumerate() {
        ranks[vert.rank].push(at);
    }
    // The order in a rank: where the places that it is joined to are, a few times down and up.
    let mut place: Vec<f32> = vec![0.0; verts.len()];
    let settle = |ranks: &Vec<Vec<usize>>, place: &mut Vec<f32>| {
        for list in ranks {
            for (n, v) in list.iter().enumerate() {
                place[*v] = n as f32;
            }
        }
    };
    settle(&ranks, &mut place);
    for pass in 0..8 {
        let order: Vec<usize> = if pass % 2 == 0 { (1..ranks_total).collect() } else { (0..ranks_total.saturating_sub(1)).rev().collect() };
        for r in order {
            let near = if pass % 2 == 0 { &up } else { &down };
            let mut keyed: Vec<(f32, usize)> = ranks[r]
                .iter()
                .map(|v| {
                    let near = &near[*v];
                    let key = if near.is_empty() { place[*v] } else { near.iter().map(|n| place[*n]).sum::<f32>() / near.len() as f32 };
                    (key, *v)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            ranks[r] = keyed.into_iter().map(|(_, v)| v).collect();
            for (n, v) in ranks[r].iter().enumerate() {
                place[*v] = n as f32;
            }
        }
    }
    // Across the way of the chart: packed, then each place is moved towards the middle of those it is joined to, and kept off its neighbours.
    let apart = |verts: &Vec<Vert>, a: usize, b: usize| {
        let gap = if verts[a].node.is_none() || verts[b].node.is_none() { LANE_GAP } else { NODE_GAP };
        (verts[a].cross_len + verts[b].cross_len) / 2.0 + gap
    };
    for list in &ranks {
        let mut at = 0.0;
        for (n, v) in list.iter().enumerate() {
            if n > 0 {
                at += apart(&verts, list[n - 1], *v);
            }
            verts[*v].cross = at;
        }
    }
    for pass in 0..10 {
        let order: Vec<usize> = if pass % 2 == 0 { (1..ranks_total).collect() } else { (0..ranks_total.saturating_sub(1)).rev().collect() };
        for r in order {
            let near = if pass % 2 == 0 { &up } else { &down };
            let list = &ranks[r];
            let wish: Vec<f32> = list
                .iter()
                .map(|v| {
                    let near = &near[*v];
                    if near.is_empty() { verts[*v].cross } else { near.iter().map(|n| verts[*n].cross).sum::<f32>() / near.len() as f32 }
                })
                .collect();
            let mut left = wish.clone();
            for n in 1..left.len() {
                left[n] = left[n].max(left[n - 1] + apart(&verts, list[n - 1], list[n]));
            }
            let mut right = wish;
            for n in (0..right.len().saturating_sub(1)).rev() {
                right[n] = right[n].min(right[n + 1] - apart(&verts, list[n], list[n + 1]));
            }
            for (n, v) in list.iter().enumerate() {
                verts[*v].cross = (left[n] + right[n]) / 2.0;
            }
        }
    }
    // Along the way of the chart: each rank is as deep as its deepest box, with room for the words of a line between ranks.
    let labelled: Vec<bool> = (0..ranks_total)
        .map(|r| links.iter().enumerate().any(|(e, link)| link.words && chains[e].windows(2).any(|pair| verts[pair[0]].rank.min(verts[pair[1]].rank) == r)))
        .collect();
    let mut at = 0.0;
    for r in 0..ranks_total {
        let deepest = ranks[r].iter().map(|v| verts[*v].main_len).fold(0.0, f32::max);
        let centre = at + deepest / 2.0;
        for v in &ranks[r] {
            verts[*v].main = centre;
        }
        at = centre + deepest / 2.0 + RANK_GAP + if labelled[r] { 22.0 } else { 0.0 };
    }
    Layers { verts, chains }
}

/// A frame round a group: the middle of it, and how far it reaches along the way the chart runs and across it.
#[derive(Clone, Copy, Debug)]
struct Frame {
    main: f32,
    cross: f32,
    main_len: f32,
    cross_len: f32,
}

/// What the layout of a chart made: where each box is (the first places are the boxes, in their order), the places that each line passes
/// from the box it leaves to the box it reaches, and the frames of the groups.
struct Laid {
    verts: Vec<Vert>,
    routes: Vec<Option<Vec<usize>>>,
    frames: Vec<Option<Frame>>,
}

/// What stands in a group, or in the whole chart: its places and frames as they lie round the middle of it, and the room it takes.
struct Placed {
    verts: Vec<usize>,
    frames: Vec<usize>,
    main_len: f32,
    cross_len: f32,
}

/// One thing of the layout of a scope: a box, or a group that was laid out as a block.
enum Thing {
    Node(usize),
    Block(usize, Placed),
}

/// The room at the edge of a frame, and the strip at its top for the title.
const FRAME_PAD: f32 = 14.0;
const FRAME_TITLE: f32 = 20.0;

impl Flow {
    /// The boxes in ranks, the groups round them and the way of each line. A group is laid out on its own and takes the room of one box in
    /// what it stands in, so that the frames of two groups never lie on each other.
    fn lay_out(&self) -> Laid {
        let across = self.dir.across();
        let verts = self
            .nodes
            .iter()
            .enumerate()
            .map(|(at, node)| {
                let (w, h) = box_size(&node.label, node.shape);
                let (main_len, cross_len) = if across { (w, h) } else { (h, w) };
                Vert { node: Some(at), rank: 0, main_len, cross_len, main: 0.0, cross: 0.0 }
            })
            .collect();
        let mut laid = Laid { verts, routes: vec![None; self.edges.len()], frames: vec![None; self.groups.len()] };
        let owner = self.owners();
        self.place(None, &owner, &mut laid);
        laid
    }

    /// The group that each box stands in: the deepest of those that name it, and the first of two that stand side by side.
    fn owners(&self) -> Vec<Option<usize>> {
        let mut owner: Vec<Option<usize>> = vec![None; self.nodes.len()];
        for (g, group) in self.groups.iter().enumerate() {
            for member in &group.members {
                match owner[*member] {
                    None => owner[*member] = Some(g),
                    Some(held) if self.stands_in(g, held) => owner[*member] = Some(g),
                    Some(_) => {}
                }
            }
        }
        owner
    }

    /// Whether group `inner` is `outer` or stands in it, however deep.
    fn stands_in(&self, inner: usize, outer: usize) -> bool {
        let mut at = Some(inner);
        while let Some(group) = at {
            if group == outer {
                return true;
            }
            at = self.groups[group].parent;
        }
        false
    }

    /// Lays out what stands in `scope`: a group, or the whole chart when it is `None`. Its boxes and its groups (each a block, laid out
    /// first) are placed in ranks, and so are the lines between them; the places that come out are round the middle of what is laid out.
    fn place(&self, scope: Option<usize>, owner: &[Option<usize>], laid: &mut Laid) -> Option<Placed> {
        let across = self.dir.across();
        let mut things: Vec<Thing> = Vec::new();
        let mut sizes: Vec<(f32, f32)> = Vec::new();
        let mut of_node: HashMap<usize, usize> = HashMap::new();
        let mut of_group: HashMap<usize, usize> = HashMap::new();
        #[allow(clippy::needless_range_loop)]
        for n in 0..self.nodes.len() {
            if owner[n] == scope {
                of_node.insert(n, things.len());
                sizes.push((laid.verts[n].main_len, laid.verts[n].cross_len));
                things.push(Thing::Node(n));
            }
        }
        for g in 0..self.groups.len() {
            if self.groups[g].parent != scope {
                continue;
            }
            if let Some(inner) = self.place(Some(g), owner, laid) {
                of_group.insert(g, things.len());
                sizes.push((inner.main_len, inner.cross_len));
                things.push(Thing::Block(g, inner));
            }
        }
        if things.is_empty() {
            return None;
        }
        // The thing of this scope that a box is in, or is.
        let thing_of = |n: usize| -> Option<usize> {
            let mut at = owner[n];
            if at == scope {
                return of_node.get(&n).copied();
            }
            while let Some(group) = at {
                if self.groups[group].parent == scope {
                    return of_group.get(&group).copied();
                }
                at = self.groups[group].parent;
            }
            None
        };
        let mut links: Vec<Link> = Vec::new();
        let mut linked: Vec<usize> = Vec::new();
        for (e, edge) in self.edges.iter().enumerate() {
            if edge.from == edge.to {
                continue;
            }
            if let (Some(from), Some(to)) = (thing_of(edge.from), thing_of(edge.to))
                && from != to
            {
                links.push(Link { from, to, words: !edge.label.is_empty() });
                linked.push(e);
            }
        }
        let layers = layer(&sizes, &links);

        // Where the things went; a block takes the places and frames of its group with it. The strip for the title is at the top of the
        // picture, so the inside of a block lies a little below its middle.
        let strip = FRAME_TITLE / 2.0;
        let (down_main, down_cross) = match self.dir {
            Dir::Down => (strip, 0.0),
            Dir::Up => (-strip, 0.0),
            Dir::Right | Dir::Left => (0.0, strip),
        };
        let mut mine: Vec<usize> = Vec::new();
        let mut frames: Vec<usize> = Vec::new();
        for (t, thing) in things.iter().enumerate() {
            let (main, cross) = (layers.verts[t].main, layers.verts[t].cross);
            match thing {
                Thing::Node(n) => {
                    laid.verts[*n].main = main;
                    laid.verts[*n].cross = cross;
                    mine.push(*n);
                }
                Thing::Block(g, inner) => {
                    for v in &inner.verts {
                        laid.verts[*v].main += main + down_main;
                        laid.verts[*v].cross += cross + down_cross;
                    }
                    for f in &inner.frames {
                        if let Some(frame) = laid.frames[*f].as_mut() {
                            frame.main += main + down_main;
                            frame.cross += cross + down_cross;
                        }
                    }
                    laid.frames[*g] = Some(Frame { main, cross, main_len: inner.main_len, cross_len: inner.cross_len });
                    mine.extend(&inner.verts);
                    frames.extend(&inner.frames);
                    frames.push(*g);
                }
            }
        }
        for (k, e) in linked.iter().enumerate() {
            let edge = &self.edges[*e];
            let chain = &layers.chains[k];
            let mut route = vec![edge.from];
            for v in &chain[1..chain.len() - 1] {
                laid.verts.push(Vert { node: None, rank: 0, main_len: 0.0, cross_len: 6.0, main: layers.verts[*v].main, cross: layers.verts[*v].cross });
                route.push(laid.verts.len() - 1);
                mine.push(laid.verts.len() - 1);
            }
            route.push(edge.to);
            laid.routes[*e] = Some(route);
        }

        // The room that all of it takes, and the middle of that, which is where it is moved to.
        let (mut m0, mut m1, mut c0, mut c1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for v in &mine {
            let vert = &laid.verts[*v];
            m0 = m0.min(vert.main - vert.main_len / 2.0);
            m1 = m1.max(vert.main + vert.main_len / 2.0);
            c0 = c0.min(vert.cross - vert.cross_len / 2.0);
            c1 = c1.max(vert.cross + vert.cross_len / 2.0);
        }
        for f in &frames {
            if let Some(frame) = &laid.frames[*f] {
                m0 = m0.min(frame.main - frame.main_len / 2.0);
                m1 = m1.max(frame.main + frame.main_len / 2.0);
                c0 = c0.min(frame.cross - frame.cross_len / 2.0);
                c1 = c1.max(frame.cross + frame.cross_len / 2.0);
            }
        }
        let (mid_main, mid_cross) = ((m0 + m1) / 2.0, (c0 + c1) / 2.0);
        for v in &mine {
            laid.verts[*v].main -= mid_main;
            laid.verts[*v].cross -= mid_cross;
        }
        for f in &frames {
            if let Some(frame) = laid.frames[*f].as_mut() {
                frame.main -= mid_main;
                frame.cross -= mid_cross;
            }
        }
        let (content_main, content_cross) = (m1 - m0, c1 - c0);
        let Some(group) = scope else {
            return Some(Placed { verts: mine, frames, main_len: content_main, cross_len: content_cross });
        };
        // A group is its inside, room round it, the strip for its title, and at least as wide as the title.
        let title = text_width(self.groups[group].title.lines().next().unwrap_or_default()) + 24.0;
        let (inside_w, inside_h) = if across { (content_main, content_cross) } else { (content_cross, content_main) };
        let (width, height) = ((inside_w + 2.0 * FRAME_PAD).max(title), inside_h + 2.0 * FRAME_PAD + FRAME_TITLE);
        let (main_len, cross_len) = if across { (width, height) } else { (height, width) };
        Some(Placed { verts: mine, frames, main_len, cross_len })
    }
}

/// A point of a flowchart, from the two ways of its layout: where along the chart and where across it.
fn point(dir: Dir, main: f32, cross: f32, main_total: f32) -> (f32, f32) {
    match dir {
        Dir::Down => (cross, main),
        Dir::Up => (cross, main_total - main),
        Dir::Right => (main, cross),
        Dir::Left => (main_total - main, cross),
    }
}

impl Flow {
    /// The picture: boxes, groups, lines and their words.
    fn draw(&self, colors: &Colors, kind: &'static str) -> Drawing {
        let laid = self.lay_out();
        let dir = self.dir;
        let across = dir.across();
        let main_total = laid.verts.iter().map(|v| v.main + v.main_len / 2.0).fold(0.0, f32::max);
        // Where each box is, as the middle of it and its size.
        let mut at: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(self.nodes.len());
        for (n, node) in self.nodes.iter().enumerate() {
            let vert = &laid.verts[n];
            let (x, y) = point(dir, vert.main, vert.cross, main_total);
            let (w, h) = box_size(&node.label, node.shape);
            at.push((x, y, w, h));
        }
        let mut frames: Vec<(usize, (f32, f32, f32, f32))> = Vec::new();
        for (g, frame) in laid.frames.iter().enumerate() {
            let Some(frame) = frame else { continue };
            let (x, y) = point(dir, frame.main, frame.cross, main_total);
            let (w, h) = if across { (frame.main_len, frame.cross_len) } else { (frame.cross_len, frame.main_len) };
            frames.push((g, (x - w / 2.0, y - h / 2.0, w, h)));
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for vert in &laid.verts {
            let (x, y) = point(dir, vert.main, vert.cross, main_total);
            let (w, h) = if across { (vert.main_len, vert.cross_len) } else { (vert.cross_len, vert.main_len) };
            min_x = min_x.min(x - w / 2.0);
            max_x = max_x.max(x + w / 2.0);
            min_y = min_y.min(y - h / 2.0);
            max_y = max_y.max(y + h / 2.0);
        }
        for (_, (x, y, w, h)) in &frames {
            min_x = min_x.min(*x);
            max_x = max_x.max(x + w);
            min_y = min_y.min(*y);
            max_y = max_y.max(y + h);
        }
        // A line that loops on a box leaves room at the side.
        let side = self.edges.iter().any(|edge| edge.from == edge.to);
        let (shift_x, shift_y) = (MARGIN - min_x, MARGIN - min_y);
        let width = max_x - min_x + 2.0 * MARGIN + if side { 56.0 } else { 0.0 };
        let height = max_y - min_y + 2.0 * MARGIN;
        let shift = |p: (f32, f32)| (p.0 + shift_x, p.1 + shift_y);

        let mut svg = svg_head(width, height, colors);
        for (g, (x, y, w, h)) in &frames {
            let (x, y) = shift((*x, *y));
            let _ = write!(svg, r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="8" fill="{}" stroke="{}" stroke-opacity="0.5"/>"#, colors.frame, colors.stroke);
            let _ = write!(svg, r#"<text x="{:.1}" y="{:.1}" fill="{}" font-weight="600">{}</text>"#, x + 10.0, y + 15.0, colors.dim, escape(self.groups[*g].title.lines().next().unwrap_or_default()));
        }
        // Lines, then the words of the lines on top of them, then the boxes.
        let mut labels = String::new();
        let mut lanes: HashMap<(usize, usize), usize> = HashMap::new();
        // How many lines go between the same two boxes, and whether any of them has words: those are kept further apart.
        let mut sharing: HashMap<(usize, usize), (usize, bool)> = HashMap::new();
        for edge in &self.edges {
            let seen = sharing.entry((edge.from.min(edge.to), edge.from.max(edge.to))).or_default();
            seen.0 += 1;
            seen.1 |= !edge.label.is_empty();
        }
        for (e, edge) in self.edges.iter().enumerate() {
            if edge.stroke == Stroke::Hidden {
                continue;
            }
            let pair = (edge.from.min(edge.to), edge.from.max(edge.to));
            let (spread, lane) = {
                let seen = lanes.entry(pair).or_default();
                let n = *seen;
                *seen += 1;
                let (count, words) = sharing[&pair];
                let spread = n as f32 - (count as f32 - 1.0) / 2.0;
                (spread, spread * if words { LANE_GAP * 2.4 } else { LANE_GAP })
            };
            let (stroke_width, dash) = match edge.stroke {
                Stroke::Thick => (3.0, ""),
                Stroke::Dotted => (1.5, r#" stroke-dasharray="4 4""#),
                _ => (1.5, ""),
            };
            let marker = |tip: Tip, start: bool| match (tip, start) {
                (Tip::Arrow, false) => r#" marker-end="url(#arrow)""#,
                (Tip::Arrow, true) => r#" marker-start="url(#arrow-back)""#,
                (Tip::Cross, false) => r#" marker-end="url(#cross)""#,
                (Tip::Cross, true) => r#" marker-start="url(#cross)""#,
                (Tip::Dot, false) => r#" marker-end="url(#dot)""#,
                (Tip::Dot, true) => r#" marker-start="url(#dot)""#,
                (Tip::None, _) => "",
            };
            let style = format!(r#"fill="none" stroke="{}" stroke-width="{stroke_width}"{dash}{}{}"#, colors.line, marker(edge.head, false), marker(edge.tail, true));
            let from = at[edge.from];
            if edge.from == edge.to {
                let (x, y) = shift((from.0 + from.2 / 2.0, from.1));
                let _ = write!(svg, r#"<path d="M{x:.1},{:.1} C{:.1},{:.1} {:.1},{:.1} {x:.1},{:.1}" {style}/>"#, y - 8.0, x + 36.0, y - 26.0, x + 36.0, y + 26.0, y + 8.0);
                if !edge.label.is_empty() {
                    edge_label(&mut labels, &edge.label, (x + 42.0 + text_width(edge.label.lines().next().unwrap_or_default()) / 2.0, y), colors, false);
                }
                continue;
            }
            // The places the line passes, from the box it leaves to the box it reaches.
            let Some(verts) = &laid.routes[e] else { continue };
            let mut points: Vec<(f32, f32)> = Vec::new();
            for (n, v) in verts.iter().enumerate() {
                let vert = &laid.verts[*v];
                let end = n == 0 || n + 1 == verts.len();
                // A box is left from the side that faces the next place and entered from the side that faces the last.
                let main = if end && vert.node.is_some() {
                    let other = &laid.verts[if n == 0 { verts[1] } else { verts[n - 1] }];
                    vert.main + if other.main >= vert.main { 1.0 } else { -1.0 } * vert.main_len / 2.0
                } else {
                    vert.main
                };
                points.push(shift(point(dir, main, if end { vert.cross + lane } else { vert.cross }, main_total)));
            }
            let mut path = format!("M{:.1},{:.1}", points[0].0, points[0].1);
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if across {
                    let mid = (a.0 + b.0) / 2.0;
                    let _ = write!(path, " C{mid:.1},{:.1} {mid:.1},{:.1} {:.1},{:.1}", a.1, b.1, b.0, b.1);
                } else {
                    let mid = (a.1 + b.1) / 2.0;
                    let _ = write!(path, " C{:.1},{mid:.1} {:.1},{mid:.1} {:.1},{:.1}", a.0, b.0, b.0, b.1);
                }
            }
            let _ = write!(svg, r#"<path d="{path}" {style}/>"#);
            if !edge.label.is_empty() {
                // Words of lines that share their boxes sit at different heights of the lines, the same way for both ways of the pair.
                let middle = if points.len() >= 3 {
                    points[points.len() / 2]
                } else {
                    let t = (0.5 + spread * 0.3).clamp(0.25, 0.75);
                    curve_point(points[0], points[1], across, if edge.from <= edge.to { t } else { 1.0 - t })
                };
                edge_label(&mut labels, &edge.label, middle, colors, false);
            }
        }
        svg.push_str(&labels);
        for (n, node) in self.nodes.iter().enumerate() {
            let (x, y, w, h) = at[n];
            let (x, y) = shift((x, y));
            node_svg(&mut svg, node, (x, y, w, h), colors);
        }
        svg.push_str("</svg>");
        Drawing { svg, kind, nodes: self.nodes.len(), edges: self.edges.len() }
    }
}

/// The point at `t` (0 to 1) of the curve that joins two places, as the path of a line is drawn between them.
fn curve_point(a: (f32, f32), b: (f32, f32), across: bool, t: f32) -> (f32, f32) {
    let (p1, p2) = if across { (((a.0 + b.0) / 2.0, a.1), ((a.0 + b.0) / 2.0, b.1)) } else { ((a.0, (a.1 + b.1) / 2.0), (b.0, (a.1 + b.1) / 2.0)) };
    let u = 1.0 - t;
    let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
    (mix(a.0, p1.0, p2.0, b.0), mix(a.1, p1.1, p2.1, b.1))
}

/// The words of a line, set on a patch of the ground so that the line goes behind them.
fn edge_label(out: &mut String, label: &str, (x, y): (f32, f32), colors: &Colors, quiet: bool) {
    let lines = label.split('\n').count() as f32;
    let words = label.split('\n').map(text_width).fold(0.0, f32::max);
    let (w, h) = (words + 12.0, lines * LINE_H + 4.0);
    let _ = write!(out, r#"<rect x="{:.1}" y="{:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="{}" fill-opacity="0.92"/>"#, x - w / 2.0, y - h / 2.0, colors.ground);
    svg_lines(out, label, x, y, if quiet { &colors.dim } else { &colors.text }, "middle", false);
}

/// One box as SVG: its shape in the colours of its dress or of the theme, and its words.
fn node_svg(out: &mut String, node: &Node, (x, y, w, h): (f32, f32, f32, f32), colors: &Colors) {
    let fill = node.dress.fill.as_deref().unwrap_or(&colors.fill);
    let stroke = node.dress.stroke.as_deref().unwrap_or(&colors.stroke);
    let ink = node.dress.ink.as_deref().unwrap_or(&colors.text);
    let (left, top) = (x - w / 2.0, y - h / 2.0);
    let paint = format!(r#"fill="{fill}" stroke="{stroke}" stroke-width="1.4""#);
    match node.shape {
        Shape::Rect => {
            let _ = write!(out, r#"<rect x="{left:.1}" y="{top:.1}" width="{w:.1}" height="{h:.1}" rx="4" {paint}/>"#);
        }
        Shape::Round => {
            let _ = write!(out, r#"<rect x="{left:.1}" y="{top:.1}" width="{w:.1}" height="{h:.1}" rx="{:.1}" {paint}/>"#, (h / 2.0).min(12.0));
        }
        Shape::Stadium => {
            let _ = write!(out, r#"<rect x="{left:.1}" y="{top:.1}" width="{w:.1}" height="{h:.1}" rx="{:.1}" {paint}/>"#, h / 2.0);
        }
        Shape::Subroutine => {
            let _ = write!(out, r#"<rect x="{left:.1}" y="{top:.1}" width="{w:.1}" height="{h:.1}" rx="3" {paint}/>"#);
            let _ = write!(out, r#"<path d="M{:.1},{top:.1} V{:.1} M{:.1},{top:.1} V{:.1}" fill="none" stroke="{stroke}" stroke-width="1.4"/>"#, left + 8.0, top + h, left + w - 8.0, top + h);
        }
        Shape::Cylinder => {
            let ry = 7.0;
            let _ = write!(
                out,
                r#"<path d="M{left:.1},{:.1} V{:.1} A{:.1},{ry} 0 0 0 {:.1},{:.1} V{:.1} A{:.1},{ry} 0 0 0 {left:.1},{:.1} Z" {paint}/>"#,
                top + ry,
                top + h - ry,
                w / 2.0,
                left + w,
                top + h - ry,
                top + ry,
                w / 2.0,
                top + ry
            );
            let _ = write!(out, r#"<path d="M{left:.1},{:.1} A{:.1},{ry} 0 0 0 {:.1},{:.1}" fill="none" stroke="{stroke}" stroke-width="1.4"/>"#, top + ry, w / 2.0, left + w, top + ry);
        }
        Shape::Circle => {
            let _ = write!(out, r#"<circle cx="{x:.1}" cy="{y:.1}" r="{:.1}" {paint}/>"#, w / 2.0);
        }
        Shape::Diamond => {
            let _ = write!(out, r#"<polygon points="{x:.1},{top:.1} {:.1},{y:.1} {x:.1},{:.1} {left:.1},{y:.1}" {paint}/>"#, left + w, top + h);
        }
        Shape::Hexagon => {
            let off = h * 0.28;
            let _ = write!(
                out,
                r#"<polygon points="{:.1},{top:.1} {:.1},{top:.1} {:.1},{y:.1} {:.1},{:.1} {:.1},{:.1} {left:.1},{y:.1}" {paint}/>"#,
                left + off,
                left + w - off,
                left + w,
                left + w - off,
                top + h,
                left + off,
                top + h
            );
        }
        Shape::Slant => {
            let _ = write!(out, r#"<polygon points="{:.1},{top:.1} {:.1},{top:.1} {:.1},{:.1} {left:.1},{:.1}" {paint}/>"#, left + 12.0, left + w, left + w - 12.0, top + h, top + h);
        }
        Shape::Flag => {
            let _ = write!(out, r#"<polygon points="{left:.1},{top:.1} {:.1},{top:.1} {:.1},{:.1} {left:.1},{:.1} {:.1},{y:.1}" {paint}/>"#, left + w, left + w, top + h, top + h, left + 12.0);
        }
        Shape::Start => {
            let _ = write!(out, r#"<circle cx="{x:.1}" cy="{y:.1}" r="9" fill="{}" stroke="{}" stroke-width="1.4"/>"#, colors.text, colors.text);
        }
        Shape::Stop => {
            let _ = write!(out, r#"<circle cx="{x:.1}" cy="{y:.1}" r="11" fill="{}" stroke="{}" stroke-width="1.4"/>"#, colors.ground, colors.text);
            let _ = write!(out, r#"<circle cx="{x:.1}" cy="{y:.1}" r="6" fill="{}"/>"#, colors.text);
        }
    }
    if !matches!(node.shape, Shape::Start | Shape::Stop) && !node.label.is_empty() {
        svg_lines(out, &node.label, x, y, ink, "middle", false);
    }
}

// ---- sequence diagrams ------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Actor {
    id: String,
    label: String,
}

#[derive(Clone, Debug)]
enum Happening {
    Message { from: usize, to: usize, text: String, dashed: bool, tip: Tip, open: bool, on: Option<bool> },
    Note { spans: (usize, usize), text: String, side: Side },
    Activate(usize),
    Deactivate(usize),
    Begin { kind: String, text: String },
    Else { text: String },
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Over,
    Left,
    Right,
}

/// The index of the person called `id`, made if there is not one yet.
fn actor(actors: &mut Vec<Actor>, id: &str, label: Option<&str>) -> Option<usize> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    match actors.iter().position(|actor| actor.id == id) {
        Some(at) => {
            if let Some(label) = label {
                actors[at].label = plain_label(label);
            }
            Some(at)
        }
        None if actors.len() < MOST_ACTORS => {
            actors.push(Actor { id: id.to_string(), label: plain_label(label.unwrap_or(id)) });
            Some(actors.len() - 1)
        }
        None => None,
    }
}

/// The arrows of a sequence diagram, longest first so that `-->>` is not read as `-->`: how each is drawn.
const ARROWS: [(&str, bool, Tip, bool); 8] = [
    ("-->>", true, Tip::Arrow, false),
    ("->>", false, Tip::Arrow, false),
    ("--)", true, Tip::Arrow, true),
    ("-)", false, Tip::Arrow, true),
    ("--x", true, Tip::Cross, false),
    ("-x", false, Tip::Cross, false),
    ("-->", true, Tip::None, false),
    ("->", false, Tip::None, false),
];

/// A sequence diagram: who is in it, what they say to each other, and how they are framed.
fn sequence(lines: &[String], colors: &Colors) -> Result<Drawing, Failure> {
    let mut actors: Vec<Actor> = Vec::new();
    let mut events: Vec<Happening> = Vec::new();
    let mut numbered = false;
    for line in lines {
        if events.len() >= MOST_EVENTS {
            return Err(Failure::TooBig);
        }
        let word = line.split_whitespace().next().unwrap_or_default();
        let rest = line[word.len()..].trim();
        match word {
            "participant" | "actor" => {
                let (id, label) = match rest.split_once(" as ") {
                    Some((id, label)) => (id.trim(), Some(label.trim())),
                    None => (rest, None),
                };
                actor(&mut actors, id, label);
            }
            "autonumber" => numbered = true,
            "title" | "box" | "link" | "links" | "create" | "destroy" | "accTitle" | "accDescr" => {}
            "activate" | "deactivate" => {
                if let Some(who) = actor(&mut actors, rest, None) {
                    events.push(if word == "activate" { Happening::Activate(who) } else { Happening::Deactivate(who) });
                }
            }
            "loop" | "alt" | "opt" | "par" | "critical" | "break" | "rect" => events.push(Happening::Begin { kind: word.to_string(), text: speech(rest) }),
            "else" | "and" | "option" => events.push(Happening::Else { text: speech(rest) }),
            "end" => events.push(Happening::End),
            "Note" | "note" => {
                let Some((head, text)) = rest.split_once(':') else { continue };
                let lower = head.to_ascii_lowercase();
                let (side, names) = if let Some(names) = lower.strip_prefix("over ") {
                    (Side::Over, head[head.len() - names.len()..].to_string())
                } else if let Some(names) = lower.strip_prefix("left of ") {
                    (Side::Left, head[head.len() - names.len()..].to_string())
                } else if let Some(names) = lower.strip_prefix("right of ") {
                    (Side::Right, head[head.len() - names.len()..].to_string())
                } else {
                    continue;
                };
                let mut parts = names.split(',');
                let first = parts.next().and_then(|name| actor(&mut actors, name, None));
                let second = parts.next().and_then(|name| actor(&mut actors, name, None));
                if let Some(first) = first {
                    events.push(Happening::Note { spans: (first, second.unwrap_or(first)), text: speech(text), side });
                }
            }
            _ => {
                // `A->>B: words`, with `+` or `-` after the arrow to start or end an activation of B.
                let Some((head, text)) = line.split_once(':').map(|(a, b)| (a, b.trim())).or(Some((line.as_str(), ""))) else { continue };
                let found = ARROWS.iter().find_map(|(arrow, dashed, tip, open)| head.find(arrow).map(|at| (at, *arrow, *dashed, *tip, *open)));
                let Some((at, arrow, dashed, tip, open)) = found else { continue };
                let (from, to) = (head[..at].trim(), head[at + arrow.len()..].trim());
                let (to, on) = match to.chars().next() {
                    Some('+') => (to[1..].trim(), Some(true)),
                    Some('-') => (to[1..].trim(), Some(false)),
                    _ => (to, None),
                };
                let (Some(from), Some(to)) = (actor(&mut actors, from, None), actor(&mut actors, to, None)) else { continue };
                events.push(Happening::Message { from, to, text: speech(text), dashed, tip, open, on });
            }
        }
    }
    if actors.is_empty() {
        return Err(Failure::Empty);
    }
    let messages = events.iter().filter(|event| matches!(event, Happening::Message { .. })).count();

    // How far apart the lifelines are: the boxes of the people, and room for the words that go between two of them.
    let widths: Vec<f32> = actors.iter().map(|actor| actor.label.split('\n').map(text_width).fold(0.0, f32::max).max(54.0) + 32.0).collect();
    let mut gaps: Vec<f32> = (0..actors.len().saturating_sub(1)).map(|n| ((widths[n] + widths[n + 1]) / 2.0 + 26.0).max(130.0)).collect();
    let mut tail = 0.0_f32;
    let mut needs: Vec<(usize, usize, f32)> = Vec::new();
    for event in &events {
        match event {
            Happening::Message { from, to, text, .. } => {
                let words = text.split('\n').map(text_width).fold(0.0, f32::max);
                if from == to {
                    if *from + 1 < actors.len() {
                        needs.push((*from, *from + 1, words + 60.0));
                    } else {
                        tail = tail.max(words + 60.0);
                    }
                } else {
                    needs.push((*from.min(to), *from.max(to), words + 36.0));
                }
            }
            Happening::Note { spans: (a, b), text, side } => {
                let words = text.split('\n').map(text_width).fold(0.0, f32::max) + 24.0;
                match side {
                    Side::Over if a != b => needs.push((*a.min(b), *a.max(b), words + 8.0)),
                    Side::Over => {
                        if *a > 0 {
                            needs.push((*a - 1, *a, words / 2.0 + widths[*a - 1] / 2.0 + 12.0));
                        }
                        if *a + 1 < actors.len() {
                            needs.push((*a, *a + 1, words / 2.0 + widths[*a + 1] / 2.0 + 12.0));
                        }
                    }
                    Side::Right if *a + 1 < actors.len() => needs.push((*a, *a + 1, words + 24.0)),
                    Side::Right => tail = tail.max(words + 24.0),
                    Side::Left if *a > 0 => needs.push((*a - 1, *a, words + 24.0)),
                    Side::Left => {}
                }
            }
            _ => {}
        }
    }
    needs.sort_by_key(|(from, to, _)| to - from);
    for (from, to, need) in needs {
        let have: f32 = gaps[from..to].iter().sum();
        if have < need {
            let more = (need - have) / (to - from) as f32;
            for gap in &mut gaps[from..to] {
                *gap += more;
            }
        }
    }
    let left_room = events
        .iter()
        .filter_map(|event| match event {
            Happening::Note { spans: (a, _), text, side: Side::Left } if *a == 0 => Some(text.split('\n').map(text_width).fold(0.0, f32::max) + 48.0),
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    let mut centre: Vec<f32> = Vec::with_capacity(actors.len());
    let mut x = MARGIN + (widths[0] / 2.0).max(left_room);
    for (n, _) in actors.iter().enumerate() {
        centre.push(x);
        if n < gaps.len() {
            x += gaps[n];
        }
    }
    let box_h = |label: &str| label.split('\n').count().max(1) as f32 * LINE_H + 18.0;
    let head_h = actors.iter().map(|actor| box_h(&actor.label)).fold(34.0, f32::max);

    // Down the page.
    struct Frame {
        kind: String,
        text: String,
        top: f32,
        left: f32,
        right: f32,
        splits: Vec<(f32, String)>,
    }
    let mut body = String::new();
    let mut frames_svg = String::new();
    let mut bars_svg = String::new();
    let mut y = MARGIN + head_h + 26.0;
    let mut open: Vec<Frame> = Vec::new();
    let mut bars: Vec<Vec<f32>> = vec![Vec::new(); actors.len()];
    let mut number = 0;
    // What goes on inside a frame makes the room of the frame that it is in; a frame that ends makes room in the one around it.
    let stretch = |open: &mut Vec<Frame>, a: f32, b: f32| {
        if let Some(frame) = open.last_mut() {
            frame.left = frame.left.min(a);
            frame.right = frame.right.max(b);
        }
    };
    // Where the edge of the bars on a lifeline is, on the side that a message comes from or goes to.
    let edge_of = |bars: &[Vec<f32>], who: usize, right: bool| -> f32 {
        match bars[who].len() {
            0 => 0.0,
            n if right => 4.0 + 4.0 * (n - 1) as f32,
            _ => -4.0,
        }
    };
    let bar = |bars_svg: &mut String, depth: usize, from: f32, to: f32, centre: f32| {
        let _ = write!(bars_svg, r#"<rect x="{:.1}" y="{from:.1}" width="8" height="{:.1}" fill="{}" stroke="{}" stroke-width="1.2"/>"#, centre - 4.0 + depth as f32 * 4.0, (to - from).max(4.0), colors.fill, colors.stroke);
    };
    for event in &events {
        match event {
            Happening::Message { from, to, text, dashed, tip, open: open_head, on } => {
                number += 1;
                let text = if numbered { format!("{number}. {text}") } else { text.clone() };
                let lines = text.split('\n').count().max(1) as f32;
                let (a, b) = (centre[*from], centre[*to]);
                let dash = if *dashed { r#" stroke-dasharray="5 4""# } else { "" };
                let end = match (tip, open_head) {
                    (Tip::Cross, _) => r#" marker-end="url(#cross)""#,
                    (Tip::Arrow, true) => r#" marker-end="url(#open)""#,
                    (Tip::Arrow, false) => r#" marker-end="url(#arrow)""#,
                    _ => "",
                };
                if from == to {
                    let line_y = y + lines * LINE_H + 4.0;
                    if !text.is_empty() {
                        svg_lines(&mut body, &text, a + 12.0 + text.split('\n').map(text_width).fold(0.0, f32::max) / 2.0, y + (lines * LINE_H) / 2.0 - 2.0, &colors.text, "middle", false);
                    }
                    let _ = write!(body, r#"<path d="M{a:.1},{line_y:.1} C{:.1},{line_y:.1} {:.1},{:.1} {a:.1},{:.1}" fill="none" stroke="{}" stroke-width="1.5"{dash}{end}/>"#, a + 46.0, a + 46.0, line_y + 22.0, line_y + 22.0, colors.line);
                    stretch(&mut open, a - 6.0, a + 52.0 + text.split('\n').map(text_width).fold(0.0, f32::max));
                    y += lines * LINE_H + 38.0;
                } else {
                    let line_y = y + lines * LINE_H + 6.0;
                    if !text.is_empty() {
                        svg_lines(&mut body, &text, (a + b) / 2.0, y + (lines * LINE_H) / 2.0 - 1.0, &colors.text, "middle", false);
                    }
                    if *on == Some(true) {
                        bars[*to].push(line_y);
                    }
                    let rightwards = b > a;
                    let (a_end, b_end) = (a + edge_of(&bars, *from, rightwards), b + edge_of(&bars, *to, !rightwards));
                    let _ = write!(body, r#"<path d="M{a_end:.1},{line_y:.1} L{b_end:.1},{line_y:.1}" fill="none" stroke="{}" stroke-width="1.5"{dash}{end}/>"#, colors.line);
                    stretch(&mut open, a.min(b) - 6.0, a.max(b) + 6.0);
                    if *on == Some(false)
                        && let Some(from_y) = bars[*from].pop()
                    {
                        bar(&mut bars_svg, bars[*from].len(), from_y, line_y, centre[*from]);
                    }
                    y += lines * LINE_H + 22.0;
                }
            }
            Happening::Note { spans: (a, b), text, side } => {
                let lines = text.split('\n').count().max(1) as f32;
                let words = text.split('\n').map(text_width).fold(0.0, f32::max) + 24.0;
                let (left, width) = match side {
                    Side::Over if a != b => (centre[*a.min(b)] - 12.0, (centre[*a.max(b)] - centre[*a.min(b)]) + 24.0),
                    Side::Over => (centre[*a] - words / 2.0, words),
                    Side::Right => (centre[*a] + 12.0, words),
                    Side::Left => (centre[*a] - 12.0 - words, words),
                };
                let height = lines * LINE_H + 12.0;
                let _ = write!(body, r#"<rect x="{left:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" rx="3" fill="{}" stroke="{}" stroke-opacity="0.6"/>"#, colors.frame, colors.stroke);
                svg_lines(&mut body, text, left + width / 2.0, y + height / 2.0, &colors.dim, "middle", false);
                stretch(&mut open, left - 4.0, left + width + 4.0);
                y += height + 14.0;
            }
            Happening::Activate(who) => bars[*who].push(y),
            Happening::Deactivate(who) => {
                if let Some(from_y) = bars[*who].pop() {
                    bar(&mut bars_svg, bars[*who].len(), from_y, y - 6.0, centre[*who]);
                }
            }
            Happening::Begin { kind, text } => {
                open.push(Frame { kind: kind.clone(), text: text.clone(), top: y, left: f32::MAX, right: f32::MIN, splits: Vec::new() });
                y += 28.0;
            }
            Happening::Else { text } => {
                if let Some(frame) = open.last_mut() {
                    frame.splits.push((y, text.clone()));
                    y += 24.0;
                }
            }
            Happening::End => {
                if let Some(frame) = open.pop() {
                    let tab = text_width(&frame.kind) + 16.0;
                    let (left, right) = if frame.left > frame.right { (centre[0] - 20.0, centre[centre.len() - 1] + 20.0) } else { (frame.left - 14.0, frame.right + 14.0) };
                    let right = right.max(left + tab + 16.0 + text_width(frame.text.lines().next().unwrap_or_default()) + 16.0);
                    stretch(&mut open, left - 8.0, right + 8.0);
                    let bottom = y + 2.0;
                    let _ = write!(frames_svg, r#"<rect x="{left:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="4" fill="{}" fill-opacity="0.45" stroke="{}" stroke-opacity="0.7"/>"#, frame.top, right - left, bottom - frame.top, colors.frame, colors.stroke);
                    let _ = write!(frames_svg, r#"<path d="M{left:.1},{:.1} h{tab:.1} v14 l-6,6 h-{:.1} z" fill="{}" stroke="{}" stroke-opacity="0.7"/>"#, frame.top, tab - 6.0, colors.fill, colors.stroke);
                    let _ = write!(frames_svg, r#"<text x="{:.1}" y="{:.1}" fill="{}" font-weight="600">{}</text>"#, left + 8.0, frame.top + 14.0, colors.text, escape(&frame.kind));
                    if !frame.text.is_empty() {
                        let _ = write!(frames_svg, r#"<text x="{:.1}" y="{:.1}" fill="{}">[{}]</text>"#, left + tab + 8.0, frame.top + 14.0, colors.dim, escape(frame.text.lines().next().unwrap_or_default()));
                    }
                    for (at, words) in &frame.splits {
                        let _ = write!(frames_svg, r#"<path d="M{left:.1},{at:.1} H{right:.1}" stroke="{}" stroke-opacity="0.7" stroke-dasharray="6 4" fill="none"/>"#, colors.stroke);
                        if !words.is_empty() {
                            let _ = write!(frames_svg, r#"<text x="{:.1}" y="{:.1}" fill="{}">[{}]</text>"#, left + 8.0, at + 15.0, colors.dim, escape(words.lines().next().unwrap_or_default()));
                        }
                    }
                    y += 14.0;
                }
            }
        }
    }
    // What was never closed is closed where the diagram ends.
    for who in 0..actors.len() {
        while let Some(from_y) = bars[who].pop() {
            bar(&mut bars_svg, bars[who].len(), from_y, y - 6.0, centre[who]);
        }
    }
    let foot_y = y + 10.0;
    let width = (centre[centre.len() - 1] + widths[widths.len() - 1] / 2.0 + MARGIN).max(centre[centre.len() - 1] + tail + MARGIN);
    let height = foot_y + head_h + MARGIN;
    let mut svg = svg_head(width, height, colors);
    for (who, x) in centre.iter().enumerate() {
        let _ = write!(svg, r#"<path d="M{x:.1},{:.1} V{foot_y:.1}" stroke="{}" stroke-opacity="0.55" stroke-dasharray="5 5" fill="none"/>"#, MARGIN + head_h, colors.line);
        for top in [MARGIN, foot_y] {
            let w = widths[who];
            let _ = write!(svg, r#"<rect x="{:.1}" y="{top:.1}" width="{w:.1}" height="{head_h:.1}" rx="5" fill="{}" stroke="{}" stroke-width="1.4"/>"#, x - w / 2.0, colors.fill, colors.stroke);
            svg_lines(&mut svg, &actors[who].label, *x, top + head_h / 2.0, &colors.text, "middle", true);
        }
    }
    svg.push_str(&frames_svg);
    svg.push_str(&bars_svg);
    svg.push_str(&body);
    svg.push_str("</svg>");
    Ok(Drawing { svg, kind: "sequence diagram", nodes: actors.len(), edges: messages })
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod linear_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn colours() -> Colors {
        let hex = |text: &str| text.to_string();
        Colors { text: hex("#e6e6e6"), dim: hex("#999999"), line: hex("#aaaaaa"), fill: hex("#223344"), stroke: hex("#5588cc"), ground: hex("#101010"), frame: hex("#1a2433") }
    }

    fn drawn(source: &str) -> Drawing {
        draw(source, &colours()).unwrap_or_else(|why| panic!("{why:?} for\n{source}"))
    }

    /// The size that a drawing says it is, from the root of its SVG.
    fn size_of(drawing: &Drawing) -> (f32, f32) {
        let number = |name: &str| -> f32 {
            let at = drawing.svg.find(&format!(" {name}=\"")).expect("the root has a size") + name.len() + 3;
            drawing.svg[at..].split('"').next().and_then(|text| text.parse().ok()).expect("a number")
        };
        (number("width"), number("height"))
    }

    /// Whether the SVG is made of tags that open and close in order: what a parser needs of it.
    fn balanced(svg: &str) -> bool {
        let mut stack: Vec<String> = Vec::new();
        let mut rest = svg;
        while let Some(start) = rest.find('<') {
            let Some(end) = rest[start..].find('>') else { return false };
            let tag = &rest[start + 1..start + end];
            rest = &rest[start + end + 1..];
            if tag.starts_with('?') || tag.starts_with('!') || tag.ends_with('/') {
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                if stack.pop().as_deref() != Some(name.trim()) {
                    return false;
                }
            } else {
                stack.push(tag.split_whitespace().next().unwrap_or_default().to_string());
            }
        }
        stack.is_empty()
    }

    #[test]
    fn a_flowchart_has_its_boxes_its_lines_and_the_words_of_both() {
        let drawing = drawn("graph TD\n  A[Start] --> B{Is it done?}\n  B -->|Yes| C[Ship it]\n  B -- No --> D(Fix it)\n  D --> B\n");
        assert_eq!((drawing.kind, drawing.nodes, drawing.edges), ("flowchart", 4, 4));
        for words in ["Start", "Is it done?", "Ship it", "Fix it", "Yes", "No"] {
            assert!(drawing.svg.contains(&format!(">{words}</tspan>")), "{words} is in\n{}", drawing.svg);
        }
        assert!(balanced(&drawing.svg), "{}", drawing.svg);
        assert!(drawing.svg.contains("<polygon"), "a decision is a diamond");
        let (width, height) = size_of(&drawing);
        assert!(width > 100.0 && height > 150.0, "{width}x{height}");
        assert!(drawing.svg.starts_with("<svg xmlns=") && drawing.svg.ends_with("</svg>"));
    }

    #[test]
    fn a_chain_and_an_ampersand_make_a_line_for_each_pair_and_the_shapes_are_told_apart() {
        let drawing = drawn("flowchart LR\n  A & B --> C --> D[(Database)]\n  C --> E((Ring)) --> F([Pill]) --> G[[Sub]] --> H{{Hex}} --> I[/Slant/]\n");
        assert_eq!((drawing.nodes, drawing.edges), (9, 8));
        assert!(drawing.svg.contains("<circle") && drawing.svg.contains("<polygon") && drawing.svg.contains("<path d=\"M"), "{}", drawing.svg);
        let (width, height) = size_of(&drawing);
        assert!(width > height, "left to right is wider than it is tall: {width}x{height}");
    }

    #[test]
    fn what_looks_like_a_line_but_is_not_and_what_is_dressed_is_read_as_it_was_meant() {
        let drawing = drawn("graph TD\n  A --- B\n  B -.-> C\n  C ==> D\n  D --x E\n  E --o F\n  F <--> A\n  A ~~~ F\n  style A fill:#f9f,stroke:#333,color:#000\n  classDef hot fill:#f00\n  class B hot\n  C:::hot\n");
        assert_eq!(drawing.edges, 7);
        assert!(drawing.svg.contains("stroke-dasharray=\"4 4\"") && drawing.svg.contains("marker-end=\"url(#cross)\"") && drawing.svg.contains("marker-end=\"url(#dot)\""));
        assert!(drawing.svg.contains("fill=\"#f9f\"") && drawing.svg.contains("fill=\"#f00\""), "the styles are used");
        // What is not a colour is not let into the picture.
        let odd = drawn("graph TD\n  A --> B\n  style A fill:red\" onload=\"x,stroke:url(#a)\n");
        assert!(!odd.svg.contains("onload") && !odd.svg.contains("url(#a)"), "{}", odd.svg);
    }

    #[test]
    fn subgraphs_are_drawn_as_the_room_of_their_boxes_with_their_titles() {
        let drawing = drawn("flowchart TB\n  subgraph one [The first]\n    A --> B\n  end\n  subgraph two\n    C\n  end\n  B --> C\n");
        assert_eq!((drawing.nodes, drawing.edges), (3, 2));
        assert!(drawing.svg.contains(">The first</text>") && drawing.svg.contains(">two</text>"), "{}", drawing.svg);
        assert!(balanced(&drawing.svg));
    }

    #[test]
    fn a_cycle_a_self_loop_and_two_lines_between_the_same_boxes_are_all_drawn() {
        let drawing = drawn("graph LR\n  A --> B\n  B --> C\n  C --> A\n  B --> B\n  A --> B\n  B --> A\n");
        assert_eq!(drawing.edges, 6);
        assert_eq!(drawing.svg.matches("marker-end=\"url(#arrow)\"").count(), 6, "every line is drawn, with its head: {}", drawing.svg);
        assert!(balanced(&drawing.svg));
    }

    #[test]
    fn boxes_of_a_rank_do_not_lie_on_each_other_and_ranks_follow_the_lines() {
        let source = "graph TD\n  A --> B & C & D & E\n  B --> F\n  C --> F\n  D --> G\n  E --> G\n  F --> H\n  G --> H\n  A --> H\n";
        let lines = lines_of(source);
        let flow = read_flow(&lines[1..], Dir::Down, false).unwrap();
        let things: Vec<(f32, f32)> = flow.nodes.iter().map(|node| box_size(&node.label, node.shape)).map(|(w, h)| (h, w)).collect();
        let links: Vec<Link> = flow.edges.iter().map(|edge| Link { from: edge.from, to: edge.to, words: false }).collect();
        let layers = layer(&things, &links);
        let ranks_total = layers.verts.iter().map(|vert| vert.rank).max().unwrap_or(0) + 1;
        for rank in 0..ranks_total {
            let mut list: Vec<&Vert> = layers.verts.iter().filter(|vert| vert.rank == rank).collect();
            list.sort_by(|a, b| a.cross.partial_cmp(&b.cross).expect("places are numbers"));
            for pair in list.windows(2) {
                assert!(pair[1].cross - pair[0].cross >= (pair[0].cross_len + pair[1].cross_len) / 2.0 - 0.01, "{:?} {:?}", pair[0], pair[1]);
            }
        }
        let rank_of = |id: &str| layers.verts[flow.index[id]].rank;
        assert!(rank_of("A") < rank_of("B") && rank_of("B") < rank_of("F") && rank_of("F") < rank_of("H"));
        assert_eq!(ranks_total, 4, "A, B-E, F-G and H");
        let (a, h) = (flow.index["A"], flow.index["H"]);
        let at = flow.edges.iter().position(|edge| edge.from == a && edge.to == h).expect("the line from A to H is read");
        assert_eq!(layers.chains[at].len(), 4, "and the long line from A to H has a place in each rank between");
        assert!(balanced(&drawn(source).svg));
    }

    #[test]
    fn a_line_that_closes_a_cycle_is_ranked_the_other_way_and_drawn_as_it_was() {
        let links = [Link { from: 0, to: 1, words: false }, Link { from: 1, to: 2, words: false }, Link { from: 2, to: 0, words: false }];
        let layers = layer(&[(30.0, 40.0); 3], &links);
        let rank = |at: usize| layers.verts[at].rank;
        assert!(rank(0) < rank(1) && rank(1) < rank(2));
        assert_eq!((layers.chains[0].first(), layers.chains[0].last()), (Some(&0), Some(&1)));
        // The line back from the last to the first starts at the last and has a place in the rank between.
        assert_eq!((layers.chains[2].first(), layers.chains[2].last(), layers.chains[2].len()), (Some(&2), Some(&0), 3));
    }

    #[test]
    fn groups_are_laid_out_as_blocks_so_that_no_frame_lies_on_another_or_on_a_box_that_is_not_in_it() {
        for dir in ["TB", "BT", "LR", "RL"] {
            let source = format!(
                "flowchart {dir}\n  subgraph client [Client]\n    UI[Chat window] --> Store[(Local state)]\n  end\n  subgraph server [Session server]\n    Srv[Server] --> Agent[ACP agent]\n    Agent --> Tools{{Tool call?}}\n    Tools -->|read| Fs[Files]\n    Tools -->|run| Sh[Shell]\n    subgraph inner [Models]\n      Model((Model)) --> Cache[(Cache)]\n    end\n  end\n  UI -->|socket| Srv\n  Srv -.->|events| UI\n  Agent ==> Model\n  Loose --> UI\n  Sh --> Loose\n"
            );
            let lines = lines_of(&source);
            let dir_of = Dir::from_word(lines[0].split_whitespace().nth(1).unwrap_or(""));
            let flow = read_flow(&lines[1..], dir_of, false).unwrap();
            let laid = flow.lay_out();
            let across = dir_of.across();
            let rect = |main: f32, cross: f32, main_len: f32, cross_len: f32| {
                let (x, y) = point(dir_of, main, cross, 0.0);
                let (w, h) = if across { (main_len, cross_len) } else { (cross_len, main_len) };
                (x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0)
            };
            let boxes: Vec<_> = laid.verts.iter().take(flow.nodes.len()).map(|v| rect(v.main, v.cross, v.main_len, v.cross_len)).collect();
            let frames: Vec<_> = laid.frames.iter().map(|frame| frame.map(|f| rect(f.main, f.cross, f.main_len, f.cross_len))).collect();
            let inside = |inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)| inner.0 >= outer.0 - 0.01 && inner.1 >= outer.1 - 0.01 && inner.2 <= outer.2 + 0.01 && inner.3 <= outer.3 + 0.01;
            let apart = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1;
            let owner = flow.owners();
            for (n, boxed) in boxes.iter().enumerate() {
                for (g, frame) in frames.iter().enumerate() {
                    let Some(frame) = frame else { continue };
                    let stands = owner[n].is_some_and(|held| flow.stands_in(held, g));
                    if stands {
                        assert!(inside(*boxed, *frame), "{dir}: {} is in the frame of {}", flow.nodes[n].label, flow.groups[g].title);
                    } else {
                        assert!(apart(*boxed, *frame), "{dir}: {} is not in the frame of {}", flow.nodes[n].label, flow.groups[g].title);
                    }
                }
            }
            for (a, fa) in frames.iter().enumerate() {
                for (b, fb) in frames.iter().enumerate().skip(a + 1) {
                    let (Some(fa), Some(fb)) = (fa, fb) else { continue };
                    if !flow.stands_in(a, b) && !flow.stands_in(b, a) {
                        assert!(apart(*fa, *fb), "{dir}: the frames of {} and {} are apart", flow.groups[a].title, flow.groups[b].title);
                    }
                }
            }
            assert!(balanced(&drawn(&source).svg));
        }
    }

    #[test]
    fn a_state_diagram_has_a_start_an_end_and_the_words_on_its_lines() {
        let drawing = drawn("stateDiagram-v2\n  [*] --> Still\n  Still --> Moving: push\n  Moving --> Still: stop\n  Moving --> Crash\n  Crash --> [*]\n  state \"A long name\" as Long\n  Still --> Long\n");
        assert_eq!((drawing.kind, drawing.nodes, drawing.edges), ("state diagram", 6, 6));
        for words in ["Still", "Moving", "push", "stop", "Crash", "A long name"] {
            assert!(drawing.svg.contains(&format!(">{words}</tspan>")), "{words}");
        }
        assert!(balanced(&drawing.svg));
    }

    #[test]
    fn a_sequence_diagram_has_its_people_its_messages_its_notes_and_its_frames() {
        let source = "sequenceDiagram\n  autonumber\n  participant A as Alice\n  actor B as Bob\n  A->>+B: Hello Bob\n  B-->>-A: Hi Alice\n  Note over A,B: A talk\n  loop Every minute\n    A->>B: Ping\n    alt ok\n      B-)A: Pong\n    else not ok\n      B--xA: Lost\n    end\n  end\n  A->>A: Think\n  Note right of B: Done\n  activate A\n  deactivate A\n";
        let drawing = drawn(source);
        assert_eq!((drawing.kind, drawing.nodes, drawing.edges), ("sequence diagram", 2, 6));
        for words in ["Alice", "Bob", "1. Hello Bob", "2. Hi Alice", "A talk", "3. Ping", "4. Pong", "5. Lost", "6. Think", "Done"] {
            assert!(drawing.svg.contains(&format!(">{words}</tspan>")), "{words} is in\n{}", drawing.svg);
        }
        assert!(drawing.svg.contains(">loop</text>") && drawing.svg.contains(">alt</text>") && drawing.svg.contains("[Every minute]") && drawing.svg.contains("[not ok]"));
        assert!(balanced(&drawing.svg), "{}", drawing.svg);
    }

    #[test]
    fn people_who_are_not_declared_are_made_by_what_they_say_and_wide_words_make_room() {
        let words = "a very long message that needs a good deal of room between the two of them";
        let drawing = drawn(&format!("sequenceDiagram\n  A->>B: {words}\n  B->>C: short\n"));
        assert_eq!(drawing.nodes, 3);
        assert!(size_of(&drawing).0 > text_width(words) + 100.0, "the words have room: {}", size_of(&drawing).0);
    }

    #[test]
    fn what_is_not_drawn_says_so_by_name_and_what_is_empty_or_too_big_is_told_apart() {
        for (source, name) in [("classDiagram\n  A <|-- B", "class diagram"), ("erDiagram\n  A ||--o{ B : has", "ER diagram"), ("gantt\n  title x", "Gantt chart"), ("pie\n  \"a\" : 1", "pie chart"), ("mindmap\n  root", "mind map")] {
            assert_eq!(draw(source, &colours()).err(), Some(Failure::Unsupported(name.to_string())), "{source}");
            assert_eq!(Failure::Unsupported(name.to_string()).words(), format!("No preview for a {name} yet"));
        }
        assert_eq!(kind_of("graph TD\n A-->B").as_deref(), Some("flowchart"));
        assert_eq!(kind_of("%% only a comment\n").as_deref(), None);
        assert_eq!(draw("", &colours()).err(), Some(Failure::Empty));
        assert_eq!(draw("graph TD\n", &colours()).err(), Some(Failure::Empty));
        let many: String = std::iter::once("graph TD\n".to_string()).chain((0..200).map(|n| format!("  N{n} --> N{}\n", n + 1))).collect();
        assert_eq!(draw(&many, &colours()).err(), Some(Failure::TooBig));
        assert_eq!(draw(&"x".repeat(MOST_SOURCE + 1), &colours()).err(), Some(Failure::TooBig));
    }

    #[test]
    fn front_matter_comments_and_semicolons_are_not_in_the_way() {
        let drawing = drawn("---\ntitle: A title\n---\n%%{init: {\"theme\": \"dark\"}}%%\nflowchart TD\n  %% a comment\n  A --> B; B --> C;\n  C --> D\n");
        assert_eq!((drawing.nodes, drawing.edges), (4, 3));
    }

    #[test]
    fn words_in_a_label_are_wrapped_cleaned_and_made_safe() {
        assert_eq!(plain_label("one<br/>two<br>three"), "one\ntwo\nthree");
        assert_eq!(plain_label("a &lt; b &amp; c"), "a < b & c");
        assert_eq!(plain_label("\"quoted words\""), "quoted words");
        assert_eq!(plain_label("<b>bold</b> and <i>it</i>"), "bold and it");
        let long = plain_label(&"word ".repeat(80));
        assert!(long.lines().count() <= MOST_LINES && long.chars().count() <= MOST_LABEL + 16, "{long}");
        assert!(long.lines().all(|line| line.chars().count() <= WRAP + 2), "{long}");
        let drawing = drawn("graph TD\n  A[\"<script>alert(1)</script> & \\\"x\\\"\"] --> B\n");
        assert!(!drawing.svg.contains("<script"), "{}", drawing.svg);
        assert!(balanced(&drawing.svg), "{}", drawing.svg);
        assert_eq!(escape("a<b>&\"c\u{7}"), "a&lt;b&gt;&amp;&quot;c");
    }

    /// What the window sets a drawing with: it must read every picture that is made here, at twice its size, and put something in it.
    #[test]
    fn every_drawing_is_read_by_the_renderer_that_the_window_uses_and_is_not_blank() {
        let samples = [
            "graph TD\n  A[Start] --> B{Is it done?}\n  B -->|Yes| C[Ship it]\n  B -- No --> D(Fix it)\n  D --> B\n  C --> E((Done))\n",
            "flowchart LR\n  A & B --> C --> D[(Database)]\n  C --> E((Ring)) --> F([Pill]) --> G[[Sub]] --> H{{Hex}} --> I[/Slant/]\n",
            "flowchart TB\n  subgraph client [Client]\n    UI[Chat window] --> Store[(Local state)]\n  end\n  subgraph server [Session server]\n    Srv[Server] --> Agent[ACP agent]\n    Agent --> Tools{Tool call?}\n    Tools -->|read| Fs[Files]\n  end\n  UI -->|socket| Srv\n  Srv -.->|events| UI\n  Agent ==> Model((Model))\n",
            "stateDiagram-v2\n  [*] --> Still\n  Still --> Moving: push\n  Moving --> Still: stop\n  Moving --> Crash\n  Crash --> [*]\n  state \"A long name\" as Long\n  Still --> Long\n",
            "sequenceDiagram\n  autonumber\n  participant A as Alice\n  actor B as Bob\n  A->>+B: Hello Bob\n  B-->>-A: Hi Alice\n  Note over A,B: A talk\n  loop Every minute\n    A->>B: Ping\n    alt ok\n      B-)A: Pong\n    else not ok\n      B--xA: Lost\n    end\n  end\n  A->>A: Think\n  Note right of B: Done\n",
            "graph RL\n  \u{4e2d}\u{6587}[\u{4f60}\u{597d}] --> B[\"<script>x</script> & more\"]\n",
        ];
        let renderer = gpui_kit::SvgRenderer::new(std::sync::Arc::new(()));
        for source in samples {
            let drawing = drawn(source);
            let image = renderer.render_single_frame(drawing.svg.as_bytes(), 1.0).unwrap_or_else(|why| panic!("{why} for\n{}", drawing.svg));
            let size = image.size(0);
            let (width, height) = size_of(&drawing);
            assert!((size.width.0 as f32 - width * 2.0).abs() <= 2.0 && (size.height.0 as f32 - height * 2.0).abs() <= 2.0, "{size:?} is twice {width}x{height}");
            let ink = image.as_bytes(0).expect("a frame").as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 0).count();
            assert!(ink > 2_000, "{ink} pixels of ink in\n{source}");
        }
    }

    #[test]
    fn nothing_that_is_typed_makes_it_panic() {
        let nasty = [
            "graph",
            "graph TD\n  A -->",
            "graph TD\n  A --> --> B",
            "graph TD\n  A[unclosed --> B",
            "graph TD\n  A((x) --> B",
            "graph TD\n  A -- text",
            "graph TD\n  A -. text",
            "graph TD\n  --> B",
            "graph TD\n  A -->|unclosed B",
            "graph TD\n  subgraph\n  end\n  end\n  end",
            "graph TD\n  A:::\n  class\n  style\n  classDef",
            "graph TD\n  \u{1f600} --> \u{4e2d}\u{6587}",
            "stateDiagram-v2\n  [*] --> [*]\n  state {\n  }\n  }\n  state X <<choice>>\n  X --> Y : \n  : \n",
            "sequenceDiagram\n  ->>: \n  A->>: x\n  Note over : x\n  Note left of: \n  end\n  else\n  activate\n  deactivate X\n  loop\n",
            "sequenceDiagram\n  A->>A: x\n  A-->>A: y\n  Note over A: z\n  Note left of A: w\n",
            "flowchart LR\n  A --> A --> A\n  A --- A\n",
            "%%\n%%{\n---\n---",
        ];
        for source in nasty {
            let _ = draw(source, &colours());
            let _ = kind_of(source);
        }
        // A hundred lines of line noise.
        let mut seed = 7_u64;
        for _ in 0..200 {
            let mut text = String::from("graph TD\n");
            for _ in 0..40 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let pieces = ["A", "B", "-->", "---", "-.->", "==>", "|x|", "[", "]", "(", ")", "{", "}", " ", "\n", ";", "&", "\"", "-- t --", ":::", "x", "o"];
                text.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
            }
            let _ = draw(&text, &colours());
        }
    }
}
