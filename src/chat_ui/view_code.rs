//! The keys of the field while its caret is in a block of code, in the window (`prompt_code.rs` is what they do to the words): Return and Shift and Return write a line that begins as
//! the one they were pressed in, Tab and Shift and Tab put the lines that are selected in and out, and Command and Return (Control and Return on a PC) is the key that sends. The tip of
//! the button says so while the caret is there, with the rows it always has (`for_code`). Nowhere else in the field is a key changed, and where Command and Return already sends
//! nothing is.

use std::cell::Cell;

use super::send_ways::{Choice, SendFacts};
use super::*;
use crate::config::{SendWhileWorking, SendWith};

/// Whether the caret of the field is in a block of code, as the field last told of its words and its selection. The words are read again for the answer only where their length or
/// the selection moved: the tip of the button asks in every frame.
#[derive(Default)]
pub(super) struct CodeCaret {
    /// The length of the words and the selection that `here` was read at.
    seen: Cell<Option<(usize, usize, usize)>>,
    here: Cell<bool>,
    /// Escape was the last key that went down in the field: the Tab after it is not the block's (`saw`).
    freed: Cell<bool>,
}

impl CodeCaret {
    /// Whether the caret was in a block of code at the last look.
    pub(super) fn here(&self) -> bool {
        self.here.get()
    }

    /// The words changed in a way that their length and the selection do not tell (a letter for a letter): the next look reads them again.
    pub(super) fn forget(&self) {
        self.seen.set(None);
    }

    /// A key went down in the window, and `in_field` says whether the keyboard is in the field. Escape in the field lets the Tab after it walk on, so that a person on the keyboard is
    /// never held in a block of code (the arrow keys leave it too); any other key takes that back. Whether this very key is a Tab that Escape let go.
    pub(super) fn saw(&self, key: &str, in_field: bool) -> bool {
        let freed = self.freed.replace(in_field && key == "escape");
        freed && key == "tab"
    }
}

/// The facts of the send button with the caret in a block of code: Return is a line there, so Command and Return is the one key that sends, and the way it sends is the one it had.
/// Where it was the other key of two (it steers while Return queues) the choice is turned about so that the key that is left sends as it did; an agent that cannot take a message into
/// a turn queues with both, and a setting that already sends with Command and Return is left as it is.
pub(super) fn for_code(facts: SendFacts) -> SendFacts {
    if facts.choice.with == SendWith::CommandReturn {
        return facts;
    }
    let at_work = match (facts.may_steer(), facts.choice.at_work) {
        (true, SendWhileWorking::Queue) => SendWhileWorking::Steer,
        (true, SendWhileWorking::Steer) => SendWhileWorking::Queue,
        (false, at_work) => at_work,
    };
    SendFacts { choice: Choice { with: SendWith::CommandReturn, at_work }, ..facts }
}

impl ChatView {
    /// The field has told that it changed: whether its caret is in a block of code is read again where its words or its selection moved, and the Thread is drawn again when the answer
    /// changed, for the tip of the button.
    pub(super) fn code_follows(&mut self, cx: &mut Context<Self>) {
        let (key, selection) = {
            let field = self.composer.read(cx);
            let selection = field.selected_range();
            ((field.text().len(), selection.start, selection.end), selection)
        };
        if self.code.seen.get() == Some(key) {
            return;
        }
        let here = prompt_code::in_code(&self.composer.read(cx).value(), selection);
        self.code.seen.set(Some(key));
        if self.code.here.replace(here) != here {
            cx.notify();
        }
    }

    /// Return and Shift and Return with the caret in a block of code: a line is written that begins as the one the key was pressed in does, as ONE step of undo. Whether the key was
    /// the block's; Command and Return is not (it sends), nor is a Return while a list of offers is open or letters of the input method are marked, and a selection that is not all
    /// inside the block is left to the field.
    pub(super) fn code_on_enter(&mut self, action: &Enter, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if action.secondary || self.offering.is_some() || self.composing.get() || !self.focus.is_focused(window) {
            return false;
        }
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value(), field.selected_range())
        };
        let Some(edit) = prompt_code::code_enter(&text, selection) else { return false };
        self.write_edit(&edit, window, cx);
        true
    }

    /// Tab and Shift and Tab with the selection among the words of a block of code in the field: the lines it touches are put in or out by a step (`prompt_code::code_tab`), as ONE step
    /// of undo. Whether the key was the block's; where it was not, it is what it always was (the keyboard goes on, or a suggestion is taken).
    pub(super) fn code_tab(&mut self, outdent: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.offering.is_some() || self.composing.get() || !self.focus.is_focused(window) {
            return false;
        }
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value(), field.selected_range())
        };
        let Some(edit) = prompt_code::code_tab(&text, selection, outdent) else { return false };
        self.write_edit(&edit, window, cx);
        true
    }
}
