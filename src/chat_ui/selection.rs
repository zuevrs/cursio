//! The bar that comes up over a selection of the conversation: which rows give one, what it offers, which keys do the same, how much room it
//! takes in a pane, which words it works on, and what makes his own words something that can be selected.
//!
//! What decides is a plain function with a test; what is drawn is `ChatView::selection_menu` (`cursor.rs`), which only asks it.

use super::ChatView;
use crate::chat::Item;
use gpui_kit::base::GlobalState;
use gpui_kit::{
    App, BorderStyle, Bounds, Context, Corners, Edges, Element, ElementId, FontWeight, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, SharedString, StyledText, TextLayout, WeakEntity, Window, actions, transparent_black,
};
use std::ops::Range;

actions!(
    cursio,
    [
        // Quote the words that a bar over a selection of the Thread holds (`BAR_CONTEXT`).
        QuoteSelection,
    ]
);

/// One thing the bar over a selection does, in the order of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarAction {
    /// Put the words, quoted, in the field, and the keyboard there.
    Quote,
    /// Put the words on the clipboard.
    Copy,
    /// Read the answer aloud from the paragraph that the words begin in, to its end (`ChatView::read_from_selection`). Only an answer of the agent has it.
    Read,
    /// The lines that plugins add for the words of one message (`plugin_acts`), in a small menu where the pointer was let go. It is on the bar only while a plugin that runs offers a line for these words,
    /// and is never among `bar_actions`: the Thread adds it (`look_at_selection`).
    More,
}

impl BarAction {
    /// What a script clicks it by (`ctl NAME`).
    pub(super) fn name(self) -> &'static str {
        match self {
            BarAction::Quote => "chat-selection-quote",
            BarAction::Copy => "chat-selection-copy",
            BarAction::Read => "chat-selection-read",
            BarAction::More => "chat-selection-more",
        }
    }

    /// What the button says.
    pub(super) fn label(self) -> &'static str {
        match self {
            BarAction::Quote => tr!("Quote"),
            BarAction::Copy => tr!("Copy"),
            BarAction::Read => tr!("Read from here"),
            BarAction::More => tr!("More"),
        }
    }

    /// The key that does the same from the keyboard, written as the key caps of the window draw a chord (`controls::key_caps`): none where no
    /// key is bound, and a key that is not bound is never drawn on the bar.
    pub(super) fn keys(self) -> Option<&'static str> {
        match self {
            BarAction::Quote => quote_keys(),
            BarAction::Copy => Some(copy_keys()),
            BarAction::Read | BarAction::More => None,
        }
    }
}

/// What the Thread's key context has in it while a bar is up. Quote's key (`QuoteSelection`, `quote_keys`) is bound for this context and for
/// nothing else (`app.rs`), so with no bar up the key goes where it always went and nothing of the field's or of a terminal's is taken.
pub(crate) const BAR_CONTEXT: &str = "SelectionBar";

/// Quote's key: free in the whole window (the keymap, the field and the terminal have no Command-L, and every other pane lets it through) and
/// the one that Cursor gives to the same thing. It is not Cursor's Shift-Command-S: that is this window's Sessions. A Mac says it as it always has, and a PC says the keys that the
/// window binds for `quote-selection` there, or none where a person took them away (`keymap::live::keys_or`).
pub(super) fn quote_keys() -> Option<&'static str> {
    crate::keymap::live::keys_or("quote-selection", "\u{2318}L")
}

/// Copy's key: the system's own, `⌘C` on a Mac and `Ctrl+C` on a PC (the library's Copy takes the main modifier of the system). What it copies while a bar is up is the words
/// that the bar holds (`ChatView::copy_by_key`), unless the field has a selection of its own, which is the field's.
pub(super) fn copy_keys() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}C", "ctrl-c")
}

/// The Thread's key context: `base` as it always was, and the bar's (`BAR_CONTEXT`) in it while a bar is up.
pub(super) fn key_context(base: &str, bar_up: bool) -> gpui_kit::KeyContext {
    let mut context = gpui_kit::KeyContext::parse(base).unwrap_or_default();
    if bar_up {
        context.add(BAR_CONTEXT);
    }
    context
}

// ---- the room of the bar ------------------------------------------------------------------------------------------------------

/// The measures of the bar, in design points: it is a card of the family (`Form::Popup` corners, a list) with `BAR_PAD` round its actions; an action is
/// a box `ACTION_H` high with `ACTION_PAD` on both sides of what it says (its word, then `ACTION_GAP`, then its key caps `CAPS_GAP` apart); between
/// two actions stands a hairline `HAIR_H` high with `HAIR_GAP` on both sides. `LIFT` is how far over the place where the pointer was let go
/// the bottom of the bar is. The words come first: what a narrow pane takes away is the caps.
pub(super) const BAR_PAD: f32 = super::S1;
pub(super) const ACTION_H: f32 = 24.0;
pub(super) const ACTION_PAD: f32 = super::S2;
pub(super) const ACTION_GAP: f32 = super::S2;
pub(super) const CAPS_GAP: f32 = 2.0;
pub(super) const HAIR_H: f32 = 16.0;
pub(super) const HAIR_GAP: f32 = super::S1;
pub(super) const LIFT: f32 = 16.0;

