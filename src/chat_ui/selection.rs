//! The bar that comes up over a selection of the conversation: which rows give one, what it offers, which words it works on, and what makes
//! his own words something that can be selected.
//!
//! What decides is a plain function with a test; what is drawn is `ChatView::selection_menu` (`cursor.rs`), which only asks it.

use super::ChatView;
use crate::chat::Item;
use gpui_kit::base::GlobalState;
use gpui_kit::{
    App, BorderStyle, Bounds, Context, Corners, Edges, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, SharedString, StyledText, TextLayout, WeakEntity, Window, transparent_black,
};
use std::ops::Range;

/// One thing the bar over a selection does, in the order of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarAction {
    /// Put the words, quoted, in the field, and the keyboard there.
    Quote,
    /// Put the words on the clipboard.
    Copy,
}

impl BarAction {
    /// What a script clicks it by (`ctl NAME`).
    pub(super) fn name(self) -> &'static str {
        match self {
            BarAction::Quote => "chat-selection-quote",
            BarAction::Copy => "chat-selection-copy",
        }
    }

    /// What the button says.
    pub(super) fn label(self) -> &'static str {
        match self {
            BarAction::Quote => "Quote",
            BarAction::Copy => "Copy",
        }
    }
}

/// What the bar offers over a selection that was let go in the row of this item: nothing, where it gives no bar. A drag over several rows
/// is judged by the row where it is let go (`Spans::row_at` the height of the pointer), whatever was selected on the way: let go over a
/// tool's row it gives none, as one that began there would.
pub(super) fn bar_actions(item: &Item) -> Vec<BarAction> {
    match item {
        // What the agent said, and what the user said that the agent has taken up (a message that still waits in the queue is no row).
        Item::Said(_) | Item::User { queued: false, .. } => vec![BarAction::Quote, BarAction::Copy],
        _ => Vec::new(),
    }
}

/// Whether a selection let go in the row of this item gets a bar.
pub(super) fn bar_for(item: &Item) -> bool {
    !bar_actions(item).is_empty()
}

/// The words a bar works on: what was selected, less the blanks round it (the room that his box leaves at the end of its last line for the
/// buttons of its corner is blanks too). None where no word is left of it.
pub(super) fn words(selected: &str) -> Option<String> {
    let words = selected.trim();
    (!words.is_empty()).then(|| words.to_string())
}

// ---- his words, as something that can be selected -------------------------------------------------------------------------------

/// What is selected in his words: the message (the item), its words as they are drawn, and the two ends of the selection in them, as byte
/// places (the anchor is where the press was, the cursor where the pointer is), and whether the button is still down.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HisPick {
    pub ix: usize,
    pub text: SharedString,
    pub anchor: usize,
    pub cursor: usize,
    pub held: bool,
}

impl HisPick {
    /// What is selected, from the earlier end to the later one, on boundaries of letters.
    pub(super) fn range(&self) -> Range<usize> {
        let (from, to) = (self.anchor.min(self.cursor).min(self.text.len()), self.anchor.max(self.cursor).min(self.text.len()));
        let from = (0..=from).rev().find(|at| self.text.is_char_boundary(*at)).unwrap_or(0);
        let to = (to..=self.text.len()).find(|at| self.text.is_char_boundary(*at)).unwrap_or(self.text.len());
        from..to
    }

    /// The words that are selected.
    pub(super) fn words(&self) -> &str {
        &self.text[self.range()]
    }
}

/// The word that the byte place `at` is in, or the run of blanks or of marks that it is in: what a double press selects.
pub(super) fn word_at(text: &str, at: usize) -> (usize, usize) {
    let at = (0..=at.min(text.len())).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0);
    let kind = |c: char| (c.is_alphanumeric() || c == '_', c.is_whitespace());
    let Some(here) = text[at..].chars().next().or_else(|| text[..at].chars().next_back()) else {
        return (at, at);
    };
    let here = kind(here);
    let from = text[..at].char_indices().rev().take_while(|(_, c)| kind(*c) == here).last().map_or(at, |(i, _)| i);
    let to = text[at..].char_indices().find(|(_, c)| kind(*c) != here).map_or(text.len(), |(i, _)| at + i);
    (from, to)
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
    selected: Option<Range<usize>>,
    color: Hsla,
    view: WeakEntity<ChatView>,
}

