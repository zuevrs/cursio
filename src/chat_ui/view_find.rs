use super::*;
use crate::find_kit::{self, Bar, Switch};
use crate::design::{Form, Shaped};

/// How far below the top of the list a message stands that a search has brought into sight, as a part of the list's height: a third, so that
/// some of what led to the message is over it and the rest of what follows is under it, and it is not at the very edge where a person's eye
/// has to look for it (`found_up`). The one search takes a Thread to its message at this depth (`view_hit`); the find in a Thread (Command-F)
/// still takes its hit to the top edge (`reveal`) and is not changed by it.
pub(super) const FOUND_AT: f32 = 1.0 / 3.0;

/// How long the window waits between two turns of a find that reads more rows than a frame can spare (`find_go_on`): the frames that are due are drawn and the keys that came are taken in that time.
const FIND_TURNS_APART: std::time::Duration = std::time::Duration::from_millis(1);

/// How far over a row that stands `room` points under the top of a list `height` points high the list is to be taken back, so that the row
/// stands `FOUND_AT` of the height under the top: the point that far over the row is put at the top of the list and the row comes down with
/// it. None where the list would not heed it, a request that does not reach over the top of the list is none to it: a pane so low that the
/// row stands deep enough already keeps the row where it is. Both numbers are in the unit that the rows were drawn in.
pub(super) fn found_up(height: f32, room: f32) -> Option<f32> {
    let up = height * FOUND_AT - room;
    (up > room + 1.0).then_some(up)
}

impl ChatView {
    /// The first list row of the item at `ix`.
    pub(super) fn list_row_of(&self, ix: usize) -> Option<usize> {
        if ix < self.from {
            return None;
        }
        let lead = usize::from(self.from > 0);
        let pos = self.rows.partition_point(|entry| entry.ix < ix);
        if self.rows.get(pos).is_some_and(|entry| entry.ix == ix) {
            Some(lead + pos)
        } else {
            chat_msgs::row_of(ix, self.from)
        }
    }

    /// The range of list rows belonging to the item at `ix`.
    pub(super) fn list_rows_of(&self, ix: usize) -> Option<std::ops::Range<usize>> {
        self.list_rows_range(ix, 1)
    }

    /// The range of list rows belonging to the items `first..first + count`.
    pub(super) fn list_rows_range(&self, first: usize, count: usize) -> Option<std::ops::Range<usize>> {
        if first < self.from || count == 0 {
            return None;
        }
        let lead = usize::from(self.from > 0);
        let start = self.rows.partition_point(|entry| entry.ix < first);
        let end = self.rows.partition_point(|entry| entry.ix < first + count);
        if start < end {
            Some((lead + start)..(lead + end))
        } else {
            chat_msgs::row_of(first, self.from).map(|row| row..row + count)
        }
    }

    /// The list goes to the item at `ix`. Rows that were left out are built first, with a step of what is before it for company; a shut run of
    /// work that holds `ix` is opened first so that `ix` has a row of its own in sight.
    pub(super) fn reveal(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.reveal_inset(ix, 0.0, cx);
    }

    /// `reveal` as a move, where motion is wanted and the way is one to glide (`scroller::jump::way`): a Find hit, a tick of the rail, a message far from the one
    /// that is read. Where it is not, the list goes at once, as `reveal` does.
    pub(super) fn glide_to(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.walk_let_go();
        self.reveal_how(ix, 0.0, true, cx);
    }

    /// `reveal`, with the item stood `inset` points higher than the list's padding puts it (the message of a page in a narrow pane).
    pub(super) fn reveal_inset(&mut self, ix: usize, inset: f32, cx: &mut Context<Self>) {
        self.reveal_how(ix, inset, false, cx);
    }