/// How wide the bar is, in design points, when the word of each action is as wide as `parts` says (`(its width, how many key caps it has)`),
/// with the key caps or without them.
pub(super) fn bar_width(parts: &[(f32, usize)], caps: bool) -> f32 {
    let actions: f32 = parts
        .iter()
        .map(|&(word, keys)| {
            let keys = if caps && keys > 0 { ACTION_GAP + keys as f32 * crate::controls::CAP + (keys - 1) as f32 * CAPS_GAP } else { 0.0 };
            2.0 * ACTION_PAD + word + keys
        })
        .sum();
    let hairlines = parts.len().saturating_sub(1) as f32 * (1.0 + 2.0 * HAIR_GAP);
    2.0 * BAR_PAD + actions + hairlines
}

/// Whether the bar keeps its key caps in a pane that has `room` design points for it (none where the pane is not known yet): they are given
/// up before the bar is cut.
pub(super) fn keys_fit(parts: &[(f32, usize)], room: Option<f32>) -> bool {
    room.is_none_or(|room| bar_width(parts, true) <= room)
}

/// Where the left edge of a bar `width` wide goes, in the window's points: at the place where the pointer was let go, kept `margin` inside the
/// pane `(left, right)` that the words are in (none where that is not known yet). A bar wider than the room has its left edge at the pane's.
pub(super) fn left_edge(at: f32, width: f32, pane: Option<(f32, f32)>, margin: f32) -> f32 {
    match pane.filter(|(left, right)| right > left) {
        Some((left, right)) => at.min(right - margin - width).max(left + margin),
        None => at,
    }
}

/// How wide `text` is set on one line in the window's own font at `size` design points and `weight`, in the window's real points.
pub(super) fn measure(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(size), &[run], None).width)
}

/// What the bar offers over a selection that was let go in the row of this item: nothing, where it gives no bar. A drag over several rows
/// is judged by the row where it is let go (`Spans::row_at` the height of the pointer), whatever was selected on the way: let go over a
/// tool's row it gives none, as one that began there would.
pub(super) fn bar_actions(item: &Item) -> Vec<BarAction> {
    match item {
        // What the agent said: it can also be read aloud. And what the user said that the agent has taken up (a message that still waits in the queue is no row).
        Item::Said(_) => vec![BarAction::Quote, BarAction::Copy, BarAction::Read],
        Item::User { queued: false, .. } => vec![BarAction::Quote, BarAction::Copy],
        _ => Vec::new(),
    }
}

/// Whether a selection let go in the row of this item gets a bar.
pub(super) fn bar_for(item: &Item) -> bool {
    !bar_actions(item).is_empty()
}

/// The words a bar works on: what was selected, less the blanks round it (the room that his box leaves at the end of its last line for the
/// buttons of its corner is blanks too). None where no word is left of it. Over more than one line the blanks that stand before the first
/// word are kept (the blank lines above it go, its own way in does not): the lines of a block of code that were picked from the start of
/// the first one come back with the lines under them where they were, and the copy of them runs. A blank that a mark stands on (a space with an accent, a joiner after a space) and a mark that
/// goes before the letter after it (the Arabic number sign, with a blank after it) are one letter to the pointer: the trim stops at the edge of a letter and keeps that blank, so that what is
/// copied is never half of one.
pub(super) fn words(selected: &str) -> Option<String> {
    let trimmed = selected.trim_end();
    let first = trimmed.len() - trimmed.trim_start().len();
    if first == trimmed.len() {
        return None;
    }
    let (first, last) = (letter_start(selected, first), letter_end(selected, trimmed.len()));
    if !selected[first..last].contains('\n') {
        return Some(selected[first..last].to_string());
    }
    let lead = &selected[..first];
    Some(selected[lead.rfind('\n').map_or(0, |at| at + 1)..last].to_string())
}

/// Where the letter that holds the byte place `at` of `text` begins: `at` itself where a letter begins there. A line break is a letter of its own, so this never goes back over one.
fn letter_start(text: &str, at: usize) -> usize {
    let mut cursor = unicode_segmentation::GraphemeCursor::new(at, text.len(), true);
    match cursor.is_boundary(text, 0) {
        Ok(false) => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
        _ => at,
    }
}

/// Where the letter that holds the byte place `at` of `text` ends: `at` itself where a letter ends there.
fn letter_end(text: &str, at: usize) -> usize {
    let mut cursor = unicode_segmentation::GraphemeCursor::new(at, text.len(), true);
    match cursor.is_boundary(text, 0) {
        Ok(false) => cursor.next_boundary(text, 0).ok().flatten().unwrap_or(text.len()),
        _ => at,
    }
}

