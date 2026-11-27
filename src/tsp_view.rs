//! The document of a program that speaks the Tern Surface Protocol, drawn by the window.
//!
//! `tsp` keeps the tree of nodes the program describes and writes it as plain text into the pane's screen; a window that asked
//! for it (`tsp_native`) is told the tree itself (`Terminal::tsp_doc`), and this view draws it in the pane's place: every kind
//! the hello claims is a Calm surface, the transcript is a virtual list that keeps its place and follows the end only while it
//! is at the end, the editor is a text field of the library's, and the Ask dialog has the look of the rest.
//!
//! The pane's own `TerminalView` is still there, under this view. It keeps the keyboard (so that keys, paste and the size of
//! the pane are what they always were), and a click here is turned into what the protocol says (a `pointer` event, when the
//! program asked for those) or else into the keys that do the same in the program's own screen.

use crate::design::{self, LG, MD, R_CONTROL, R_FULL, R_PANEL, R_SMALL, SM, Surface as _, Tone, XL, XS};
use crate::keymap::chord::Mods;
use crate::menu::Press;
use crate::probe;
use crate::scale::px;
use crate::terminal::Terminal;
use crate::theme::{Theme, mix, to_hsla};
use crate::tsp::{self, Ask, Hears, Input, blocks};
use crate::view::TerminalView;
use crate::{assets, controls, highlight, widgets};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, DismissEvent, Entity, Focusable as _, FontStyle, FontWeight,
    HighlightStyle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ObjectFit, ParentElement, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, StyledImage as _, StyledText, Subscription, WeakEntity,
    Window, div, img, relative,
};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// A `col` with more children than this is not one row of the transcript but as many as it has: only the rows that are in sight
/// are made, however long the column is.
const WIDE: usize = 48;
/// The most lines of a diff, of code and of rows that are laid out; the rest is said to be there.
const MOST_LINES: usize = 600;
/// How tall a list in the middle of the transcript grows before it scrolls inside itself, in rows.
const LIST_ROWS: usize = 10;
/// The most bytes of one run of words, of markdown and of a line of code that are drawn: a program may hold 8 MiB in a node, and
/// laying that out every frame would stop the window. What is left out is said.
const MOST_WORDS: usize = 64 * 1024;
const MOST_MARKDOWN: usize = 256 * 1024;
const MOST_LINE: usize = 2000;
/// The most rows of one list that are built: a list that is longer shows this many around the one that is picked, and says how many
/// are not shown (every row is built again whenever the document changes, and a program may stream into a document sixty times a second).
const MOST_ROWS: usize = 400;
/// The height of a row of a list.
const ROW: f32 = 32.0;
/// The line of a field: the same in the engine and in the text that stands in its place, so that taking the keyboard moves nothing.
const FIELD_LINE: f32 = 20.0;
const BODY: f32 = 13.0;
const SMALL: f32 = 12.0;
const CODE: f32 = 12.0;

type Fields = Rc<RefCell<HashMap<String, Editing>>>;
type Lists = Rc<RefCell<HashMap<String, ListScroll>>>;

/// What a list that scrolls inside itself remembers: where it is scrolled, and which row the program had picked when it last looked.
#[derive(Default)]
struct ListScroll {
    handle: ScrollHandle,
    picked: Option<String>,
}

/// The text field of an `editor` or an `input` node: the library's engine, and what is known of the program's own text.
struct Editing {
    state: Entity<TextareaState>,
    /// What the document said last time it was looked at: the engine is given the text again when this changes, and not when
    /// only the engine's own text is not what the document says yet (the program has not answered what was typed).
    told: (String, Option<usize>),
    /// What the program is believed to hold: what the document said, and then what was said to it. A change in the engine is
    /// told as the difference between this and the engine's text.
    held: (String, Option<usize>),
    _hears: Subscription,
}

/// Where the document that a `TspView` draws is kept, and where what the person does in it goes.
pub enum Source {
    /// A pane's program: the document is the terminal's. What is done goes to the program (as `pointer`, `key` and `edit` events
    /// when it hears those, else as the keys that do the same), and the pane has the keyboard when no field does.
    Terminal { pane: Entity<TerminalView>, terminal: Entity<Terminal> },
    /// A plugin's panel: the document is one that this window keeps (`PanelDoc`), built from the news the server tells; what is done
    /// is said as `TspEvent::Said`, and the window sends it to the plugin. Nothing is ever typed into a pane.
    Plugin { doc: Entity<PanelDoc> },
}

/// What the closures that draw hold of a `Source`: where to read the document, which they can clone.
#[derive(Clone)]
enum Held {
    Terminal(Entity<Terminal>),
    Plugin(Entity<PanelDoc>),
}

impl Held {
    fn doc<'a>(&'a self, cx: &'a App) -> &'a tsp::Doc {
        match self {
            Held::Terminal(terminal) => &terminal.read(cx).tsp_doc,
            Held::Plugin(doc) => &doc.read(cx).doc,
        }
    }
}

impl Source {
    fn held(&self) -> Held {
        match self {
            Source::Terminal { terminal, .. } => Held::Terminal(terminal.clone()),
            Source::Plugin { doc } => Held::Plugin(doc.clone()),
        }
    }
}

/// The document of one plugin's panel as a window holds it: the news that the server tells (`tsp::Native`) applied in order, as a
/// pane's program's document is, so that the same view draws it.
#[derive(Default)]
pub struct PanelDoc {
    doc: tsp::Doc,
}

impl PanelDoc {
    /// Takes in what the server said, and says whether anything is open after it (a panel that was closed has nothing).
    pub fn apply(&mut self, news: &tsp::Native, cx: &mut Context<Self>) -> bool {
        self.doc.apply_native(news);
        cx.notify();
        self.doc.is_open()
    }

    pub fn doc(&self) -> &tsp::Doc {
        &self.doc
    }
}

/// What a `TspView` of a plugin's panel tells the window that holds it.
pub enum TspEvent {
    /// The person did something in the panel: the plugin is to be told.
    Said(Input),
    /// A click that no field took: the keyboard goes back to where it was (the pane).
    GiveBack,
}

impl gpui_kit::EventEmitter<TspEvent> for TspView {}

pub struct TspView {
    source: Source,
    theme: Theme,
    mono: SharedString,
    list: Entity<MessageScrollerState>,
    /// What the transcript holds as the list was last told: the id of each row's node, and when it last changed.
    seen: Vec<(String, u64)>,
    ids: Rc<Vec<String>>,
    /// The surface the list is of: another one starts the list again.
    which: String,
    fields: Fields,
    lists: Lists,
    /// The count of the document (`Doc::rev`) that the list and the fields were last made from: nothing is read again while it
    /// is the same.
    synced: Option<u64>,
    /// The menu of a `select` that is open: which one, where it opens, and the menu.
    menu: Option<OpenMenu>,
    /// What the program was last told of motion: how many surfaces had been opened (`Doc::opened`) and whether the window reduces it.
    motion: Option<(u64, bool)>,
    /// What the program was last told of the window's look: how many surfaces had been opened and whether the window was dark.
    looked: Option<(u64, bool)>,
    _watch: Subscription,
}

/// The menu of a `select` that has more choices than the segmented control has room for, while it is open.
struct OpenMenu {
    select: String,
    at: (f32, f32),
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

// ---- what the document says, read -------------------------------------------------------------

fn text_of<'a>(node: &'a tsp::SurfaceNode, key: &str) -> Option<&'a str> {
    node.props.get(key).and_then(Value::as_str)
}

fn flag(node: &tsp::SurfaceNode, key: &str) -> bool {
    node.props.get(key).and_then(Value::as_bool) == Some(true)
}

/// A space of the scale, by the word the program says it with or by a number that is taken to the nearest.
fn space(value: Option<&Value>, default: f32) -> f32 {
    match value {
        Some(Value::String(word)) => match word.as_str() {
            "none" | "0" => 0.0,
            "xs" => XS,
            "sm" => SM,
            "md" => MD,
            "lg" => LG,
            "xl" => XL,
            _ => default,
        },
        Some(Value::Number(number)) => {
            let wanted = number.as_f64().unwrap_or(0.0) as f32;
            [0.0, XS, SM, MD, LG, XL].into_iter().min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs())).unwrap_or(default)
        }
        _ => default,
    }
}

/// The colour a word of the program stands for: a tone it names, else the text's own.
fn tone_colour(word: &str, theme: &Theme) -> Option<Hsla> {
    Some(match word {
        "dim" | "muted" => theme.text_dim,
        "faint" => theme.text_faint,
        // accent: own-colour — a plugin that names the colour accent, info, link or primary gets the look's accent
        "accent" | "info" | "link" | "primary" => theme.accent,
        "success" | "ins" | "ok" | "done" => theme.ok,
        "warning" | "warn" | "mark" => theme.warn,
        "error" | "del" | "danger" | "fail" => theme.danger,
        _ => return None,
    })
}

/// Text that is a string or a list of styled runs (`{ t, s }`, with `s` a few words of how), as the text and what is done to
/// parts of it. A run that says `hide` is not there.
fn rich(value: Option<&Value>, theme: &Theme) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    match value {
        Some(Value::String(text)) => (clip(text, MOST_WORDS).to_string(), Vec::new()),
        Some(Value::Array(spans)) => {
            let (mut text, mut runs) = (String::new(), Vec::new());
            for span in spans {
                if text.len() >= MOST_WORDS {
                    break;
                }
                let words = span.get("s").and_then(Value::as_str).unwrap_or("");
                let Some(piece) = span.get("t").and_then(Value::as_str) else { continue };
                let piece = clip(piece, MOST_WORDS - text.len());
                if words.split_whitespace().any(|word| word == "hide") {
                    continue;
                }
                let mut style = HighlightStyle::default();
                for word in words.split_whitespace() {
                    match word {
                        "strong" | "bold" | "key" => style.font_weight = Some(FontWeight::SEMIBOLD),
                        "em" | "italic" => style.font_style = Some(FontStyle::Italic),
                        other => {
                            if let Some(colour) = tone_colour(other, theme) {
                                style.color = Some(colour);
                            }
                        }
                    }
                }
                let start = text.len();
                text.push_str(piece);
                if style != HighlightStyle::default() && !piece.is_empty() {
                    runs.push((start..text.len(), style));
                }
            }
            (text, runs)
        }
        _ => (String::new(), Vec::new()),
    }
}

/// The start of some text that is at most `most` bytes long, cut where a whole cluster ends (a flag, a family of emoji or a letter with its accents is never torn). A
/// cluster that is longer than `most` by itself is cut between two characters, so that what is clipped is not left empty.
fn clip(text: &str, most: usize) -> &str {
    let kept = crate::graphemes::head_bytes(text, most);
    if !kept.is_empty() || text.is_empty() {
        return kept;
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The start of some text that is at most `most` bytes long, cut at the end of a line when one is near: markdown cut in the middle
/// of a fence or a table is a worse page than one cut a line sooner.
fn clip_lines(text: &str, most: usize) -> &str {
    let head = clip(text, most);
    if head.len() == text.len() {
        return head;
    }
    match head.rfind('\n') {
        Some(at) if head.len() - at <= 4096 => &head[..at],
        _ => head,
    }
}

/// Text that is a string or a list of styled runs, as the text alone: what a field has in it when it is empty.
fn plain(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(spans)) => spans.iter().filter_map(|span| span.get("t").and_then(Value::as_str)).collect(),
        _ => String::new(),
    }
}

/// Rich text as a line of words that wraps, in `colour`.
fn words(value: Option<&Value>, theme: &Theme, colour: Hsla, size: f32) -> Option<AnyElement> {
    let (text, runs) = rich(value, theme);
    if text.is_empty() {
        return None;
    }
    Some(
        div()
            .min_w_0()
            .text_size(px(size))
            .text_color(colour)
            .child(StyledText::new(SharedString::from(text)).with_highlights(runs))
            .into_any_element(),
    )
}

/// The base colour a node's `tone` says (`accent`, `error`...), else `fallback`.
fn base_colour(node: &tsp::SurfaceNode, theme: &Theme, fallback: Hsla) -> Hsla {
    text_of(node, "tone").and_then(|word| tone_colour(word, theme)).unwrap_or(fallback)
}

/// What a click on this node is said to do (`actions.click`), for a kind that has no way of telling its clicks of its own: a row, a tab and a
/// field do, and the rest of what says what a click does hears one as a `pointer` event, where the program takes those.
fn click_of(node: &tsp::SurfaceNode) -> Option<&str> {
    let own = matches!(
        shape(&node.kind),
        Shape::Item | Shape::Tabs | Shape::Seg | Shape::Field | Shape::Overlay | Shape::Button | Shape::Select | Shape::Switch
    );
    let act = node.props.get("actions")?.get("click")?.as_str()?;
    (!own && !act.is_empty()).then_some(act)
}

/// Whether the row with this id is the one a list says it has picked: its `selected` is the id, or the end of the id after a `/` or a `.`.
fn is_picked(id: &str, selected: Option<&str>) -> bool {
    selected.is_some_and(|key| id == key || id.ends_with(&format!("/{key}")) || id.ends_with(&format!(".{key}")))
}

/// The rows of a list of `len` that are built, as a start and an end: all of them, or `MOST_ROWS` of them around the one that is picked.
fn window_of(len: usize, picked: Option<usize>) -> (usize, usize) {
    if len <= MOST_ROWS {
        return (0, len);
    }
    let start = picked.unwrap_or(0).saturating_sub(MOST_ROWS / 2).min(len - MOST_ROWS);
    (start, start + MOST_ROWS)
}

/// Where a click on `item` of `list` goes in the program's own screen: the cursor is moved to it with the arrow keys, and
/// Enter picks it. Which row the cursor is on is the list's `selected`, named by the end of an id as the text painter does.
pub fn item_keys(surface: &tsp::Surface, list: &str, item: &str) -> Vec<Press> {
    let Some(node) = surface.nodes.get(list) else { return vec![Press::Enter] };
    let rows: Vec<&String> = node.children.iter().filter(|id| surface.nodes.get(*id).is_some_and(|row| !row.hidden())).collect();
    let selected = text_of(node, "selected");
    let here = rows.iter().position(|id| is_picked(id, selected)).unwrap_or(0);
    let to = rows.iter().position(|id| id.as_str() == item).unwrap_or(here);
    let mut keys: Vec<Press> = std::iter::repeat_n(if to >= here { Press::Down } else { Press::Up }, to.abs_diff(here)).collect();
    keys.push(Press::Enter);
    keys
}

/// Where a click on a tab goes: the arrow keys from the active one to it.
pub fn tab_keys(surface: &tsp::Surface, tabs: &str, item: &str) -> Vec<Press> {
    let Some(node) = surface.nodes.get(tabs) else { return Vec::new() };
    let ids: Vec<&str> = node.props.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(|tab| tab.get("id").and_then(Value::as_str)).collect();
    let active = text_of(node, "active");
    let here = ids.iter().position(|id| Some(*id) == active).unwrap_or(0);
    let to = ids.iter().position(|id| *id == item).unwrap_or(here);
    std::iter::repeat_n(if to >= here { Press::Right } else { Press::Left }, to.abs_diff(here)).collect()
}

/// What a key of a `kbd` node is written as: a modifier as the keys of the system say it (a Mac's mark, and on a PC the word on its cap: `Mods::glyphs`), a name as itself with a capital.
fn key_name(key: &str) -> String {
    let alone = |held: fn(&mut Mods)| {
        let mut mods = Mods::NONE;
        held(&mut mods);
        mods.glyphs()
    };
    match key.to_lowercase().as_str() {
        "ctrl" | "control" => alone(|mods| mods.ctrl = true),
        "alt" | "opt" | "option" => alone(|mods| mods.alt = true),
        "shift" => alone(|mods| mods.shift = true),
        "cmd" | "super" | "meta" | "command" => alone(|mods| mods.cmd = true),
        "enter" | "return" => "\u{23ce}".into(),
        "esc" | "escape" => "Esc".into(),
        "tab" => "Tab".into(),
        "up" => "\u{2191}".into(),
        "down" => "\u{2193}".into(),
        "left" => "\u{2190}".into(),
        "right" => "\u{2192}".into(),
        "space" => "Space".into(),
        "backspace" => "\u{232b}".into(),
        other if other.chars().count() == 1 => other.to_uppercase(),
        _ => {
            let mut chars = key.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
        }
    }
}

