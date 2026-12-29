//! The tree that a plugin draws a message with: a few kinds of node, each with a few properties that are words, and the limits that hold the whole.
//!
//! This is the contract between a plugin and the Thread, and it stands on its own: it is not the document of a plugin's panel (`tsp`) and has none of its parts that act. A node is
//! drawn by Cursio's own controls in the colours of the theme in use, so a tree has no colour, no size in points, no font and no position to give: it names a step of a scale that
//! Cursio keeps (`gap = "sm"`, `style = "title"`, `ink = "dim"`), and the theme decides what a step is. There is no node that can be pressed, typed in, hovered, dragged, shown over
//! another or put outside the box of the message, which is why a tree cannot stand in for a control of Cursio's or hide one.
//!
//! The kinds:
//!
//! - `col` and `row` hold the nodes under `children`, one under another or side by side. They have a `gap` between the children, the room inside them (`pad`, `pad_x`, `pad_y`), how the
//!   children stand across (`align`) and along (`justify`) the line, how wide they are (`width`), a `fill` (none, the quiet fill of a card, or a tint of `tone`), an `edge` line on one side in
//!   `tone`, and how round the corners are (`round`).
//! - `text` is words (`text`) set as a `style` (`body`, `small`, `caption`, `title`, `heading`, `code`) with a `weight`, `italic`, an `ink`, at most `lines` lines, and an `align`.
//! - `badge` is a short word in a small plate, `icon` is one of a few drawn signs, `rule` is a hairline across, and `space` is room (`size`).
//! - `body` is the whole message, drawn by Cursio exactly as it draws it without a plugin: the words can be selected and searched, the links and the blocks of code work. `block` (with
//!   `index`, from 1) is the one block of the message that `subject` lists under that number, drawn by Cursio in the same way. A plugin that wants the words of the message to stay as they
//!   are puts `body` or the blocks into its layout and sets what stands round them.
//!
//! The words of a tree that are not a message's own (a `text` or a `badge`) are the plugin's and are drawn plain: no Markdown, no link and no picture, and the characters that move or hide
//! text (the controls and the marks that turn its direction) are left out where the tree is read (`clean`).
//!
//! A tree is read once, by `parse`, which is strict: a kind or a property it does not know, a word that is not one of the steps, a number out of range, a node too deep, too many nodes
//! or too many words, and two `body` or one block placed twice, are each the whole tree refused, in words that say which node and what is wrong, and the message stays as Cursio draws it.

use serde_json::{Map, Value as Json};

/// How many nodes a tree may have, how many levels deep it may go, and how much text its nodes may hold in all and each: the tree of a message is drawn when the message comes into view, so
/// these hold the work of one message to a little, whatever the plugin says.
pub const MAX_NODES: usize = 160;
pub const MAX_DEPTH: usize = 8;
pub const MAX_WORDS: usize = 2_048;
pub const MAX_WORDS_TOTAL: usize = 16 * 1024;

/// The most blocks of a message that a tree may place one by one.
pub const MAX_BLOCKS: usize = 64;

/// The most lines that `lines` of a `text` may ask for.
pub const MOST_LINES: u64 = 20;