// ---- his words, as something that can be selected -------------------------------------------------------------------------------

/// What is selected in his words: the message (the item), its words as they are drawn, and the two ends of the selection in them, as byte
/// places (the anchor is where the press was, the cursor where the pointer is), and whether the button is still down.
#[derive(Clone, Debug)]
pub(super) struct HisPick {
    pub ix: usize,
    /// The piece of the message that this is a pick of, where pictures stand in its words and cut them in pieces (`HisWords::in_piece`); none where the words are one block.
    pub piece: Option<usize>,
    pub text: SharedString,
    pub anchor: usize,
    pub cursor: usize,
    pub held: bool,
    /// Where the letters of `text` begin, read once for the pick (`range`): a message of a megabyte of joined emoji is read one time and not at every place that the pointer passes.
    pub edges: LetterEdges,
}

impl PartialEq for HisPick {
    /// The edges are a fact about the text and not part of what is picked.
    fn eq(&self, other: &Self) -> bool {
        (self.ix, &self.text, self.anchor, self.cursor, self.held) == (other.ix, &other.text, other.anchor, other.cursor, other.held)
    }
}

/// The places where a letter begins in a text, found on first asking and kept: a letter with its marks, a flag and a family of emoji are one letter, so a place in the middle of one is no edge.
/// Plain ASCII, which is nearly every long message, has an edge at every place but the one between a carriage return and the line feed that comes after it, and keeps nothing.
#[derive(Clone, Debug, Default)]
pub(super) struct LetterEdges(std::cell::OnceCell<Option<std::sync::Arc<[usize]>>>);

impl LetterEdges {
    /// The edge at or before `at` and the edge at or after `to`, both on the letters of `text`.
    fn around(&self, text: &str, at: usize, to: usize) -> (usize, usize) {
        let starts = self.0.get_or_init(|| {
            if text.is_ascii() {
                return None;
            }
            use unicode_segmentation::UnicodeSegmentation;
            let mut starts: Vec<usize> = text.grapheme_indices(true).map(|(start, _)| start).collect();
            starts.push(text.len());
            Some(starts.into())
        });
        match starts {
            Some(starts) => {
                let before = starts.partition_point(|&start| start <= at).saturating_sub(1);
                let after = starts.partition_point(|&start| start < to);
                (starts[before], starts.get(after).copied().unwrap_or(text.len()))
            }
            None => {
                // A carriage return and the line feed after it are one letter.
                let bytes = text.as_bytes();
                let joined = |place: usize| place > 0 && place < bytes.len() && bytes[place - 1] == b'\r' && bytes[place] == b'\n';
                (if joined(at) { at - 1 } else { at }, if joined(to) { to + 1 } else { to })
            }
        }
    }
}

impl HisPick {
    /// A pick of `text`, with nothing read of it yet.
    pub(super) fn new(ix: usize, text: SharedString, anchor: usize, cursor: usize, held: bool) -> HisPick {
        HisPick { ix, piece: None, text, anchor, cursor, held, edges: LetterEdges::default() }
    }

    /// The pick is of one piece of the words of the message (`piece`), not of the words as one block.
    pub(super) fn in_piece(mut self, piece: Option<usize>) -> HisPick {
        self.piece = piece;
        self
    }

    /// What is selected, from the earlier end to the later one, on the edges of whole letters: a letter with its marks, a flag and a family of emoji are one thing to the pointer, and a copy of
    /// half of one (`e` without its accent) is a different letter. The edges are read from the text one time for the pick (`LetterEdges`), so asking again as the pointer moves costs a search and not a
    /// look back from each place (a message of a megabyte of joined emoji took the square of its length that way).
    pub(super) fn range(&self) -> Range<usize> {
        let (from, to) = (self.anchor.min(self.cursor).min(self.text.len()), self.anchor.max(self.cursor).min(self.text.len()));
        if from == to {
            // A press that has not moved is a caret between two characters: it selects nothing.
            let at = (0..=from).rev().find(|at| self.text.is_char_boundary(*at)).unwrap_or(0);
            return at..at;
        }
        // Places in the middle of a character are not places of the text: they go back to the character that holds them, and forward for the other end.
        let from = (0..=from).rev().find(|at| self.text.is_char_boundary(*at)).unwrap_or(0);
        let to = (to..=self.text.len()).find(|at| self.text.is_char_boundary(*at)).unwrap_or(self.text.len());
        let (from, to) = self.edges.around(&self.text, from, to);
        from..to
    }

    /// The words that are selected.
    pub(super) fn words(&self) -> &str {
        &self.text[self.range()]
    }

