//! The choice `Hide calls` of the settings (`Config::hide_calls`) as a Thread reads it: which calls have no row because of it, and the setter that a Thread that is open takes
//! it up with. A call that is left out is nothing to the rows round it, as a thought that is not shown is (`list_slots::Thoughts`): it begins no run of work, it is a step inside
//! one and it does not stay at the end of one, so the rows are what they would be had the agent never made the call. It is still an item of the session, so the word `none`
//! brings every row back as it was, and the live line still says what the agent does while its call has no row to say it (`ChatView::row_tells_the_work`).

use super::*;
pub(super) use crate::config::HideCalls;

/// Whether the call at `at` has no row of its own, as `hide` says. NEVER a call that went badly, nor one that asks (a question that is not answered stands for it), whatever
/// `hide` says: a Thread that hid them would hide the one thing that wants a look. `worked` leaves out the calls that ended well, `all` every other call too (one at work,
/// one that was stopped), and `answers` is `all` for the calls (it leaves the thoughts out as well, `hides_thoughts`).
///
/// What is no plain call is not left out either: the reply to a slash command and a call that never ran (a card of its own: `activity::is_tool_that_ran`), the approval of a
/// plan, a call that begins a helper (its card is the way to the helper), a step that a helper takes (the helper's card holds it) and a call that a refused question already
/// has no row for. Leaving them out would change what a run is made of, or hide an agent that is at work.
pub(super) fn hides_call(hide: HideCalls, items: &[Item], at: usize, pairs: &govern::PermissionPairs) -> bool {
    if hide == HideCalls::Nothing {
        return false;
    }
    let Some(Item::Tool(tool)) = items.get(at) else { return false };
    if !activity::is_tool_that_ran(tool) || govern::is_plan_approval(tool) || tool.kind == activity::SUBAGENT || tool.parent.is_some() || activity::went_badly(tool) {
        return false;
    }
    let asks = pairs.ask_for_tool(at).and_then(|ask| items.get(ask)).is_some_and(|item| matches!(item, Item::Ask(ask) if ask.answer.is_none()));
    if asks || pairs.tool_hidden(items, at) {
        return false;
    }
    match hide {
        HideCalls::Nothing => false,
        HideCalls::Worked => tool.state == ToolState::Done,
        HideCalls::All | HideCalls::Answers => true,
    }
}

/// Whether the choice leaves the thoughts of the agent out too, as the switch `Show thinking` does when it is off: `answers` is what the agent says and what the person says.
pub(super) fn hides_thoughts(hide: HideCalls) -> bool {
    hide == HideCalls::Answers
}

impl ChatView {
    /// Whether the item at `at` is a call that the words of a run do not count: a step that a helper takes (the card of the helper holds it), and a call that has no row
    /// because of the choice `Hide calls`, so that the line of a run says what its rows are. With the choice `none` it is the steps of a helper alone, as it always was.
    pub(super) fn is_not_counted(&self, items: &[Item], at: usize) -> bool {
        self.tree.parent(at).is_some()
            || (self.hide_calls != HideCalls::Nothing
                && matches!(items.get(at), Some(Item::Tool(_)))
                && self.slots.get(at).is_some_and(|slot| slot.shown == Shown::Hidden))
    }

    /// Tells the Thread which calls have rows (`Config::hide_calls`). Every row is set again from the first of the conversation, since a call that goes can change what a run of
    /// work begins with, what the line of a run says, how many rows it holds and the room above its neighbours; the list is told which rows are not as they were, and so keeps
    /// the place that it was at. What the reader opened is forgotten, as in `set_calls_grouped`: the runs are not the same ones. The calls are items of the session either way:
    /// they come back as they were. What the find looks for is what is shown, so a call that has no row is not lit.
    pub fn set_hide_calls(&mut self, hide: HideCalls, cx: &mut Context<Self>) {
        if hide == self.hide_calls {
            return;
        }
        self.hide_calls = hide;
        self.folds.clear();
        let caught_up = self.terminal.read(cx).chat().is_some_and(|log| log.told == self.told) && !self.states.read(cx).hides_the_list(cx);
        if !caught_up {
            // The list is not built from what the Thread holds yet (see `set_thoughts_shown`): `sync` sets every row when the Thread is ready.
            self.slots.clear();
            return;
        }
        self.set_rows_again(cx);
        self.find_update(false, cx, |find, items| find.leave_out_calls(hide, items));
    }
}