/// Defines a set of words that a property takes: the enum, the words in the order they are told in, and the way from a word to the step and back.
macro_rules! words {
    ($(#[$meta:meta])* $name:ident, $default:ident, { $($variant:ident = $word:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            /// The words that the property takes, in the order they are told.
            pub const WORDS: &'static [&'static str] = &[$($word),+];

            pub fn parse(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// The word that a step goes by, which the tests read back.
            #[cfg(any(test, test_support))]
            pub fn word(self) -> &'static str {
                match self {
                    $(Self::$variant => $word),+
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }
    };
}

words!(
    /// A step of room: between children (`gap`), inside a box (`pad`) or alone (`space`).
    Space, None, { None = "none", Xs = "xs", Sm = "sm", Md = "md", Lg = "lg" }
);

words!(
    /// How children stand across the line of a `col` or a `row`.
    Align, Stretch, { Start = "start", Center = "center", End = "end", Stretch = "stretch" }
);

words!(
    /// How children stand along the line of a `col` or a `row`, where there is room left.
    Justify, Start, { Start = "start", Center = "center", End = "end", Between = "between" }
);

words!(
    /// How wide a box is: the whole room, as wide as what is in it, a half of the room, or three quarters of it.
    Width, Fill, { Fill = "fill", Fit = "fit", Half = "half", Wide = "wide" }
);

words!(
    /// The tone of a box: what its tint and its edge are made of.
    Tone, Neutral, { Neutral = "neutral", Accent = "accent", Ok = "ok", Warn = "warn", Danger = "danger" }
);

words!(
    /// What fills a box: nothing, the quiet fill of a card, or a tint of the box's tone.
    Fill, None, { None = "none", Quiet = "quiet", Tint = "tint" }
);

words!(
    /// A line along one side of a box, in its tone.
    Edge, None, { None = "none", Start = "start", End = "end", Top = "top", Bottom = "bottom" }
);

words!(
    /// How round the corners of a filled box are.
    Round, Small, { None = "none", Small = "small", Card = "card" }
);

words!(
    /// What words are drawn in: the ink of the Thread's words, or one of its quieter or stronger inks.
    Ink, Normal, { Normal = "normal", Dim = "dim", Faint = "faint", Accent = "accent", Ok = "ok", Warn = "warn", Danger = "danger" }
);

words!(
    /// How words are set: the Thread's own body size, smaller ones, larger ones, and the monospace of code.
    Style, Body, { Body = "body", Small = "small", Caption = "caption", Title = "title", Heading = "heading", Code = "code" }
);

words!(
    /// How heavy words are: the style's own weight is used where none is said.
    Weight, Normal, { Normal = "normal", Strong = "strong" }
);

words!(
    /// Where the lines of a text stand in its box.
    TextAlign, Start, { Start = "start", Center = "center", End = "end" }
);

words!(
    /// The drawn signs a tree may use: each is one of the icons that Cursio's own screens use.
    Glyph, Agent, {
        Agent = "agent", Check = "check", Alert = "alert", Star = "star", Sparkles = "sparkles", File = "file", Code = "code", Think = "think",
        Zap = "zap", Pin = "pin", Eye = "eye", Chat = "chat", Terminal = "terminal", Globe = "globe", Pencil = "pencil"
    }
);

/// The box that `col` and `row` are: how it is laid out and what it holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub gap: Space,
    pub pad_x: Space,
    pub pad_y: Space,
    pub align: Align,
    pub justify: Justify,
    pub width: Width,
    pub fill: Fill,
    pub tone: Tone,
    pub edge: Edge,
    pub round: Round,
    pub children: Vec<Node>,
}

/// The words of a `text`, and how they are set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub style: Style,
    /// None says that the style's own weight is the weight.
    pub weight: Option<Weight>,
    pub italic: bool,
    pub ink: Ink,
    /// The most lines that are shown, the rest cut with an ellipsis; none is as many as the words take.
    pub lines: Option<u8>,
    pub align: TextAlign,
}

/// One node of a tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Col(Frame),
    Row(Frame),
    Text(Words),
    Badge { text: String, ink: Ink },
    Icon { glyph: Glyph, ink: Ink },
    Rule { tone: Tone },
    Space(Space),
    /// The whole message, drawn by Cursio.
    Body,
    /// One block of the message, drawn by Cursio: its place in the list of the subject, from 0.
    Block(usize),
}

/// A tree that was read and accepted, with what it was found to hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub root: Node,
    /// How many nodes it has.
    pub nodes: usize,
    /// Whether the whole message is placed in it (`body`).
    pub body: bool,
    /// The blocks that it places, in the order they stand in, from 0.
    pub blocks: Vec<usize>,
}

impl Tree {
    /// A tree that holds nothing but the whole message, which is what a message is with no plugin: the layout that Cursio draws.
    #[cfg(any(test, test_support))]
    pub fn stock() -> Tree {
        Tree { root: Node::Body, nodes: 1, body: true, blocks: Vec::new() }
    }