    /// Whether `item`, which stands at the place of the message that this was made in, is a message of his that still ends in its words (the words of a helper's opening are the message without
    /// its mark, and the room at the end of his box is no part of them). A Thread that is swapped, or one whose rows moved, has another message at that place.
    pub(super) fn is_in(&self, item: Option<&Item>) -> bool {
        match self.piece {
            // A piece of words that pictures cut the message into is anywhere in it, not only at its end.
            Some(_) => matches!(item, Some(Item::User { text, .. }) if text.contains(self.text.trim_end())),
            None => matches!(item, Some(Item::User { text, .. }) if text.trim_end().ends_with(self.text.trim_end())),
        }
    }
}

/// The word that the byte place `at` is in, or the run of blanks or of marks that it is in: what a double press selects. A letter and the marks that stand on it are one thing, kept
/// together by the kind of its first character (`e` and an accent are a letter, the vowel signs of a word of Hindi or Thai are a part of it), so a word is never taken without them.
/// The clusters are read once from the start, so that a line of a megabyte of flags or of marks costs one pass and not one for each step (a cluster is found from its left).
pub(super) fn word_at(text: &str, at: usize) -> (usize, usize) {
    use unicode_segmentation::UnicodeSegmentation;
    let at = at.min(text.len());
    let kind = |cluster: &str| cluster.chars().next().map(|c| (c.is_alphanumeric() || c == '_', c.is_whitespace()));
    // The run of clusters of one kind that is being read: where it began, and its kind.
    let mut run: Option<(usize, Option<(bool, bool)>)> = None;
    for (start, cluster) in text.grapheme_indices(true) {
        let here = kind(cluster);
        match run {
            Some((_, was)) if was == here => {}
            Some((from, _)) => {
                if at < start {
                    return (from, start);
                }
                run = Some((start, here));
            }
            None => run = Some((start, here)),
        }
    }
    // The last run ends with the text, and a place at the end of the text is in it.
    run.map_or((at, at), |(from, _)| (from, text.len()))
}

/// His words in the card of his message, selected with the pointer as the agent's are. The kit's selection is the window's, and what a
/// drag takes is every participant between its two ends, in a reading order that the kit counts for the answers (`TextView`) from one
/// in each frame and that the words of the user cannot be given a place in: a drag that begins in them and ends in an answer, or the
/// other way, would take what is between by a count that is not theirs. So they are not the kit's to select. A press in them
/// (`begin_his_pick`) keeps the kit from beginning a selection of its own, the drag sets the cursor (`drag_his_pick`), and what is
/// selected is painted under the glyphs in the colour of every selection. The pointer is the message's own while it is held: it takes
/// nothing of the rows that it passes over.
pub(super) struct HisWords {
    id: ElementId,
    text: SharedString,
    styled: StyledText,
    ix: usize,
    /// Which piece of the message these words are, where pictures stand in them (`in_piece`).
    piece: Option<usize>,
    selected: Option<Range<usize>>,
    color: Hsla,
    view: WeakEntity<ChatView>,
}

impl HisWords {
    /// His words of the message that is item `ix`, with the part of them that is selected painted in `color`.
    pub(super) fn new(ix: usize, text: SharedString, selected: Option<Range<usize>>, color: Hsla, view: WeakEntity<ChatView>) -> Self {
        Self { id: ElementId::from(("his-words", ix)), styled: StyledText::new(text.clone()), text, ix, piece: None, selected, color, view }
    }

    /// These words are the piece `piece` of a message that pictures stand in: each piece is selected by itself, and the pointer that is held in one sets only its own selection.
    pub(super) fn in_piece(mut self, piece: usize) -> Self {
        self.id = ElementId::from(("his-words-piece", self.ix * 1000 + piece));
        self.piece = Some(piece);
        self
    }

    fn paint_selection(layout: &TextLayout, range: Range<usize>, color: Hsla, window: &mut Window) {
        let (Some(start), Some(end)) = (layout.position_for_index(range.start), layout.position_for_index(range.end)) else {
            return;
        };
        for bounds in selection_quads(start, end, layout.bounds(), layout.line_height()) {
            window.paint_quad(PaintQuad {
                bounds,
                background: color.into(),
                corner_radii: Corners::default(),
                border_widths: Edges::default(),
                border_color: transparent_black(),
                border_style: BorderStyle::default(),
            });
        }
    }