/// The picture a name of the program stands for in our own set of icons.
fn icon_path(name: &str) -> Option<&'static str> {
    Some(match name {
        "check" | "tick" | "done" => assets::CHECK,
        "x" | "close" | "cancel" => assets::CLOSE,
        "plus" | "add" => assets::PLUS,
        "minus" => assets::MINUS,
        "search" => assets::SEARCH,
        "folder" => assets::FOLDER,
        "file" => assets::FILE,
        "code" => assets::FILE_CODE,
        "text" => assets::FILE_TEXT,
        "alert" | "warning" | "error" => assets::ALERT,
        "play" | "run" => assets::PLAY,
        "stop" => assets::STOP, // look-allow: the picture a plugin gets when its surface names the icon `stop`
        "branch" | "git" => assets::GIT_BRANCH,
        "edit" | "pencil" => assets::PENCIL,
        "settings" | "gear" => assets::SETTINGS,
        "send" => assets::SEND,
        "think" | "thinking" => assets::THINK,
        "tool" | "wrench" => assets::WRENCH,
        "globe" | "web" => assets::GLOBE,
        "chevron-right" | "chevron" => assets::CHEVRON_RIGHT,
        "chevron-down" => assets::CHEVRON_DOWN,
        "chevron-up" => assets::CHEVRON_UP,
        "eye" => assets::EYE,
        "pin" => assets::PIN,
        "bolt" | "zap" => assets::ZAP,
        "bot" | "agent" => assets::BOT,
        _ => return None,
    })
}

/// The rows of the transcript: what `main` holds, and what the program put beside the three regions, with a long column read
/// into the rows it holds.
pub fn transcript(surface: &tsp::Surface) -> Vec<String> {
    fn rows(surface: &tsp::Surface, id: &str, depth: usize, out: &mut Vec<String>) {
        let Some(node) = surface.nodes.get(id) else { return };
        if node.hidden() {
            return;
        }
        if node.kind == "col" && node.children.len() > WIDE && depth < 4 {
            for child in &node.children {
                rows(surface, child, depth + 1, out);
            }
        } else {
            out.push(id.to_string());
        }
    }
    let mut out = Vec::new();
    let Some(root) = surface.nodes.get(&surface.id) else { return out };
    for child in &root.children {
        match child.as_str() {
            "main" => {
                if let Some(main) = surface.nodes.get("main") {
                    for row in &main.children {
                        rows(surface, row, 0, &mut out);
                    }
                }
            }
            "dock" | "layer" => {}
            other => rows(surface, other, 0, &mut out),
        }
    }
    out
}

/// The nodes of a region of the surface, shown.
fn region<'a>(surface: &'a tsp::Surface, id: &str) -> Vec<&'a String> {
    surface.nodes.get(id).map(|node| node.children.iter().filter(|child| surface.nodes.get(*child).is_some_and(|node| !node.hidden())).collect()).unwrap_or_default()
}

/// The `editor` and `input` nodes of the surface that are shown: where the text is, and what is wanted of the field. What is under
/// a hidden node is not shown, and has no field.
fn editors(surface: &tsp::Surface) -> Vec<(String, String, Option<usize>, String, bool)> {
    let mut out = Vec::new();
    let mut stack = vec![surface.id.as_str()];
    while let Some(next) = stack.pop() {
        let Some((id, node)) = surface.nodes.get_key_value(next) else { continue };
        if node.hidden() {
            continue;
        }
        if matches!(node.kind.as_str(), "editor" | "input") {
            out.push((
                id.to_string(),
                text_of(node, "text").unwrap_or("").to_string(),
                node.props.get("cursor").and_then(Value::as_u64).map(|at| at as usize),
                plain(node.props.get("placeholder")),
                node.kind == "input",
            ));
        }
        stack.extend(node.children.iter().rev().map(String::as_str));
    }
    out
}

/// A number for the id of a node, which is what the pieces of a piece of markdown are told apart by.
fn key_of(id: &str) -> usize {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish() as usize
}

// ---- ANSI -------------------------------------------------------------------------------------

/// A colour from three parts of one, for what is not in the pane's palette.
pub(crate) fn rgb_parts(r: f32, g: f32, b: f32) -> Hsla {
    gpui_kit::Rgba { r, g, b, a: 1.0 }.into()
}

/// The colour of one of the 256: the pane's sixteen, then the cube of six levels a side, then the greys.
pub(crate) fn ansi_256(n: u32, theme: &Theme) -> Hsla {
    // The look's own table when the setting `extended_palette` is on, as the panes have it: one switch for what a program paints with.
    if let (16..=255, Some(table)) = (n, theme.term.extended) {
        return to_hsla(table[n as usize - 16]);
    }
    match n {
        0..=15 => to_hsla(theme.term.ansi[n as usize]),
        16..=231 => {
            let n = n - 16;
            let level = |v: u32| if v == 0 { 0.0 } else { (55.0 + 40.0 * v as f32) / 255.0 };
            rgb_parts(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        _ => {
            let grey = (8 + 10 * (n.min(255) - 232)) as f32 / 255.0;
            rgb_parts(grey, grey, grey)
        }
    }
}

/// What the colour codes of a line have said so far.
#[derive(Clone, Copy, Default, PartialEq)]
struct Sgr {
    colour: Option<Hsla>,
    bold: bool,
    dim: bool,
    italic: bool,
}

impl Sgr {
    fn style(self, theme: &Theme) -> HighlightStyle {
        HighlightStyle {
            color: if self.dim { self.colour.or(Some(theme.text_dim)) } else { self.colour },
            font_weight: self.bold.then_some(FontWeight::BOLD),
            font_style: self.italic.then_some(FontStyle::Italic),
            ..HighlightStyle::default()
        }
    }

    /// Takes in the numbers of one `ESC [ ... m`.
    fn apply(&mut self, numbers: &[u32], theme: &Theme) {
        let mut at = 0;
        while at < numbers.len() {
            match numbers[at] {
                0 => *self = Sgr::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                22 => (self.bold, self.dim) = (false, false),
                23 => self.italic = false,
                39 => self.colour = None,
                n @ 30..=37 => self.colour = Some(to_hsla(theme.term.ansi[(n - 30) as usize])),
                n @ 90..=97 => self.colour = Some(to_hsla(theme.term.ansi[(n - 90) as usize + 8])),
                38 => match numbers.get(at + 1) {
                    Some(5) => {
                        if let Some(&n) = numbers.get(at + 2) {
                            self.colour = Some(ansi_256(n, theme));
                        }
                        at += 2;
                    }
                    Some(2) => {
                        if let (Some(&r), Some(&g), Some(&b)) = (numbers.get(at + 2), numbers.get(at + 3), numbers.get(at + 4)) {
                            self.colour = Some(rgb_parts(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0));
                        }
                        at += 4;
                    }
                    _ => {}
                },
                _ => {}
            }
            at += 1;
        }
    }
}

/// A line with colours in it (`ESC [ ... m`), as the text and what is done to parts of it; every other sequence is let go whole (`escapes` says where one ends),
/// and so is every control character but the tab, which is four spaces. The words of a title (`ESC ] ... BEL`) stay, as the page of an agent has always shown them.
fn ansi_line(line: &str, theme: &Theme) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    use crate::escapes::{pieces, sgr_params, Piece};
    /// What stands among the words: a tab is four spaces and a control character is let go.
    fn put(text: &mut String, words: &str) {
        for ch in words.chars() {
            if ch == '\t' {
                text.push_str("    ");
            } else if !ch.is_control() {
                text.push(ch);
            }
        }
    }
    let (mut text, mut runs) = (String::new(), Vec::new());
    let (mut now, mut start) = (Sgr::default(), 0);
    // What was written since the last change of colours is a run, when it is not in the plain style.
    let close = |text: &str, runs: &mut Vec<(Range<usize>, HighlightStyle)>, start: &mut usize, now: Sgr| {
        let style = now.style(theme);
        if text.len() > *start && style != HighlightStyle::default() {
            runs.push((*start..text.len(), style));
        }
        *start = text.len();
    };
    for piece in pieces(line) {
        match piece {
            Piece::Text(words) => put(&mut text, words),
            Piece::Sequence(sequence) => {
                if let Some(params) = sgr_params(sequence) {
                    close(&text, &mut runs, &mut start, now);
                    if params.is_empty() {
                        now = Sgr::default();
                    } else {
                        let numbers: Vec<u32> = params.split([';', ':']).map(|part| part.parse().unwrap_or(0)).collect();
                        now.apply(&numbers, theme);
                    }
                } else if let Some(title) = sequence.strip_prefix("\u{1b}]") {
                    put(&mut text, "]");
                    put(&mut text, title.strip_suffix("\u{1b}\\").unwrap_or(title));
                }
            }
        }
    }
    close(&text, &mut runs, &mut start, now);
    (text, runs)
}

/// What a kind of the protocol is drawn as. A kind that is not in this is `Unknown`, which says what the node says, and what is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Stack,
    Card,
    Section,
    Rule,
    Spacer,
    Words,
    Markdown,
    Code,
    Diff,
    Ansi,
    Pairs,
    Badge,
    Keys,
    Icon,
    Spinner,
    Elapsed,
    Progress,
    List,
    Item,
    Tabs,
    Seg,
    Status,
    Field,
    Overlay,
    Unknown,
    Button,
    Table,
    Select,
    Switch,
    /// A picture that a plugin PROCESS sent (b2696): from its folder or as bytes, which the host checked and kept as a file of its own. It is not a kind that the hello claims.
    Image,
}

/// The tone of a card that stands on `on`: raised off the page or off a well, and a well when what it stands on is already raised
/// or floats (a raised card in a raised one is not allowed).
fn card_tone(on: Tone) -> Tone {
    match on {
        Tone::Ground | Tone::Sunken | Tone::Well => Tone::Raised,
        Tone::Raised | Tone::Floating | Tone::Card | Tone::Panel => Tone::Sunken,
    }
}

/// The tone of a well (code, a diff, a field, a track) in what stands on `on`: one step sunk, and raised out of a well.
fn well_tone(on: Tone) -> Tone {
    if on == Tone::Sunken { Tone::Raised } else { Tone::Sunken }
}

fn shape(kind: &str) -> Shape {
    match kind {
        "col" | "row" => Shape::Stack,
        "card" | "tool" | "agent" => Shape::Card,
        "section" => Shape::Section,
        "rule" => Shape::Rule,
        "spacer" => Shape::Spacer,
        "text" | "toast" => Shape::Words,
        "md" => Shape::Markdown,
        "code" => Shape::Code,
        "diff" => Shape::Diff,
        "ansi" | "rows" => Shape::Ansi,
        "kv" => Shape::Pairs,
        "badge" => Shape::Badge,
        "kbd" => Shape::Keys,
        "icon" => Shape::Icon,
        "spinner" => Shape::Spinner,
        "elapsed" => Shape::Elapsed,
        "progress" => Shape::Progress,
        "list" => Shape::List,
        "item" => Shape::Item,
        "tabs" => Shape::Tabs,
        "seg" => Shape::Seg,
        "status" => Shape::Status,
        "editor" | "input" => Shape::Field,
        "overlay" => Shape::Overlay,
        "button" => Shape::Button,
        "table" => Shape::Table,
        "select" => Shape::Select,
        "switch" => Shape::Switch,
        "image" => Shape::Image,
        _ => Shape::Unknown,
    }
}

/// The most points that a side of a picture node is drawn at: a node that says more is held to it.
const PICTURE_SIDE_MOST: f32 = 640.0;
/// The longest side of a picture that its node gives no size to, where the picture is larger: it is drawn at its own size when it is smaller.
const PICTURE_SIDE_DEFAULT: f32 = 240.0;

/// The size in points that a picture node is drawn at: the `w` and `h` that the node says (one of them alone keeps the picture's own shape), else the picture's own size in pixels
/// (`pw`, `ph`) brought down to `PICTURE_SIDE_DEFAULT` on its longer side. No side is less than a point or more than `PICTURE_SIDE_MOST`, and a number that is no number, or not
/// positive, is as if it was not said.
fn fit_box(pw: u32, ph: u32, w: Option<f32>, h: Option<f32>) -> (f32, f32) {
    let (pw, ph) = (pw.max(1) as f32, ph.max(1) as f32);
    let held = |side: f32| side.clamp(1.0, PICTURE_SIDE_MOST);
    let said = |side: Option<f32>| side.filter(|side| side.is_finite() && *side > 0.0);
    match (said(w), said(h)) {
        (Some(w), Some(h)) => (held(w), held(h)),
        (Some(w), None) => (held(w), held(held(w) * ph / pw)),
        (None, Some(h)) => (held(held(h) * pw / ph), held(h)),
        (None, None) => {
            let scale = (PICTURE_SIDE_DEFAULT / pw.max(ph)).min(1.0);
            (held(pw * scale), held(ph * scale))
        }
    }
}

/// The file of a picture node that a window may draw: only a document that a plugin sent, and only a file of the host's own folder of checked pictures. A program in a pane that writes
/// a path into a node of this kind gets the words of the node's `alt` and no file opened, and neither does a path that a document of another computer carries.
fn drawable(file: Option<&str>, plugin: bool) -> Option<&str> {
    file.filter(|file| plugin && crate::plugin_proto::picture::is_kept(file))
}

/// The words a node says of itself, which is what a kind that is not known is drawn as.
fn said_by(node: &tsp::SurfaceNode) -> Option<&Value> {
    ["spans", "text", "label", "head", "title"].iter().find_map(|key| node.props.get(*key).filter(|value| !matches!(value, Value::Null)))
}

// ---- drawing ----------------------------------------------------------------------------------

/// What every node is drawn with.
struct Ctx<'a> {
    theme: Theme,
    mono: &'a SharedString,
    surface: &'a tsp::Surface,
    view: &'a WeakEntity<TspView>,
    fields: &'a Fields,
    lists: &'a Lists,
    /// The window the document is drawn in, when it has one to ask about focus: a block of the chat has none, and no field there has focus.
    window: Option<&'a Window>,
    /// The document is a plugin's: a field of it that is empty has a caret only where the plugin says where it is (a program in a pane
    /// has its own caret drawn there always).
    plugin: bool,
    cx: &'a App,
}