    /// Whether the tree is drawn as Cursio draws the message, with no more than the message itself in it.
    pub fn is_stock(&self) -> bool {
        matches!(self.root, Node::Body)
    }
}

/// Why a tree was not accepted, in words that name the node and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal(pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}

fn refuse<T>(words: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal(words.into()))
}

/// The kinds of node, in the order the guide lists them.
pub const KINDS: [&str; 9] = ["col", "row", "text", "badge", "icon", "rule", "space", "body", "block"];

/// The properties that each kind takes.
fn props_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "col" | "row" => &["kind", "children", "gap", "pad", "pad_x", "pad_y", "align", "justify", "width", "fill", "tone", "edge", "round"],
        "text" => &["kind", "text", "style", "weight", "italic", "ink", "lines", "align"],
        "badge" => &["kind", "text", "ink"],
        "icon" => &["kind", "name", "ink"],
        "rule" => &["kind", "tone"],
        "space" => &["kind", "size"],
        "block" => &["kind", "index"],
        _ => &["kind"],
    }
}

/// Words with what moves or hides them taken out: the controls (but for a line break), and the marks that turn the direction of the text after them, which would let a tree set words
/// in an order that is not the order they are written in.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|ch| *ch == '\n' || !(ch.is_control() || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}')))
        .collect()
}

/// What `parse` keeps count of while it goes down the tree.
struct Walk {
    nodes: usize,
    words: usize,
    body: usize,
    blocks: Vec<usize>,
    /// How many blocks the message has, so that a block that is not there is refused.
    have: usize,
}

/// Reads the tree that a plugin gave for a message of `have` blocks (JSON as a plugin's table crosses: `convert`), or says why it is not one. The tree is the root node itself.
pub fn parse(value: &Json, have: usize) -> Result<Tree, Refusal> {
    let mut walk = Walk { nodes: 0, words: 0, body: 0, blocks: Vec::new(), have };
    let root = node(value, &mut walk, &mut Vec::new())?;
    if walk.body > 0 && !walk.blocks.is_empty() {
        return refuse("the tree places the whole message (`body`) and blocks of it (`block`): use one of the two, so that no words are drawn twice");
    }
    Ok(Tree { root, nodes: walk.nodes, body: walk.body > 0, blocks: walk.blocks })
}

/// The place of a node as a person reads it: `child 2.1` is the first child of the second child of the root.
fn place(at: &[usize]) -> String {
    if at.is_empty() {
        return "the root".to_string();
    }
    format!("child {}", at.iter().map(usize::to_string).collect::<Vec<_>>().join("."))
}