    /// What the pointer does over these words, for the frame that is drawn: a press begins a selection (a second one takes a word, a third
    /// all the words), a press anywhere else lets go of it, the pointer moved with the button down sets its other end, the button let
    /// go ends it.
    fn listen(&self, hitbox: Hitbox, layout: TextLayout, window: &mut Window) {
        let (ix, piece, text, view) = (self.ix, self.piece, self.text.clone(), self.view.clone());
        let (down_hitbox, down_layout, down_view) = (hitbox, layout.clone(), view.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            // The left click that only brings the window to the front (`first_mouse`) selects nothing and lets go of nothing (b1850, B7).
            if event.button != MouseButton::Left || event.first_mouse {
                return;
            }
            let inside = down_hitbox.is_hovered(window);
            if phase.capture() && !inside {
                down_view.update(cx, |this, cx| this.let_go_of_his_pick(ix, cx)).ok();
            } else if phase.bubble() && inside {
                let at = down_layout.index_for_position(event.position).unwrap_or_else(|nearest| nearest);
                let (anchor, cursor) = match event.click_count {
                    0 | 1 => (at, at),
                    2 => word_at(&text, at),
                    _ => (0, text.len()),
                };
                // The window's own handler of the press comes after this one: it is told that the press is not its to begin a selection with.
                GlobalState::suppress_text_selection(cx);
                down_view.update(cx, |this, cx| this.begin_his_pick(HisPick::new(ix, text.clone(), anchor, cursor, event.click_count <= 1).in_piece(piece), cx)).ok();
            }
        });
        let (move_layout, move_view) = (layout, view.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                let at = move_layout.index_for_position(event.position).unwrap_or_else(|nearest| nearest);
                move_view.update(cx, |this, cx| this.drag_his_pick(ix, piece, at, cx)).ok();
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && event.button == MouseButton::Left {
                view.update(cx, |this, cx| this.end_his_pick(ix, piece, cx)).ok();
            }
        });
    }
}

/// What a selection from `start` to `end` of the lines of `bounds` is painted over: the rest of its first line, the lines between them
/// whole, and the beginning of its last.
fn selection_quads(start: Point<Pixels>, end: Point<Pixels>, bounds: Bounds<Pixels>, line_height: Pixels) -> Vec<Bounds<Pixels>> {
    if start.y == end.y {
        return vec![Bounds::from_corners(start, Point::new(end.x, end.y + line_height))];
    }
    let mut quads = vec![Bounds::from_corners(start, Point::new(bounds.right(), start.y + line_height))];
    if end.y > start.y + line_height {
        quads.push(Bounds::from_corners(Point::new(bounds.left(), start.y + line_height), Point::new(bounds.right(), end.y)));
    }
    quads.push(Bounds::from_corners(Point::new(bounds.left(), end.y), Point::new(end.x, end.y + line_height)));
    quads
}

impl IntoElement for HisWords {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for HisWords {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, global_id: Option<&GlobalElementId>, inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        self.styled.request_layout(global_id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.styled.prepaint(global_id, inspector_id, bounds, &mut (), window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        if let Some(range) = self.selected.clone().filter(|range| !range.is_empty()) {
            Self::paint_selection(&layout, range, self.color, window);
        }
        self.styled.paint(global_id, inspector_id, bounds, &mut (), &mut (), window, cx);
        self.listen(hitbox.clone(), layout, window);
    }
}

impl ChatView {
    /// A press in his words began a selection (or took a word, or all of them): it is the one selection of his words, and none of the
    /// window's goes with it.
    pub(super) fn begin_his_pick(&mut self, pick: HisPick, cx: &mut Context<Self>) {
        self.picked = None;
        self.code_pick = None;
        self.his_pick = Some(pick);
        cx.notify();
    }

    /// The pointer moved over the message `ix` with the button down: where the selection ends is where it is.
    pub(super) fn drag_his_pick(&mut self, ix: usize, piece: Option<usize>, at: usize, cx: &mut Context<Self>) {
        if let Some(pick) = self.his_pick.as_mut().filter(|pick| pick.ix == ix && pick.piece == piece && pick.held && pick.cursor != at) {
            pick.cursor = at;
            cx.notify();
        }
    }

    /// The button was let go: what was selected is as it is, and a press that selected nothing selected nothing.
    pub(super) fn end_his_pick(&mut self, ix: usize, piece: Option<usize>, cx: &mut Context<Self>) {
        if let Some(pick) = self.his_pick.as_mut().filter(|pick| pick.ix == ix && pick.piece == piece && pick.held) {
            pick.held = false;
            if pick.range().is_empty() {
                self.his_pick = None;
            }
            cx.notify();
        }
    }

    /// A press that is not in the words of the message `ix` lets go of what was selected in them.
    pub(super) fn let_go_of_his_pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.his_pick.as_ref().is_some_and(|pick| pick.ix == ix) {
            self.his_pick = None;
            cx.notify();
        }
    }

    /// What was picked in his words is let go of with the row that holds it: a row that the list no longer draws has no press that lets go of its words, so the pick would stay and come up as a bar over
    /// the next click in an answer, with words that nothing shows as selected. The same where the place of the pick holds another message now (the Thread was swapped for another's), whose row is drawn.
    pub(super) fn let_go_of_his_pick_not_there(&mut self, cx: &App) {
        let gone = self.his_pick.as_ref().is_some_and(|pick| {
            let item = self.terminal.read(cx).chat().and_then(|log| log.items.get(pick.ix));
            !pick.is_in(item) || !self.spans.borrow().shows(pick.ix)
        });
        if gone {
            self.his_pick = None;
        }
        self.let_go_of_code_pick_not_there();
    }

