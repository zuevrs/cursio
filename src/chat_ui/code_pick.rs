//! A drag inside a block of code selects its lines. The lines of a block are drawn as styled text (`code_row`), which the window's selection does not hold, so the block keeps the pick itself, as the
//! words of his messages do (`selection::HisPick`): a press in a line begins it (a second press takes the line and a third all of the block's lines), the pointer moved over other lines with the button
//! down sets its other end, and the lines between the two ends are painted selected and are what the bar over a selection copies and quotes, as they were written. A press that moves nowhere selects
//! nothing. The pill of the block (`CodeButtons`) stays what it was: it copies the whole block.

use super::*;
use gpui_kit::base::GlobalState;
use gpui_kit::{Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent};
use std::ops::RangeInclusive;
use std::sync::Arc;

/// How far the pointer must go along its own line, in points, for a press to be a drag that selects that line: a click is never quite still.
const SLOP: f32 = 4.0;

/// What is selected in a block of code: the block (`code_blocks::part_id` of the part that holds it), its words as they were written, the line that the press was in and the line that the pointer is
/// in, whether the pointer went anywhere with the button down, and whether the button is still down.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CodePick {
    pub(super) id: usize,
    code: Arc<str>,
    anchor: usize,
    cursor: usize,
    /// Where the press was, in points of the window.
    origin: (f32, f32),
    moved: bool,
    held: bool,
}

impl CodePick {
    /// The pick that a press at `origin` in line `line` of the block begins: a press is a caret that selects nothing, the second one takes the line, the third all the lines of the block.
    pub(super) fn press(id: usize, code: Arc<str>, line: usize, clicks: usize, origin: (f32, f32)) -> CodePick {
        let last = code.lines().count().saturating_sub(1);
        match clicks {
            0 | 1 => CodePick { id, code, anchor: line, cursor: line, origin, moved: false, held: true },
            2 => CodePick { id, code, anchor: line, cursor: line, origin, moved: true, held: false },
            _ => CodePick { id, code, anchor: 0, cursor: last, origin, moved: true, held: false },
        }
    }

    /// The pointer is over line `line` at `at`, with the button down. Whether that changed what is selected.
    pub(super) fn dragged_to(&mut self, line: usize, at: (f32, f32)) -> bool {
        if !self.held {
            return false;
        }
        let away = line != self.anchor || (at.0 - self.origin.0).hypot(at.1 - self.origin.1) >= SLOP;
        if !away && !self.moved {
            return false;
        }
        let changed = !self.moved || self.cursor != line;
        self.moved = true;
        self.cursor = line;
        changed
    }

    /// The button was let go. Whether something is selected: a press that went nowhere selected nothing.
    pub(super) fn released(&mut self) -> bool {
        self.held = false;
        self.moved
    }

    /// The lines that are selected, from the earlier end to the later one, on the lines that the block has.
    pub(super) fn lines(&self) -> RangeInclusive<usize> {
        let last = self.code.lines().count().saturating_sub(1);
        self.anchor.min(self.cursor).min(last)..=self.anchor.max(self.cursor).min(last)
    }

    /// What the bar over a selection is given: the selected lines, once the button is up.
    pub(super) fn held_words(&self) -> Option<String> {
        (self.moved && !self.held).then(|| self.words())
    }

    /// The selected lines as they were written (tabs and all), joined by a line feed and none after the last: a line that
    /// ended in a return and a line feed has the line feed alone. They are the lines that the block is drawn in.
    pub(super) fn words(&self) -> String {
        let lines = self.lines();
        self.code.lines().skip(*lines.start()).take(lines.end() - lines.start() + 1).collect::<Vec<_>>().join("\n")
    }
}

impl ChatView {
    /// A press in a line of a block of code began a selection of its lines: it is the one selection that the Thread holds, and none of the window's goes with it.
    pub(super) fn begin_code_pick(&mut self, pick: CodePick, cx: &mut Context<Self>) {
        self.picked = None;
        self.his_pick = None;
        self.code_pick = Some(pick);
        cx.notify();
    }

    /// The pointer moved over line `line` of the block `id` with the button down.
    pub(super) fn drag_code_pick(&mut self, id: usize, line: usize, at: (f32, f32), cx: &mut Context<Self>) {
        if self.code_pick.as_mut().filter(|pick| pick.id == id).is_some_and(|pick| pick.dragged_to(line, at)) {
            cx.notify();
        }
    }