fn node(value: &Json, walk: &mut Walk, at: &mut Vec<usize>) -> Result<Node, Refusal> {
    let here = place(at);
    if at.len() > MAX_DEPTH {
        return refuse(format!("{here} is more than {MAX_DEPTH} levels deep"));
    }
    walk.nodes += 1;
    if walk.nodes > MAX_NODES {
        return refuse(format!("the tree has more than {MAX_NODES} nodes"));
    }
    let Some(fields) = value.as_object() else {
        return refuse(format!("{here} is not a node: a node is a table with a `kind`"));
    };
    let Some(kind) = fields.get("kind").and_then(Json::as_str) else {
        return refuse(format!("{here} has no `kind` (one of {})", KINDS.join(", ")));
    };
    if !KINDS.contains(&kind) {
        return refuse(format!("{here} has the kind `{}`, which is none of {}", crate::graphemes::head(kind, 24), KINDS.join(", ")));
    }
    let allowed = props_of(kind);
    if let Some(unknown) = fields.keys().find(|key| !allowed.contains(&key.as_str())) {
        return refuse(format!(
            "{here} (`{kind}`) has the property `{}`, which a `{kind}` does not take (it takes {})",
            crate::graphemes::head(unknown, 24),
            allowed.join(", ")
        ));
    }
    let ctx = Ctx { here: &here, kind, fields };
    Ok(match kind {
        "col" | "row" => {
            let frame = frame(&ctx, walk, at)?;
            if kind == "col" { Node::Col(frame) } else { Node::Row(frame) }
        }
        "text" => Node::Text(Words {
            text: words(&ctx, walk, "text", true)?,
            style: step(&ctx, "style")?,
            weight: ctx.get("weight").map(|_| step::<Weight>(&ctx, "weight")).transpose()?,
            italic: flag(&ctx, "italic")?,
            ink: step(&ctx, "ink")?,
            lines: lines(&ctx)?,
            align: step(&ctx, "align")?,
        }),
        "badge" => Node::Badge { text: words(&ctx, walk, "text", true)?, ink: step(&ctx, "ink")? },
        "icon" => {
            let name = ctx.get("name").ok_or_else(|| Refusal(format!("{here} (`icon`) has no `name` (one of {})", Glyph::WORDS.join(", "))))?;
            let glyph = name.as_str().and_then(Glyph::parse).ok_or_else(|| Refusal(format!("{here} (`icon`): `name` is one of {}", Glyph::WORDS.join(", "))))?;
            Node::Icon { glyph, ink: step(&ctx, "ink")? }
        }
        "rule" => Node::Rule { tone: step(&ctx, "tone")? },
        "space" => Node::Space(match ctx.get("size") {
            None => return refuse(format!("{here} (`space`) has no `size` (one of {})", Space::WORDS.join(", "))),
            Some(_) => step::<Space>(&ctx, "size")?,
        }),
        "body" => {
            walk.body += 1;
            if walk.body > 1 {
                return refuse(format!("{here} is a second `body`: the whole message is placed once"));
            }
            Node::Body
        }
        _ => {
            let index = match ctx.get("index").and_then(Json::as_u64) {
                Some(index) if index >= 1 => index as usize,
                _ => return refuse(format!("{here} (`block`): `index` is a whole number from 1, the number of a block in the subject")),
            };
            if index > walk.have {
                return refuse(format!("{here} (`block`): `index` is {index}, and the message has {} block{}", walk.have, if walk.have == 1 { "" } else { "s" }));
            }
            if walk.blocks.contains(&(index - 1)) {
                return refuse(format!("{here} (`block`): block {index} is placed twice"));
            }
            if walk.blocks.len() >= MAX_BLOCKS {
                return refuse(format!("the tree places more than {MAX_BLOCKS} blocks"));
            }
            walk.blocks.push(index - 1);
            Node::Block(index - 1)
        }
    })
}

/// What a property is read from: the node's place for the words of a refusal, its kind, and its table.
struct Ctx<'a> {
    here: &'a str,
    kind: &'a str,
    fields: &'a Map<String, Json>,
}

impl Ctx<'_> {
    fn get(&self, key: &str) -> Option<&Json> {
        self.fields.get(key).filter(|value| !value.is_null())
    }

    fn bad(&self, key: &str, wanted: &str) -> Refusal {
        Refusal(format!("{} (`{}`): `{key}` is {wanted}", self.here, self.kind))
    }
}

/// A property that is one of the words of `T`: its default when it is not there.
fn step<T: Default + WordOf>(ctx: &Ctx, key: &str) -> Result<T, Refusal> {
    match ctx.get(key) {
        None => Ok(T::default()),
        Some(value) => value.as_str().and_then(T::of).ok_or_else(|| ctx.bad(key, &format!("one of {}", T::all().join(", ")))),
    }
}

/// What `step` needs of a set of words.
trait WordOf: Sized {
    fn of(word: &str) -> Option<Self>;
    fn all() -> &'static [&'static str];
}

macro_rules! word_of {
    ($($name:ident),+ $(,)?) => {
        $(impl WordOf for $name {
            fn of(word: &str) -> Option<Self> {
                Self::parse(word)
            }
            fn all() -> &'static [&'static str] {
                Self::WORDS
            }
        })+
    };
}