    /// Whether there is something selected in his words.
    pub(super) fn his_selects(&self) -> bool {
        self.his_pick.as_ref().is_some_and(|pick| !pick.range().is_empty())
    }

    /// What is selected in his words, when the button is up.
    pub(super) fn his_words(&self) -> Option<String> {
        self.his_pick.as_ref().filter(|pick| !pick.held).map(|pick| pick.words().to_string())
    }

    /// The part of the message `ix` that is selected, for it to paint.
    pub(super) fn his_selected(&self, ix: usize) -> Option<Range<usize>> {
        self.his_pick.as_ref().filter(|pick| pick.ix == ix && pick.piece.is_none()).map(HisPick::range)
    }

    /// The same for the piece `piece` of a message that pictures stand in.
    pub(super) fn his_selected_in(&self, ix: usize, piece: usize) -> Option<Range<usize>> {
        self.his_pick.as_ref().filter(|pick| pick.ix == ix && pick.piece == Some(piece)).map(HisPick::range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{How, Step, Tool, ToolState};

    fn user(text: &str, queued: bool) -> Item {
        Item::User { text: text.into(), queued, files: Vec::new() }
    }

    fn tool() -> Item {
        Item::Tool(Tool { id: "1".into(), title: "Run it".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None, purpose: None })
    }

    // Mended to the new fact: an answer's bar also reads it aloud (`Read`), which his words, that the voice has no business with, do not have.
    #[test]
    fn what_the_agent_said_gives_a_bar_that_quotes_copies_and_reads() {
        let said = Item::Said("The answer is forty-two.".into());
        assert!(bar_for(&said));
        assert_eq!(bar_actions(&said), [BarAction::Quote, BarAction::Copy, BarAction::Read]);
    }

    #[test]
    fn only_what_the_agent_said_can_be_read_aloud() {
        assert!(!bar_actions(&user("fix the build", false)).contains(&BarAction::Read));
        assert_eq!(BarAction::Read.keys(), None, "no key is bound to it, and a key that is not bound is never drawn");
    }

    #[test]
    fn his_words_give_the_same_bar() {
        let his = user("fix the build", false);
        assert!(bar_for(&his), "a selection in his own message is quoted as one in an answer is");
        assert_eq!(bar_actions(&his), [BarAction::Quote, BarAction::Copy]);
    }

    #[test]
    fn his_words_that_wait_in_the_queue_give_none() {
        assert!(!bar_for(&user("and the tests", true)));
        assert!(bar_actions(&user("and the tests", true)).is_empty());
    }

    #[test]
    fn a_tool_a_thought_a_plan_a_footer_and_a_note_give_none() {
        let others = [
            tool(),
            Item::Thought("hm".into()),
            Item::Plan(Vec::<Step>::new()),
            Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
            Item::Note { text: "New".into(), bad: false },
        ];
        for item in others {
            assert!(!bar_for(&item), "{item:?} gives no bar");
            assert!(bar_actions(&item).is_empty(), "{item:?} offers nothing");
        }
    }

    #[test]
    fn the_buttons_keep_the_names_that_scripts_click_them_by() {
        assert_eq!(BarAction::Quote.name(), "chat-selection-quote");
        assert_eq!(BarAction::Copy.name(), "chat-selection-copy");
        assert_eq!(BarAction::Read.name(), "chat-selection-read");
        assert_eq!((BarAction::Quote.label(), BarAction::Copy.label()), ("Quote", "Copy"));
    }

    #[test]
    fn a_selection_must_hold_words_after_trim() {
        assert_eq!(words(""), None);
        assert_eq!(words("  \n\t "), None, "blanks are no words");
        assert_eq!(words("\u{2003}\u{2003}"), None, "nor is the room at the end of his box");
        assert_eq!(words("forty-two").as_deref(), Some("forty-two"));
    }

    #[test]
    fn the_blanks_round_the_words_are_not_quoted_with_them() {
        assert_eq!(words("\n forty-two \u{2003}\u{2003}").as_deref(), Some("forty-two"));
    }

    /// The bar is read in its source, as the words of a state are (`controls.rs`): what a window shows of the edge round it is a picture, and a
    /// picture is only looked at; the law of what it is made of is kept here. Mended to the new fact on 2026-10-23 (the owner's lift: "in Cursor
    /// it is better"): this said that the bar has no line round it, as the pill of two chips had none; it is now ONE card of the ladder, with
    /// the edge that the window's other floating cards have (`Surface::edge`, a ring that takes no room, still no border) and a corner of the ladder.
    /// Mended to the new fact on 2026-11-07 (build168, s9): the frame left the drawing for `bar_frame` and is a LIST of step 1 of the table
    /// (`design::POP.list()`: `elevated` gives the tone, the tight shadow and the ring of 12 per cent, and the corner of a list), so the
    /// drawing says that it takes the bar's frame and the frame says its step; the numbers themselves are read as data in `chat_ui::tests::surface_frames`.
    #[test]
    fn the_bar_is_one_card_of_the_ladder_with_the_tone_the_shadow_and_the_edge_of_what_floats() {
        let source = include_str!("cursor.rs");
        let from = source.find("pub(super) fn selection_menu").expect("the bar is drawn in cursor.rs");
        let drawn = &source[from..];
        let drawn = &drawn[..drawn.find("\n// ----").unwrap_or(drawn.len())];
        let frame = &source[source.find("pub(super) fn bar_frame").expect("the bar's frame is in cursor.rs")..];
        let frame = &frame[..frame.find("\n}").expect("the frame ends")];
        assert!(drawn.contains("bar_frame(&theme)"), "it is drawn in the frame of the bar");
        assert!(frame.contains("elevated(theme, design::POP.list())"), "it is what floats, a list of step 1: the tone, the tight shadow and the ring of the table, and a popup's corner");
        for part in [drawn, frame] {
            assert!(!part.contains(".border") && !part.contains("card_border"), "the edge is the ring of the ladder and takes no room: no border box");
            assert!(!part.contains("Form::Press") && !part.contains("Form::Round"), "not a pill, and its actions are not chips");
            assert!(!part.contains("chat-selection-ask") && !part.contains("Explain this"), "the agent is not asked on the user's behalf");
        }
    }

    #[test]
    fn each_action_has_the_key_that_is_bound_for_it_and_the_caps_draw_a_modifier_and_a_letter() {
        assert_eq!(BarAction::Copy.keys(), Some("\u{2318}C"), "Copy is the system's own");
        assert_eq!(BarAction::Quote.keys(), Some("\u{2318}L"), "Quote's is Command-L");
        assert_eq!(quote_keys(), Some("\u{2318}L"));
        assert_ne!(quote_keys(), Some("\u{21e7}\u{2318}S"), "Cursor's key for its side chat is this window's Sessions");
        for action in [BarAction::Quote, BarAction::Copy] {
            let caps = crate::controls::key_caps(action.keys().expect("an action of the bar has a key"));
            assert_eq!(caps.len(), 2, "{action:?}: the Command cap and one for the letter");
            assert_eq!(caps[0], "\u{2318}");
        }
        assert_ne!(BarAction::Quote.keys(), BarAction::Copy.keys(), "no key does two things");
    }

    /// On a PC the bar says the keys that the window binds there (Quote is `Ctrl+Shift+L` in the table of Windows, Copy is the system's own, `Ctrl+C`), in the words of a PC and with
    /// a cap for each, and not a glyph of a Mac's.
    #[test]
    fn on_a_pc_the_keys_of_the_bar_are_control_words_and_the_caps_draw_a_cap_for_each() {
        crate::keymap::windows::as_a_pc(|| {
            assert_eq!(BarAction::Copy.keys(), Some("Ctrl+C"));
            assert_eq!(quote_keys(), Some("Ctrl+Shift+L"));
            for action in [BarAction::Quote, BarAction::Copy] {
                let keys = action.keys().expect("an action of the bar has a key");
                assert!(!keys.chars().any(|ch| "\u{2318}\u{2325}\u{21e7}\u{2303}".contains(ch)), "{keys}");
                assert_eq!(crate::controls::key_caps(keys).first().map(String::as_str), Some("Ctrl"), "{action:?}");
            }
            assert_eq!(crate::controls::key_caps("Ctrl+Shift+L"), ["Ctrl", "Shift", "L"]);
        });
    }

    #[test]
    fn the_keys_context_has_the_bars_name_only_while_a_bar_is_up() {
        for base in ["Chat", "Chat Permit"] {
            let (up, down) = (key_context(base, true), key_context(base, false));
            for name in base.split(' ') {
                assert!(up.contains(name) && down.contains(name), "{name} is in the context either way");
            }
            assert!(up.contains(BAR_CONTEXT), "the bar's name is in it with a bar up");
            assert!(!down.contains(BAR_CONTEXT), "and not without one: Quote's key is bound for nothing else");
        }
    }

    #[test]
    fn the_bar_is_as_wide_as_its_padding_its_actions_and_its_hairline_say() {
        let cap = crate::controls::CAP;
        let (quote, copy) = ((40.0, 2), (32.0, 2));
        let action = |word: f32, keys: f32| 2.0 * ACTION_PAD + word + keys;
        let caps = ACTION_GAP + 2.0 * cap + CAPS_GAP;
        let hairline = 1.0 + 2.0 * HAIR_GAP;
        assert_eq!(bar_width(&[quote, copy], true), 2.0 * BAR_PAD + action(40.0, caps) + action(32.0, caps) + hairline);
        assert_eq!(bar_width(&[quote, copy], false), 2.0 * BAR_PAD + action(40.0, 0.0) + action(32.0, 0.0) + hairline, "the words alone");
        assert_eq!(bar_width(&[(40.0, 0)], true), bar_width(&[(40.0, 0)], false), "an action with no key has no caps and no gap for them");
        assert_eq!(bar_width(&[], true), 2.0 * BAR_PAD);
        const { assert!(ACTION_H >= crate::controls::CAP + 2.0, "the caps stand inside an action") };
    }

    #[test]
    fn the_caps_are_given_up_before_the_bar_is_cut() {
        let parts = [(36.0, 2), (30.0, 2)];
        let with = bar_width(&parts, true);
        assert!(keys_fit(&parts, None), "a pane that is not known yet cuts nothing");
        assert!(keys_fit(&parts, Some(with)), "just the room that they take");
        assert!(!keys_fit(&parts, Some(with - 0.5)), "a hair less: they are given up");
        assert!(bar_width(&parts, false) < with, "and the bar is narrower for it");
    }

    #[test]
    fn the_bar_stands_where_the_pointer_was_let_go_and_is_kept_inside_its_pane() {
        let pane = Some((100.0, 700.0));
        assert_eq!(left_edge(300.0, 200.0, pane, 8.0), 300.0, "with room it is where the pointer was let go");
        assert_eq!(left_edge(650.0, 200.0, pane, 8.0), 700.0 - 8.0 - 200.0, "at the right edge it is pulled back, a margin inside");
        assert_eq!(left_edge(90.0, 200.0, pane, 8.0), 108.0, "at the left edge it is pushed in");
        assert_eq!(left_edge(300.0, 800.0, pane, 8.0), 108.0, "wider than the room it begins at the pane's own left");
        assert_eq!(left_edge(650.0, 200.0, None, 8.0), 650.0, "with no pane known there is nothing to keep it inside");
        assert_eq!(left_edge(650.0, 200.0, Some((50.0, 50.0)), 8.0), 650.0, "and a pane with no width is none");
    }

    fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
        HisPick::new(0, text.to_string().into(), anchor, cursor, false)
    }

    #[test]
    fn what_is_selected_in_his_words_runs_from_the_earlier_end_to_the_later_whichever_way_the_drag_went() {
        let forward = pick("fix the build", 4, 7);
        let back = pick("fix the build", 7, 4);
        assert_eq!((forward.range(), back.range()), (4..7, 4..7));
        assert_eq!(forward.words(), "the");
        assert_eq!(pick("fix the build", 3, 3).words(), "", "a press that was not dragged selects nothing");
    }

    #[test]
    fn what_is_selected_in_his_words_never_cuts_a_letter_and_never_runs_past_the_end() {
        // "héllo": the é is the two bytes 1..3.
        assert_eq!(pick("héllo", 2, 4).words(), "él", "an end inside a letter takes the whole letter");
        assert_eq!(pick("héllo", 0, 2).words(), "hé");
        assert_eq!(pick("héllo", 0, 99).words(), "héllo", "an end past the words is their end");
        assert_eq!(pick("", 3, 9).range(), 0..0);
    }

    #[test]
    fn a_double_press_takes_the_word_the_run_of_marks_or_the_run_of_blanks_it_is_in() {
        let text = "fix the build";
        assert_eq!(word_at(text, 5), (4, 7), "the middle of a word");
        assert_eq!(word_at(text, 4), (4, 7), "its first letter");
        assert_eq!(word_at(text, 3), (3, 4), "a blank between two words is the blank");
        assert_eq!(word_at(text, 13), (8, 13), "the end of the words is the last word");
        assert_eq!(word_at("a -- b", 3), (2, 4), "marks are a run of their own");
        assert_eq!(word_at("héllo wörld", 2), (0, 6), "a place inside a letter is the letter's");
        assert_eq!(word_at("", 0), (0, 0));
    }

    #[test]
    fn a_selection_over_one_line_is_one_quad_and_over_more_it_is_the_rest_of_the_first_the_lines_between_and_the_start_of_the_last() {
        use gpui_kit::{point, px, size};
        let bounds = Bounds::new(point(px(10.0), px(20.0)), size(px(100.0), px(100.0)));
        let line = px(20.0);
        assert_eq!(selection_quads(point(px(20.0), px(20.0)), point(px(60.0), px(20.0)), bounds, line).len(), 1);
        let across = selection_quads(point(px(50.0), px(20.0)), point(px(30.0), px(60.0)), bounds, line);
        assert_eq!(across.len(), 3);
        assert_eq!(across[0].right(), bounds.right(), "the first line runs to the edge");
        assert_eq!(across[2].left(), bounds.left(), "the last begins at the edge");
        let next = selection_quads(point(px(50.0), px(20.0)), point(px(30.0), px(40.0)), bounds, line);
        assert_eq!(next.len(), 2, "two lines that touch have nothing between them");
    }
}

#[cfg(test)]
mod clusters_tests;
#[cfg(test)]
mod code_blocks_tests;
#[cfg(test)]
mod shapes_tests;
#[cfg(test)]
mod source_range_tests;
#[cfg(test)]
mod stale_tests;