impl Ctx<'_> {
    fn node(&self, id: &str, on: Tone) -> Option<AnyElement> {
        let node = self.surface.nodes.get(id)?;
        // The Ask dialog is the window's card (`ask_card`), whichever of its two shapes it is and wherever the program puts it.
        if node.hidden() || tsp::is_ask_root(node) {
            return None;
        }
        let theme = self.theme;
        let p = &node.props;
        // The nodes that are called the same here: what the painter writes alike.
        let el = match shape(&node.kind) {
            Shape::Stack => self.stack(id, node, on),
            Shape::Card => self.card(id, node, on),
            Shape::Section => self.section(id, node, on),
            Shape::Rule => self.rule(node),
            Shape::Spacer => self.spacer(node),
            Shape::Words => words(p.get("spans").or(p.get("text")), &theme, base_colour(node, &theme, theme.text), BODY)?,
            Shape::Markdown => self.markdown(id, node),
            Shape::Code => self.code(id, node, on),
            Shape::Diff => self.diff(node, on),
            Shape::Ansi => self.ansi_block(node, on),
            Shape::Pairs => self.pairs(node),
            Shape::Badge => self.badge(node, on),
            Shape::Keys => self.keys(node, on),
            Shape::Icon => self.icon(node),
            Shape::Spinner => self.spinner(id, node),
            Shape::Elapsed => self.elapsed(node),
            Shape::Progress => self.progress(node, on),
            Shape::List => self.list(id, node, on),
            Shape::Item => self.item(id, id, node, false, on),
            Shape::Tabs => self.tabs(id, node),
            Shape::Seg => self.seg(id, node),
            Shape::Status => self.status(node),
            Shape::Field => self.field(id, node, on),
            Shape::Overlay => self.overlay(id, node),
            // A kind that this does not know is what it says, and what is in it: never a hole.
            Shape::Unknown => self.unknown(id, node, on),
            Shape::Button => self.button(id, node),
            Shape::Table => self.table(id, node, on),
            Shape::Select => self.select(id, node, on),
            Shape::Switch => self.switch(id, node),
            Shape::Image => self.image(id, node, on),
        };
        Some(if click_of(node).is_some() { self.pointing(id, el) } else { el })
    }

    /// An element that a click on it is told for: a `pointer` event for the node, with what the node says it does.
    fn pointing(&self, id: &str, el: AnyElement) -> AnyElement {
        let (view, node, name) = (self.view.clone(), id.to_string(), format!("tsp-act-{id}"));
        let button = div()
            .id(SharedString::from(name.clone()))
            .flex_none()
            .cursor_pointer()
            .on_click(move |event: &ClickEvent, _window, cx| {
                let (view, node) = (view.clone(), node.clone());
                let at = event.position();
                view.update(cx, |this, cx| this.node_clicked(&node, (f32::from(at.x), f32::from(at.y)), cx)).ok();
            })
            .child(el);
        probe::named(button, move || name).into_any_element()
    }

    fn children(&self, node: &tsp::SurfaceNode, on: Tone) -> Vec<AnyElement> {
        node.children.iter().filter_map(|child| self.node(child, on)).collect()
    }

    fn spacer(&self, node: &tsp::SurfaceNode) -> AnyElement {
        if node.props.contains_key("grow") {
            div().flex_1().into_any_element()
        } else {
            div().h(px(MD)).flex_none().into_any_element()
        }
    }

    fn elapsed(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let age = node.props.get("age").and_then(Value::as_u64).unwrap_or(0) / 1000;
        let shown = crate::elapsed::took_secs(age);
        div().text_size(px(SMALL)).text_color(self.theme.text_dim).child(SharedString::from(shown)).into_any_element()
    }

    /// `col` and `row`: what is in them one after the other, with the room the program says.
    fn stack(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let children = self.children(node, on);
        Self::stack_shell(node, children)
    }

    #[inline(never)]
    fn stack_shell(node: &tsp::SurfaceNode, children: Vec<AnyElement>) -> AnyElement {
        let p = &node.props;
        let row = node.kind == "row";
        let gap = space(p.get("gap"), if row { SM } else { XS });
        let pad = space(p.get("pad").or(p.get("padding")), 0.0);
        let align = text_of(node, "align");
        let justify = text_of(node, "justify");
        div()
            .flex()
            .min_w_0()
            .when(row, |el| el.flex_row().items_center())
            .when(!row, |el| el.flex_col().w_full())
            .when(row && flag(node, "wrap"), |el| el.flex_wrap())
            .gap(px(gap))
            .p(px(pad))
            .when(p.contains_key("grow"), |el| el.flex_1())
            .when(align == Some("start"), |el| el.items_start())
            .when(align == Some("center"), |el| el.items_center())
            .when(align == Some("end"), |el| el.items_end())
            .when(justify == Some("center"), |el| el.justify_center())
            .when(justify == Some("end"), |el| el.justify_end())
            .when(justify == Some("between"), |el| el.justify_between())
            .children(children)
            .into_any_element()
    }

    /// A card: a raised piece of the page with its head, as the settings do theirs. The page it stands on is the ground; in
    /// something that is raised already it is a well.
    fn card(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let tone = card_tone(on);
        let children = self.children(node, tone);
        self.card_shell(node, tone, children)
    }

    #[inline(never)]
    fn card_shell(&self, node: &tsp::SurfaceNode, tone: Tone, children: Vec<AnyElement>) -> AnyElement {
        let theme = self.theme;
        let head = words(node.props.get("head"), &theme, theme.text, BODY).map(|head| div().font_weight(FontWeight::SEMIBOLD).child(head));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(SM))
            .p(px(MD))
            .rounded(px(R_PANEL))
            .tone(&theme, tone)
            .when_some(head, |card, head| card.child(head))
            .children(children)
            .into_any_element()
    }

    /// A section: a quiet heading and what belongs under it, set apart by room and not by a line.
    fn section(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let children = self.children(node, on);
        self.section_shell(node, children)
    }

    #[inline(never)]
    fn section_shell(&self, node: &tsp::SurfaceNode, children: Vec<AnyElement>) -> AnyElement {
        let theme = self.theme;
        let head = words(node.props.get("head"), &theme, theme.text_dim, SMALL).map(|head| div().font_weight(FontWeight::SEMIBOLD).child(head));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(SM))
            .pt(px(SM))
            .when_some(head, |section, head| section.child(head))
            .children(children)
            .into_any_element()
    }

    /// A rule: one point between two groups, with a word on it when it has one.
    fn rule(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let label = words(node.props.get("label"), &theme, theme.text_faint, 11.0);
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(SM))
            .py(px(XS))
            .when_some(label, |rule, label| rule.child(label))
            .child(div().flex_1().child(design::divider(&theme, Tone::Ground)))
            .into_any_element()
    }

    /// Markdown, in the look the chat gives it.
    fn markdown(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let whole = text_of(node, "text").unwrap_or("");
        let clipped = clip_lines(whole, MOST_MARKDOWN);
        let left = whole.len() - clipped.len();
        // The rows of a table that have no pipe at the start have one given them, as in the chat: the library drops the rows that begin with a mark.
        let text = crate::chat_ui::with_leading_pipes(clipped).into_owned();
        let key = key_of(id);
        div()
            .w_full()
            .min_w_0()
            .text_size(px(BODY))
            .text_color(theme.text)
            .child(crate::chat_ui::in_pieces(("tsp-md", key), &text, move |id, words| {
                TextView::markdown(id, words)
                    .style(crate::chat_ui::prose_style(theme))
                    .text_color(theme.text)
                    .on_link_click(|url, _, _, cx| crate::links::clicked(url, cx))
            }))
            .when(left > 0, |page| page.child(div().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(tr_f!("{count} more bytes", count = crate::diff::thousands(left))))))
            .into_any_element()
    }

    /// A block of code: a well, in the font of code, with the colours of its language when it is known.
    fn code(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let well = well_tone(on);
        let text = text_of(node, "text").unwrap_or("");
        let path = text_of(node, "path");
        let lang = text_of(node, "lang")
            .or(text_of(node, "language"))
            .and_then(|name| highlight::Lang::from_path(std::path::Path::new(&format!("x.{name}"))))
            .or_else(|| path.and_then(|path| highlight::Lang::from_path(std::path::Path::new(path))));
        let shown = cut(text, MOST_LINES);
        let runs: Vec<(Range<usize>, HighlightStyle)> = match lang.filter(|_| !highlight::too_big(&shown.0)) {
            Some(lang) => {
                let palette = highlight::palette_on(&theme, design::fill(&theme, well));
                highlight::cached_spans(lang, &shown.0)
                    .iter()
                    .filter(|span| !palette.is_text(span.kind))
                    .map(|span| (span.range.clone(), HighlightStyle { color: Some(palette.color(span.kind)), ..Default::default() }))
                    .collect()
            }
            None => Vec::new(),
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(XS))
            .p(px(MD))
            .rounded(px(R_CONTROL))
            .tone(&theme, well)
            .when_some(path, |well, path| well.child(div().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(path.to_string()))))
            .child(
                div()
                    .w_full()
                    .overflow_x_hidden()
                    .font_family(self.mono.clone())
                    .text_size(px(CODE))
                    .line_height(px(CODE * 1.5))
                    .text_color(theme.text)
                    .child(StyledText::new(SharedString::from(shown.0)).with_highlights(runs)),
            )
            .when(shown.1 > 0, |well| well.child(more(shown.1, &theme)))
            .into_any_element()
    }

    /// A change, as the Changes panel shows one: each line on a tint of its side.
    fn diff(&self, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let well = well_tone(on);
        let text = text_of(node, "text").unwrap_or("");
        let (shown, left) = cut(text, MOST_LINES);
        let ground = design::fill(&theme, well);
        let (added, removed) = (mix(ground, theme.diff_add(), theme.diff_wash(0.16)), mix(ground, theme.diff_del(), theme.diff_wash(0.16)));
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .py(px(SM))
            .rounded(px(R_CONTROL))
            .tone(&theme, well)
            .font_family(self.mono.clone())
            .text_size(px(CODE))
            .children(shown.split('\n').map(|line| {
                let (fill, ink) = match line.chars().next() {
                    Some('+') if !line.starts_with("+++") => (Some(added), theme.text),
                    Some('-') if !line.starts_with("---") => (Some(removed), theme.text),
                    Some('@') => (None, theme.text),
                    _ => (None, theme.text_dim),
                };
                div()
                    .w_full()
                    .px(px(MD))
                    .min_h(px(CODE * 1.5))
                    .line_height(px(CODE * 1.5))
                    .text_color(ink)
                    .when_some(fill, |row, fill| row.bg(fill))
                    .child(SharedString::from(line.replace('\t', "    ")))
            }))
            .when(left > 0, |well| well.child(div().px(px(MD)).child(more(left, &theme))))
            .into_any_element()
    }

    /// Text that has colours in it, as a terminal wrote it: lines in the font of code.
    fn ansi_block(&self, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let (lines, left): (Vec<String>, usize) = if node.kind == "rows" {
            let all: Vec<&str> = node.props.get("lines").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
            (all.iter().take(MOST_LINES).map(|line| clip(line, MOST_LINE).to_string()).collect(), all.len().saturating_sub(MOST_LINES))
        } else {
            let (shown, left) = cut(text_of(node, "text").unwrap_or(""), MOST_LINES);
            (shown.split('\n').map(|line| line.trim_end_matches('\r').to_string()).collect(), left)
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .p(px(MD))
            .rounded(px(R_CONTROL))
            .tone(&theme, well_tone(on))
            .font_family(self.mono.clone())
            .text_size(px(CODE))
            .line_height(px(CODE * 1.5))
            .text_color(theme.text)
            .children(lines.iter().map(|line| {
                let (text, runs) = ansi_line(line, &theme);
                div().w_full().min_h(px(CODE * 1.5)).child(StyledText::new(SharedString::from(text)).with_highlights(runs))
            }))
            .when(left > 0, |well| well.child(more(left, &theme)))
            .into_any_element()
    }

    /// Pairs of a name and what it is: two columns that line up, and no lines.
    fn pairs(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let items: Vec<&Value> = node.props.get("items").and_then(Value::as_array).into_iter().flatten().collect();
        let widest = items.iter().map(|item| rich(item.get("k"), &theme).0.chars().count()).max().unwrap_or(0);
        let key_width = (widest as f32 * 7.0 + XS).clamp(64.0, 220.0);
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(XS))
            .children(items.into_iter().map(|item| {
                div()
                    .w_full()
                    .flex()
                    .gap(px(MD))
                    .child(div().w(px(key_width)).flex_none().children(words(item.get("k"), &theme, theme.text_dim, SMALL)))
                    .child(div().flex_1().min_w_0().children(words(item.get("v"), &theme, theme.text, SMALL)))
            }))
            .into_any_element()
    }

    /// A chip of a tone: the word on a small tint of the colour that stands for it.
    fn badge(&self, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let tone = text_of(node, "tone").and_then(|word| tone_colour(word, &theme));
        let (fill, ink) = match tone {
            Some(colour) => (mix(design::fill(&theme, on), colour, 0.20), colour),
            None => (design::selected(&theme, on), theme.text_dim),
        };
        let label = words(node.props.get("text").or(node.props.get("label")), &theme, ink, 11.0);
        div()
            .flex_none()
            .h(px(controls::CAP))
            .px(px(SM))
            .flex()
            .items_center()
            .rounded(px(R_SMALL))
            .bg(fill)
            .font_weight(FontWeight::MEDIUM)
            .children(label)
            .into_any_element()
    }

    /// Key caps, each a small tone of its own on what it stands on, as lit as the neutral badge is. The library's cap is made for a
    /// menu, where it stands on what floats; on the page of a light window it is a tone away from the page and cannot be seen.
    fn keys(&self, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let fill = design::selected(&theme, on);
        let caps = node.props.get("keys").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(key_name);
        div().flex_none().flex().items_center().gap(px(2.0)).children(caps.map(|cap| controls::key_cap_over(cap, theme.text_dim, fill))).into_any_element()
    }

    /// A picture of our own set when the name is one of it, else a quiet dot in its place.
    fn icon(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let colour = base_colour(node, &theme, theme.text_dim);
        match text_of(node, "name").and_then(icon_path) {
            Some(path) => crate::workspace::glyph(path, controls::ICON, colour).into_any_element(),
            None => match text_of(node, "name").or(text_of(node, "glyph")).filter(|glyph| glyph.chars().count() == 1) {
                Some(glyph) => div().flex_none().text_size(px(BODY)).text_color(colour).child(SharedString::from(glyph.to_string())).into_any_element(),
                None => widgets::dot(colour, 5.0).flex_none().into_any_element(),
            },
        }
    }

    /// `image`: the picture that the host kept for the node (`file`, with its size in pixels as `pw` and `ph`), drawn through the bounded cache (`picture_cache::source`) at the size that
    /// `fit_box` gives. Only a plugin's document draws one, and only a file in the host's own folder of checked pictures (`picture::is_kept`): a path that anything else wrote into a node is
    /// never opened. What a picture that is not drawn leaves is its `alt` words, quietly, or nothing.
    fn image(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let p = &node.props;
        let file = drawable(p.get("file").and_then(Value::as_str), self.plugin);
        let Some(file) = file else {
            let alt = text_of(node, "alt").map(str::trim).filter(|alt| !alt.is_empty());
            return match alt {
                Some(alt) => div()
                    .flex_none()
                    .max_w_full()
                    .px(px(SM))
                    .py(px(XS))
                    .rounded(px(R_SMALL))
                    .tone(&theme, well_tone(on))
                    .text_size(px(SMALL))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(alt.to_string()))
                    .into_any_element(),
                None => div().into_any_element(),
            };
        };
        let side = |key: &str| p.get(key).and_then(Value::as_f64).map(|side| side as f32);
        let pixels = |key: &str| p.get(key).and_then(Value::as_u64).map_or(1, |side| side.min(u64::from(u32::MAX)) as u32);
        let (w, h) = fit_box(pixels("pw"), pixels("ph"), side("w"), side("h"));
        let name = format!("tsp-image-{id}");
        probe::named(
            div()
                .relative()
                .flex_none()
                .w(px(w))
                .h(px(h))
                .max_w_full()
                .child(img(crate::picture_cache::source(file.to_string())).size_full().rounded(px(R_SMALL)).object_fit(ObjectFit::Contain)),
            move || name.clone(),
        )
        .into_any_element()
    }

    fn spinner(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let label = words(node.props.get("label"), &theme, theme.text_dim, BODY);
        div()
            .flex()
            .items_center()
            .gap(px(SM))
            .child(widgets::breathing(widgets::dot(theme.working(), 7.0), SharedString::from(format!("tsp-spin-{id}"))))
            .children(label)
            .into_any_element()
    }

    /// A thin bar on a well, and the words and the number beside it.
    fn progress(&self, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let value = node.props.get("value").and_then(Value::as_f64).map(|v| v.clamp(0.0, 1.0) as f32);
        let label = words(node.props.get("label"), &theme, theme.text_dim, SMALL);
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(SM))
            .children(label)
            .child(
                div()
                    .flex_1()
                    .min_w(px(96.0))
                    .h(px(4.0))
                    .rounded(px(R_FULL))
                    .tone(&theme, well_tone(on))
                    .child(div().h_full().rounded(px(R_FULL)).bg(if value.unwrap_or(0.0) >= 1.0 { theme.ok } else { theme.text_dim }).w(relative(value.unwrap_or(0.0)))),
            )
            .when_some(value, |row, value| {
                row.child(div().text_size(px(SMALL)).text_color(theme.text_dim).child(SharedString::from(format!("{:.0}%", value * 100.0))))
            })
            .into_any_element()
    }

    /// A list: rows of 32 that the pointer lights and the program's cursor picks out. A long one scrolls inside itself, and follows the
    /// cursor of the program; one that is too long to build shows the rows around the one that is picked.
    fn list(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let selected = text_of(node, "selected");
        let all: Vec<&String> = node.children.iter().filter(|child| self.surface.nodes.get(*child).is_some_and(|row| !row.hidden())).collect();
        let picked = all.iter().position(|row| is_picked(row, selected));
        let (start, end) = window_of(all.len(), picked);
        let rows = &all[start..end];
        let here = picked.filter(|at| (start..end).contains(at)).map(|at| at - start);
        let (above, below) = (start, all.len() - end);
        let mut shown: Vec<AnyElement> = Vec::new();
        if above > 0 {
            shown.push(more_rows(above, true, &theme));
        }
        shown.extend(rows.iter().enumerate().filter_map(|(at, row)| {
            let node = self.surface.nodes.get(*row)?;
            Some(if node.kind == "item" { self.item(row, id, node, here == Some(at), on) } else { self.node(row, on)? })
        }));
        if below > 0 {
            shown.push(more_rows(below, false, &theme));
        }
        let body = div().w_full().flex().flex_col().children(shown);
        if rows.len() <= LIST_ROWS {
            return body.into_any_element();
        }
        // The row that the program picked is scrolled into view when it changes and not otherwise: a hand that scrolled is not fought.
        let handle = {
            let mut lists = self.lists.borrow_mut();
            let state = lists.entry(id.to_string()).or_default();
            if state.picked.as_deref() != selected {
                state.picked = selected.map(str::to_string);
                if let Some(at) = here {
                    state.handle.scroll_to_item(at + usize::from(above > 0));
                }
            }
            state.handle.clone()
        };
        body.id(SharedString::from(format!("tsp-list-{id}"))).max_h(px(ROW * LIST_ROWS as f32)).overflow_y_scroll().track_scroll(&handle).into_any_element()
    }

    /// A row of a list: a tick, the words, and what is beside them; a click on it picks it.
    fn item(&self, id: &str, list: &str, node: &tsp::SurfaceNode, picked: bool, on: Tone) -> AnyElement {
        let theme = self.theme;
        let p = &node.props;
        let ticked = text_of(node, "icon") == Some("check");
        let label = words(p.get("label"), &theme, base_colour(node, &theme, theme.text), BODY);
        let detail = words(p.get("detail"), &theme, theme.text_dim, SMALL);
        let value = words(p.get("value"), &theme, theme.text, SMALL);
        let (view, list, item) = (self.view.clone(), list.to_string(), id.to_string());
        let row = div()
            .id(SharedString::from(format!("tsp-item-{id}")))
            .w_full()
            .h(px(ROW))
            .flex_none()
            .px(px(MD))
            .flex()
            .items_center()
            .gap(px(SM))
            .rounded(px(R_CONTROL))
            .cursor_pointer()
            .when(picked, |row| row.selected_tone(&theme, on))
            .when(!picked, |row| row.hover_tone(&theme, on))
            .pressed_tone(&theme, on)
            .on_click(move |event: &ClickEvent, _window, cx| {
                let (view, list, item) = (view.clone(), list.clone(), item.clone());
                let at = event.position();
                view.update(cx, |this, cx| this.item_clicked(&list, &item, (f32::from(at.x), f32::from(at.y)), cx)).ok();
            })
            .child(div().w(px(controls::ICON)).flex_none().children(ticked.then(|| crate::workspace::glyph(assets::CHECK, controls::ICON, theme.text))))
            .child(div().flex_1().min_w_0().truncate().children(label))
            .children(detail.map(|detail| div().max_w(relative(0.4)).truncate().child(detail)))
            .children(value);
        probe::named(row, || format!("tsp-item-{id}")).into_any_element()
    }

    /// Tabs: the track of the segmented control, and the tab that is active raised in it.
    fn tabs(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let active = text_of(node, "active").map(str::to_string);
        let tabs: Vec<(String, String)> = node
            .props
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|tab| (tab.get("id").and_then(Value::as_str).unwrap_or("").to_string(), rich(tab.get("label"), &theme).0))
            .collect();
        let track = controls::segmented(theme).children(tabs.into_iter().map(|(tab, label)| {
            let on = active.as_deref() == Some(tab.as_str());
            let (view, node, item) = (self.view.clone(), id.to_string(), tab.clone());
            let name = format!("tsp-tab-{id}-{tab}");
            probe::named(
                controls::segment(SharedString::from(name.clone()), label, on, theme).on_click(move |event: &ClickEvent, _window, cx| {
                    let (view, node, item) = (view.clone(), node.clone(), item.clone());
                    let at = event.position();
                    view.update(cx, |this, cx| this.tab_clicked(&node, &item, (f32::from(at.x), f32::from(at.y)), cx)).ok();
                }),
                move || name,
            )
        }));
        div().flex().child(track).into_any_element()
    }

    /// `seg`: a piece of the status line, or, with choices in it, the segmented control.
    fn seg(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        if node.props.contains_key("items") {
            return self.tabs(id, node);
        }
        words(node.props.get("spans").or(node.props.get("text")), &theme, base_colour(node, &theme, theme.text_dim), SMALL)
            .unwrap_or_else(|| div().into_any_element())
    }

    /// The status line: one quiet line of what the program says of itself.
    fn status(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .min_h(px(24.0))
            .flex()
            .items_center()
            .gap(px(MD))
            .text_size(px(SMALL))
            .text_color(theme.text_dim)
            .children(self.children(node, Tone::Ground))
            .into_any_element()
    }

    /// What a kind that is not known is: its words, and what is in it.
    fn unknown(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let said = words(said_by(node), &theme, theme.text, BODY);
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(XS))
            .children(said)
            .children(self.children(node, on))
            .into_any_element()
    }

    /// An overlay that is not the Ask dialog: a sheet over the page, opaque, with a shadow and no outline.
    fn overlay(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let width = match text_of(node, "size") {
            Some("sm") => 360.0,
            Some("lg") => 720.0,
            _ => 520.0,
        };
        let head = words(node.props.get("head"), &theme, theme.text, 14.0).map(|head| div().font_weight(FontWeight::SEMIBOLD).px(px(XS)).child(head));
        let sheet = div()
            .id(SharedString::from(format!("tsp-overlay-{id}")))
            .w(px(width))
            .max_w(relative(0.94))
            .max_h(relative(0.8))
            .overflow_y_scroll()
            .occlude()
            .flex()
            .flex_col()
            .gap(px(SM))
            .p(px(MD))
            .rounded(px(R_PANEL))
            .tone(&theme, Tone::Floating)
            .when_some(head, |sheet, head| sheet.child(head))
            .children(self.children(node, Tone::Floating));
        let anchored_low = text_of(node, "anchor") == Some("bottom");
        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full()
            .flex()
            .justify_center()
            .when(anchored_low, |layer| layer.items_end().pb(px(LG)))
            .when(!anchored_low, |layer| layer.items_center())
            .child(probe::named(sheet, || "tsp-overlay".to_string()))
            .into_any_element()
    }

    /// The text field of an `editor` or an `input`: the library's engine while it has the keyboard, and else the text as the
    /// program has it, with its caret.
    fn field(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let well = well_tone(on);
        let line = px(FIELD_LINE);
        let p = &node.props;
        let prompt = words(p.get("prompt"), &theme, theme.text_dim, BODY);
        let held = self.fields.borrow();
        let engine = held.get(id);
        let focused = engine.is_some_and(|editing| self.window.is_some_and(|window| editing.state.focus_handle(self.cx).is_focused(window)));
        let name = format!("tsp-editor-{id}");
        let body: AnyElement = match engine.filter(|_| focused) {
            Some(editing) => {
                let view = self.view.clone();
                div()
                    .flex_1()
                    .min_w_0()
                    .line_height(line)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        let interrupt = interrupts(&event.keystroke);
                        if matches!(key, "escape" | "up" | "down" | "tab") || interrupt {
                            let (view, key) = (view.clone(), if interrupt { "ctrl-c" } else { key }.to_string());
                            view.update(cx, |this, cx| this.field_key(&key, window, cx)).ok();
                        }
                    })
                    .child(Textarea::new(&editing.state).appearance(false).bordered(false).p(px(0.0)).text_size(px(BODY)).line_height(line))
                    .into_any_element()
            }
            None => {
                let text = text_of(node, "text").unwrap_or("");
                let hint = rich(p.get("placeholder"), &theme).0;
                let cursor = p.get("cursor").and_then(Value::as_u64).map(|at| at as usize);
                let (view, node) = (self.view.clone(), id.to_string());
                div()
                    .id(SharedString::from(name.clone()))
                    .flex_1()
                    .min_w_0()
                    .cursor_text()
                    .text_size(px(BODY))
                    .line_height(line)
                    .text_color(theme.text)
                    .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                        let (view, node) = (view.clone(), node.clone());
                        view.update(cx, |this, cx| this.field_clicked(&node, window, cx)).ok();
                    })
                    .child(if self.plugin && text.is_empty() && cursor.is_none() {
                        div().text_color(theme.text_faint).child(SharedString::from(hint.to_string())).into_any_element()
                    } else {
                        caret_text(text, cursor, &hint, &theme, design::fill(&theme, well))
                    })
                    .into_any_element()
            }
        };
        let well = div()
            .w_full()
            .min_h(px(controls::CONTROL + XS))
            .px(px(MD))
            .py(px(SM))
            .flex()
            .items_start()
            .gap(px(SM))
            .rounded(px(R_CONTROL))
            .tone(&theme, well)
            .when(focused, |this| this.keyed(&theme, well))
            .children(prompt.map(|prompt| div().flex_none().h(line).flex().items_center().child(prompt)))
            .child(body);
        probe::named(well, move || name).into_any_element()
    }
}