    /// The button was let go: what was selected is as it is, and a press that selected nothing selected nothing.
    pub(super) fn end_code_pick(&mut self, id: usize, cx: &mut Context<Self>) {
        if let Some(pick) = self.code_pick.as_mut().filter(|pick| pick.id == id && pick.held) {
            if !pick.released() {
                self.code_pick = None;
            }
            cx.notify();
        }
    }

    /// A press anywhere in the Thread lets go of what was selected in a block of code; the press that is in a line of a block begins its own after it.
    pub(super) fn let_go_of_code_pick(&mut self, cx: &mut Context<Self>) {
        if self.code_pick.take().is_some() {
            cx.notify();
        }
    }

    /// What was picked in a block is let go of with the row that holds it: a row that the list no longer draws has no press that lets go of its lines, so the pick would stay and come up as a bar over
    /// the next click in an answer.
    pub(super) fn let_go_of_code_pick_not_there(&mut self) {
        if self.code_pick.as_ref().is_some_and(|pick| !self.spans.borrow().shows(code_blocks::row_of_part(pick.id))) {
            self.code_pick = None;
        }
    }

    /// Whether there is something selected in a block of code.
    pub(super) fn code_selects(&self) -> bool {
        self.code_pick.as_ref().is_some_and(|pick| pick.moved)
    }

    /// The lines that are selected in a block of code, as they were written, when the button is up.
    pub(super) fn code_words(&self) -> Option<String> {
        self.code_pick.as_ref().and_then(CodePick::held_words)
    }

    /// The lines of the block `id` that are selected, for it to paint.
    pub(super) fn code_picked(&self, id: usize) -> Option<RangeInclusive<usize>> {
        self.code_pick.as_ref().filter(|pick| pick.id == id && pick.moved).map(CodePick::lines)
    }

    /// Whether the Thread holds a selection of its own, which the window's does not: his words, or lines of a block of code.
    pub(super) fn own_selects(&self) -> bool {
        self.his_selects() || self.code_selects()
    }

    /// What is selected in it, when the button is up.
    pub(super) fn own_words(&self) -> Option<String> {
        self.his_words().or_else(|| self.code_words())
    }
}

/// What the rows of a block of code are given for the pointer to pick them: where they are, their words, the lines that are selected now and the colour of a selected line.
#[derive(Clone)]
pub(super) struct Pickable {
    id: usize,
    code: Arc<str>,
    view: WeakEntity<ChatView>,
    lit: Option<RangeInclusive<usize>>,
    ground: Hsla,
}

impl Pickable {
    /// The block `id` of `code`, as the Thread has it picked now.
    pub(super) fn new(id: usize, code: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Pickable {
        let lit = view.read_with(cx, |this, _| this.code_picked(id)).ok().flatten();
        Pickable { id, code: Arc::from(code), view: view.clone(), lit, ground: theme.term.selection }
    }

    /// The row of line `at`: painted as selected where it is, and told what the pointer does over it. A press begins a pick (and the kit is told that the press is not its to begin a selection
    /// with: its own handler of the press comes after this one), and the pointer moved over it with the button down sets the other end.
    pub(super) fn row(&self, row: Div, at: usize) -> Div {
        let (id, code, view) = (self.id, self.code.clone(), self.view.clone());
        let drag_view = self.view.clone();
        row.when(self.lit.as_ref().is_some_and(|lit| lit.contains(&at)), |row| row.bg(self.ground))
            .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                // The left click that only brings the window to the front selects nothing.
                if event.first_mouse {
                    return;
                }
                GlobalState::suppress_text_selection(cx);
                let origin = (f32::from(event.position.x), f32::from(event.position.y));
                let pick = CodePick::press(id, code.clone(), at, event.click_count, origin);
                view.update(cx, |this, cx| this.begin_code_pick(pick, cx)).ok();
            })
            .on_mouse_move(move |event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    let place = (f32::from(event.position.x), f32::from(event.position.y));
                    drag_view.update(cx, |this, cx| this.drag_code_pick(id, at, place, cx)).ok();
                }
            })
    }

    /// The box of all the rows of the block hears the button let go, inside it or out of it.
    pub(super) fn lines(&self, lines: Div) -> Div {
        let (id, inside, outside) = (self.id, self.view.clone(), self.view.clone());
        lines
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                inside.update(cx, |this, cx| this.end_code_pick(id, cx)).ok();
            })
            .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                outside.update(cx, |this, cx| this.end_code_pick(id, cx)).ok();
            })
    }
}

#[cfg(test)]
mod tests;