word_of!(Space, Align, Justify, Width, Tone, Fill, Edge, Round, Ink, Style, Weight, TextAlign, Glyph);

fn flag(ctx: &Ctx, key: &str) -> Result<bool, Refusal> {
    match ctx.get(key) {
        None => Ok(false),
        Some(Json::Bool(on)) => Ok(*on),
        Some(_) => Err(ctx.bad(key, "true or false")),
    }
}

/// The `lines` of a text: a whole number from 1 to `MOST_LINES`.
fn lines(ctx: &Ctx) -> Result<Option<u8>, Refusal> {
    match ctx.get("lines") {
        None => Ok(None),
        Some(value) => match value.as_u64() {
            Some(count) if (1..=MOST_LINES).contains(&count) => Ok(Some(count as u8)),
            _ => Err(ctx.bad("lines", &format!("a whole number from 1 to {MOST_LINES}"))),
        },
    }
}

/// The words of a property, cleaned and counted: each is held to `MAX_WORDS` and all of them to `MAX_WORDS_TOTAL`.
fn words(ctx: &Ctx, walk: &mut Walk, key: &str, needed: bool) -> Result<String, Refusal> {
    let Some(value) = ctx.get(key) else {
        return if needed { Err(ctx.bad(key, "needed: the words to show")) } else { Ok(String::new()) };
    };
    let Some(text) = value.as_str() else { return Err(ctx.bad(key, "a string of words")) };
    if text.len() > MAX_WORDS {
        return Err(ctx.bad(key, &format!("{} bytes of text, and a node may hold {MAX_WORDS}", text.len())));
    }
    walk.words += text.len();
    if walk.words > MAX_WORDS_TOTAL {
        return Err(Refusal(format!("the words of the tree are more than {} KiB in all", MAX_WORDS_TOTAL / 1024)));
    }
    Ok(clean(text))
}

fn frame(ctx: &Ctx, walk: &mut Walk, at: &mut Vec<usize>) -> Result<Frame, Refusal> {
    let pad: Option<Space> = ctx.get("pad").map(|_| step::<Space>(ctx, "pad")).transpose()?;
    let side = |key: &str| -> Result<Space, Refusal> {
        match ctx.get(key) {
            Some(_) => step::<Space>(ctx, key),
            None => Ok(pad.unwrap_or_default()),
        }
    };
    let mut boxed = Frame {
        gap: step(ctx, "gap")?,
        pad_x: side("pad_x")?,
        pad_y: side("pad_y")?,
        align: step(ctx, "align")?,
        justify: step(ctx, "justify")?,
        width: step(ctx, "width")?,
        fill: step(ctx, "fill")?,
        tone: step(ctx, "tone")?,
        edge: step(ctx, "edge")?,
        round: step(ctx, "round")?,
        children: Vec::new(),
    };
    match ctx.get("children") {
        None => {}
        Some(Json::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                at.push(index + 1);
                let child = node(item, walk, at);
                at.pop();
                boxed.children.push(child?);
            }
        }
        Some(_) => return Err(ctx.bad("children", "a list of nodes")),
    }
    Ok(boxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_words_of_a_property_are_read_back_as_they_are_told() {
        for word in Style::WORDS {
            assert_eq!(Style::parse(word).map(Style::word), Some(*word));
        }
        for word in Glyph::WORDS {
            assert_eq!(Glyph::parse(word).map(Glyph::word), Some(*word));
        }
        assert_eq!(Space::parse("huge"), None);
    }

    #[test]
    fn clean_leaves_the_words_and_the_line_breaks_and_drops_what_moves_or_hides_them() {
        assert_eq!(clean("a\nb"), "a\nb");
        assert_eq!(clean("a\u{1b}[31mb"), "a[31mb");
        assert_eq!(clean("pay \u{202e}drowssap"), "pay drowssap");
        assert_eq!(clean("\u{2066}x\u{2069}"), "x");
        assert_eq!(clean("caf\u{e9} \u{1f600} \u{200d}"), "caf\u{e9} \u{1f600} \u{200d}");
    }
}