impl HisWords {
    /// His words of the message that is item `ix`, with the part of them that is selected painted in `color`.
    pub(super) fn new(ix: usize, text: SharedString, selected: Option<Range<usize>>, color: Hsla, view: WeakEntity<ChatView>) -> Self {
        Self { id: ElementId::from(("his-words", ix)), styled: StyledText::new(text.clone()), text, ix, selected, color, view }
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
        let (ix, text, view) = (self.ix, self.text.clone(), self.view.clone());
        let (down_hitbox, down_layout, down_view) = (hitbox, layout.clone(), view.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if event.button != MouseButton::Left {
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
                down_view.update(cx, |this, cx| this.begin_his_pick(HisPick { ix, text: text.clone(), anchor, cursor, held: event.click_count <= 1 }, cx)).ok();
            }
        });
        let (move_layout, move_view) = (layout, view.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                let at = move_layout.index_for_position(event.position).unwrap_or_else(|nearest| nearest);
                move_view.update(cx, |this, cx| this.drag_his_pick(ix, at, cx)).ok();
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() && event.button == MouseButton::Left {
                view.update(cx, |this, cx| this.end_his_pick(ix, cx)).ok();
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
        self.his_pick = Some(pick);
        cx.notify();
    }

    /// The pointer moved over the message `ix` with the button down: where the selection ends is where it is.
    pub(super) fn drag_his_pick(&mut self, ix: usize, at: usize, cx: &mut Context<Self>) {
        if let Some(pick) = self.his_pick.as_mut().filter(|pick| pick.ix == ix && pick.held && pick.cursor != at) {
            pick.cursor = at;
            cx.notify();
        }
    }

    /// The button was let go: what was selected is as it is, and a press that selected nothing selected nothing.
    pub(super) fn end_his_pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(pick) = self.his_pick.as_mut().filter(|pick| pick.ix == ix && pick.held) {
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
        self.his_pick.as_ref().filter(|pick| pick.ix == ix).map(HisPick::range)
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
        Item::Tool(Tool { id: "1".into(), title: "Run it".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None })
    }

    #[test]
    fn what_the_agent_said_gives_a_bar_that_quotes_and_copies() {
        let said = Item::Said("The answer is forty-two.".into());
        assert!(bar_for(&said));
        assert_eq!(bar_actions(&said), [BarAction::Quote, BarAction::Copy]);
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

    /// The bar is read in its source, as the words of a state are (`controls.rs`): what a window shows of a line round it is a picture, and a
    /// picture is only looked at; the law that it has none is kept here.
    #[test]
    fn the_bar_is_the_tone_and_the_shadow_of_what_floats_and_has_no_line_round_it() {
        let source = include_str!("cursor.rs");
        let from = source.find("pub(super) fn selection_menu").expect("the bar is drawn in cursor.rs");
        let drawn = &source[from..];
        let drawn = &drawn[..drawn.find("\n// ----").unwrap_or(drawn.len())];
        assert!(!drawn.contains(".border") && !drawn.contains("card_border"), "a bar has a tone and a shadow and no line");
        assert!(drawn.contains("Tone::Floating"), "it is what floats: the tone and the shadow that the menus have");
        assert!(!drawn.contains("chat-selection-ask") && !drawn.contains("Explain this"), "the agent is not asked on the user's behalf");
    }

    fn pick(text: &str, anchor: usize, cursor: usize) -> HisPick {
        HisPick { ix: 0, text: text.to_string().into(), anchor, cursor, held: false }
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