/// The kinds that a plugin's screen needs besides those above (`tsp::blocks` reads what they say): a button, a table, a choice and a
/// switch. A pane's program may use them as well.
impl Ctx<'_> {
    /// `button`: a small button with words in it, the one fill of the place when its tone is `accent`. A press is a `pointer` event for
    /// the node, with what `actions.click` says; one that is `disabled` is faint and does nothing.
    fn button(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let button = blocks::Button::of(node);
        let name = format!("tsp-button-{id}");
        let (view, target) = (self.view.clone(), id.to_string());
        let look = div()
            .id(SharedString::from(name.clone()))
            .h(px(22.0))
            .px(px(9.0))
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(crate::controls::RADIUS))
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM);
        let look = if button.primary {
            let fills = design::primary(&theme);
            look.bg(fills.fill).text_color(fills.ink).hover(move |style| style.bg(fills.hover)).active(move |style| style.bg(fills.pressed))
        } else {
            let ink = button.tone.as_deref().and_then(|word| tone_colour(word, &theme)).unwrap_or(theme.text_dim);
            look.text_color(ink).hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised)
        };
        let look = if button.disabled {
            look.opacity(controls::DISABLED)
        } else {
            look.cursor_pointer().on_click(move |event: &ClickEvent, _window, cx| {
                let (view, target) = (view.clone(), target.clone());
                let at = event.position();
                view.update(cx, |this, cx| this.node_clicked(&target, (f32::from(at.x), f32::from(at.y)), cx)).ok();
            })
        };
        probe::named(look.child(SharedString::from(button.label)), move || name).into_any_element()
    }

    /// `switch`: the library's switch, with the words of its label beside it. Flipping it, by the switch or by its words, is a `pointer`
    /// event for the node (`actions.click`, or `toggle`): the program holds what is on, so the switch shows what the document says and
    /// no more.
    fn switch(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let switch = blocks::Switch::of(node);
        let name = format!("tsp-switch-{id}");
        let (view, target) = (self.view.clone(), id.to_string());
        let (label_view, label_target) = (view.clone(), target.clone());
        let control = Switch::new(SharedString::from(format!("{name}-switch")))
            .checked(switch.on)
            .disabled(switch.disabled)
            .on_click(move |_flipped: &bool, _window, cx| {
                let (view, target) = (view.clone(), target.clone());
                view.update(cx, |this, cx| this.switched(&target, cx)).ok();
            });
        // The words flip it too, as the label of a switch does; they are no part of the switch, so a press is one event and not two.
        let label = div()
            .id(SharedString::from(format!("{name}-label")))
            .flex()
            .items_center()
            .children(words(node.props.get("label").or(node.props.get("text")), &theme, theme.text, BODY))
            .when(!switch.disabled, |label| {
                label.cursor_pointer().on_click(move |_: &ClickEvent, _window, cx| {
                    let (view, target) = (label_view.clone(), label_target.clone());
                    view.update(cx, |this, cx| this.switched(&target, cx)).ok();
                })
            });
        let row = div().id(SharedString::from(name.clone())).self_start().flex().items_center().gap(px(SM)).child(div().flex().flex_none().child(control)).child(label);
        probe::named(row, move || name).into_any_element()
    }

    /// `select`: a few choices are the segmented control, and more are a button that opens a menu under itself. A choice that is picked
    /// is a `pointer` event for `<node id>/<choice id>`, with what `actions.click` says (`select` when it says none).
    fn select(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let select = blocks::Select::of(node);
        let caption = words(node.props.get("label"), &theme, theme.text_dim, SMALL);
        let control: AnyElement = if select.segmented() {
            let track = controls::segmented(theme).children(select.choices.iter().map(|choice| {
                let on = select.value.as_deref() == Some(choice.id.as_str());
                let name = format!("tsp-select-{id}-{}", choice.id);
                let (view, target, pick) = (self.view.clone(), id.to_string(), choice.id.clone());
                probe::named(
                    controls::segment(SharedString::from(name.clone()), choice.label.clone(), on, theme).on_click(move |_: &ClickEvent, _window, cx| {
                        let (view, target, pick) = (view.clone(), target.clone(), pick.clone());
                        view.update(cx, |this, cx| this.select_picked(&target, &pick, cx)).ok();
                    }),
                    move || name,
                )
            }));
            div().flex().child(track).into_any_element()
        } else {
            let name = format!("tsp-select-{id}");
            let (view, target) = (self.view.clone(), id.to_string());
            let shown = select.shown().map(str::to_string).unwrap_or_else(|| select.placeholder.clone());
            let ink = if select.shown().is_some() { theme.text } else { theme.text_faint };
            let trigger = div()
                .id(SharedString::from(name.clone()))
                .h(px(controls::CONTROL))
                .min_w(px(120.0))
                .px(px(MD))
                .flex()
                .items_center()
                .gap(px(SM))
                .rounded(px(R_CONTROL))
                .tone(&theme, well_tone(on))
                .text_size(px(BODY))
                .text_color(ink)
                .when(!select.disabled, |trigger| {
                    trigger.cursor_pointer().on_click(move |event: &ClickEvent, window, cx| {
                        let (view, target) = (view.clone(), target.clone());
                        let at = event.position();
                        view.update(cx, |this, cx| this.open_select(&target, (f32::from(at.x), f32::from(at.y)), window, cx)).ok();
                    })
                })
                .when(select.disabled, |trigger| trigger.opacity(controls::DISABLED))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(shown)))
                .child(crate::workspace::glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint));
            probe::named(trigger, move || name).into_any_element()
        };
        let note = (select.cut > 0).then(|| more(select.cut, &theme));
        div().flex().flex_col().gap(px(XS)).children(caption).child(control).children(note).into_any_element()
    }

    /// `table`: a head in the quiet words of a label over a hairline, then a line for each row with a hairline between, in columns
    /// that the program may give a width and a way to set their cells. A cell is words or a node (a badge, a button). Rows past the
    /// most are left out, and the table says how many.
    fn table(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let table = blocks::Table::of(node, &|row| blocks::row_cells(self.surface, row));
        let column = |at: usize, content: AnyElement| {
            let col = table.cols.get(at);
            let (align, width) = (col.map(|col| col.align).unwrap_or_default(), col.and_then(|col| col.width));
            let cell = div().min_w_0().flex().items_center().overflow_hidden();
            let cell = match width {
                Some(width) => cell.w(px(width)).flex_none(),
                None => cell.flex_1(),
            };
            match align {
                blocks::Align::Start => cell.justify_start(),
                blocks::Align::Center => cell.justify_center(),
                blocks::Align::End => cell.justify_end(),
            }
            .child(content)
            .into_any_element()
        };
        let line = |cells: Vec<AnyElement>| div().w_full().min_h(px(28.0)).px(px(SM)).flex().items_center().gap(px(MD)).children(cells);
        let head = table.has_head().then(|| {
            let cells = table
                .cols
                .iter()
                .enumerate()
                .map(|(at, col)| column(at, words(Some(&Value::String(col.label.clone())), &theme, theme.text_dim, 11.0).unwrap_or_else(|| div().into_any_element())))
                .collect();
            div().w_full().flex().flex_col().child(line(cells)).child(design::divider(&theme, on))
        });
        let rows = table.rows.iter().enumerate().map(|(at, row)| {
            let cells = row
                .iter()
                .enumerate()
                .map(|(col, cell)| {
                    let content = match cell {
                        blocks::Cell::Text(text) => words(Some(&Value::String(text.clone())), &theme, theme.text, SMALL),
                        blocks::Cell::Node(child) => self.node(child, on),
                    };
                    column(col, content.unwrap_or_else(|| div().into_any_element()))
                })
                .collect();
            div()
                .id(SharedString::from(format!("tsp-table-{id}-{at}")))
                .w_full()
                .flex()
                .flex_col()
                .when(at > 0, |row| row.child(design::divider(&theme, on)))
                .child(line(cells))
        });
        let rest = (table.cut > 0).then(|| more_rows(table.cut, false, &theme));
        let body = div().w_full().flex().flex_col().children(head).children(rows).children(rest);
        probe::named(body, move || format!("tsp-table-{id}")).into_any_element()
    }
}

/// The text of a field as the program has it, and its caret as a block over the letter it is on, as the text painter does.
fn caret_text(text: &str, cursor: Option<usize>, hint: &str, theme: &Theme, under: Hsla) -> AnyElement {
    let caret = HighlightStyle { color: Some(under), background_color: Some(theme.text), ..Default::default() };
    if text.is_empty() {
        let at = SharedString::from(" ");
        return div()
            .flex()
            .child(StyledText::new(at).with_highlights(vec![(0..1, caret)]))
            .child(div().text_color(theme.text_faint).child(SharedString::from(hint.to_string())))
            .into_any_element();
    }
    let mut shown = text.to_string();
    let mut runs = Vec::new();
    if let Some(units) = cursor {
        let (mut seen, mut at) = (0usize, shown.len());
        for (index, ch) in text.char_indices() {
            if seen >= units {
                at = index;
                break;
            }
            seen += ch.len_utf16();
        }
        if seen < units && at == shown.len() {
            at = shown.len();
        }
        let width = shown[at..].chars().next().filter(|ch| *ch != '\n').map_or(0, char::len_utf8);
        if width == 0 {
            shown.insert(at, ' ');
            runs.push((at..at + 1, caret));
        } else {
            runs.push((at..at + width, caret));
        }
    }
    StyledText::new(SharedString::from(shown)).with_highlights(runs).into_any_element()
}

