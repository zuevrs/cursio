//! The tree that a plugin made for a message, drawn (`plugin_message::tree` is the contract and has the limits).
//!
//! Every node is drawn by Cursio's own parts in the colours and the steps of the Thread: a step of room is a step of the Thread's scale (`S1` to `S4`), a style is the size of the Thread's words or of
//! its small print or of its code, an ink and a tone are colours of the theme, a glyph is one of the pictures that Cursio's own screens use, and the corners are the forms of the design. A tree
//! has nothing to press, type in or hover, so what is drawn here answers to nothing: the buttons, the menu and the keys of the message are the ones that stand round it (`rows::row`), and the `body` and
//! `block` nodes are the message's own views, which are drawn by `Slots` as Cursio draws them, with their selection, their links, their search and their copy.

use super::*;
use crate::plugin_message::tree::{Align, Edge, Fill, Frame, Glyph, Ink, Justify, Node, Round, Space, Style, TextAlign, Tone as Hue, Tree, Weight, Width, Words};
use gpui_kit::Hsla;

/// The views of the message that the tree places, each placed once (the contract holds a tree to that): the whole message as Cursio draws it, and the blocks that the tree names, by their place in the
/// subject.
pub(super) struct Slots {
    pub body: Option<AnyElement>,
    pub blocks: Vec<Option<AnyElement>>,
}

/// The room that a step of the scale is, in points.
fn room(space: Space) -> f32 {
    match space {
        Space::None => 0.0,
        Space::Xs => S1,
        Space::Sm => S2,
        Space::Md => S3,
        Space::Lg => S4,
    }
}

/// The colour that a tone is: a tint and an edge are made of it.
fn hue(tone: Hue, theme: &Theme) -> Hsla {
    match tone {
        Hue::Neutral => theme.text_dim,
        // accent: own-colour — the message specifies its own accent tone for edges and text
        Hue::Accent => theme.accent,
        Hue::Ok => theme.ok,
        Hue::Warn => theme.warn,
        Hue::Danger => theme.danger,
    }
}

/// The colour of words in an ink.
fn ink(ink: Ink, theme: &Theme) -> Hsla {
    match ink {
        Ink::Normal => theme.text,
        Ink::Dim => theme.text_dim,
        Ink::Faint => theme.text_faint,
        Ink::Accent => hue(Hue::Accent, theme),
        Ink::Ok => theme.ok,
        Ink::Warn => theme.warn,
        Ink::Danger => theme.danger,
    }
}

/// The picture of a glyph.
fn picture(glyph: Glyph) -> &'static str {
    match glyph {
        Glyph::Agent => assets::BOT,
        Glyph::Check => assets::CHECK,
        Glyph::Alert => assets::ALERT,
        Glyph::Star => assets::STAR,
        Glyph::Sparkles => assets::SPARKLES,
        Glyph::File => assets::FILE,
        Glyph::Code => assets::FILE_CODE,
        Glyph::Think => assets::THINK,
        Glyph::Zap => assets::ZAP,
        Glyph::Pin => assets::PIN,
        Glyph::Eye => assets::EYE,
        Glyph::Chat => assets::CHAT,
        Glyph::Terminal => assets::TERMINAL,
        Glyph::Globe => assets::GLOBE,
        Glyph::Pencil => assets::PENCIL,
    }
}

/// Draws the tree. `slots` are the message's own views that the tree places; one that the tree does not place is not drawn, and one that it names more than once (which the contract refuses) is drawn once.
pub(super) fn draw(tree: &Tree, mut slots: Slots, theme: Theme, mono: &SharedString) -> AnyElement {
    node(&tree.root, false, &mut slots, theme, mono)
}

/// One node. `in_row` is whether the box that holds it lays its children side by side: the room that a node fills is the whole line in a column and its share of the line in a row.
fn node(at: &Node, in_row: bool, slots: &mut Slots, theme: Theme, mono: &SharedString) -> AnyElement {
    match at {
        Node::Col(frame) => boxed(frame, false, in_row, slots, theme, mono),
        Node::Row(frame) => boxed(frame, true, in_row, slots, theme, mono),
        Node::Text(words) => text(words, theme, mono),
        Node::Badge { text, ink: tint } => badge(text, ink(*tint, &theme), theme),
        Node::Icon { glyph: sign, ink: tint } => crate::workspace::glyph(picture(*sign), text_size::prose() + 1.0, ink(*tint, &theme)).into_any_element(),
        Node::Rule { tone } => {
            let line = if *tone == Hue::Neutral { mix(pane(theme), theme.text, 0.2) } else { hue(*tone, &theme).opacity(0.6) };
            div().w_full().h(px(1.0)).flex_none().bg(line).into_any_element()
        }
        Node::Space(step) => div().flex_none().w(px(room(*step))).h(px(room(*step))).into_any_element(),
        Node::Body => slots.body.take().unwrap_or_else(|| div().into_any_element()),
        Node::Block(index) => slots.blocks.get_mut(*index).and_then(Option::take).unwrap_or_else(|| div().into_any_element()),
    }
}

