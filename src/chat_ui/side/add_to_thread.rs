//! `Add to the Thread`: the button beside Copy under a finished answer of the side, which quotes the answer into the Thread's own field (his A994). The words
//! go in as a draft that the person edits and sends: the button sends nothing, and a Thread that is at work is not touched. The rows of the side are drawn by a view
//! of their own over the side's pane (`SideCard::view`), and it knows the Thread that the side is beside only through `Beside`.

use super::*;
use crate::chat_msgs::{Action, Now};

/// What the view of a side's rows knows of the Thread the side is beside: its program, which says whether the Thread is at work, and its view, which takes the words.
#[derive(Clone)]
pub(super) struct Beside {
    program: Entity<Terminal>,
    thread: WeakEntity<ChatView>,
}

/// Whether the answer `item` has `Add to the Thread` under it: it has words, it is over (`in_flight` says it is still being written) and the Thread beside
/// the side is open and at rest. `thread` is how the Thread stands, and none where it has no conversation.
fn offered(item: &Item, in_flight: bool, thread: Option<Now>) -> bool {
    matches!(item, Item::Said(text) if !text.trim().is_empty()) && !in_flight && thread.is_some_and(|now| now.open && !now.busy)
}

/// What goes into the Thread's field for the answer `item`: its words as the person reads them, with every line quoted and a blank line after, for the person's
/// own words to be written there.
fn quoted(item: &Item) -> Option<String> {
    chat_msgs::plain(item).map(|words| chat_msgs::quote(&words))
}

impl ChatView {
    /// The view that draws the rows of a side is told the Thread that the side is beside (`SideCard::new`).
    pub(super) fn set_beside(&mut self, program: Entity<Terminal>, thread: WeakEntity<ChatView>) {
        self.side.beside = Some(Beside { program, thread });
    }

    /// The Thread that this view's rows are beside, where the view draws a side's rows: what its links and its window-wide asks go through.
    pub(in crate::chat_ui) fn thread_beside(&self) -> Option<WeakEntity<ChatView>> {
        self.side.beside.as_ref().map(|beside| beside.thread.clone())
    }

    /// Whether the answer `item` of this view has the button of `Add to the Thread` under it: only in the view of a side's rows, and where `offered` says.
    pub(in crate::chat_ui) fn add_to_thread_offered(&self, item: &Item, in_flight: bool, cx: &App) -> bool {
        let Some(beside) = &self.side.beside else { return false };
        offered(item, in_flight, beside.program.read(cx).chat().map(Now::of))
    }

    /// `Add to the Thread` put among the `actions` of an answer where `add_to_thread_offered` says: right after Copy. The button under the answer (`cards::strip_facts`) and
    /// the line of the answer's menu (`open_msg_menu`) are made by this one rule, so that the menu never lacks what the button has (b2678).
    pub(in crate::chat_ui) fn offer_add_to_thread(&self, actions: &mut Vec<Action>, item: &Item, in_flight: bool, cx: &App) {
        if self.add_to_thread_offered(item, in_flight, cx) {
            let after_copy = actions.iter().position(|action| *action == Action::Copy).map_or(0, |at| at + 1);
            actions.insert(after_copy, Action::AddToThread);
        }
    }

    /// The button pressed under the answer at `ix` of the side's rows: the Thread takes the answer as a quote (`take_from_side`).
    pub(in crate::chat_ui) fn add_to_thread(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(thread) = self.side.beside.as_ref().map(|beside| beside.thread.clone()) else { return };
        let Some(quote) = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)).and_then(quoted) else { return };
        thread.update(cx, |thread, cx| thread.take_from_side(&quote, window, cx)).ok();
    }

    /// Words from the side's card are put at the end of this Thread's field as a draft, after a blank line where something is written, with the caret after them
    /// and the keyboard in the field. A Thread that is at work, or is not open, is not touched. Whether the words went in.
    pub(in crate::chat_ui) fn take_from_side(&mut self, quote: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let at_rest = self.terminal.read(cx).chat().map(Now::of).is_some_and(|now| now.open && !now.busy);
        if !at_rest {
            return false;
        }
        self.add_text(quote, window, cx);
        window.focus(&self.focus, cx);
        true
    }

    /// Whether the Thread beside the side takes a conclusion that was selected in an answer (`conclusion::thread_takes`).
    pub(in crate::chat_ui) fn takes_conclusion(&self, cx: &App) -> bool {
        self.side.beside.as_ref().is_some_and(|beside| beside.program.read(cx).chat().map(Now::of).is_some_and(conclusion::thread_takes))
    }

    /// The words of a conclusion (`conclusion::quoted`) are put at the end of this Thread's field, as `take_from_side` puts a quote, and nothing else is done: nothing is sent, the
    /// files of the draft stay, and what was written stays before them. Where a question of the agent has the field, the draft is put and the keyboard is left where it is.
    /// Whether the words went in.
    pub(in crate::chat_ui) fn take_conclusion(&mut self, quote: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let up = self.terminal.read(cx).chat().map(Now::of).is_some_and(conclusion::thread_takes);
        if !up {
            return false;
        }
        let asked = self.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some());
        self.add_text(quote, window, cx);
        if !asked {
            window.focus(&self.focus, cx);
        }
        true
    }
}