/// The first `most` lines of some text, each at most `MOST_LINE` bytes long, and how many lines were left out.
fn cut(text: &str, most: usize) -> (String, usize) {
    let mut out = String::new();
    // The break that ends the last line does not start another.
    let text = text.strip_suffix('\n').unwrap_or(text);
    let mut lines = text.split('\n');
    for at in 0..most {
        let Some(line) = lines.next() else { return (out, 0) };
        if at > 0 {
            out.push('\n');
        }
        let shown = clip(line, MOST_LINE);
        out.push_str(shown);
        if shown.len() < line.len() {
            out.push('\u{2026}');
        }
    }
    (out, lines.count())
}

/// The line at an end of a list that is not shown whole: at its top (`above`) or at its bottom. Each is a whole sentence, so that a language words the side where it wants it.
fn more_rows(left: usize, above: bool, theme: &Theme) -> AnyElement {
    let count = crate::diff::thousands(left);
    let words = if above { tr_f!("{count} more above", count = count) } else { tr_f!("{count} more below", count = count) };
    div()
        .h(px(ROW * 0.75))
        .px(px(MD))
        .flex()
        .items_center()
        .text_size(px(11.0))
        .text_color(theme.text_faint)
        .child(SharedString::from(words))
        .into_any_element()
}

fn more(left: usize, theme: &Theme) -> AnyElement {
    div().pt(px(XS)).text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(tr_f!("{count} more lines", count = crate::diff::thousands(left)))).into_any_element()
}

// ---- the view ---------------------------------------------------------------------------------

impl TspView {
    pub fn new(pane: Entity<TerminalView>, terminal: Entity<Terminal>, theme: Theme, mono: SharedString, cx: &mut Context<Self>) -> TspView {
        let watch = cx.observe(&terminal, |_, _, cx| cx.notify());
        TspView::from_source(Source::Terminal { pane, terminal }, watch, theme, mono, cx)
    }

    /// The view of a plugin's panel: it draws the document that `doc` holds, and says what the person does as `TspEvent`s.
    pub fn for_plugin(doc: Entity<PanelDoc>, theme: Theme, mono: SharedString, cx: &mut Context<Self>) -> TspView {
        let watch = cx.observe(&doc, |_, _, cx| cx.notify());
        TspView::from_source(Source::Plugin { doc }, watch, theme, mono, cx)
    }

    fn from_source(source: Source, watch: Subscription, theme: Theme, mono: SharedString, cx: &mut Context<Self>) -> TspView {
        let list = cx.new(|cx| MessageScrollerState::new(0, cx));
        TspView {
            source,
            theme,
            mono,
            list,
            seen: Vec::new(),
            ids: Rc::new(Vec::new()),
            which: String::new(),
            fields: Rc::new(RefCell::new(HashMap::new())),
            lists: Rc::new(RefCell::new(HashMap::new())),
            synced: None,
            menu: None,
            motion: None,
            looked: None,
            _watch: watch,
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            // The list of a select that is open has rows made in the old inks: it says it is let go, and `close_menu` closes it (b329).
            if let Some(menu) = &self.menu {
                menu.popup.update(cx, |_, cx| cx.emit(DismissEvent));
            }
            cx.notify();
        }
    }

    /// The document that this draws, wherever it is kept.
    fn doc<'a>(&'a self, cx: &'a App) -> &'a tsp::Doc {
        match &self.source {
            Source::Terminal { terminal, .. } => &terminal.read(cx).tsp_doc,
            Source::Plugin { doc } => &doc.read(cx).doc,
        }
    }

    /// Whether the program has a surface open that this draws: the pane then shows this and not its screen.
    pub fn shows(&self, cx: &App) -> bool {
        self.doc(cx).live().is_some()
    }

    /// Tells the list what the transcript holds now: rows that came, rows that went and rows that changed.
    fn sync_list(&mut self, which: &str, now: Vec<(String, u64)>, cx: &mut Context<Self>) {
        if self.which != which {
            self.which = which.to_string();
            self.seen = now;
            self.ids = Rc::new(self.seen.iter().map(|(id, _)| id.clone()).collect());
            let count = self.seen.len();
            // A transcript starts at its end; a plugin's panel is read from its top.
            let from_top = matches!(self.source, Source::Plugin { .. });
            self.list.update(cx, |list, cx| {
                list.reset(count, cx);
                if from_top && count > 0 {
                    list.scroll_to_item(0, cx);
                }
            });
            return;
        }
        if now == self.seen {
            return;
        }
        let before = std::mem::replace(&mut self.seen, now);
        let after = &self.seen;
        // What is the same at the top and at the bottom is kept; the rows between are told as replaced.
        let head = before.iter().zip(after).take_while(|(a, b)| a.0 == b.0).count();
        let tail = before[head..].iter().rev().zip(after[head..].iter().rev()).take_while(|(a, b)| a.0 == b.0).count();
        let (gone, came) = (head..before.len() - tail, head..after.len() - tail);
        // Of the rows that stayed, the ones that changed are measured again.
        let changed: Vec<usize> = (0..head).filter(|&at| before[at].1 != after[at].1).chain(
            (0..tail).map(|back| (before.len() - 1 - back, after.len() - 1 - back)).filter(|&(was, now)| before[was].1 != after[now].1).map(|(_, now)| now),
        ).collect();
        self.ids = Rc::new(after.iter().map(|(id, _)| id.clone()).collect());
        self.list.update(cx, |list, cx| {
            if !gone.is_empty() || !came.is_empty() {
                list.splice(gone, came.len(), cx);
            }
            for at in changed {
                list.remeasure_items(at..at + 1, cx);
            }
        });
    }

    /// Makes the fields that the document has, gives them what it says when that is new, and lets go of those that are gone. The
    /// map of fields is not held while an engine is told anything: what an engine says back is heard after this, but it is not
    /// this that is to find the map borrowed if it were not.
    fn sync_fields(&mut self, wanted: Vec<(String, String, Option<usize>, String, bool)>, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.borrow_mut().retain(|id, _| wanted.iter().any(|(want, ..)| want == id));
        for (id, text, cursor, hint, single) in wanted {
            let known = self.fields.borrow().get(&id).map(|editing| (editing.state.clone(), editing.told.clone()));
            let Some((state, told)) = known else {
                let state = cx.new(|cx| {
                    let state = TextareaState::new(window, cx).scroll_bounce(false).submit_on_enter(true).placeholder(hint);
                    if single { state.auto_grow(1, 1) } else { state.auto_grow(1, 8) }
                });
                state.update(cx, |input, cx| {
                    input.set_value(text.clone(), window, cx);
                    let at = offset_of(&text, cursor);
                    input.set_selected_range(at..at, cx);
                });
                let node = id.clone();
                let hears = cx.subscribe_in(&state, window, move |this, state, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.field_changed(&node, state, cx),
                    InputEvent::PressEnter { shift: false, .. } => this.field_entered(&node, window, cx),
                    InputEvent::Blur => cx.notify(),
                    _ => {}
                });
                self.fields.borrow_mut().insert(id, Editing { state, told: (text.clone(), cursor), held: (text, cursor), _hears: hears });
                continue;
            };
            if told == (text.clone(), cursor) {
                continue;
            }
            // The program said something: what is in the field is what it says, whatever was typed meanwhile.
            if let Some(editing) = self.fields.borrow_mut().get_mut(&id) {
                editing.told = (text.clone(), cursor);
                editing.held = (text.clone(), cursor);
            }
            let here = state.read(cx).value().to_string();
            if here != text || told.0 != text || cursor.is_some() {
                let at = offset_of(&text, cursor);
                state.update(cx, |input, cx| {
                    if here != text {
                        input.set_value(text.clone(), window, cx);
                    }
                    input.set_selected_range(at..at, cx);
                });
            }
        }
    }

    // ---- what a person does here is said to the program ----

    /// Presses keys in the program, one after another, as the pane does for its own dialogs. A plugin's panel has no program to press
    /// them in.
    fn press(&mut self, keys: Vec<Press>, cx: &mut Context<Self>) {
        if let Source::Terminal { pane, .. } = &self.source {
            pane.update(cx, |pane, cx| pane.press(keys, cx));
        }
    }

    /// The surface the program's words are about, and how the program is told what a person does there: a plugin's panel always hears
    /// a pointer, a key and an edit as such, and a program in a pane as it said (`Doc::hears`).
    fn speaking(&self, cx: &App) -> Option<(String, Hears)> {
        let doc = self.doc(cx);
        let hears = if matches!(self.source, Source::Plugin { .. }) { Hears::Native } else { doc.hears() };
        doc.live().map(|surface| (surface.id.clone(), hears))
    }

    /// How the program of this view is told what a person does: as keys where there is no surface to speak of.
    fn hears(&self, cx: &App) -> Hears {
        self.speaking(cx).map_or(Hears::Keys, |(_, hears)| hears)
    }

    /// Whether the program hears this build's own messages (`NATIVE`) for a pointer, a key and an edit, which a plugin's panel always does.
    fn hears_native(&self, cx: &App) -> bool {
        self.hears(cx) == Hears::Native
    }

    /// Whether the program of this pane is told what is done as the protocol's own events and listed `feature` (`edit`, `send`): it is
    /// told that kind of event and no other. A plugin's panel has no program in a pane, and is told as `NATIVE`.
    fn applies(&self, feature: &str, cx: &App) -> bool {
        matches!(self.source, Source::Terminal { .. }) && self.hears(cx) == Hears::Protocol && self.doc(cx).applies(feature)
    }

    /// Writes a message of `tsp::events` to the program of the pane. Whether it was written; a plugin's panel has no program to tell.
    fn tell(&self, bytes: Vec<u8>, cx: &App) -> bool {
        match &self.source {
            Source::Terminal { terminal, .. } => terminal.read(cx).write(bytes),
            Source::Plugin { .. } => false,
        }
    }

    /// Tells a program that applies the protocol's own events whether the window moves, as it is for someone who asked the system, or the
    /// file, for less motion (`events::motion_due`): for each surface that is new, and again when that changes. The hello says none of it,
    /// for it is answered in the server, which has no window.
    fn tell_motion(&mut self, cx: &mut Context<Self>) {
        if self.hears(cx) != Hears::Protocol {
            return;
        }
        let opened = self.doc(cx).opened();
        if let Some(reduce) = tsp::events::motion_due(self.motion, opened, cx.reduce_motion())
            && self.tell(tsp::events::motion(reduce), cx)
        {
            self.motion = Some((opened, reduce));
        }
    }

    /// Tells a program that applies the protocol's own events whether the window is dark (`events::theme_due`): for each surface that is new, and
    /// again when the person changes the look. The hello says `dark` for every window, for it is answered in the server, which has no window, so
    /// omp drew itself dark in a light window and kept its colours when the look was turned over.
    fn tell_theme(&mut self, cx: &mut Context<Self>) {
        if self.hears(cx) != Hears::Protocol {
            return;
        }
        let opened = self.doc(cx).opened();
        let dark = self.theme.appearance == crate::theme::Appearance::Dark;
        if let Some(dark) = tsp::events::theme_due(self.looked, opened, dark)
            && self.tell(tsp::events::theme(dark), cx)
        {
            self.looked = Some((opened, dark));
        }
    }

    /// Tells a program that is told the protocol's own events what `make` writes of its document: a row chosen, a tab chosen. Whether it
    /// was told; a program that is told otherwise gets nothing here and has its keys.
    fn tell_events(&self, make: impl FnOnce(&tsp::Surface) -> Option<Vec<u8>>, cx: &App) -> bool {
        if !matches!(self.source, Source::Terminal { .. }) || self.hears(cx) != Hears::Protocol {
            return false;
        }
        self.doc(cx).live().and_then(make).is_some_and(|bytes| self.tell(bytes, cx))
    }

    /// Says what the person did: to the program as the message it reads, or to the window, for a plugin. Whether anyone heard. A program
    /// that applies the protocol's own events is told those (`tsp::events`) where the person's act is one, and one that hears only keys
    /// is told nothing here.
    fn say(&self, input: &Input, cx: &mut Context<Self>) -> bool {
        let Some((sf, hears)) = self.speaking(cx) else { return false };
        match (&self.source, hears) {
            (Source::Plugin { .. }, _) => {
                cx.emit(TspEvent::Said(input.clone()));
                true
            }
            (Source::Terminal { terminal, .. }, Hears::Native) => terminal.read(cx).write(tsp::input_wire(&sf, input)),
            (Source::Terminal { .. }, Hears::Protocol) => match input {
                Input::Pointer { id, act: Some(act), .. } => self.tell_events(|surface| tsp::events::pointer(surface, id, act), cx),
                _ => false,
            },
            (Source::Terminal { .. }, Hears::Keys) => false,
        }
    }

    fn pointer(&self, node: &str, at: (f32, f32), cx: &mut Context<Self>) -> bool {
        let act = self
            .doc(cx)
            .live()
            .and_then(|surface| surface.nodes.get(node))
            .and_then(|node| node.props.get("actions"))
            .and_then(|actions| actions.get("click"))
            .and_then(Value::as_str)
            .map(str::to_string);
        self.say(&Input::Pointer { id: node.to_string(), act, button: "left", x: at.0, y: at.1 }, cx)
    }

    /// A row of a list was clicked.
    pub fn item_clicked(&mut self, list: &str, item: &str, at: (f32, f32), cx: &mut Context<Self>) {
        // A program that applies the protocol's own events is told the row, which is what a click on a row of a list is in them.
        if self.tell_events(|surface| tsp::events::row_clicked(surface, list, item), cx) || self.pointer(item, at, cx) {
            return;
        }
        let keys = self.doc(cx).live().map(|surface| item_keys(surface, list, item)).unwrap_or_default();
        self.press(keys, cx);
    }

    /// A node that says what a click on it does was clicked: a program that takes pointer events is told, and one that applies the
    /// protocol's own events is told the `action` the node names (omp's Hide, Note, Skip and Submit). A program that hears only keys
    /// has no way to be told this (the protocol says nothing of a click on what is not a row or a tab), and nothing is sent.
    pub fn node_clicked(&mut self, node: &str, at: (f32, f32), cx: &mut Context<Self>) {
        self.pointer(node, at, cx);
    }

    /// A switch was flipped: the program is told with what the node says (`toggle` when it says nothing), and it answers with the
    /// document that has the switch as it is.
    pub fn switched(&mut self, node: &str, cx: &mut Context<Self>) {
        let act = self.doc(cx).live().and_then(|surface| surface.nodes.get(node)).map(|node| blocks::Switch::of(node).act);
        if let Some(act) = act {
            self.say(&Input::Pointer { id: node.to_string(), act: Some(act), button: "left", x: 0.0, y: 0.0 }, cx);
        }
    }

    /// A choice of a `select` was picked: told as a pointer event for `<select id>/<choice id>`, as a tab is.
    pub fn select_picked(&mut self, select: &str, choice: &str, cx: &mut Context<Self>) {
        let act = self.doc(cx).live().and_then(|surface| surface.nodes.get(select)).map(|node| blocks::Select::of(node).act.unwrap_or_else(|| "select".to_string()));
        if let Some(act) = act {
            self.say(&Input::Pointer { id: format!("{select}/{choice}"), act: Some(act), button: "left", x: 0.0, y: 0.0 }, cx);
        }
    }

    /// Opens the menu of a `select` at the place of the click, with the choices that the document lists now.
    pub fn open_select(&mut self, select: &str, at: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        let Some(chosen) = self.doc(cx).live().and_then(|surface| surface.nodes.get(select)).map(blocks::Select::of) else { return };
        if chosen.choices.is_empty() {
            return;
        }
        let (theme, this, target) = (self.theme, cx.entity().downgrade(), select.to_string());
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(180.0));
            for choice in chosen.choices.iter().cloned() {
                let (this, target) = (this.clone(), target.clone());
                let on = chosen.value.as_deref() == Some(choice.id.as_str());
                let name = format!("tsp-select-{target}-{}", choice.id);
                let label = choice.label.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let name = name.clone();
                        let look = controls::MenuLook { icon: on.then_some(assets::CHECK), keys: None, ..Default::default() };
                        probe::named(controls::menu_line(label.clone(), look, true, theme), move || name)
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.close_menu(window, cx);
                            this.select_picked(&target, &choice.id, cx);
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_menu(window, cx));
        window.focus(&popup.focus_handle(cx), cx);
        self.menu = Some(OpenMenu { select: select.to_string(), at: (at.0 - 12.0, at.1 + 14.0), popup, _let_go: let_go });
        cx.notify();
    }

    /// Closes the menu of a `select`, and the keyboard goes back to where it was.
    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            self.give_back(window, cx);
            cx.notify();
        }
    }

    /// The menu that is open, over the whole window, while the select it belongs to is still in the document.
    fn menu_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        self.doc(cx).live().and_then(|surface| surface.nodes.get(&menu.select))?;
        let view = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            view.update(cx, |view, cx| view.close_menu(window, cx));
        });
        Some(controls::popup_layer("tsp-select-menu", &menu.popup, menu.at, away))
    }

    /// A tab was clicked.
    pub fn tab_clicked(&mut self, tabs: &str, item: &str, at: (f32, f32), cx: &mut Context<Self>) {
        if self.tell_events(|surface| tsp::events::tab_clicked(surface, tabs, item), cx)
            || self.pointer(&format!("{tabs}/{item}"), at, cx)
            || self.pointer(tabs, at, cx)
        {
            return;
        }
        let keys = self.doc(cx).live().map(|surface| tab_keys(surface, tabs, item)).unwrap_or_default();
        self.press(keys, cx);
    }

    /// The text of a field was clicked: the field takes the keyboard, with the text the program has.
    pub fn field_clicked(&mut self, node: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.fields.borrow().get(node).map(|editing| editing.state.clone()) else { return };
        // A program that applies the protocol's own events may take its own keyboard focus there; the field has ours either way.
        if let Some((sf, Hears::Protocol)) = self.speaking(cx) {
            self.tell(tsp::events::focus(&sf, node), cx);
        }
        state.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// What the engine of a field holds changed: the program is told, as a native edit when it hears those, as the protocol's own `edit`
    /// when it applies those, and else as the keys that make its text this one.
    fn field_changed(&mut self, node: &str, state: &Entity<TextareaState>, cx: &mut Context<Self>) {
        let (text, caret) = {
            let input = state.read(cx);
            (input.value().to_string(), units_at(&input.value(), input.cursor()))
        };
        let (held, structured) = {
            let fields = self.fields.borrow();
            let Some(editing) = fields.get(node) else { return };
            if editing.held.0 == text {
                return;
            }
            (editing.held.clone(), self.hears_native(cx))
        };
        if structured {
            let (at, removed, inserted) = difference(&held.0, &text);
            self.say(&Input::Edit { id: node.to_string(), at, removed, inserted, text: text.clone(), cursor: caret, anchor: caret }, cx);
        } else if self.applies("edit", cx) {
            let (at, removed, inserted) = difference(&held.0, &text);
            let edit = Input::Edit { id: node.to_string(), at, removed, inserted, text: text.clone(), cursor: caret, anchor: caret };
            if let Some((sf, _)) = self.speaking(cx)
                && let Some(bytes) = tsp::events::edit(&sf, &edit, held.0.encode_utf16().count())
            {
                self.tell(bytes, cx);
            }
        } else {
            let mut bytes = Vec::new();
            for key in tsp::edit_keys(&held.0, held.1, &text) {
                bytes.extend(key.bytes(false));
            }
            if !bytes.is_empty()
                && let Source::Terminal { terminal, .. } = &self.source
            {
                terminal.read(cx).input(bytes);
            }
        }
        if let Some(editing) = self.fields.borrow_mut().get_mut(node) {
            editing.held = (text, Some(caret));
        }
    }

    /// Return in a field: the program is told, and the keyboard goes back to the pane. A composer that a program applying `send` says is
    /// ready is sent what is in the field as a prompt, with no key made up; every other program is told Return.
    fn field_entered(&mut self, node: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.hears_native(cx) {
            self.say(&Input::Key { key: "enter".into(), mods: Vec::new(), text: None }, cx);
        } else if !self.sent(node, cx) {
            self.press(vec![Press::Enter], cx);
        }
        self.give_back(window, cx);
    }

    /// Sends what is in the composer `node` as one prompt, to a program that listed `send` and says the composer is ready for one
    /// (`sendable`, which is not what the keyboard or the text being writable say). Blank text is no prompt. Whether it was sent.
    fn sent(&self, node: &str, cx: &App) -> bool {
        if !self.applies("send", cx) {
            return false;
        }
        let ready = self.doc(cx).live().and_then(|surface| surface.nodes.get(node)).is_some_and(|node| node.props.get("sendable").and_then(Value::as_bool) == Some(true));
        let text = self.fields.borrow().get(node).map(|editing| editing.state.read(cx).value().to_string()).unwrap_or_default();
        let Some((sf, _)) = self.speaking(cx) else { return false };
        ready && !text.trim().is_empty() && self.tell(tsp::events::send(&sf, node, &text), cx)
    }

    /// A key that the field does not keep for itself is the program's: it is told as it would be in the pane.
    fn field_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let press = match key {
            "ctrl-c" => Press::Text("\u{3}".into()),
            "escape" => Press::Escape,
            "up" => Press::Up,
            "down" => Press::Down,
            _ => Press::Text("\t".into()),
        };
        let said = match key {
            "ctrl-c" => Input::Key { key: "c".into(), mods: vec!["ctrl"], text: None },
            other => Input::Key { key: other.to_string(), mods: Vec::new(), text: None },
        };
        if !self.say(&said, cx) {
            self.press(vec![press], cx);
        }
        if key == "escape" {
            self.give_back(window, cx);
        }
    }

    /// Types into the field that has the keyboard, as an input method does, for a scripted run: what is before a line break, and
    /// then Return, as it is for a person. What follows Return is not the field's (the keyboard is the pane's again) and is given
    /// back; `None` when no field has the keyboard.
    pub fn type_into_field(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<String> {
        let (id, state) = self
            .fields
            .borrow()
            .iter()
            .find(|(_, editing)| editing.state.focus_handle(cx).is_focused(window))
            .map(|(id, editing)| (id.clone(), editing.state.clone()))?;
        let (typed, after) = match text.find(['\r', '\n']) {
            Some(at) => (&text[..at], Some(text[at + 1..].strip_prefix('\n').unwrap_or(&text[at + 1..]))),
            None => (text, None),
        };
        if !typed.is_empty() {
            let typed = typed.to_string();
            state.update(cx, |input, cx| input.replace(typed, window, cx));
            // The program is told now, and not when the engine's own event is heard, so that Return is after the words.
            self.field_changed(&id, &state, cx);
        }
        let Some(after) = after else { return Some(String::new()) };
        self.field_entered(&id, window, cx);
        Some(after.to_string())
    }

    /// The keyboard goes back to the pane, which is where the keys of the program are made. A plugin's panel tells the window to do it.
    fn give_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.source {
            Source::Terminal { pane, .. } => {
                let focus = pane.read(cx).focus.clone();
                window.focus(&focus, cx);
            }
            Source::Plugin { .. } => cx.emit(TspEvent::GiveBack),
        }
        cx.notify();
    }

    /// Whether the keyboard is in one of the fields.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.fields.borrow().values().any(|editing| editing.state.focus_handle(cx).is_focused(window))
    }
}