/// A `col` or a `row`.
fn boxed(frame: &Frame, row: bool, in_row: bool, slots: &mut Slots, theme: Theme, mono: &SharedString) -> AnyElement {
    let tone = hue(frame.tone, &theme);
    let mut one = div().flex().min_w_0();
    one = if row { one.flex_row() } else { one.flex_col() };
    one = match (frame.width, in_row) {
        (Width::Fill, true) => one.flex_1(),
        (Width::Fill, false) => one.w_full(),
        (Width::Fit, _) => one.flex_none(),
        (Width::Half, _) => one.w(relative(0.5)),
        (Width::Wide, _) => one.w(relative(0.75)),
    };
    one = one.gap(px(room(frame.gap))).px(px(room(frame.pad_x))).py(px(room(frame.pad_y)));
    one = match frame.align {
        Align::Start => one.items_start(),
        Align::Center => one.items_center(),
        Align::End => one.items_end(),
        Align::Stretch => one,
    };
    one = match frame.justify {
        Justify::Start => one.justify_start(),
        Justify::Center => one.justify_center(),
        Justify::End => one.justify_end(),
        Justify::Between => one.justify_between(),
    };
    one = match frame.fill {
        Fill::None => one,
        Fill::Quiet => one.bg(theme.card),
        Fill::Tint => one.bg(tone.opacity(0.1)),
    };
    one = match frame.edge {
        Edge::None => one,
        Edge::Start => one.border_l_2().border_color(tone),
        Edge::End => one.border_r_2().border_color(tone),
        Edge::Top => one.border_t_2().border_color(tone),
        Edge::Bottom => one.border_b_2().border_color(tone),
    };
    one = match frame.round {
        Round::None => one,
        Round::Small => one.shaped(Form::Chip),
        Round::Card => one.shaped(Form::Card),
    };
    one.children(frame.children.iter().map(|child| node(child, row, slots, theme, mono))).into_any_element()
}

/// The words of a `text`, set as the Thread sets its own: a style is a size, a line and a weight, and the words are cut at the lines that the node asks for.
fn text(words: &Words, theme: Theme, mono: &SharedString) -> AnyElement {
    let prose = text_size::prose();
    let (size, line, heavy) = match words.style {
        Style::Body => (prose, PROSE_LINE, false),
        Style::Small => (THREAD_META, 1.5, false),
        Style::Caption => (THREAD_SMALL, 1.4, false),
        Style::Title => (prose * 1.2, 1.35, true),
        Style::Heading => (prose * code_blocks::HEADING_STEPS[0], code_blocks::HEADING_LINE, true),
        Style::Code => (code_text_size(), 1.5, false),
    };
    let heavy = words.weight.map_or(heavy, |weight| weight == Weight::Strong);
    let (shown, cut) = match words.lines {
        Some(lines) => crate::graphemes::clamp_lines(&words.text, usize::from(lines)),
        None => (words.text.as_str(), false),
    };
    let shown = if cut { format!("{shown}\u{2026}") } else { shown.to_string() };
    let one = div()
        .min_w_0()
        .text_size(px(size))
        .line_height(relative(line))
        .text_color(ink(words.ink, &theme))
        .when(heavy, |one| one.font_weight(gpui_kit::FontWeight::SEMIBOLD))
        .when(words.italic, |one| one.italic())
        .when(matches!(words.style, Style::Code), |one| one.font_family(mono.clone()))
        .when(words.align == TextAlign::Center, |one| one.text_center())
        .when(words.align == TextAlign::End, |one| one.text_right())
        .when_some(words.lines, |one, lines| one.line_clamp(usize::from(lines)).text_ellipsis());
    one.child(SharedString::from(shown)).into_any_element()
}

/// A `badge`: a short word in a small plate, tinted by its ink.
fn badge(words: &str, tint: Hsla, _theme: Theme) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(20.0))
        .px(px(S2))
        .shaped(Form::Round)
        .bg(tint.opacity(0.14))
        .text_size(px(THREAD_SMALL))
        .text_color(tint)
        .child(SharedString::from(words.to_string()))
        .into_any_element()
}
