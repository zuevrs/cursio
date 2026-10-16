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
use crate::menu::Press;
use crate::probe;
use crate::scale::px;
use crate::terminal::Terminal;
use crate::theme::{Theme, mix, to_hsla};
use crate::tsp::{self, Ask, Input};
use crate::view::TerminalView;
use crate::{assets, controls, highlight, widgets};
use gpui_kit::component::input::{InputEvent, Position, Textarea, TextareaState};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, Focusable as _, FontStyle, FontWeight,
    HighlightStyle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, StyledText, Subscription, WeakEntity, Window, div,
    relative,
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
/// The height of a row of a list.
const ROW: f32 = 32.0;
const BODY: f32 = 13.0;
const SMALL: f32 = 12.0;
const CODE: f32 = 12.0;

type Fields = Rc<RefCell<HashMap<String, Editing>>>;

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

pub struct TspView {
    pane: Entity<TerminalView>,
    terminal: Entity<Terminal>,
    theme: Theme,
    mono: SharedString,
    list: Entity<MessageScrollerState>,
    /// What the transcript holds as the list was last told: the id of each row's node, and when it last changed.
    seen: Vec<(String, u64)>,
    ids: Rc<Vec<String>>,
    /// The surface the list is of: another one starts the list again.
    which: String,
    fields: Fields,
    /// The count of the document (`Doc::rev`) that the list and the fields were last made from: nothing is read again while it
    /// is the same.
    synced: Option<u64>,
    _watch: Subscription,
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
        Some(Value::String(text)) => (text.clone(), Vec::new()),
        Some(Value::Array(spans)) => {
            let (mut text, mut runs) = (String::new(), Vec::new());
            for span in spans {
                let words = span.get("s").and_then(Value::as_str).unwrap_or("");
                let Some(piece) = span.get("t").and_then(Value::as_str) else { continue };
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

/// Where a click on `item` of `list` goes in the program's own screen: the cursor is moved to it with the arrow keys, and
/// Enter picks it. Which row the cursor is on is the list's `selected`, named by the end of an id as the text painter does.
pub fn item_keys(surface: &tsp::Surface, list: &str, item: &str) -> Vec<Press> {
    let Some(node) = surface.nodes.get(list) else { return vec![Press::Enter] };
    let rows: Vec<&String> = node.children.iter().filter(|id| surface.nodes.get(*id).is_some_and(|row| !row.hidden())).collect();
    let selected = text_of(node, "selected");
    let here = rows
        .iter()
        .position(|id| selected.is_some_and(|key| id.as_str() == key || id.ends_with(&format!("/{key}")) || id.ends_with(&format!(".{key}"))))
        .unwrap_or(0);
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

/// What a key of a `kbd` node is written as: the modifiers as their marks, a name as itself with a capital.
fn key_name(key: &str) -> String {
    match key.to_lowercase().as_str() {
        "ctrl" | "control" => "\u{2303}".into(),
        "alt" | "opt" | "option" => "\u{2325}".into(),
        "shift" => "\u{21e7}".into(),
        "cmd" | "super" | "meta" | "command" => "\u{2318}".into(),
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
        "stop" => assets::STOP,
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

/// The `editor` and `input` nodes of the surface: where the text is, and what is wanted of the field.
fn editors(surface: &tsp::Surface) -> Vec<(String, String, Option<usize>, String, bool)> {
    let mut out = Vec::new();
    surface.walk(&surface.id, &mut |id, node| {
        if matches!(node.kind.as_str(), "editor" | "input") && !node.hidden() {
            out.push((
                id.to_string(),
                text_of(node, "text").unwrap_or("").to_string(),
                node.props.get("cursor").and_then(Value::as_u64).map(|at| at as usize),
                plain(node.props.get("placeholder")),
                node.kind == "input",
            ));
        }
    });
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
fn rgb_parts(r: f32, g: f32, b: f32) -> Hsla {
    gpui_kit::Rgba { r, g, b, a: 1.0 }.into()
}

/// The colour of one of the 256: the pane's sixteen, then the cube of six levels a side, then the greys.
fn ansi_256(n: u32, theme: &Theme) -> Hsla {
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

/// A line with colours in it (`ESC [ ... m`), as the text and what is done to parts of it; every other sequence is let go, and
/// so is every control character but the tab, which is four spaces.
fn ansi_line(line: &str, theme: &Theme) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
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
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\t' {
            text.push_str("    ");
            continue;
        }
        if ch != '\u{1b}' {
            if !ch.is_control() {
                text.push(ch);
            }
            continue;
        }
        if chars.peek() != Some(&'[') {
            continue;
        }
        chars.next();
        let (mut params, mut last) = (String::new(), ' ');
        for next in chars.by_ref() {
            if next.is_ascii_digit() || next == ';' || next == ':' {
                params.push(next);
            } else {
                last = next;
                break;
            }
        }
        if last != 'm' {
            continue;
        }
        close(&text, &mut runs, &mut start, now);
        if params.is_empty() {
            now = Sgr::default();
        } else {
            let numbers: Vec<u32> = params.split([';', ':']).map(|part| part.parse().unwrap_or(0)).collect();
            now.apply(&numbers, theme);
        }
    }
    close(&text, &mut runs, &mut start, now);
    (text, runs)
}

// ---- drawing ----------------------------------------------------------------------------------

/// What every node is drawn with.
struct Ctx<'a> {
    theme: Theme,
    mono: &'a SharedString,
    surface: &'a tsp::Surface,
    view: &'a WeakEntity<TspView>,
    fields: &'a Fields,
    window: &'a Window,
    cx: &'a App,
}

impl Ctx<'_> {
    fn node(&self, id: &str, on: Tone) -> Option<AnyElement> {
        let node = self.surface.nodes.get(id)?;
        if node.hidden() {
            return None;
        }
        let theme = self.theme;
        let p = &node.props;
        let kind = node.kind.as_str();
        // The nodes that are called the same here: what the painter writes alike.
        let el = match kind {
            "col" | "row" => self.stack(id, node, on),
            "card" | "tool" | "agent" => self.card(id, node),
            "section" => self.section(id, node, on),
            "rule" => self.rule(node),
            "spacer" => {
                if p.contains_key("grow") { div().flex_1().into_any_element() } else { div().h(px(MD)).flex_none().into_any_element() }
            }
            "text" | "toast" => words(p.get("spans").or(p.get("text")), &theme, base_colour(node, &theme, theme.text), BODY)?,
            "md" => self.markdown(id, node),
            "code" => self.code(id, node),
            "diff" => self.diff(node),
            "ansi" | "rows" => self.ansi_block(node),
            "kv" => self.pairs(node),
            "badge" => self.badge(node),
            "kbd" => self.keys(node),
            "icon" => self.icon(node),
            "spinner" => self.spinner(id, node),
            "elapsed" => {
                let age = p.get("age").and_then(Value::as_u64).unwrap_or(0) / 1000;
                let shown = if age >= 60 { format!("{}m {:02}s", age / 60, age % 60) } else { format!("{age}s") };
                div().text_size(px(SMALL)).text_color(theme.text_dim).child(SharedString::from(shown)).into_any_element()
            }
            "progress" => self.progress(node),
            "list" => self.list(id, node, on),
            "item" => self.item(id, id, node, false, on),
            "tabs" => self.tabs(id, node),
            "seg" => self.seg(id, node),
            "status" => self.status(node),
            "editor" | "input" => self.field(id, node),
            "overlay" => self.overlay(id, node),
            // A kind that this does not know is what it says, and what is in it: never a hole.
            _ => self.unknown(id, node, on),
        };
        Some(el)
    }

    fn children(&self, node: &tsp::SurfaceNode, on: Tone) -> Vec<AnyElement> {
        node.children.iter().filter_map(|child| self.node(child, on)).collect()
    }

    /// `col` and `row`: what is in them one after the other, with the room the program says.
    fn stack(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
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
            .children(self.children(node, on))
            .into_any_element()
    }

    /// A card: a raised piece of the page with its head, as the settings do theirs. The page it stands on is the ground.
    fn card(&self, _id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let head = words(node.props.get("head"), &theme, theme.text, BODY).map(|head| div().font_weight(FontWeight::SEMIBOLD).child(head));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(SM))
            .p(px(MD))
            .rounded(px(R_PANEL))
            .tone(&theme, Tone::Raised)
            .when_some(head, |card, head| card.child(head))
            .children(self.children(node, Tone::Raised))
            .into_any_element()
    }

    /// A section: a quiet heading and what belongs under it, set apart by room and not by a line.
    fn section(&self, _id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let head = words(node.props.get("head"), &theme, theme.text_dim, SMALL).map(|head| div().font_weight(FontWeight::SEMIBOLD).child(head));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(SM))
            .pt(px(SM))
            .when_some(head, |section, head| section.child(head))
            .children(self.children(node, on))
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
        let text = text_of(node, "text").unwrap_or("").to_string();
        let key = key_of(id);
        div()
            .w_full()
            .min_w_0()
            .text_size(px(BODY))
            .text_color(theme.text)
            .child(crate::chat_ui::in_pieces(("tsp-md", key), &text, move |id, words| {
                TextView::markdown(id, words).style(crate::chat_ui::prose_style(theme)).text_color(theme.text)
            }))
            .into_any_element()
    }

    /// A block of code: a well, in the font of code, with the colours of its language when it is known.
    fn code(&self, _id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let text = text_of(node, "text").unwrap_or("");
        let path = text_of(node, "path");
        let lang = text_of(node, "lang")
            .or(text_of(node, "language"))
            .and_then(|name| highlight::Lang::from_path(std::path::Path::new(&format!("x.{name}"))))
            .or_else(|| path.and_then(|path| highlight::Lang::from_path(std::path::Path::new(path))));
        let shown = cut(text, MOST_LINES);
        let runs: Vec<(Range<usize>, HighlightStyle)> = match lang.filter(|_| !highlight::too_big(&shown.0)) {
            Some(lang) => {
                let palette = highlight::palette_on(&theme, theme.sunken);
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
            .tone(&theme, Tone::Sunken)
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
    fn diff(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let text = text_of(node, "text").unwrap_or("");
        let (shown, left) = cut(text, MOST_LINES);
        let (added, removed) = (mix(theme.sunken, theme.ok, 0.16), mix(theme.sunken, theme.danger, 0.16));
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .py(px(SM))
            .rounded(px(R_CONTROL))
            .tone(&theme, Tone::Sunken)
            .font_family(self.mono.clone())
            .text_size(px(CODE))
            .children(shown.split('\n').map(|line| {
                let (fill, ink) = match line.chars().next() {
                    Some('+') if !line.starts_with("+++") => (Some(added), theme.text),
                    Some('-') if !line.starts_with("---") => (Some(removed), theme.text),
                    Some('@') => (None, theme.accent),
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
    fn ansi_block(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let lines: Vec<String> = if node.kind == "rows" {
            node.props.get("lines").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
        } else {
            text_of(node, "text").unwrap_or("").split('\n').map(|line| line.trim_end_matches('\r').to_string()).collect()
        };
        let left = lines.len().saturating_sub(MOST_LINES);
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .p(px(MD))
            .rounded(px(R_CONTROL))
            .tone(&theme, Tone::Sunken)
            .font_family(self.mono.clone())
            .text_size(px(CODE))
            .line_height(px(CODE * 1.5))
            .text_color(theme.text)
            .children(lines.iter().take(MOST_LINES).map(|line| {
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
    fn badge(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let tone = text_of(node, "tone").and_then(|word| tone_colour(word, &theme));
        let (fill, ink) = match tone {
            Some(colour) => (mix(theme.raised, colour, 0.20), colour),
            None => (design::selected(&theme, Tone::Raised), theme.text_dim),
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

    fn keys(&self, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let caps = node.props.get("keys").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(key_name);
        div().flex_none().flex().items_center().gap(px(2.0)).children(caps.map(|cap| controls::key_cap(cap, &theme))).into_any_element()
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

    fn spinner(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let label = words(node.props.get("label"), &theme, theme.text_dim, BODY);
        div()
            .flex()
            .items_center()
            .gap(px(SM))
            .child(widgets::breathing(widgets::dot(theme.accent, 7.0), SharedString::from(format!("tsp-spin-{id}"))))
            .children(label)
            .into_any_element()
    }

    /// A thin bar on a well, and the words and the number beside it.
    fn progress(&self, node: &tsp::SurfaceNode) -> AnyElement {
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
                    .tone(&theme, Tone::Sunken)
                    .child(div().h_full().rounded(px(R_FULL)).bg(theme.accent).w(relative(value.unwrap_or(0.0)))),
            )
            .when_some(value, |row, value| {
                row.child(div().text_size(px(SMALL)).text_color(theme.text_dim).child(SharedString::from(format!("{:.0}%", value * 100.0))))
            })
            .into_any_element()
    }

    /// A list: rows of 32 that the pointer lights and the program's cursor picks out. A long one scrolls inside itself.
    fn list(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let selected = text_of(node, "selected");
        let rows: Vec<&String> = node.children.iter().filter(|child| self.surface.nodes.get(*child).is_some_and(|row| !row.hidden())).collect();
        let long = rows.len() > LIST_ROWS;
        let here = rows.iter().position(|row| selected.is_some_and(|key| row.as_str() == key || row.ends_with(&format!("/{key}")) || row.ends_with(&format!(".{key}"))));
        let body = div()
            .w_full()
            .flex()
            .flex_col()
            .children(rows.iter().enumerate().filter_map(|(at, row)| {
                let node = self.surface.nodes.get(*row)?;
                Some(if node.kind == "item" { self.item(row, id, node, here == Some(at), on) } else { self.node(row, on)? })
            }));
        if long {
            div()
                .id(SharedString::from(format!("tsp-list-{id}")))
                .w_full()
                .max_h(px(ROW * LIST_ROWS as f32))
                .overflow_y_scroll()
                .child(body)
                .into_any_element()
        } else {
            body.into_any_element()
        }
    }

    /// A row of a list: a tick, the words, and what is beside them; a click on it picks it.
    fn item(&self, id: &str, list: &str, node: &tsp::SurfaceNode, picked: bool, on: Tone) -> AnyElement {
        let theme = self.theme;
        let p = &node.props;
        let ticked = text_of(node, "icon") == Some("check");
        let label = words(p.get("label"), &theme, base_colour(node, &theme, theme.text), BODY);
        let detail = words(p.get("detail"), &theme, theme.text_dim, SMALL);
        let value = words(p.get("value"), &theme, theme.accent, SMALL);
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
            .child(div().w(px(14.0)).flex_none().children(ticked.then(|| crate::workspace::glyph(assets::CHECK, controls::ICON, theme.accent))))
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
        let p = &node.props;
        let said = ["spans", "text", "label", "head", "title"].iter().find_map(|key| words(p.get(*key), &theme, theme.text, BODY));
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
    fn field(&self, id: &str, node: &tsp::SurfaceNode) -> AnyElement {
        let theme = self.theme;
        let p = &node.props;
        let prompt = words(p.get("prompt"), &theme, theme.accent, BODY);
        let held = self.fields.borrow();
        let engine = held.get(id);
        let focused = engine.is_some_and(|editing| editing.state.focus_handle(self.cx).is_focused(self.window));
        let name = format!("tsp-editor-{id}");
        let body: AnyElement = match engine.filter(|_| focused) {
            Some(editing) => {
                let (view, node) = (self.view.clone(), id.to_string());
                div()
                    .flex_1()
                    .min_w_0()
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        if matches!(key, "escape" | "up" | "down" | "tab") {
                            let (view, node, key) = (view.clone(), node.clone(), key.to_string());
                            view.update(cx, |this, cx| this.field_key(&node, &key, window, cx)).ok();
                        }
                    })
                    .child(Textarea::new(&editing.state).appearance(false).bordered(false).text_size(px(BODY)))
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
                    .text_color(theme.text)
                    .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                        let (view, node) = (view.clone(), node.clone());
                        view.update(cx, |this, cx| this.field_clicked(&node, window, cx)).ok();
                    })
                    .child(caret_text(text, cursor, &hint, &theme))
                    .into_any_element()
            }
        };
        let well = div()
            .w_full()
            .min_h(px(controls::CONTROL + XS))
            .px(px(MD))
            .py(px(SM))
            .flex()
            .gap(px(SM))
            .rounded(px(R_CONTROL))
            .tone(&theme, Tone::Sunken)
            .when(focused, |well| well.shadow(design::focus_ring(&theme)))
            .children(prompt.map(|prompt| div().flex_none().child(prompt)))
            .child(body);
        probe::named(well, move || name).into_any_element()
    }
}

/// The text of a field as the program has it, and its caret as a block over the letter it is on, as the text painter does.
fn caret_text(text: &str, cursor: Option<usize>, hint: &str, theme: &Theme) -> AnyElement {
    if text.is_empty() {
        let at = SharedString::from(" ");
        let caret = HighlightStyle { color: Some(theme.sunken), background_color: Some(theme.text), ..Default::default() };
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
            runs.push((at..at + 1, HighlightStyle { color: Some(theme.sunken), background_color: Some(theme.text), ..Default::default() }));
        } else {
            runs.push((at..at + width, HighlightStyle { color: Some(theme.sunken), background_color: Some(theme.text), ..Default::default() }));
        }
    }
    StyledText::new(SharedString::from(shown)).with_highlights(runs).into_any_element()
}

/// The first `most` lines of some text, and how many lines were left out.
fn cut(text: &str, most: usize) -> (String, usize) {
    let lines = text.split('\n').count();
    if lines <= most {
        return (text.to_string(), 0);
    }
    (text.split('\n').take(most).collect::<Vec<_>>().join("\n"), lines - most)
}

fn more(left: usize, theme: &Theme) -> AnyElement {
    div().pt(px(XS)).text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(format!("{} more lines", crate::diff::thousands(left)))).into_any_element()
}

// ---- the view ---------------------------------------------------------------------------------

impl TspView {
    pub fn new(pane: Entity<TerminalView>, terminal: Entity<Terminal>, theme: Theme, mono: SharedString, cx: &mut Context<Self>) -> TspView {
        let list = cx.new(|cx| MessageScrollerState::new(0, cx));
        let watch = cx.observe(&terminal, |_, _, cx| cx.notify());
        TspView {
            pane,
            terminal,
            theme,
            mono,
            list,
            seen: Vec::new(),
            ids: Rc::new(Vec::new()),
            which: String::new(),
            fields: Rc::new(RefCell::new(HashMap::new())),
            synced: None,
            _watch: watch,
        }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    /// Whether the program has a surface open that this draws: the pane then shows this and not its screen.
    pub fn shows(&self, cx: &App) -> bool {
        self.terminal.read(cx).tsp_doc.live().is_some()
    }

    /// Tells the list what the transcript holds now: rows that came, rows that went and rows that changed.
    fn sync_list(&mut self, which: &str, now: Vec<(String, u64)>, cx: &mut Context<Self>) {
        if self.which != which {
            self.which = which.to_string();
            self.seen = now;
            self.ids = Rc::new(self.seen.iter().map(|(id, _)| id.clone()).collect());
            let count = self.seen.len();
            self.list.update(cx, |list, cx| list.reset(count, cx));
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
            if gone.len() > 0 || came.len() > 0 {
                list.splice(gone, came.len(), cx);
            }
            for at in changed {
                list.remeasure_items(at..at + 1, cx);
            }
        });
    }

    /// Makes the fields that the document has, gives them what it says when that is new, and lets go of those that are gone.
    fn sync_fields(&mut self, wanted: Vec<(String, String, Option<usize>, String, bool)>, window: &mut Window, cx: &mut Context<Self>) {
        let mut fields = self.fields.borrow_mut();
        fields.retain(|id, _| wanted.iter().any(|(want, ..)| want == id));
        for (id, text, cursor, hint, single) in wanted {
            match fields.get_mut(&id) {
                Some(editing) => {
                    if editing.told != (text.clone(), cursor) {
                        // The program said something: what is in the field is what it says, whatever was typed meanwhile.
                        let text_changed = editing.told.0 != text;
                        editing.told = (text.clone(), cursor);
                        editing.held = (text.clone(), cursor);
                        let state = editing.state.clone();
                        let here = state.read(cx).value().to_string();
                        if here != text || text_changed {
                            let place = position_of(&text, cursor);
                            state.update(cx, |input, cx| {
                                if here != text {
                                    input.set_value(text.clone(), window, cx);
                                }
                                input.set_cursor_position(place, window, cx);
                            });
                        } else if let Some(place) = cursor.map(|_| position_of(&text, cursor)) {
                            state.update(cx, |input, cx| input.set_cursor_position(place, window, cx));
                        }
                    }
                }
                None => {
                    let state = cx.new(|cx| {
                        let state = TextareaState::new(window, cx).submit_on_enter(true).placeholder(hint);
                        if single { state.auto_grow(1, 1) } else { state.auto_grow(1, 8) }
                    });
                    state.update(cx, |input, cx| {
                        input.set_value(text.clone(), window, cx);
                        input.set_cursor_position(position_of(&text, cursor), window, cx);
                    });
                    let node = id.clone();
                    let hears = cx.subscribe_in(&state, window, move |this, state, event: &InputEvent, window, cx| match event {
                        InputEvent::Change => this.field_changed(&node, state, cx),
                        InputEvent::PressEnter { shift: false, .. } => this.field_entered(&node, window, cx),
                        InputEvent::Blur => cx.notify(),
                        _ => {}
                    });
                    fields.insert(id, Editing { state, told: (text.clone(), cursor), held: (text, cursor), _hears: hears });
                }
            }
        }
    }

    // ---- what a person does here is said to the program ----

    /// Presses keys in the program, one after another, as the pane does for its own dialogs.
    fn press(&mut self, keys: Vec<Press>, cx: &mut Context<Self>) {
        self.pane.update(cx, |pane, cx| pane.press(keys, cx));
    }

    /// The surface the program's words are about, and whether it hears a pointer, a key and an edit as such.
    fn speaking(&self, cx: &App) -> Option<(String, bool)> {
        let terminal = self.terminal.read(cx);
        terminal.tsp_doc.live().map(|surface| (surface.id.clone(), terminal.tsp_doc.structured()))
    }

    fn say(&self, input: &Input, cx: &App) -> bool {
        let Some((sf, true)) = self.speaking(cx) else { return false };
        self.terminal.read(cx).write(tsp::input_wire(&sf, input))
    }

    fn pointer(&self, node: &str, at: (f32, f32), cx: &App) -> bool {
        let act = {
            let terminal = self.terminal.read(cx);
            terminal.tsp_doc.live().and_then(|surface| surface.nodes.get(node)).and_then(|node| node.props.get("actions")).and_then(|actions| actions.get("click")).and_then(Value::as_str).map(str::to_string)
        };
        self.say(&Input::Pointer { id: node.to_string(), act, button: "left", x: at.0, y: at.1 }, cx)
    }

    /// A row of a list was clicked.
    pub fn item_clicked(&mut self, list: &str, item: &str, at: (f32, f32), cx: &mut Context<Self>) {
        if self.pointer(item, at, cx) {
            return;
        }
        let keys = self.terminal.read(cx).tsp_doc.live().map(|surface| item_keys(surface, list, item)).unwrap_or_default();
        self.press(keys, cx);
    }

    /// A tab was clicked.
    pub fn tab_clicked(&mut self, tabs: &str, item: &str, at: (f32, f32), cx: &mut Context<Self>) {
        if self.pointer(&format!("{tabs}/{item}"), at, cx) || self.pointer(tabs, at, cx) {
            return;
        }
        let keys = self.terminal.read(cx).tsp_doc.live().map(|surface| tab_keys(surface, tabs, item)).unwrap_or_default();
        self.press(keys, cx);
    }

    /// The text of a field was clicked: the field takes the keyboard, with the text the program has.
    pub fn field_clicked(&mut self, node: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.fields.borrow().get(node).map(|editing| editing.state.clone()) else { return };
        state.update(cx, |_, _| {});
        window.focus(&state.focus_handle(cx), cx);
        cx.notify();
    }

    /// What the engine of a field holds changed: the program is told, as a native edit when it hears those, and else as the
    /// keys that make its text this one.
    fn field_changed(&mut self, node: &str, state: &Entity<TextareaState>, cx: &mut Context<Self>) {
        let (text, caret) = {
            let input = state.read(cx);
            (input.value().to_string(), units_at(&input.value(), input.cursor()))
        };
        let (held, structured, sf) = {
            let fields = self.fields.borrow();
            let Some(editing) = fields.get(node) else { return };
            if editing.held.0 == text {
                return;
            }
            (editing.held.clone(), self.speaking(cx).is_some_and(|(_, structured)| structured), self.speaking(cx).map(|(sf, _)| sf).unwrap_or_default())
        };
        if structured {
            let (at, removed, inserted) = difference(&held.0, &text);
            self.say(&Input::Edit { id: node.to_string(), at, removed, inserted, text: text.clone(), cursor: caret, anchor: caret }, cx);
        } else {
            let mut bytes = Vec::new();
            for key in tsp::edit_keys(&held.0, held.1, &text) {
                bytes.extend(key.bytes(false));
            }
            if !bytes.is_empty() {
                self.terminal.read(cx).input(bytes);
            }
        }
        let _ = sf;
        if let Some(editing) = self.fields.borrow_mut().get_mut(node) {
            editing.held = (text, Some(caret));
        }
    }

    /// Return in a field: the program is told, and the keyboard goes back to the pane.
    fn field_entered(&mut self, node: &str, window: &mut Window, cx: &mut Context<Self>) {
        let structured = self.speaking(cx).is_some_and(|(_, structured)| structured);
        if structured {
            self.say(&Input::Key { key: "enter".into(), mods: Vec::new(), text: None }, cx);
        } else {
            self.press(vec![Press::Enter], cx);
        }
        let _ = node;
        self.give_back(window, cx);
    }

    /// A key that the field does not keep for itself is the program's: it is told as it would be in the pane.
    fn field_key(&mut self, node: &str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let press = match key {
            "escape" => Press::Escape,
            "up" => Press::Up,
            "down" => Press::Down,
            _ => Press::Text("\t".into()),
        };
        if self.speaking(cx).is_some_and(|(_, structured)| structured) {
            self.say(&Input::Key { key: key.to_string(), mods: Vec::new(), text: None }, cx);
        } else {
            self.press(vec![press], cx);
        }
        if key == "escape" {
            self.give_back(window, cx);
        }
        let _ = node;
    }

    /// The keyboard goes back to the pane, which is where the keys of the program are made.
    fn give_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.pane.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Whether the keyboard is in one of the fields.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.fields.borrow().values().any(|editing| editing.state.focus_handle(cx).is_focused(window))
    }
}

/// Where in a text a place of the program's (UTF-16 units) is, as the engine counts: a line and a character.
fn position_of(text: &str, cursor: Option<usize>) -> Position {
    let units = cursor.unwrap_or_else(|| text.encode_utf16().count());
    let (mut seen, mut line, mut column) = (0usize, 0u32, 0u32);
    for ch in text.chars() {
        if seen >= units {
            break;
        }
        seen += ch.len_utf16();
        if ch == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    Position::new(line, column)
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
                .child(div().flex_none().w(px(16.0)).text_color(if here { theme.accent } else { theme.text_faint }).child(marker))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div().flex().gap(px(SM)).child(SharedString::from(option.label.clone())).when_some(option.mark.clone(), |line, mark| {
                                line.child(div().text_size(px(11.5)).text_color(theme.accent).child(SharedString::from(mark)))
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

impl Render for TspView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (which, rev) = {
            let doc = &self.terminal.read(cx).tsp_doc;
            (doc.live().map(|surface| surface.id.clone()), doc.rev())
        };
        let Some(which) = which else {
            probe::forget_named("tsp-");
            self.fields.borrow_mut().clear();
            self.which.clear();
            self.synced = None;
            return div().into_any_element();
        };
        // What needs a state of its own, read from the document when it is not what it was: the rows of the list and the fields.
        if self.synced != Some(rev) {
            let (now, wanted) = {
                let terminal = self.terminal.read(cx);
                let Some(surface) = terminal.tsp_doc.live() else { return div().into_any_element() };
                let rows = transcript(surface)
                    .into_iter()
                    .map(|id| {
                        let rev = surface.nodes.get(&id).map_or(0, |node| node.rev);
                        (id, rev)
                    })
                    .collect();
                (rows, editors(surface))
            };
            self.sync_list(&which, now, cx);
            self.sync_fields(wanted, window, cx);
            self.synced = Some(rev);
        }

        let view = cx.weak_entity();
        let ask = self.terminal.read(cx).ask.clone();
        let (dock, layer, toast) = {
            let terminal = self.terminal.read(cx);
            let Some(surface) = terminal.tsp_doc.live() else { return div().into_any_element() };
            let ctx = Ctx { theme, mono: &self.mono, surface, view: &view, fields: &self.fields, window, cx };
            let dock: Vec<AnyElement> = region(surface, "dock").into_iter().filter_map(|id| ctx.node(id, Tone::Ground)).collect();
            let layer: Vec<AnyElement> = region(surface, "layer")
                .into_iter()
                .filter(|id| surface.nodes.get(*id).is_some_and(|node| node.kind != "toast" && !(node.kind == "overlay" && node.role() == Some(tsp::ASK_ROLE))))
                .filter_map(|id| ctx.node(id, Tone::Floating))
                .collect();
            let toast: Vec<AnyElement> = region(surface, "layer")
                .into_iter()
                .filter(|id| surface.nodes.get(*id).is_some_and(|node| node.kind == "toast"))
                .filter_map(|id| surface.nodes.get(id).and_then(|node| words(node.props.get("spans").or(node.props.get("text")), &theme, theme.text, SMALL)))
                .collect();
            (dock, layer, toast)
        };

        let (terminal, mono, ids, fields) = (self.terminal.clone(), self.mono.clone(), self.ids.clone(), self.fields.clone());
        let list_view = view.clone();
        let rows = MessageScroller::new("tsp-list", self.list.clone(), move |at, window, cx| {
            let Some(id) = ids.get(at) else { return div().into_any_element() };
            let terminal = terminal.read(cx);
            let Some(surface) = terminal.tsp_doc.live() else { return div().into_any_element() };
            let ctx = Ctx { theme, mono: &mono, surface, view: &list_view, fields: &fields, window, cx };
            match ctx.node(id, Tone::Ground) {
                Some(row) => div().w_full().pb(px(SM)).child(row).into_any_element(),
                None => div().into_any_element(),
            }
        })
        .with_row_style(StyleRefinement::default().pb(px(0.0)).px(px(LG)))
        .with_list_style(StyleRefinement::default().pt(px(LG)).pb(px(SM)))
        .with_jump_button_label("Back to the latest");

        let pane_focus = self.pane.read(cx).focus.clone();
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
            // The keyboard is the pane's unless a field has it: a click that did not go to a field puts it back.
            .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                let (this, pane_focus) = (this.clone(), pane_focus.clone());
                window.defer(cx, move |window, cx| {
                    let typing = this.read_with(cx, |this, cx| this.typing(window, cx)).unwrap_or(false);
                    if !typing {
                        window.focus(&pane_focus, cx);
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
                        .child(div().px(px(MD)).py(px(SM)).rounded(px(R_FULL)).tone(&theme, Tone::Floating).children(toast)),
                )
            })
            .when_some(ask, |page, ask| page.child(self.ask_card(&ask, cx)))
            .into_any_element()
    }
}