/// Where in a text a place of the program's (UTF-16 units) is, as the engine counts: a byte. No place is the end.
fn offset_of(text: &str, cursor: Option<usize>) -> usize {
    let Some(units) = cursor else { return text.len() };
    let mut seen = 0usize;
    for (at, ch) in text.char_indices() {
        if seen >= units {
            return at;
        }
        seen += ch.len_utf16();
    }
    text.len()
}

/// UTF-16 units before a byte offset.
fn units_at(text: &str, byte: usize) -> usize {
    text.get(..byte.min(text.len())).map_or_else(|| text.encode_utf16().count(), |before| before.encode_utf16().count())
}

/// What replaced what: where the two texts differ, in UTF-16 units, how much of the first was taken out and what was put in.
fn difference(old: &str, new: &str) -> (usize, usize, String) {
    let (before, after): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let head = before.iter().zip(&after).take_while(|(a, b)| a == b).count();
    let tail = before[head..].iter().rev().zip(after[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let at: usize = before[..head].iter().map(|ch| ch.len_utf16()).sum();
    let removed: usize = before[head..before.len() - tail].iter().map(|ch| ch.len_utf16()).sum();
    (at, removed, after[head..after.len() - tail].iter().collect())
}

// ---- the Ask dialog ---------------------------------------------------------------------------

impl TspView {
    /// The Ask dialog of the program, over the page: what a click does is press the keys that do the same in the program's own
    /// dialog, for it is the program that moves its cursor.
    fn ask_card(&self, ask: &Ask, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity();
        let click = move |keys: Vec<Press>| {
            let view = view.clone();
            move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                view.update(cx, |this, cx| this.press(keys.clone(), cx));
            }
        };
        let tabs = (ask.tabs.len() > 1).then(|| {
            let chips = ask.tabs.iter().enumerate().map(|(at, tab)| {
                let name = format!("tsp-ask-tab-{at}");
                let segment = controls::segment(("tsp-ask-tab", at), tab.label.clone(), tab.active, theme).on_mouse_down(MouseButton::Left, click(ask.tab(at)));
                probe::named(segment, move || name)
            });
            div().flex().child(controls::segmented(theme).children(chips))
        });
        let rows = ask.options.iter().enumerate().map(|(at, option)| {
            let here = ask.cursor == Some(at);
            let marker = match (ask.multi && !option.other, option.checked) {
                (true, true) => "\u{2611}",
                (true, false) => "\u{2610}",
                (false, true) => "\u{25cf}",
                (false, false) => "\u{25cb}",
            };
            let row = div()
                .id(("tsp-ask-option", at))
                .w_full()
                .min_h(px(ROW))
                .px(px(MD))
                .py(px(XS))
                .flex()
                .items_center()
                .gap(px(SM))
                .rounded(px(R_CONTROL))
                .cursor_pointer()
                .when(here, |row| row.selected_tone(&theme, Tone::Floating))
                .when(!here, |row| row.hover_tone(&theme, Tone::Floating))
                .pressed_tone(&theme, Tone::Floating)
                .on_mouse_down(MouseButton::Left, click(ask.pick(at)))
                .child(div().flex_none().w(px(16.0)).text_color(if here { theme.text } else { theme.text_faint }).child(marker))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div().flex().gap(px(SM)).child(SharedString::from(option.label.clone())).when_some(option.mark.clone(), |line, mark| {
                                line.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(mark)))
                            }),
                        )
                        .when_some(option.detail.clone(), |col, detail| {
                            col.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(detail)))
                        }),
                );
            probe::named(row, move || format!("tsp-ask-option-{at}"))
        });
        let review = ask.review.iter().map(|(question, answer)| {
            div()
                .flex()
                .gap(px(MD))
                .px(px(MD))
                .child(div().flex_none().text_color(theme.text_dim).child(SharedString::from(question.clone())))
                .child(div().min_w_0().child(SharedString::from(answer.clone())))
        });
        let primary = design::primary(&theme);
        let quiet = design::quiet(&theme);
        let buttons = ask.actions.iter().enumerate().filter(|(_, action)| !ask.act(&action.act).is_empty()).map(|(at, action)| {
            let main = action.act == "submit";
            let fills = if main { primary } else { quiet };
            let button = div()
                .id(("tsp-ask-action", at))
                .h(px(controls::CONTROL))
                .px(px(MD))
                .flex()
                .items_center()
                .gap(px(SM))
                .rounded(px(R_CONTROL))
                .cursor_pointer()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .bg(fills.fill)
                .text_color(fills.ink)
                .hover(move |style| style.bg(fills.hover))
                .active(move |style| style.bg(fills.pressed))
                .on_mouse_down(MouseButton::Left, click(ask.act(&action.act)))
                .child(SharedString::from(action.label.clone()))
                .when_some(action.keys.clone(), |button, keys| {
                    button.child(div().text_size(px(10.5)).text_color(fills.ink).child(SharedString::from(keys)))
                });
            let name = format!("tsp-ask-{}", action.act);
            probe::named(button, move || name)
        });
        let card = div()
            .id("tsp-ask")
            .w(px(540.0))
            .max_w(relative(0.94))
            .p(px(MD))
            .flex()
            .flex_col()
            .gap(px(SM))
            .rounded(px(R_PANEL))
            .tone(&theme, Tone::Floating)
            .text_size(px(BODY))
            .text_color(theme.text)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when_some(tabs, |card, tabs| card.child(tabs))
            .when(!ask.question.is_empty(), |card| {
                card.child(div().px(px(MD)).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(ask.question.clone())))
            })
            .when_some(ask.warning.clone(), |card, warning| card.child(div().px(px(MD)).text_color(theme.warn).child(SharedString::from(warning))))
            .children(rows)
            .children(review)
            .when_some(ask.preview.clone(), |card, preview| {
                card.child(div().px(px(MD)).text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(preview)))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(XS))
                    .child(div().text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(ask.countdown.clone().unwrap_or_default())))
                    .child(div().flex().gap(px(SM)).children(buttons)),
            );
        div()
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(LG))
            .flex()
            .justify_center()
            .child(probe::named(card, || "tsp-ask".to_string()))
            .into_any_element()
    }
}

/// A document drawn once, with nothing in it that answers: the blocks of the chat that a plugin draws (`chat_ui::visual::fence`). Its
/// rows are those that the transcript of the same document has, one under the other, at the width of the place that holds them; a
/// button or a switch in it is drawn as it is and does nothing, since there is no plugin panel for its clicks to go to.
pub fn draw_static(doc: &tsp::Doc, theme: Theme, mono: &SharedString, cx: &App) -> AnyElement {
    let Some(surface) = doc.live() else { return div().into_any_element() };
    let view = WeakEntity::<TspView>::new_invalid();
    let (fields, lists): (Fields, Lists) = (Fields::default(), Lists::default());
    let ctx = Ctx { theme, mono, surface, view: &view, fields: &fields, lists: &lists, window: None, plugin: true, cx };
    let rows: Vec<AnyElement> = transcript(surface).iter().filter_map(|id| ctx.node(id, Tone::Ground)).collect();
    div().w_full().flex().flex_col().gap(px(SM)).p(px(LG)).text_size(px(BODY)).text_color(theme.text).children(rows).into_any_element()
}