    /// `reveal_inset`, and the list goes to the row as a move when `gliding`.
    fn reveal_how(&mut self, ix: usize, inset: f32, gliding: bool, cx: &mut Context<Self>) {
        // A place in the conversation is asked for: the page of an assistant that stands over the list gives way to it (`assistant_space.rs`).
        self.leave_space(cx);
        if ix < self.from {
            self.widen_to(ix.saturating_sub(chat_msgs::STEP), cx);
        }
        // A place in the words of a spoken call, which a line stands for, is a row of its own once those words are brought back among the rows (`call_fold.rs`).
        self.unfold_talk_at(ix, cx);
        let run = match self.slots.get(ix).copied() {
            Some(Slot { shown: Shown::Run(count), shut, .. }) => Some((ix, count, shut)),
            Some(Slot { shown: Shown::Inside(first), .. }) => {
                let first_slot = self.slots.get(first).copied();
                let count = match first_slot.map(|slot| slot.shown) {
                    Some(Shown::Run(count)) => count,
                    _ => 1,
                };
                Some((first, count, first_slot.is_some_and(|slot| slot.shut)))
            }
            _ => None,
        };
        if let Some((first, count, shut)) = run
            && !self.fold_open(first, shut)
        {
            self.folds.insert(first, true);
            self.moves.get_mut().settle_now(&format!("fold-{first}"));
            if let Some(rows) = self.list_rows_range(first, count) {
                self.list.update(cx, |list, cx| {
                    list.remeasure_items(rows, cx);
                });
            }
        }
        if let Some(row) = self.list_row_of(ix) {
            let part_offset = if self.find.is_open() && !self.find.query().trim().is_empty() {
                self.terminal
                    .read(cx)
                    .chat()
                    .and_then(|log| match log.items.get(ix) {
                        Some(Item::Said(text)) => ensure_split_said(&self.said_blocks, ix, text).map(|cached| {
                            // The part that has the place that is looked at, where the answer has its words lit place by place; else the first part that says them.
                            let strong = self.find.words_of(ix).and_then(|words| words.strong);
                            strong
                                .and_then(|strong| super::find_lights::part_of_place(&cached.place_counts(&super::find_lights::Lights::new(&self.find, self.theme, None)), strong))
                                .unwrap_or_else(|| first_part_matching(&cached.blocks, self.find.matcher()))
                        }),
                        _ => None,
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            let target = row + part_offset;
            self.list.update(cx, |list, cx| {
                if gliding {
                    list.glide_to_item_at(target, inset, cx);
                } else {
                    list.scroll_to_item_at(target, inset, cx);
                }
            });
        }
        cx.notify();
    }

    /// The way to the rows that were left out was clicked: the next step of them is built, or all of them.
    pub(super) fn show_earlier(&mut self, all: bool, cx: &mut Context<Self>) {
        let len = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let to = if all { 0 } else { chat_msgs::window(len, self.from, chat_msgs::STEP).start };
        self.widen_to(to, cx);
    }

    /// The rows from the item `to` on are built, where those from `self.from` on were. The new ones go in under the way to them, and the
    /// list is put to stand on the row that was the first of the content, so that what the reader looks at stays where it was looked at.
    pub(super) fn widen_to(&mut self, to: usize, cx: &mut Context<Self>) {
        let old = self.from;
        if to >= old {
            return;
        }
        // Where the reader stands before any row comes over it: what the list is on, and how far under the top of the list the first built item was drawn.
        let (stands_on, follows) = {
            let list = self.list.read(cx);
            (list.logical_scroll_top(), list.is_following_tail())
        };
        let first_at = self.spans.borrow().place_of(old);
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let fresh_at = self
            .read_mark
            .and_then(|mark| unread::first_unread(&log.items, mark))
            .map(|first| unread::carrier(&log.items, &self.slots, first).max(to));
        let mut fresh_moved = false;
        for (at, slot) in self.slots.iter_mut().enumerate() {
            let wanted = fresh_at == Some(at);
            if slot.fresh != wanted {
                slot.fresh = wanted;
                fresh_moved = true;
            }
        }
        let sigs = if !fresh_moved && self.sigs.len() == log.items.len().saturating_sub(old) {
            let again = log.retry().map(|retry| retry.row);
            let last_plan = log.plan_at_work();
            let mut out = Vec::with_capacity(log.items.len().saturating_sub(to));
            for (offset, item) in log.items[to..old].iter().enumerate() {
                let at = to + offset;
                out.push(signature_at(log, &self.slots, &self.tree, at, item, again, last_plan));
            }
            out.extend_from_slice(&self.sigs);
            out
        } else {
            signatures_from_with_tree(log, &self.slots, to, &self.tree)
        };
        let added_rows = build_rows_range(log, &self.slots, &sigs, to, to..old, self.render_summary.last_footer, &self.said_blocks);
        let added_count = added_rows.len();
        self.rows = if fresh_moved {
            build_rows_range(
                log,
                &self.slots,
                &sigs,
                to,
                to..log.items.len(),
                self.render_summary.last_footer,
                &self.said_blocks,
            )
        } else {
            let mut rows = added_rows;
            rows.append(&mut self.rows);
            rows
        };
        self.sigs = sigs;
        self.from = to;
        self.widened = true;
        self.arrived.clear();
        let anchor = chat_msgs::row_after(1, to + added_count, to);
        // A reader who is in the rows is left where he is: the list moves its place by the rows that came over it (`ListState::splice`), and the row at its top stands as it stood, as high
        // as it was. One who stands on the way to the earlier rows is put on the row that was the first, and the first frame that draws it takes the list back over the rows that came
        // (`Spans::take_hold`), so that the row stands where it was read and not at the top. A list that follows its end goes on following it.
        let on_the_way = !follows && stands_on.item_ix == 0;
        self.list.update(cx, |list, cx| {
            // The way to the rows goes with the last of them.
            list.splice(if to == 0 { 0..1 } else { 1..1 }, added_count, cx);
            if on_the_way {
                list.scroll_to_item(anchor, cx);
            }
        });
        if let Some(y) = first_at.filter(|_| on_the_way) {
            self.spans.borrow_mut().hold_at(old, y);
        }
        cx.notify();
    }

    // ---- Command-F: finding words in the conversation (see `find`) ----

    /// Opens the bar of the find over the conversation (Command-F, and so the sign in the head of the pane, which is the same command), with
    /// the keyboard in it and what was looked for last selected, so that typing replaces it. Where it is open already, the keyboard comes back
    /// to it.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find.is_open() {
            self.find_update(false, cx, |find, items| find.open(items));
        }
        let focus = self.find_field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.find_field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// Whether this Thread draws the list that the find looks in. While a session is asked for, when it could not be had and when its
    /// program is not installed (`hides_the_list`) the list is not drawn (the bar is, where it is open: the keyboard that is in its field must not
    /// go with the list, as it did when the agent woke), and in a pane under 200 points the Thread is given up for the card `Needs more room`
    /// (`give_up`), which draws neither, so the head of the pane has no sign of Find then and its menu no line for it. The key is not asked
    /// (`find_by_key`): it does what it did.
    pub(crate) fn can_find(&self, cx: &App) -> bool {
        !self.states.read(cx).hides_the_list(cx) && self.narrow_class() != narrow::Class::Tiny
    }

    /// What a script reads of the find while the bar is open: `find: done` and the count once every row is read, `find: reading` before (`wait_for chat 30000 find: done`).
    pub(crate) fn find_line(&self) -> Option<String> {
        self.find.is_open().then(|| format!("find: {} {}\n", if self.find.is_pending() { "reading" } else { "done" }, self.find.label()))
    }

    /// How long the last pass of the find took, from the words that were typed to the last row that was read, for a script that measures it (`find took: 212.4 ms`).
    pub(crate) fn find_took_line(&self) -> Option<String> {
        self.find.took().map(|took| format!("find took: {:.1} ms\n", took.as_secs_f64() * 1000.0))
    }

    /// Whether the bar of the find is open: the pane's head leaves its card out while it is (`workspace::pane_view`).
    pub(crate) fn find_is_open(&self) -> bool {
        self.find.is_open()
    }

    /// Whether the bar is open and the keyboard is in its field: what a press on the sign in the head of the pane, or the key, has done, and one of the
    /// fields that the window counts as the pane's own (`keyboard_in_a_field`).
    pub(crate) fn find_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.find.is_open() && self.find_field.read(cx).focus.is_focused(window)
    }

    /// What a test says when the keyboard is not where it should be: whether the bar is open, which of the Thread's two fields has the keyboard (or whether some other place has it) and
    /// whether the list is hidden.
    #[cfg(test)]
    pub(crate) fn find_report(&self, window: &Window, cx: &App) -> String {
        format!(
            "bar open {} | keyboard in the bar {}, in the field {}, somewhere {} | list hidden {}",
            self.find.is_open(),
            self.find_field.read(cx).focus.is_focused(window),
            self.focus.is_focused(window),
            window.focused(cx).is_some(),
            self.states.read(cx).hides_the_list(cx)
        )
    }

    /// Whether Escape is the bar's to take: it is open and no sheet is over the Thread (the sheet of omp's settings and the picker have a search of their own, which Escape leaves
    /// first, as the key of the find leaves the bar to them: `find_by_key`).
    pub(super) fn escape_is_the_finds(&self) -> bool {
        self.find.is_open() && self.omp_sheet.is_none() && self.picker_sheet.is_none()
    }

    /// Command-F for this Thread, whoever asks: the key with the keyboard in the Thread (`render`), or the window's own Find with the keyboard
    /// anywhere else in the window (the palette's row, the key with the keyboard on a panel). The sheet of omp's settings has a search of its
    /// own, and so has the picker (and the find of the Thread behind either is not for the person); else it is the Thread's bar.
    pub(crate) fn find_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.omp_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.look(window, cx));
        } else if let Some(open) = &self.picker_sheet {
            // The picker has a search of its own: the key takes the keyboard to it, and the find of the Thread behind it is not for the person.
            let focus = open.sheet.read(cx).search_focus(cx);
            window.focus(&focus, cx);
        } else {
            self.open_find(window, cx);
        }
    }

    /// Command-G and Shift-Command-G of the window: the next match, or the one before it, where the bar is open, and else the bar opens, as
    /// the find of a terminal does. A terminal's bar that opened behind a Thread is not drawn, and the keyboard that went into it was lost.
    pub(crate) fn find_step_by_key(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_open() {
            self.find_step(forward, cx);
        } else {
            self.find_by_key(window, cx);
        }
    }

    /// Shuts the bar: the rows that it lit are as they were, and the keyboard goes back to the field to write in.
    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find.is_open() {
            return;
        }
        self.find_update(false, cx, |find, _| find.close());
        self.said_blocks.borrow_mut().retain(|&ix, c| c.split && ix >= self.from);
        self.said_blocks.borrow_mut().shrink_to_fit();
        window.focus(&self.focus, cx);
    }

    /// What is typed in the bar is another: the rows that say it are looked for, and the list goes to the one that is looked at.
    pub(super) fn find_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.find_field.read(cx).text().to_string();
        if self.find.is_open() && query != self.find.query() {
            self.find_update(true, cx, |find, items| find.ask(items, &query));
        }
    }

    /// A switch of the bar is turned, by a press on it or by Option with its letter: the rows that say the words are looked for again as the
    /// switches read them, and the match that was looked at stays the one that is looked at while it still says them.
    pub(super) fn find_switch(&mut self, switch: Switch, cx: &mut Context<Self>) {
        self.find_update(true, cx, |find, items| find.turn(switch, items));
    }

    /// A press on a switch of the bar: it turns as it does for its key, and the keyboard is in the field, where it was or where the press took it from, to type on.
    pub(super) fn find_switch_pressed(&mut self, switch: Switch, window: &mut Window, cx: &mut Context<Self>) {
        self.find_switch(switch, cx);
        let focus = self.find_field.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// The button at the end of the field: the field is emptied, and the keyboard stays in it to type the next words.
    pub(super) fn find_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_field.update(cx, |field, cx| field.clear(window, cx));
        self.find_changed(cx);
        let focus = self.find_field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Enter, the arrows and Command-G: the next match, or the one before it. The list goes to it.
    pub(super) fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.find_update(true, cx, |find, _| {
            find.step(forward);
        });
    }

    /// The conversation changed under an open bar: the rows that say the words are looked for again, and the list stays where it is (it is
    /// the reader's, and the agent may be writing).
    pub(super) fn find_refresh(&mut self, cx: &mut Context<Self>) {
        let Some(told) = self.terminal.read(cx).chat().map(|log| log.told) else { return };
        if self.find.is_open() && told != self.find_told {
            self.find_update(false, cx, |find, rows| find.refresh_rows(rows));
        }
    }

    /// Changes what the find holds, and shows what that comes to: the rows that were opened for the match that is left are shut, those for
    /// the match that comes are opened and the list goes to it, when `scroll` says that the person asked for it.
    pub(super) fn find_update(&mut self, scroll: bool, cx: &mut Context<Self>, change: impl FnOnce(&mut find::Find, &crate::chat::Rows)) {
        let (was, was_asked, was_read) = (self.find.item(), self.find.query().to_string(), self.find.options());
        if let Some(log) = self.terminal.read(cx).chat() {
            self.find.see_rows(&log.items);
            // What the rows leave out, the find leaves out, whatever it was told before: a Thread that is made under `Hide calls` or `Show thinking` has a find that was never told, and so has
            // one whose choice came while it was not caught up (`set_hide_calls`). Said as it is already, these two do nothing.
            self.find.leave_out_thoughts(self.thought_rows == Thoughts::Off, &log.items);
            self.find.leave_out_calls(self.hide_calls, &log.items);
            self.find.told_again(log.history, &log.items);
            change(&mut self.find, &log.items);
            self.find_told = log.told;
        }
        // Rows that are too many to be read in the time of a frame are read in turns (`find_go_on`), and the list goes to the match when they are all read, if a person asked for that.
        let pending = self.find.is_pending();
        let scroll = if pending {
            self.find_scroll |= scroll;
            false
        } else {
            scroll || std::mem::take(&mut self.find_scroll)
        };
        let now = self.find.item();
        self.find_rows(was, now, was_asked != self.find.query() || was_read != self.find.options(), cx);
        if let Some(ix) = now.filter(|_| scroll) {
            self.glide_to(ix, cx);
        }
        if pending {
            self.find_go_on(cx);
        }
        cx.notify();
    }

    /// The next turns of a find that was left unfinished (`Find::is_pending`) are made one after the other, with a moment between them for the frames to be drawn and the keys to be taken.
    fn find_go_on(&mut self, cx: &mut Context<Self>) {
        if self.find_task.is_some() {
            return;
        }
        self.find_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FIND_TURNS_APART).await;
                let more = this
                    .update(cx, |this, cx| {
                        let more = this.find_turn(cx);
                        if !more {
                            this.find_task = None;
                        }
                        more
                    })
                    .unwrap_or(false);
                if !more {
                    break;
                }
            }
        }));
    }

    /// One turn of the find that was left unfinished, over the rows as they are. Whether it goes on: when every row is read, the rows that the match asks for are measured, and the list goes to it if a
    /// person asked for that with the words that were typed.
    fn find_turn(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.find.is_open() || !self.find.is_pending() {
            return false;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return false };
        self.find.go_on_rows(&log.items);
        self.find_told = log.told;
        // The bar has nothing new to show until the last row is read: a turn that is not the last draws nothing, so the frames are for the reader.
        if self.find.is_pending() {
            return true;
        }
        cx.notify();
        let now = self.find.item();
        self.find_rows(None, now, true, cx);
        if let Some(ix) = now.filter(|_| std::mem::take(&mut self.find_scroll)) {
            self.glide_to(ix, cx);
        }
        self.find_scroll = false;
        false
    }

    /// The row of a match is shown whole while it is the one looked at (`found_open`, `found_in_run`): when the match moves from `was` to
    /// `now`, the rows that this changes are measured again, which are those of the line of work that each is in. A match that stays where it
    /// is can be shown to another depth when the words are another (`found_deep`), so its row is measured again too when `asked_again`.
    pub(super) fn find_rows(&mut self, was: Option<usize>, now: Option<usize>, asked_again: bool, cx: &mut Context<Self>) {
        if was == now && !asked_again {
            return;
        }
        let places = if was == now { [now, None] } else { [was, now] };
        for ix in places.into_iter().flatten() {
            let (first, count) = match self.slots.get(ix).map(|slot| slot.shown) {
                Some(Shown::Run(count)) => (ix, count),
                Some(Shown::Inside(first)) => (first, if let Some(Shown::Run(count)) = self.slots.get(first).map(|slot| slot.shown) { count } else { 1 }),
                _ => (ix, 1),
            };
            if let Some(rows) = self.list_rows_range(first, count) {
                self.list.update(cx, |list, cx| {
                    list.remeasure_items(rows, cx);
                });
            }
        }
    }

    /// Whether the disclosure with this key is that of a thought, a tool or a plan that the find looks at: it is open for as long as it is
    /// the match, so that what was found can be seen. A click on it still counts for after the find has gone on.
    pub(super) fn found_open(&self, key: &str) -> bool {
        let number = ["tool-", "thought-", "plan-", "user-"].iter().find_map(|prefix| key.strip_prefix(prefix)).and_then(|number| number.parse::<usize>().ok());
        number.is_some() && number == self.find.item()
    }

    /// Whether the call `tool`, the item `ix`, is the match that the find looks at and only the lines that its card does not show at rest say
    /// the words (`Find::is_deep`; `shown` is how many of the lines it printed the card shows): the way to all of them is open for as long
    /// as it is the match, as the row is (`found_open`), so that what was found can be seen. A press on it still counts for after the find
    /// has gone on.
    pub(super) fn found_deep(&self, ix: usize, tool: &crate::chat::Tool, shown: usize) -> bool {
        self.find.is_open() && self.find.is_deep(ix, tool, shown)
    }

    /// Whether the rows of the run of work that begins at `first` have the match that the find looks at in them.
    pub(super) fn found_in_run(&self, first: usize) -> bool {
        self.find.item().is_some_and(|ix| ix == first || matches!(self.slots.get(ix).map(|slot| slot.shown), Some(Shown::Inside(at)) if at == first))
    }

    /// Types in the bar of the find, as the input method would.
    pub fn find_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.find_field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Whether the three switches stand beside the field of the find, where the bar has room for them, and not in a row of their own under it (b2675). A Thread that no frame has
    /// measured yet is drawn as a wide one is.
    fn switches_beside(&self) -> bool {
        self.thread_width().is_none_or(|width| width >= SWITCHES_BESIDE)
    }

    /// How high the bar of the find is: one row, and a row more where the switches stand under the field.
    fn bar_height(beside: bool) -> f32 {
        if beside { FIND_BAR } else { FIND_BAR + SWITCH_ROW }
    }

    /// How much of the pane's height the bar of the find takes while it is open, in design points: the room under the pane's head, the padding over the bar and its own height (`find_bar`).
    /// Nothing while it is shut. The card is not let to grow over it (`field::most_rows`), as it would cover the bar.
    pub(super) fn find_room(&self) -> f32 {
        if !self.find.is_open() {
            return 0.0;
        }
        self.head_clear + S2 + Self::bar_height(self.switches_beside())
    }

    /// The bar of the find over the list: a search icon, the field, how many rows say the words and which of them is shown, the arrows that go
    /// through them and the way to shut it. Enter and Down go on, Shift and Enter and Up go back, Escape shuts it. It is a row above the list and
    /// not a card over it, as the Pinned chip is, so that it covers no message.
    pub(super) fn find_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.find.is_open() {
            return None;
        }
        let theme = self.theme;
        let count = div()
            .flex_none()
            .px(px(S1))
            .text_size(px(META))
            .text_color(if self.find.nothing_found() { theme.warn } else { dim(theme) })
            // A pattern that does not parse says so where the count stands (`Find::label`), as the Terminal's bar does.
            .child(SharedString::from(self.find.label()));
        type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
        let button = |id: &'static str, icon: &'static str, label: &'static str, key: &'static str, click: ClickHandler| {
            named(
                round_button(id, icon, theme, STRIP)
                    .stop(id)
                    .tooltip(widgets::tip(label, None, Some(key.to_string()), theme))
                    .on_click(click),
                move || id.to_string(),
            )
        };
        // In a Small pane (a Thread of 174 to 253 points) the bar has no room for its sign nor for the two arrows: the field, how many rows say the words and the way
        // to shut it stay (Enter, Shift and Enter, Up and Down go through the matches as they did; `build160_thread_narrow_rest` item 9).
        let small = self.narrow_class() <= narrow::Class::Small;
        let sign = (!small).then(|| glyph(assets::SEARCH, crate::controls::ICON, theme.text_faint));
        let arrows: Vec<_> = if small {
            Vec::new()
        } else {
            vec![
                button("chat-find-prev", assets::CHEVRON_UP, tr!("Previous match"), tr!("Shift Enter"), Box::new(cx.listener(|this, _: &ClickEvent, _, cx| this.find_step(false, cx)))),
                button("chat-find-next", assets::CHEVRON_DOWN, tr!("Next match"), tr!("Enter"), Box::new(cx.listener(|this, _: &ClickEvent, _, cx| this.find_step(true, cx)))),
            ]
        };
        // The three switches that the Terminal's bar has (the kit of the two bars: `Aa`, `ab`, `.*`) stand beside the field where the bar has room for them and in a
        // row of their own under it where it has not (b2675): a Thread of any width has them (`switches_beside`).
        let beside = self.switches_beside();
        let switches = find_kit::strip(Bar::Thread, self.find.options(), theme, |switch| cx.listener(move |this, _: &ClickEvent, window, cx| this.find_switch_pressed(switch, window, cx)));
        let (beside_field, under_field) = if beside { (Some(switches), None) } else { (None, Some(switches)) };
        // The button that empties the field is there while the field has words in it: at the end of the field where the bar is one row, and at the end of the row of the
        // switches where it is two, so that the field keeps the room that it had before the switches came.
        let empty = (!self.find_field.read(cx).text().is_empty())
            .then(|| find_kit::empty_button(Bar::Thread, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.find_empty(window, cx))));
        let (empty_beside, empty_under) = if beside { (empty, None) } else { (None, empty) };
        let line = div()
            .w_full()
            .h(px(FIND_BAR - 2.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S2))
            .children(sign)
            .child(named(div().flex_1().min_w_0().child(self.find_field.clone()), || "chat-find-input".to_string()))
            .children(empty_beside)
            .child(named(count, || "chat-find-count".to_string()))
            .children(beside_field)
            .children(arrows)
            .child(button(
                "chat-find-close",
                assets::CLOSE,
                tr!("Close"),
                tr!("Esc"),
                Box::new(cx.listener(|this, _: &ClickEvent, window, cx| this.close_find(window, cx))),
            ));
        let bar = div()
            .id("chat-find-bar")
            .w_full()
            .max_w(px(column_cap()))
            .h(px(Self::bar_height(beside)))
            .px(px(if small { S2 } else { S3 }))
            .flex()
            .flex_col()
            .shaped(Form::Card)
            .bg(field_ground(theme))
            .border_1()
            .border_color(theme.form_border())
            // Enter and the arrows go through the matches and Escape shuts the bar, as they do in the find of a terminal; the field leaves
            // them to whoever holds it (see `app::field_keys`), and none of them gets on to the chat's own keys while the bar has the keyboard.
            // Option with C, W or R turns a switch, and the letter that it would type is none of the field's.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                if let Some(switch) = find_kit::switch_for(keys) {
                    this.find_switch(switch, cx);
                    cx.stop_propagation();
                    return;
                }
                match keys.key.as_str() {
                    "escape" => this.close_find(window, cx),
                    "enter" => this.find_step(!keys.modifiers.shift, cx),
                    "down" => this.find_step(true, cx),
                    "up" => this.find_step(false, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(line)
            .children(under_field.map(|switches| div().w_full().h(px(SWITCH_ROW)).flex_none().flex().items_center().justify_between().child(switches).children(empty_under)));
        // Above the list, a row of its own like that of the Env chip: it covers no message. It begins under the pane's head where that lies over the Thread's top (`head_clear`), so the head
        // does not stand over the bar or its words (his A1396, the head over the find).
        Some(
            div()
                .flex_none()
                .w_full()
                .flex()
                .justify_center()
                .px(px(self.column_margin()))
                .pt(px(self.head_clear + S2))
                .child(named(bar, || "chat-find-bar".to_string()))
                .into_any_element(),
        )
    }

    /// A message that waits for its turn is taken back out of the queue: it is not told to the agent. `at` is its place among
    /// those that wait; the words go with it, for the one that was meant to be taken if the queue has moved since.
    pub(crate) fn unqueue(&mut self, at: usize, text: String, cx: &mut Context<Self>) -> bool {
        // The messages that wait for the agent to come up are the window's own, after the engine's: they are taken back here (`held`).
        if let Some(first) = self.first_held(cx)
            && at >= first
        {
            return self.unhold(at - first, &text, cx);
        }
        if !self.tell(&chat::Input::Unqueue { at, text }, cx) {
            return false;
        }
        self.terminal.update(cx, |terminal, cx| {
            terminal.chat_spent(chat::ChatLog::UNQUEUE_TAG + at, cx);
        });
        self.sync(cx);
        cx.notify();
        true
    }

    /// Reorders a queued message (`from` -> `to` among waiting messages).
    pub(crate) fn queue_move(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(first) = self.first_held(cx)
            && (from >= first || to >= first)
        {
            self.hold_move(from, to, first, cx);
            return;
        }
        // The optimistic swap below has twelve bits per position. A
        // truncated move would reorder a different pair on this pane.
        if from == to || from.max(to) >= 0x1000 {
            return;
        }
        // The words of the line that moves go with the places (b4841): the queue may move on the way, and the program finds the line by them.
        let text = self.terminal.read(cx).chat().and_then(|log| {
            log.items.iter().filter_map(|item| if let Item::User { text, queued: true, .. } = item { Some(text.clone()) } else { None }).nth(from)
        });
        if text.is_none() || to >= self.terminal.read(cx).chat().map_or(0, super::held::engine_waiting) {
            return;
        }
        if !self.tell(&chat::Input::QueueMove { from, to, text }, cx) {
            return;
        }
        let packed = chat::ChatLog::QUEUE_SWAP_TAG + ((from & 0xfff) << 12) + (to & 0xfff);
        self.terminal.update(cx, |terminal, cx| {
            terminal.chat_spent(packed, cx);
        });
        self.sync(cx);
        cx.notify();
    }

    /// Pulls a queued message (`place` among waiting messages) back into the composer for editing. The field is then a session (`edit_session`): a banner says what is being changed and
    /// its Cancel puts the message back where it stood. One session at a time: while one lasts, the press only gives the field the keyboard.
    pub(crate) fn queue_edit(&mut self, place: usize, text: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit_session.is_some() {
            self.focus.focus(window, cx);
            return;
        }
        // What stands in the field and where the message stood are read before it is taken out: the queue is shorter after, and the field is the message's.
        let held_at = self.first_held(cx).and_then(|first| place.checked_sub(first));
        if !self.still_waits_at(place, &text, &files, cx) {
            return;
        }
        let owner = held_at.and_then(|at| self.held.get(at + self.rows_among_held(cx)))
            .map_or_else(|| self.who_now(cx), |row| row.owner.clone());
        // A combination of messages is taken back with the name that the program gave it, so that it comes back as what it was made of if its words are not changed (`edit_session::Subject`).
        let was = if held_at.is_some() { 0 } else { self.queue_names(cx).get(place).cloned().flatten().filter(|fact| fact.parts >= 2).map_or(0, |fact| fact.id) };
        let (draft, draft_files) = (self.composer.read(cx).value().to_string(), self.attached());
        // Keep the previous crash copy until the editor holds the whole row.
        if let Some(at) = held_at {
            let index = at + self.rows_among_held(cx);
            self.held.remove(index);
        } else if !self.unqueue(place, text.clone(), cx) {
            return;
        }
        // What stood in the field is held apart for as long as the session lasts (`edit_apart`): the field has the words and the files of the message and nothing of the draft, so that what it holds
        // is what is told when the message is sent, and the draft is in the field again afterwards.
        let apart = self.take_apart(cx);
        self.edit_session = Some(edit_session::Session {
            subject: edit_session::Subject::Message { owner, place, held: held_at, words: text.clone(), files: files.clone(), was },
            draft,
            draft_files,
            apart: Some(apart),
        });
        // The words are put in as a new start, not as an edit of the draft's words: Undo in this field has nothing of the draft to bring back into the message. The pictures that stood in them
        // come back as chips in their places (`inline_media::back_to_draft`).
        let back = crate::inline_media::back_to_draft(&text, &files);
        self.composer.update(cx, |input, cx| {
            input.set_value(prompt_chips::restored(&back.text, &placing::chips_of(&back.places)), window, cx);
            input.set_cursor_position(end_of(&back.text), window, cx);
        });
        self.empty = back.text.trim().is_empty();
        self.attach(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
        // A failed attach must stay visible and block a text-only send.
        // Commit the new field together with the displaced draft.
        for path in files {
            self.keep_missing(path);
        }
        self.draft_edited = true;
        self.draft_save_now(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// "Send now" on the message that waits at `place` among those that wait: the program asks the agent to stop what it is doing and
    /// says this message first (`Engine::send_now`), or, where the choice `queue_send_now` is `steer`, puts it into the turn where the agent takes a message in; the others stay
    /// queued, in their order. The window moves nothing itself: it is told of each move, as of everything else that goes on in the program.
    pub(crate) fn queue_send_now(&mut self, place: usize, text: String, cx: &mut Context<Self>) {
        if !self.terminal.read(cx).chat().is_some_and(|log| {
            log.items.iter().filter_map(|item| match item {
                Item::User { queued: true, text, .. } => Some(text),
                _ => None,
            }).nth(place) == Some(&text)
        }) {
            return;
        }
        self.budget_look_again(cx);
        if !self.tell(&send_ways::queue_send_input(self.queue_send, place, text), cx) {
            return;
        }
        self.sync(cx);
        cx.notify();
    }

    /// "Send now" from the menu of the message at row `ix`, when it is one that waits.
    pub(super) fn send_now_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(Item::User { text, queued: true, .. }) = log.items.get(ix) else { return };
        let (place, text) = (log.queue_place(ix), text.clone());
        self.queue_send_now(place, text, cx);
    }
}