impl Render for TspView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (which, rev) = {
            let doc = self.doc(cx);
            (doc.live().map(|surface| surface.id.clone()), doc.rev())
        };
        let Some(which) = which else {
            probe::forget_named("tsp-");
            self.fields.borrow_mut().clear();
            self.lists.borrow_mut().clear();
            self.which.clear();
            self.synced = None;
            return div().into_any_element();
        };
        self.tell_motion(cx);
        self.tell_theme(cx);
        // What needs a state of its own, read from the document when it is not what it was: the rows of the list and the fields.
        if self.synced != Some(rev) {
            let (now, wanted) = {
                let Some(surface) = self.doc(cx).live() else { return div().into_any_element() };
                let rows = transcript(surface)
                    .into_iter()
                    .map(|id| {
                        let rev = surface.nodes.get(&id).map_or(0, |node| node.rev);
                        (id, rev)
                    })
                    .collect();
                self.lists.borrow_mut().retain(|id, _| surface.nodes.contains_key(id));
                (rows, editors(surface))
            };
            self.sync_list(&which, now, cx);
            self.sync_fields(wanted, window, cx);
            self.synced = Some(rev);
        }

        let view = cx.weak_entity();
        let ask = match &self.source {
            Source::Terminal { terminal, .. } => terminal.read(cx).ask.clone(),
            Source::Plugin { .. } => None,
        };
        let (dock, layer, toast) = {
            let Some(surface) = self.doc(cx).live() else { return div().into_any_element() };
            let ctx = Ctx { theme, mono: &self.mono, surface, view: &view, fields: &self.fields, lists: &self.lists, window: Some(window), plugin: matches!(self.source, Source::Plugin { .. }), cx };
            let dock: Vec<AnyElement> = region(surface, "dock").into_iter().filter_map(|id| ctx.node(id, Tone::Ground)).collect();
            let layer: Vec<AnyElement> = region(surface, "layer")
                .into_iter()
                .filter(|id| surface.nodes.get(*id).is_some_and(|node| node.kind != "toast"))
                .filter_map(|id| ctx.node(id, Tone::Floating))
                .collect();
            let toast: Vec<AnyElement> = region(surface, "layer")
                .into_iter()
                .filter(|id| surface.nodes.get(*id).is_some_and(|node| node.kind == "toast"))
                .filter_map(|id| surface.nodes.get(id).and_then(|node| words(node.props.get("spans").or(node.props.get("text")), &theme, theme.text, SMALL)))
                .collect();
            (dock, layer, toast)
        };

        let (held, mono, ids, fields, lists) = (self.source.held(), self.mono.clone(), self.ids.clone(), self.fields.clone(), self.lists.clone());
        let list_view = view.clone();
        let is_plugin = matches!(self.source, Source::Plugin { .. });
        let rows = MessageScroller::new("tsp-list", self.list.clone(), move |at, window, cx| {
            let Some(id) = ids.get(at) else { return div().into_any_element() };
            let Some(surface) = held.doc(cx).live() else { return div().into_any_element() };
            let ctx = Ctx { theme, mono: &mono, surface, view: &list_view, fields: &fields, lists: &lists, window: Some(window), plugin: is_plugin, cx };
            match ctx.node(id, Tone::Ground) {
                Some(row) => div().w_full().pb(px(SM)).child(row).into_any_element(),
                None => div().into_any_element(),
            }
        })
        .with_row_style(StyleRefinement::default().pb(px(0.0)).px(px(LG)))
        .with_list_style(StyleRefinement::default().pt(px(LG)).pb(px(SM)))
        // A transcript has a way back to its end; a panel has no end that it goes to.
        .jump_button(!is_plugin)
        .with_jump_button_label(tr!("Back to the latest"));

        let pane_focus = match &self.source {
            Source::Terminal { pane, .. } => Some(pane.read(cx).focus.clone()),
            Source::Plugin { .. } => None,
        };
        let this = cx.weak_entity();
        div()
            .id("tsp-view")
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full()
            .flex()
            .flex_col()
            .tone(&theme, Tone::Ground)
            .text_size(px(BODY))
            .text_color(theme.text)
            .occlude()
            // The keyboard is the pane's unless a field has it: a click that did not go to a field puts it back (seen first, for a
            // control that stops the click does not stop this).
            .capture_any_mouse_down(move |_: &MouseDownEvent, window, cx| {
                let (this, pane_focus) = (this.clone(), pane_focus.clone());
                window.defer(cx, move |window, cx| {
                    let typing = this.read_with(cx, |this, cx| this.typing(window, cx)).unwrap_or(false);
                    if !typing {
                        match &pane_focus {
                            Some(focus) => window.focus(focus, cx),
                            None => {
                                this.update(cx, |_, cx| cx.emit(TspEvent::GiveBack)).ok();
                            }
                        }
                    }
                });
            })
            .child(div().flex_1().min_h_0().w_full().child(rows))
            .when(!dock.is_empty(), |page| {
                page.child(div().flex_none().w_full().flex().flex_col().gap(px(XS)).px(px(LG)).pb(px(MD)).children(dock))
            })
            .children(layer)
            .when(!toast.is_empty(), |page| {
                page.child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .right(px(0.0))
                        .bottom(px(88.0))
                        .flex()
                        .justify_center()
                        .child(div().px(px(MD)).py(px(SM)).rounded(px(crate::controls::RADIUS_CARD)).tone(&theme, Tone::Floating).children(toast)),
                )
            })
            .when_some(ask, |page, ask| page.child(self.ask_card(&ask, cx)))
            .children(self.menu_layer(cx))
            .into_any_element()
    }
}

/// Whether a press in the text field of a program is Control-C, which the program is told of as the interrupt it is (`field_key`). Control with Alt is not: it is the AltGr key of a PC
/// keyboard, and the character that it types under the C (`ć` of a Polish one, `&` of a Czech one) goes to the field and not to the program as an interrupt.
fn interrupts(keys: &gpui_kit::Keystroke) -> bool {
    keys.key == "c" && keys.modifiers.control && !keys.modifiers.alt
}

#[cfg(test)]
mod altgr_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod escapes_tests;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod clip_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "offscreen")]
    use crate::wire::pane_info_for_test;
    use crate::theme::Appearance;
    use serde_json::json;

    fn theme() -> Theme {
        Theme::new(Appearance::Dark)
    }

    /// A document as a window is told it: one screen surface that the operations build.
    fn doc_of(ops: Vec<Value>) -> tsp::Doc {
        let mut doc = tsp::Doc::default();
        let opened = tsp::Opened { id: "s".into(), mode: "screen".into(), listen: true, applies: Vec::new(), ops };
        doc.apply_native(&tsp::Native::Snapshot { structured: false, surfaces: vec![opened] });
        doc
    }

    fn add(parent: &str, node: Value) -> Value {
        json!(["add", parent, parent, null, node])
    }

    fn regions() -> Vec<Value> {
        vec![
            add("s", json!({ "id": "main", "k": "col" })),
            add("s", json!({ "id": "dock", "k": "col" })),
            add("s", json!({ "id": "layer", "k": "col" })),
        ]
    }

    // ---- the mapping: what a kind is drawn as ----------------------------------------------------------------------------

    #[test]
    fn every_kind_the_hello_claims_is_drawn_as_something_of_its_own() {
        for kind in tsp::KINDS {
            assert_ne!(shape(kind), Shape::Unknown, "`{kind}` is claimed in the hello and has no drawing");
        }
        // What omp calls the same things the painter calls alike.
        assert_eq!(shape("tool"), Shape::Card);
        assert_eq!(shape("agent"), Shape::Card);
        assert_eq!(shape("toast"), Shape::Words);
        assert_eq!(shape("rows"), Shape::Ansi);
        assert_eq!(shape("input"), Shape::Field);
    }

    #[test]
    fn a_card_is_raised_off_the_page_and_a_well_in_what_is_raised_and_a_well_is_raised_out_of_a_well() {
        assert_eq!(card_tone(Tone::Ground), Tone::Raised);
        assert_eq!(card_tone(Tone::Sunken), Tone::Raised);
        assert_eq!(card_tone(Tone::Raised), Tone::Sunken, "a raised card in a raised one is not allowed");
        assert_eq!(card_tone(Tone::Floating), Tone::Sunken);
        assert_eq!(well_tone(Tone::Raised), Tone::Sunken);
        assert_eq!(well_tone(Tone::Ground), Tone::Sunken);
        assert_eq!(well_tone(Tone::Sunken), Tone::Raised, "a well in a well is raised out of it, or it could not be told");
    }

    #[test]
    fn a_list_that_is_too_long_shows_the_rows_around_the_one_that_is_picked() {
        assert_eq!(window_of(0, None), (0, 0));
        assert_eq!(window_of(MOST_ROWS, Some(3)), (0, MOST_ROWS), "a list that fits is shown whole");
        let len = MOST_ROWS * 10;
        assert_eq!(window_of(len, None), (0, MOST_ROWS));
        assert_eq!(window_of(len, Some(10)), (0, MOST_ROWS), "near the top it starts at the top");
        assert_eq!(window_of(len, Some(len / 2)), (len / 2 - MOST_ROWS / 2, len / 2 + MOST_ROWS / 2));
        assert_eq!(window_of(len, Some(len - 1)), (len - MOST_ROWS, len), "near the end it ends at the end");
        let (start, end) = window_of(len, Some(1234));
        assert!((start..end).contains(&1234) && end - start == MOST_ROWS);
        assert!(is_picked("l/b", Some("b")) && is_picked("l.b", Some("b")) && is_picked("b", Some("b")));
        assert!(!is_picked("l/ab", Some("b")) && !is_picked("l/b", None));
    }

    #[test]
    fn a_node_that_says_what_a_click_does_is_clicked_unless_its_kind_has_a_click_of_its_own() {
        let node = |kind: &str, props: Value| tsp::SurfaceNode {
            kind: kind.into(),
            props: props.as_object().cloned().unwrap_or_default(),
            children: Default::default(),
            parent: None,
            rev: 0,
        };
        let says = json!({ "actions": { "click": "go" } });
        assert_eq!(click_of(&node("badge", says.clone())), Some("go"));
        assert_eq!(click_of(&node("hologram", says.clone())), Some("go"), "a kind nobody knows is clicked too");
        for own in ["item", "tabs", "seg", "editor", "input", "overlay"] {
            assert_eq!(click_of(&node(own, says.clone())), None, "`{own}` tells its clicks itself");
        }
        assert_eq!(click_of(&node("badge", json!({ "actions": { "click": "" } }))), None);
        assert_eq!(click_of(&node("badge", json!({ "actions": { "hover": "x" } }))), None);
        assert_eq!(click_of(&node("badge", json!({ "actions": "click" }))), None);
        assert_eq!(click_of(&node("badge", json!({}))), None);
    }

    #[test]
    fn a_kind_nobody_knows_is_what_it_says_and_never_a_hole() {
        assert_eq!(shape("hologram"), Shape::Unknown);
        assert_eq!(shape(""), Shape::Unknown);
        let node = |props: Value| tsp::SurfaceNode {
            kind: "hologram".into(),
            props: props.as_object().cloned().unwrap_or_default(),
            children: Default::default(),
            parent: None,
            rev: 0,
        };
        assert_eq!(said_by(&node(json!({ "text": "words", "label": "other" }))), Some(&json!("words")));
        assert_eq!(said_by(&node(json!({ "spans": [{ "t": "a" }], "text": "words" }))), Some(&json!([{ "t": "a" }])));
        assert_eq!(said_by(&node(json!({ "title": "t" }))), Some(&json!("t")));
        assert_eq!(said_by(&node(json!({ "text": null, "head": "h" }))), Some(&json!("h")));
        assert_eq!(said_by(&node(json!({ "other": 1 }))), None);
    }

    // ---- the pure parts: what the keys of the program's own screen are for a click ---------------------------------------

    fn list_doc() -> tsp::Doc {
        let mut ops = regions();
        ops.push(add(
            "main",
            json!({ "id": "l", "k": "list", "p": { "selected": "b" }, "c": [
                { "id": "l/a", "k": "item", "p": { "label": "A" } },
                { "id": "l/b", "k": "item", "p": { "label": "B" } },
                { "id": "l/gone", "k": "item", "p": { "label": "hidden", "hidden": true } },
                { "id": "l/c", "k": "item", "p": { "label": "C" } },
            ] }),
        ));
        ops.push(add(
            "main",
            json!({ "id": "t", "k": "tabs", "p": { "active": "b", "items": [{ "id": "a", "label": "A" }, { "id": "b", "label": "B" }, { "id": "c", "label": "C" }, { "id": "d", "label": "D" }] } }),
        ));
        doc_of(ops)
    }

    #[test]
    fn a_click_on_an_item_is_the_arrows_from_the_cursor_and_enter() {
        let doc = list_doc();
        let surface = doc.live().expect("a surface");
        assert_eq!(item_keys(surface, "l", "l/c"), vec![Press::Down, Press::Enter], "a hidden row is not a step");
        assert_eq!(item_keys(surface, "l", "l/a"), vec![Press::Up, Press::Enter]);
        assert_eq!(item_keys(surface, "l", "l/b"), vec![Press::Enter]);
        assert_eq!(item_keys(surface, "l", "nowhere"), vec![Press::Enter]);
        assert_eq!(item_keys(surface, "nowhere", "l/a"), vec![Press::Enter]);
    }

    #[test]
    fn a_click_on_a_tab_is_the_arrows_from_the_active_one() {
        let doc = list_doc();
        let surface = doc.live().expect("a surface");
        assert_eq!(tab_keys(surface, "t", "d"), vec![Press::Right, Press::Right]);
        assert_eq!(tab_keys(surface, "t", "a"), vec![Press::Left]);
        assert!(tab_keys(surface, "t", "b").is_empty());
        assert!(tab_keys(surface, "nowhere", "a").is_empty());
    }

    #[test]
    fn the_transcript_is_what_main_holds_with_a_long_column_read_into_its_rows() {
        let mut ops = regions();
        ops.push(add("main", json!({ "id": "one", "k": "card" })));
        ops.push(add("main", json!({ "id": "hid", "k": "card", "p": { "hidden": true } })));
        let long: Vec<Value> = (0..WIDE + 2).map(|at| json!({ "id": format!("r{at}"), "k": "text", "p": { "text": "x" } })).collect();
        ops.push(add("main", json!({ "id": "long", "k": "col", "c": long })));
        ops.push(add("dock", json!({ "id": "ed", "k": "editor" })));
        ops.push(add("layer", json!({ "id": "ov", "k": "overlay" })));
        ops.push(add("s", json!({ "id": "beside", "k": "text", "p": { "text": "outside the regions" } })));
        let doc = doc_of(ops);
        let rows = transcript(doc.live().expect("a surface"));
        assert_eq!(rows.len(), 1 + WIDE + 2 + 1, "{rows:?}");
        assert_eq!(rows.first().map(String::as_str), Some("one"));
        assert!(!rows.iter().any(|row| row == "hid" || row == "ed" || row == "ov" || row == "long"), "{rows:?}");
        assert_eq!(rows.last().map(String::as_str), Some("beside"), "what is beside the regions is a row");
    }

    #[test]
    fn the_fields_are_the_editors_that_are_shown() {
        let mut ops = regions();
        ops.push(add("dock", json!({ "id": "ed", "k": "editor", "p": { "text": "héllo", "cursor": 2, "placeholder": [{ "t": "Mess" }, { "t": "age" }] } })));
        ops.push(add("main", json!({ "id": "shown", "k": "input", "p": { "text": "" } })));
        ops.push(add("main", json!({ "id": "veiled", "k": "col", "p": { "hidden": true }, "c": [{ "id": "under", "k": "editor" }] })));
        let doc = doc_of(ops);
        let fields = editors(doc.live().expect("a surface"));
        let ids: Vec<&str> = fields.iter().map(|field| field.0.as_str()).collect();
        assert_eq!(ids, vec!["shown", "ed"], "what is under a hidden node has no field");
        let ed = fields.iter().find(|field| field.0 == "ed").expect("the editor");
        assert_eq!((ed.1.as_str(), ed.2, ed.3.as_str(), ed.4), ("héllo", Some(2), "Message", false));
        assert!(fields.iter().find(|field| field.0 == "shown").is_some_and(|field| field.4), "an input is one line");
    }

    #[test]
    fn colour_codes_become_runs_and_everything_else_is_let_go() {
        let theme = theme();
        let (text, runs) = ansi_line("\u{1b}[31mred\u{1b}[0m plain \u{1b}[1;32mbold\u{1b}[0m", &theme);
        assert_eq!(text, "red plain bold");
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[0].0, 0..3);
        assert_eq!(runs[0].1.color, Some(to_hsla(theme.term.ansi[1])));
        assert_eq!(runs[1].0, 10..14);
        assert_eq!(runs[1].1.color, Some(to_hsla(theme.term.ansi[2])));
        assert_eq!(runs[1].1.font_weight, Some(FontWeight::BOLD));
        // True colour, the cube, and what is not a colour at all.
        let (text, runs) = ansi_line("\u{1b}[38;2;255;0;0mA\u{1b}[38;5;21mB\u{1b}[2Jmore\u{1b}]0;title\u{7}\ttab\u{1}", &theme);
        assert_eq!(text, "ABmore]0;title    tab", "a cursor movement and a control are let go, a tab is four spaces");
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[0].1.color, Some(rgb_parts(1.0, 0.0, 0.0)));
        assert_eq!(runs[1].1.color, Some(rgb_parts(0.0, 0.0, 1.0)));
        // A run that is open at the end of the line is closed there, and an empty one is not one.
        let (_, runs) = ansi_line("\u{1b}[33m", &theme);
        assert!(runs.is_empty());
        let (text, runs) = ansi_line("\u{1b}[33mtail", &theme);
        assert_eq!((text.as_str(), runs.len()), ("tail", 1));
    }

    #[test]
    fn the_cube_and_the_greys_of_a_line_follow_the_looks_table_when_the_setting_is_on_and_are_xterms_when_it_is_off() {
        let off = theme();
        let on = Theme { term: off.term.with_extended(), ..off };
        let line = "\u{1b}[38;5;21mB\u{1b}[38;5;244mG\u{1b}[38;5;3mY";
        let ((_, plain), (_, made)) = (ansi_line(line, &off), ansi_line(line, &on));
        assert_eq!(plain[0].1.color, Some(rgb_parts(0.0, 0.0, 1.0)), "xterm's blue of the cube, as it was");
        assert_eq!(made[0].1.color, Some(to_hsla(on.term.indexed(21))));
        assert_ne!(made[0].1.color, plain[0].1.color);
        assert_eq!(made[1].1.color, Some(to_hsla(on.term.indexed(244))), "and the grey");
        assert_eq!(made[2].1.color, plain[2].1.color, "the sixteen are the look's own either way");
    }

    #[test]
    fn words_keep_their_styles_and_drop_what_says_hide() {
        let theme = theme();
        let (text, runs) = rich(Some(&json!([{ "t": "a ", "s": "strong" }, { "t": "secret", "s": "hide" }, { "t": "b", "s": "accent" }, { "t": " c" }])), &theme);
        assert_eq!(text, "a b c");
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].0, 0..2);
        assert_eq!(runs[0].1.font_weight, Some(FontWeight::SEMIBOLD));
        assert_eq!(runs[1].0, 2..3);
        assert_eq!(runs[1].1.color, Some(theme.accent));
        assert_eq!(rich(Some(&json!("plain")), &theme), ("plain".to_string(), Vec::new()));
        assert_eq!(rich(None, &theme).0, "");
        assert_eq!(plain(Some(&json!([{ "t": "a" }, { "t": "b", "s": "dim" }]))), "ab");
    }

    #[test]
    fn a_change_in_a_field_is_told_as_where_what_was_taken_out_and_what_was_put_in() {
        assert_eq!(difference("hello", "help"), (3, 2, "p".to_string()));
        assert_eq!(difference("", "abc"), (0, 0, "abc".to_string()));
        assert_eq!(difference("abc", ""), (0, 3, String::new()));
        assert_eq!(difference("same", "same"), (4, 0, String::new()));
        // Places are UTF-16 units: a letter outside the plane is two of them.
        assert_eq!(difference("a\u{1f600}b", "a\u{1f600}cb"), (3, 0, "c".to_string()));
        assert_eq!(units_at("a\u{1f600}b", 5), 3);
        assert_eq!(units_at("abc", 99), 3);
    }

    #[test]
    fn the_place_of_the_program_is_a_byte_for_the_engine() {
        assert_eq!(offset_of("ab\ncd", Some(4)), 4);
        assert_eq!(offset_of("ab\ncd", Some(0)), 0);
        assert_eq!(offset_of("ab\ncd", None), 5, "no place is the end");
        assert_eq!(offset_of("ab", Some(99)), 2, "a place past the end is the end");
        assert_eq!(offset_of("\u{1f600}x", Some(2)), 4, "two units are one character of four bytes");
        assert_eq!(offset_of("\u{1f600}x", Some(3)), 5);
    }

    #[test]
    fn a_huge_text_is_cut_to_what_can_be_laid_out_and_the_rest_is_counted() {
        let huge = "x".repeat(tsp_text_limit());
        assert_eq!(clip(&huge, MOST_MARKDOWN).len(), MOST_MARKDOWN);
        let lined = "a line of words\n".repeat(MOST_MARKDOWN / 10);
        let cut_at = clip_lines(&lined, MOST_MARKDOWN);
        assert!(cut_at.len() <= MOST_MARKDOWN && cut_at.ends_with("words"), "a long markdown is cut at the end of a line");
        assert_eq!(clip_lines("short", MOST_MARKDOWN), "short");
        assert_eq!(clip_lines(&huge, MOST_MARKDOWN).len(), MOST_MARKDOWN, "no line end near: cut where it is");
        // Between two characters, never inside one.
        let wide = "\u{e9}".repeat(MOST_WORDS);
        assert!(clip(&wide, MOST_WORDS - 1).len() < MOST_WORDS);
        assert!(clip(&wide, MOST_WORDS - 1).chars().all(|ch| ch == '\u{e9}'));
        let (shown, left) = cut(&huge, MOST_LINES);
        assert_eq!((shown.len(), left), (MOST_LINE + '\u{2026}'.len_utf8(), 0), "one line, cut and marked");
        let lines = "a\n".repeat(MOST_LINES * 3);
        let (shown, left) = cut(&lines, MOST_LINES);
        assert_eq!(shown.split('\n').count(), MOST_LINES);
        assert_eq!(left, MOST_LINES * 2, "the lines that were left out; the break that ends the last is not a line");
        assert_eq!(cut("one\ntwo\n", MOST_LINES), ("one\ntwo".to_string(), 0));
        let (text, _) = rich(Some(&json!(huge)), &theme());
        assert_eq!(text.len(), MOST_WORDS);
        let spans: Vec<Value> = (0..100).map(|_| json!({ "t": "y".repeat(MOST_WORDS / 4), "s": "strong" })).collect();
        let (text, runs) = rich(Some(&Value::Array(spans)), &theme());
        assert!(text.len() <= MOST_WORDS && runs.len() <= 5, "{} {}", text.len(), runs.len());
    }

    /// The longest text a node may hold, as the document keeps it.
    fn tsp_text_limit() -> usize {
        8 << 20
    }

    // ---- the whole drawing, in a window of the test platform ------------------------------------------------------------

    #[cfg(feature = "offscreen")]
    mod window_tests {
        use super::*;
        use gpui_kit::{AvailableSpace, TestAppContext, point, size};
        use std::cell::Cell;

        /// What the window holds while a page is drawn on its own: a window draws its own root view, and what is drawn in it is a
        /// view of its own (the markdown and the animations ask which view they are in).
        struct Blank;
        impl Render for Blank {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
            }
        }

        /// The rows of a document as the view makes them, without the list that makes them lazy.
        struct Page {
            doc: tsp::Doc,
            rows: Rc<Cell<usize>>,
        }

        impl Render for Page {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let surface = self.doc.live().expect("a surface");
                let (view, fields, mono) = (WeakEntity::<TspView>::new_invalid(), Rc::new(RefCell::new(HashMap::new())), SharedString::from("Menlo"));
                let (lists, mono) = (Rc::new(RefCell::new(HashMap::new())), mono);
                let ctx = Ctx { theme: theme(), mono: &mono, surface, view: &view, fields: &fields, lists: &lists, window: Some(window), plugin: false, cx };
                let all: Vec<AnyElement> = transcript(surface).iter().filter_map(|id| ctx.node(id, Tone::Ground)).collect();
                self.rows.set(all.len());
                div().w(px(900.0)).flex().flex_col().children(all)
            }
        }

        /// Draws the rows of a document, and says how many it made.
        fn drawn(cx: &mut TestAppContext, doc: tsp::Doc) -> usize {
            cx.update(gpui_kit::init);
            let (_, cx) = cx.add_window_view(|_, _| Blank);
            let rows = Rc::new(Cell::new(0));
            let page = cx.new(|_| Page { doc, rows: rows.clone() });
            cx.draw(point(px(0.0), px(0.0)), size(AvailableSpace::Definite(px(900.0)), AvailableSpace::Definite(px(700.0))), |_, _| page.clone().into_any_element());
            rows.get()
        }

        /// One node of each kind, with what omp puts in it.
        fn every_kind() -> Vec<Value> {
            let mut ops = regions();
            let nodes = [
                json!({ "id": "k1", "k": "col", "c": [{ "id": "k1a", "k": "text", "p": { "text": "in a col" } }] }),
                json!({ "id": "k2", "k": "row", "p": { "gap": "sm" }, "c": [{ "id": "k2a", "k": "badge", "p": { "text": "row", "tone": "info" } }, { "id": "k2b", "k": "kbd", "p": { "keys": ["cmd", "k"] } }] }),
                json!({ "id": "k3", "k": "card", "p": { "head": [{ "t": "A card", "s": "strong" }] }, "c": [{ "id": "k3a", "k": "text", "p": { "text": "in a card" } }] }),
                json!({ "id": "k4", "k": "section", "p": { "head": "A section" }, "c": [{ "id": "k4a", "k": "text", "p": { "spans": [{ "t": "styled", "s": "em accent" }] } }] }),
                json!({ "id": "k5", "k": "rule", "p": { "label": "rule" } }),
                json!({ "id": "k6", "k": "spacer" }),
                json!({ "id": "k7", "k": "text", "p": { "text": "plain words" } }),
                json!({ "id": "k8", "k": "md", "p": { "text": "# Heading\n\nSome **bold** and `code`.\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n" } }),
                json!({ "id": "k9", "k": "code", "p": { "text": "fn main() {\n    println!(\"hi\");\n}\n", "lang": "rust", "path": "src/main.rs" } }),
                json!({ "id": "k10", "k": "diff", "p": { "text": "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n context\n" } }),
                json!({ "id": "k11", "k": "ansi", "p": { "text": "\u{1b}[31mred\u{1b}[0m and \u{1b}[38;5;208morange\u{1b}[0m\nsecond line" } }),
                json!({ "id": "k12", "k": "kv", "p": { "items": [{ "k": "Model", "v": "gpt" }, { "k": [{ "t": "Ctx", "s": "dim" }], "v": [{ "t": "42%", "s": "accent" }] }] } }),
                json!({ "id": "k13", "k": "badge", "p": { "text": "plain" } }),
                json!({ "id": "k14", "k": "kbd", "p": { "keys": ["ctrl", "c"] } }),
                json!({ "id": "k15", "k": "icon", "p": { "name": "check", "tone": "success" } }),
                json!({ "id": "k16", "k": "icon", "p": { "name": "no-such-icon" } }),
                json!({ "id": "k17", "k": "spinner", "p": { "label": "Thinking" } }),
                json!({ "id": "k18", "k": "elapsed", "p": { "age": 83000 } }),
                json!({ "id": "k19", "k": "progress", "p": { "label": "Index", "value": 0.4 } }),
                json!({ "id": "k20", "k": "list", "p": { "selected": "k20b" }, "c": [{ "id": "k20a", "k": "item", "p": { "label": "A", "detail": "d", "value": "v" } }, { "id": "k20b", "k": "item", "p": { "label": "B", "icon": "check" } }] }),
                json!({ "id": "k21", "k": "item", "p": { "label": "alone" } }),
                json!({ "id": "k22", "k": "tabs", "p": { "active": "a", "items": [{ "id": "a", "label": "One" }, { "id": "b", "label": "Two" }] } }),
                json!({ "id": "k23", "k": "seg", "p": { "items": [{ "id": "lo", "label": "Low" }, { "id": "hi", "label": "High" }], "active": "lo" } }),
                json!({ "id": "k24", "k": "status", "c": [{ "id": "k24a", "k": "seg", "p": { "text": "gpt-5" } }, { "id": "k24b", "k": "seg", "p": { "text": "main" } }] }),
                json!({ "id": "k25", "k": "editor", "p": { "text": "two\nlines", "cursor": 2, "prompt": [{ "t": "> " }] } }),
                json!({ "id": "k26", "k": "input", "p": { "text": "", "placeholder": "name" } }),
                json!({ "id": "k27", "k": "overlay", "p": { "head": "Sheet" }, "c": [{ "id": "k27a", "k": "text", "p": { "text": "floating" } }] }),
                json!({ "id": "k28", "k": "toast", "p": { "text": "saved" } }),
                json!({ "id": "k29", "k": "rows", "p": { "lines": ["one", "\u{1b}[1mtwo\u{1b}[0m"] } }),
                json!({ "id": "k30", "k": "hologram", "p": { "text": "a kind nobody knows" }, "c": [{ "id": "k30a", "k": "text", "p": { "text": "inside it" } }] }),
                json!({ "id": "k31", "k": "button", "p": { "label": "Merge", "tone": "accent", "actions": { "click": "merge" } } }),
                json!({ "id": "k32", "k": "table", "p": { "cols": [{ "label": "PR" }, { "label": "State", "align": "end" }], "rows": [["#12", "open"], ["#13", "merged"]] } }),
                json!({ "id": "k33", "k": "select", "p": { "label": "Sort", "value": "new", "choices": [{ "id": "new", "label": "Newest" }, { "id": "old", "label": "Oldest" }] } }),
                json!({ "id": "k34", "k": "switch", "p": { "label": "Drafts", "value": true } }),
            ];
            ops.extend(nodes.into_iter().map(|node| add("main", node)));
            ops
        }

        #[gpui_kit::test]
        fn every_kind_of_the_hello_and_a_kind_nobody_knows_are_drawn(cx: &mut TestAppContext) {
            let doc = doc_of(every_kind());
            let kinds: std::collections::HashSet<&str> = doc.live().expect("a surface").nodes.values().map(|node| node.kind.as_str()).collect();
            for kind in tsp::KINDS {
                assert!(kinds.contains(kind), "the document of this test has no `{kind}`");
            }
            assert_eq!(drawn(cx, doc), 34, "one row for each node of main, and none of them a hole");
        }

        /// A pane's view reads the document of its terminal, as it always did, and the same news in a plugin's panel makes the same tree:
        /// the two sources differ in where the document is kept and where what the person does goes, and in nothing else.
        #[gpui_kit::test]
        fn a_pane_view_draws_the_document_of_its_terminal_and_a_panel_given_the_same_news_holds_the_same_tree(cx: &mut TestAppContext) {
            use crate::{session::Session, wire::PaneInfo};
            let _guard = crate::probe::lock_window();
            let session = Session::connect(false).expect("a server inside the test");
            let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3) };
            let theme = theme();
            let news = tsp::panel::news(&json!({ "k": "col", "c": [
                { "id": "head", "k": "text", "p": { "text": "Open PRs" } },
                { "id": "list", "k": "list", "p": { "selected": "a" }, "c": [
                    { "id": "a", "k": "item", "p": { "label": "One" } },
                    { "id": "b", "k": "item", "p": { "label": "Two" } },
                ] },
            ] }))
            .expect("a good document");
            cx.update(|cx| {
                gpui_kit::init(cx);
                let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
                session.unregister(info.id);
                let (_, view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                    let pane = cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx));
                    cx.new(|cx| TspView::new(pane, terminal.clone(), theme, "Menlo".into(), cx))
                })
                .expect("a window");
                assert!(!view.read(cx).shows(cx), "a pane whose program has no surface open shows its screen");
                terminal.update(cx, |terminal, _| terminal.tsp_doc.apply_native(&news));
                assert!(view.read(cx).shows(cx), "a surface that the program opened is what the view draws");
                let panel = cx.new(|_| PanelDoc::default());
                panel.update(cx, |panel, cx| {
                    panel.apply(&news, cx);
                });
                assert_eq!(tsp::panel::describe(view.read(cx).doc(cx)), tsp::panel::describe(panel.read(cx).doc()));
                let pane_rows = transcript(view.read(cx).doc(cx).live().expect("a surface"));
                let panel_rows = transcript(panel.read(cx).doc().live().expect("a surface"));
                assert_eq!(pane_rows, panel_rows, "the same rows, one under the other");
                assert_eq!(pane_rows, ["head", "list"]);
                terminal.update(cx, |terminal, _| terminal.tsp_doc.clear());
                assert!(!view.read(cx).shows(cx), "when the program takes its surface away the pane shows its screen again");
                assert!(panel.read(cx).doc().live().is_some(), "and a plugin's panel is not a pane's: it is not touched");
            });
        }

        #[gpui_kit::test]
        fn a_column_as_deep_as_the_protocol_allows_is_drawn(cx: &mut TestAppContext) {
            // The surface is the root and `main` is under it: 62 columns more are the deepest a text can stand in.
            let mut ops = regions();
            let mut parent = "main".to_string();
            for level in 0..61 {
                let id = format!("d{level}");
                ops.push(add(&parent, json!({ "id": id, "k": "col", "p": { "gap": "xs" } })));
                parent = id;
            }
            ops.push(add(&parent, json!({ "id": "bottom", "k": "text", "p": { "text": "the bottom" } })));
            let doc = doc_of(ops);
            let surface = doc.live().expect("a surface");
            assert!(surface.nodes.contains_key("bottom"), "the document took it in");
            assert_eq!(drawn(cx, doc), 1);
        }

        #[gpui_kit::test]
        fn a_text_as_long_as_a_node_may_hold_is_drawn_in_what_a_frame_allows(cx: &mut TestAppContext) {
            let huge = "word ".repeat(tsp_text_limit() / 5);
            let lines = "a line of the output\n".repeat(tsp_text_limit() / 21);
            let mut ops = regions();
            ops.push(add("main", json!({ "id": "h1", "k": "md", "p": { "text": huge } })));
            ops.push(add("main", json!({ "id": "h2", "k": "text", "p": { "text": huge } })));
            ops.push(add("main", json!({ "id": "h3", "k": "code", "p": { "text": lines, "lang": "rust" } })));
            ops.push(add("main", json!({ "id": "h4", "k": "ansi", "p": { "text": lines } })));
            ops.push(add("main", json!({ "id": "h5", "k": "diff", "p": { "text": lines } })));
            ops.push(add("main", json!({ "id": "h6", "k": "editor", "p": { "text": huge } })));
            let rows: Vec<Value> = (0..5000).map(|at| json!({ "id": format!("h7/{at}"), "k": "item", "p": { "label": format!("row {at}") } })).collect();
            ops.push(add("main", json!({ "id": "h7", "k": "list", "p": { "selected": "4000" }, "c": rows })));
            let doc = doc_of(ops);
            let began = std::time::Instant::now();
            assert_eq!(drawn(cx, doc), 7);
            assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "drawing the longest texts took {:?}", began.elapsed());
        }
    }
}
