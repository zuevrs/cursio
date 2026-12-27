use super::*;
use crate::reasons::{Reason, Spot};
use std::cell::Cell;

thread_local! {
    /// Whether the press of the left button that is down now began away from the box that edits a message: its release away from the box is what leaves the box
    /// (`ChatView::edit_left_by_a_press`), and a drag that began in the box's own words and ends outside it is the selection of words and leaves nothing. A window is
    /// one thread, so one flag is enough; it is put down by every box that opens and every box that closes.
    static PRESS_BEGAN_AWAY: Cell<bool> = const { Cell::new(false) };
}

/// The press of the left button that has just gone down began away from the box that edits a message (`away`), or inside it (the box says it when it is drawn: `edit_row`).
pub(super) fn press_began_away(away: bool) {
    PRESS_BEGAN_AWAY.with(|began| began.set(away));
}

/// Why `Edit the nearest message` found no message to open: the agent is at work or a question waits (the arrow back under a message is not offered then either), or none of the person's
/// messages can be taken back.
pub(super) fn why_none_can_be_edited(busy: bool) -> Reason {
    if busy { Reason::EditNeedsIdleAgent } else { Reason::NothingToEdit }
}

impl ChatView {
    // ---- what is done with a message (see `chat_msgs`) ----

    /// The message at `ix` goes to the clipboard as the words it shows, and its button says so for a moment.
    pub(super) fn copy_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.copy_message_as(ix, chat_msgs::CopyForm::Words, cx);
    }

    /// The message at `ix` goes to the clipboard in `form`: the words it shows (every Copy) or the Markdown it was written in (the second line of its menu, for what the agent said). The button
    /// under it says so for a moment either way.
    pub(super) fn copy_message_as(&mut self, ix: usize, form: chat_msgs::CopyForm, cx: &mut Context<Self>) {
        let Some(item) = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)) else { return };
        // What has not come into view is not copied: the answer that is being written comes into view by steps (see `reveal`).
        let shown = match (item, self.said_blocks.cut()) {
            (Item::Said(text), Some((paced, bytes))) if paced == ix && bytes < text.len() && text.is_char_boundary(bytes) => {
                Some(Item::Said(text[..bytes].to_string()))
            }
            _ => None,
        };
        let Some(text) = chat_msgs::copy_in(shown.as_ref().unwrap_or(item), form) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some((ix, widgets::now()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            this.update(cx, |this, cx| {
                if this.copied.is_some_and(|(_, since)| widgets::now().saturating_duration_since(since) >= COPIED) {
                    this.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The conversation goes on in a session of its own, seeded up to turn `ix`.
    pub(super) fn fork_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::ForkFrom(ix));
    }

    /// Computes how many items to keep in the transcript when reverting or forking at item `ix`.
    /// For a user message (`Item::User`), `Go back to here` rolls back that user turn and all subsequent turns (putting the user's
    /// words back into the composer), whereas for an assistant message (`Item::Said`), it keeps up to the end of that assistant turn.
    pub(crate) fn turn_keep_for_revert(items: &[Item], ix: usize) -> usize {
        if matches!(items.get(ix), Some(Item::User { .. })) {
            return ix;
        }
        Self::turn_end_after(items, ix)
    }

    /// Computes the exclusive end index of the turn containing `ix` (including its `Footer` and `Checkpoint` if present).
    pub(crate) fn turn_end_after(items: &[Item], ix: usize) -> usize {
        if ix >= items.len() {
            return items.len();
        }
        for (at, item) in items.iter().enumerate().skip(ix + 1) {
            if matches!(item, Item::User { .. }) {
                return at;
            }
        }
        items.len()
    }

    /// Rolls back both the conversation transcript to turn `ix` and the working tree checkpoint (or file patches) for the reverted turns.
    /// If dirty files on disk would conflict with a checkpoint, displays a confirmation pill first (`revert-confirm-{ix}`). It is two
    /// halves with his words between them: the files (`revert_files_then`, which goes on with the rest when they are back), his words into the field, and the cut of the list (`cut_to`).
    /// The edit box (`edit_send`) takes the same two halves and says its own words after them instead.
    pub(crate) fn revert_to_here(&mut self, ix: usize, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.read(cx).chat().is_some_and(|log| !log.over && (log.working.is_some() || log.asked().is_some())) {
            if self.local {
                // Nothing is cut here: the window answers that the agent is at work, and the queue stays where it is.
                cx.emit(ChatEvent::RestartFrom { keep: ix, say: None, waiting: Vec::new() });
            }
            return;
        }
        // Refused before anything is changed where the Thread cannot be taken back: the files are not put back, the list is not cut and the field keeps its words (`back_refused`).
        if self.back_refused(ix, cx) {
            return;
        }
        // What he said is read before anything is changed: the cut takes it from the list.
        let user_restore = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
        self.revert_files_then(ix, force_overwrite, window, cx, move |this, keep, files_stay, window, cx| {
            this.editing = None;
            this.picture_places.forget_edit();
            if let Some((text, files)) = user_restore {
                this.prior_draft = Some(this.draft(cx));
                // A picture whose file went since the message was said is not attached (`attach` would only say it is not there): it comes back as the card of a file that is not there, in the place that it
                // had among the files, and the message does not go while it stands (`draft_missing`).
                let gone = if this.local { placing::pictures_not_there(&files) } else { Vec::new() };
                let from = this.files.len();
                this.attach(&files.iter().filter(|path| !gone.contains(*path)).map(PathBuf::from).collect::<Vec<_>>(), cx);
                this.keep_gone_pictures(&files, &gone, from);
                // The pictures that stood in his words come back as chips where they stood (`back_to_draft`, as the arrow of a message that waits has it), so that taking one off or moving a paragraph
                // counts them where they are when it is said again, and not as the labels of a message that was said once. The words come in as an edit of the draft that was there, which Undo gives back,
                // and the chips are written into them after (`write_chips_over`).
                let back = crate::inline_media::back_to_draft(&text, &files);
                this.composer.update(cx, |input, cx| {
                    input.replace_all(back.text.clone(), window, cx);
                    input.set_cursor_position(end_of(&back.text), window, cx);
                });
                this.write_chips_over(&placing::chips_of(&back.places), window, cx);
                this.empty = back.text.trim().is_empty();
            }
            // What waits in the queue goes with the cut, and is told with the restart: the Thread that takes the pane's place gives it back in its field.
            let waiting = this.waiting_from(keep, cx);
            this.cut_to(keep, cx);
            if this.local {
                cx.emit(ChatEvent::RestartFrom { keep, say: None, waiting });
            } else if this.terminal.read(cx).send_chat(&chat::Input::Truncate { keep }) && files_stay {
                this.say_files_stay(cx);
            }
        });
    }

    /// A Thread on another computer takes its conversation back without the files of the turns it cuts: they are there, and files are put back only where they are on this
    /// computer (`Undo` is not offered for them, and `reject_hunk` says so in these words). So the Thread says that they stand as the turns left them. The program keeps the line with the
    /// conversation, after the cut that it makes of its own: a note that the window put in after its own cut is a row that the program's cut takes away again, and a window that is opened later
    /// would not have it.
    fn say_files_stay(&mut self, cx: &mut Context<Self>) {
        let words = tr!("Nothing was restored: the files of this Thread are on another computer");
        self.tell(&chat::Input::Note { text: words.to_string() }, cx);
    }

    /// The first half of taking the conversation back to the message at `ix`: the files of the turns that are cut go back to how they were
    /// before it (from the checkpoints of the turns; where there are none, from the hunks of what the agent edited), on this computer. Then `then` is
    /// given the place where the list is cut (`keep`) once the files are done, and whether files of the turns that are cut stay as they were left because they are on another
    /// computer (`files_stay`), and the questions are let go of. Where checkpoints are read, git is asked and
    /// the files are written off the window's thread (b4843: a second press meanwhile does nothing, and `then` comes when they are done); where there are
    /// none the files are the window's own few and `then` follows at once. Where dirty files would be overwritten and `force_overwrite` is not said,
    /// nothing is changed and the pill that asks is shown instead; where the files could not be put back, the conversation is left as it is and the
    /// chat says why (b4842). Nothing follows where a question was put, or where there is no conversation.
    pub(super) fn revert_files_then(
        &mut self,
        ix: usize,
        force_overwrite: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, usize, bool, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.reverting {
            return;
        }
        let Some((cwd, keep, checkpoints, patch_hunks)) = self.terminal.read(cx).chat().map(|log| {
            // The folder the agent works in as a path of the disk (`ChatLog::folder`: it SAYS `~/proj`, which as a path is a relative one and put the files of a
            // revert in a place that is not the Thread's), else the pane's own.
            let cwd = log.folder().or_else(|| self.terminal.read(cx).cwd.clone()).unwrap_or_default();
            let keep = Self::turn_keep_for_revert(&log.items, ix);
            // The checkpoints in the reverted range `keep..` (or at the turn of `ix` if `keep == log.items.len()`): the preview of the
            // revert (`begin_revert`) asks for the same ones.
            let checkpoints = crate::chat_checkpoint::turns_to_undo(&log.items, keep);
            let mut patch_hunks = Vec::new();
            for (at, item) in log.items.iter().enumerate().skip(crate::chat_checkpoint::undo_from(&log.items, keep)) {
                if let Item::Tool(tool) = item {
                    let id = if tool.id.is_empty() { at.to_string() } else { tool.id.clone() };
                    let (_, said) = chat_tools::words(tool, tool.state);
                    let fallback = (!said.is_empty()).then_some(said);
                    for hunk in chat_tools::hunks_in(log, tool) {
                        // The agent's own files (its plan) are not the person's and are not put back with his.
                        if self.hunk_state(&id, hunk.index) != chat_tools::HunkState::Rejected && !chat_tools::hunk_is_agents_own(&cwd, fallback.as_deref(), &hunk) {
                            patch_hunks.push((fallback.clone(), hunk));
                        }
                    }
                }
            }
            (cwd, keep, checkpoints, patch_hunks)
        }) else {
            return;
        };

        if self.local && !checkpoints.is_empty() {
            self.reverting = true;
            cx.spawn_in(window, async move |this, cx| {
                let done = cx.background_executor().spawn(async move { put_back_turns(&checkpoints, force_overwrite) }).await;
                this.update_in(cx, |this, window, cx| {
                    this.reverting = false;
                    match done {
                        Ok(()) => {
                            this.revert_confirm = None;
                            this.revert_ask = None;
                            then(this, keep, false, window, cx);
                        }
                        Err(Stopped::Changed(conflicts)) => {
                            this.revert_confirm = Some((ix, keep, conflicts));
                            cx.notify();
                        }
                        Err(Stopped::Failed(why)) => {
                            let words = tr_f!("The files were not restored: {why}", why = why);
                            this.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                        }
                    }
                })
                .ok();
            })
            .detach();
            return;
        }
        if self.local && !patch_hunks.is_empty() {
            let any_exists = patch_hunks.iter().any(|(fallback, hunk)| {
                // A file that the turn deleted is not there, and is made again from the lines that were taken out of it (`chat_tools::takes_a_file_away`).
                if chat_tools::takes_a_file_away(hunk) {
                    return true;
                }
                hunk.path.as_deref().or(fallback.as_deref()).is_some_and(|raw| {
                    let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
                    let direct = Path::new(cleaned);
                    // A share or a device of Windows is not asked about (the disk would be the network): the undo refuses it in its own words.
                    if direct.is_absolute() { crate::os_fs::is_far_from(direct, Some(cwd.as_path())) || direct.exists() } else { cwd.join(direct).exists() }
                })
            });
            if any_exists {
                if !force_overwrite {
                    if let Err(err) = chat_tools::revert_turn_hunks(&cwd, &patch_hunks) {
                        self.revert_confirm = Some((ix, keep, vec![crate::chat_checkpoint::thread_back_note(&err)]));
                        cx.notify();
                        return;
                    }
                } else {
                    let _ = chat_tools::revert_nonconflicting_turn_hunks(&cwd, &patch_hunks);
                }
            }
        }

        // The files of a Thread on another computer are not here to be put back: `then` is told that those of the turns it cuts stay (`say_files_stay`).
        let files_stay = !self.local && (!checkpoints.is_empty() || !patch_hunks.is_empty());
        self.revert_confirm = None;
        self.revert_ask = None;
        then(self, keep, files_stay, window, cx);
    }

    /// What is carried over when the pane's chat session is replaced in-place (`switch_agent_in_pane` / `restart_pane_from`).
    /// What waits for the agent to come up (`held`) goes on too: a Thread that did not open and is tried again, or is switched, tells those
    /// messages to the agent that does come up. So does the draft that was put aside with Control-S (`draft_stash`): a copy of the slot, which stays in this Thread
    /// until it is let go of, so that a start that does not come loses nothing.
    pub(crate) fn carry_over(&self, cx: &App) -> (String, Option<String>, Vec<PathBuf>, Recall, Vec<held::Held>, draft_stash::PutAside) {
        // The chips of the words go in the copy of the recall, which is what the Thread that takes the place is given besides the words: a picture that stands in them stands there again.
        let mut recall = self.recall.clone();
        recall.carried = prompt_chips::kept(self.composer.read(cx).tokens(), 0);
        (
            self.draft(cx),
            self.prior_draft.clone(),
            self.files.iter().map(|f| PathBuf::from(&f.path)).collect(),
            recall,
            self.held.clone(),
            draft_stash::PutAside(self.stash.clone(), Some(self.composer.read(cx).selected_range())),
        )
    }

    pub(crate) fn restore_after_restart(
        &mut self,
        carry: (String, Option<String>, Vec<PathBuf>, Recall, Vec<held::Held>, draft_stash::PutAside),
        prelude: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (draft, prior_draft, files, mut recall, held, put_aside) = carry;
        let chips = std::mem::take(&mut recall.carried);
        self.held = held;
        // The draft that was put aside in the Thread that went stays aside in this one, as it was: it is set, not joined, so that the Thread that is given its own copy back (`carry_over` read from itself) has it once.
        // The messages that waited come after it (`take_back_waiting`), and what the field has no room for goes after those (`attach_what_fits`).
        let had_slot = put_aside.0.is_some();
        if had_slot {
            self.stash = put_aside.0;
        }
        self.restarting = true;
        self.restart_prelude = prelude;
        self.prior_draft = prior_draft.clone();
        self.draft_edited = true;
        self.recall = recall;
        if !files.is_empty() {
            // A picture whose file is not there (the card of one, in the Thread that went; a message that was taken back whose file went since) goes on as the card of a file that is not there, in its place
            // among the files, and its chip is written below: `attach` would only say that it is not there, and the chip would be left with no file.
            let paths: Vec<String> = files.iter().map(|file| file.to_string_lossy().into_owned()).collect();
            let gone = if self.local { placing::pictures_not_there(&paths) } else { Vec::new() };
            let here: Vec<PathBuf> = files.iter().zip(&paths).filter(|(_, path)| !gone.contains(*path)).map(|(file, _)| file.clone()).collect();
            let from = self.files.len();
            self.attach(&here, cx);
            // The new agent may refuse a file the previous one accepted.
            // Retain every unclaimed path, including non-image attachments.
            if self.local {
                self.keep_gone_pictures(&paths, &paths, from);
            }
        }
        let on_top_of_prior = prior_draft.is_some();
        self.composer.update(cx, |input, cx| {
            if let Some(prior) = prior_draft {
                input.set_value(prior, window, cx);
                input.replace_all(draft.clone(), window, cx);
            } else {
                input.set_value(prompt_chips::restored(&draft, &chips), window, cx);
            }
            input.set_cursor_position(end_of(&draft), window, cx);
        });
        // Words that came in over the draft that was put aside (an arrow of a message took them back) are an edit that Undo gives the old draft back from: their chips are written into them after.
        if on_top_of_prior {
            self.write_chips_over(&chips, window, cx);
        }
        // A caller can substitute another draft during handoff. Only
        // restore byte offsets that are valid in the resulting field.
        if let Some(selected) = put_aside.1
            && self.composer.read(cx).value().get(selected.clone()).is_some()
        {
            self.composer.update(cx, |input, cx| input.set_selected_range(selected, cx));
        }
        self.empty = draft.trim().is_empty();
        self.sync(cx);
        // The pane that put this Thread back has let go of the saved draft of the one before it, and an empty field makes no change that would save the slot: it is saved now, so that a window that
        // ends before the next key does not lose what was put aside.
        if had_slot {
            self.draft_save_now(cx);
        }
        // The window is being updated when a Thread is put back (`Workspace::replace_chat_in_pane`), and what the field says of whom the Thread is with is read from that window
        // (`addressee`), which cannot be read while it is updated: the field is told as soon as that update is over, and every frame tells it again.
        cx.defer_in(window, |this, window, cx| this.address(window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The messages that wait for their turn from the row `keep` on, as the words and the files of each in the order they were sent: what a cut of the list at `keep` takes off the
    /// queue. They stand after every turn, so a cut at a message takes all of them. Read before the cut (`cut_to`), which is what makes them unreadable: the Thread that takes the pane's place
    /// gets them in `ChatEvent::RestartFrom` and gives them back in its field.
    fn waiting_from(&self, keep: usize, cx: &App) -> Vec<(String, Vec<String>)> {
        let Some(log) = self.terminal.read(cx).chat() else { return Vec::new() };
        log.items
            .iter()
            .skip(keep)
            .filter_map(|item| match item {
                Item::User { text, queued: true, files } => Some((text.clone(), files.clone())),
                _ => None,
            })
            .collect()
    }

    /// The second half: the list is cut before the item `keep` in the window at once, as the program is told to cut its own (the
    /// `Truncate` that says so is sent by whoever calls this, which knows what to do when it cannot be: the arrow goes on, the box stops).
    pub(super) fn cut_to(&mut self, keep: usize, cx: &mut Context<Self>) {
        self.kept_turns.retain(|&t, _| t < keep);
        self.edit_drafts.retain(|&at, _| at < keep);
        if let Some(log) = self.terminal.read(cx).chat() {
            super::view_hunks::marks_before(&mut self.hunk_states, &log.items, keep);
        }
        self.tool_calls = super::tools_list::Tally::default();
        self.terminal.update(cx, |terminal, cx| {
            terminal.chat_spent(chat::ChatLog::TRUNCATE_TAG + keep, cx);
        });
        self.draft_save_now(cx);
        self.sync(cx);
        cx.notify();
    }

    /// The arrow under the message at `ix` ("Go back to here") was clicked. Where the files of the turns that taking the conversation back to it would undo were
    /// kept (they have a checkpoint), git is asked what putting them back would change, and the answer is a question under the message
    /// (`revert_bar`): nothing is taken back until it is confirmed. Where nothing was kept, there is nothing to tell, and the conversation is
    /// taken back at once, as it always was.
    pub(crate) fn begin_revert(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        // A question about files is no use where the Thread cannot go back at all.
        if self.back_refused(ix, cx) {
            return;
        }
        // Nor where it is at work: the arrow under a message is not offered then, but the pinned card's is drawn, and what it gets is the window's answer at once (`revert_to_here`).
        let at_work = self.terminal.read(cx).chat().is_some_and(|log| !log.over && (log.working.is_some() || log.asked().is_some()));
        let turns = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| crate::chat_checkpoint::turns_to_undo(&log.items, Self::turn_keep_for_revert(&log.items, ix)))
            .unwrap_or_default();
        if !self.local || turns.is_empty() || at_work {
            self.revert_to_here(ix, false, window, cx);
            return;
        }
        // A box that was open for another message is let go of: the conversation is about to go back.
        self.close_edit(None, cx);
        self.ask_files(ix, Then::Revert, turns, cx);
    }

    /// The question about the files under the message at `ix` (`revert_bar`): git is asked in the background what putting the files of
    /// `turns` back would change, and the bar says it when it has. `then` is what answering it goes on to do.
    pub(super) fn ask_files(&mut self, ix: usize, then: Then, turns: Vec<crate::chat_checkpoint::Turn>, cx: &mut Context<Self>) {
        self.revert_asks += 1;
        let id = self.revert_asks;
        self.revert_confirm = None;
        self.revert_ask = Some(RevertAsk { ix, id, preview: Preview::Reading, then });
        cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { crate::chat_checkpoint::preview_turns(&turns) }).await;
            this.update(cx, |this, cx| this.revert_read(id, said, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    /// Git has said what a revert would change, for the question that was asked as `id`; a question that was let go of since is not told.
    pub(super) fn revert_read(&mut self, id: u64, said: Result<Vec<(String, usize, usize)>, String>, cx: &mut Context<Self>) {
        let Some(ask) = self.revert_ask.as_mut().filter(|ask| ask.id == id) else { return };
        ask.preview = match said {
            Ok(files) => Preview::Ready(files),
            Err(why) => Preview::Failed(why),
        };
        cx.notify();
    }

    /// "Undo", on the question under the message: the conversation goes back to the message that was asked about, and its files with it (`revert_to_here` asks once
    /// more about the files that were changed since the turns ended). There is nothing to confirm until git has said what would change.
    pub(super) fn confirm_revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.revert_ask.as_ref().is_some_and(|ask| ask.preview != Preview::Reading) {
            return;
        }
        if let Some(ask) = self.revert_ask.take() {
            match ask.then {
                Then::Revert => self.revert_to_here(ask.ix, false, window, cx),
                Then::Send => self.edit_answer(ask.ix, true, false, window, cx),
            }
        }
    }

    /// "Keep files and send", the second button of the question under the edit box: the files stay as they are, and the words are said from
    /// where the message stood. It needs nothing that git says.
    pub(super) fn keep_files_and_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ask) = self.revert_ask.take_if(|ask| ask.then == Then::Send) {
            self.edit_answer(ask.ix, false, false, window, cx);
        }
    }

    /// "Cancel": the question is let go of, and nothing is taken back.
    pub(super) fn cancel_revert(&mut self, cx: &mut Context<Self>) {
        if self.revert_ask.take().is_some() {
            cx.notify();
        }
    }

    // ---- his message, edited where it stands (see `edit_box`) ----

    pub(super) fn sync_open_edit_draft(&mut self, cx: &App) {
        let Some(edit) = &self.editing else { return };
        let ix = edit.ix;
        let words = edit.field.read(cx).value().to_string();
        let files = edit.files.clone();
        let orig = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
        let unchanged = orig.is_some_and(|(orig_text, orig_files)| words == orig_text && files == orig_files);
        if (words.trim().is_empty() && files.is_empty()) || unchanged {
            self.edit_drafts.remove(&ix);
        } else {
            self.edit_drafts.insert(ix, crate::scrollsave::SavedEdit { ix, text: words, files });
        }
    }

    /// A press on his message that can be edited: its box becomes the box that edits it, with its words and its files, the keyboard in it and
    /// the caret at the end of the words. One at a time: another that was open is let go of first. Whether a box was opened.
    pub(crate) fn open_edit(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.editing.as_ref().is_some_and(|edit| edit.ix == ix) {
            return false;
        }
        let said = self
            .terminal
            .read(cx)
            .chat()
            .filter(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))))
            .and_then(|log| log.said_at(ix));
        let Some((orig_text, orig_files)) = said else { return false };
        self.close_edit(None, cx);
        let (text, files) = match self.edit_drafts.get(&ix) {
            Some(saved) => (saved.text.clone(), saved.files.clone()),
            None => (orig_text, orig_files),
        };
        // A question about taking some message back is not this box's: it goes.
        self.revert_ask = None;
        self.revert_confirm = None;
        // The text area is the field's kind, built as the field is (see `new`) but of its own: it grows with its words up to the most rows and
        // scrolls inside after them, and Return sends.
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, edit_box::MOST_ROWS).submit_on_enter(true));
        field.update(cx, |input, cx| {
            input.set_value(text.clone(), window, cx);
            input.set_cursor_position(end_of(&text), window, cx);
        });
        let listening = cx.subscribe_in(&field, window, |this, field, event: &InputEvent, window, cx| match event {
            // Return sends; Shift and Return begin another line. Where the settings say that Command and Return sends, Return begins a line
            // here as it does in the field under the conversation (`send_ways`).
            InputEvent::PressEnter { shift: false, secondary } => {
                if !*secondary && this.send_choice().with == crate::config::SendWith::CommandReturn {
                    field.update(cx, |input, cx| input.replace("\n", window, cx));
                } else {
                    this.send_edit(window, cx)
                }
            }
            InputEvent::Change => this.edit_changed(cx),
            _ => {}
        });
        field.update(cx, |input, cx| input.focus(window, cx));
        press_began_away(false);
        self.editing = Some(Edit { ix, field, files, keyed: false, _listening: listening });
        if self.edit_drafts.contains_key(&ix) {
            self.draft_save_now(cx);
        }
        self.remeasure_message(ix, cx);
        cx.notify();
        true
    }

    /// `Edit the nearest message` (Shift-Command-I, Control-Alt-M on a PC; the key Cursor has for it, b3594): the message of the person that stands at the top of what is in sight
    /// is opened as the box that edits it, and where none of their words is in sight (an answer fills the list) it is the message that answer belongs to, and the list is taken to it first
    /// (`prompt_walk::nearest`). A box that is open already is the person's: the key opens no other. Whether a box was opened.
    pub(crate) fn edit_nearest(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.editing.is_some() {
            return false;
        }
        let picked = {
            let (index, here) = (self.prompts(cx), self.here(cx));
            let Some(log) = self.terminal.read(cx).chat() else { return false };
            let now = chat_msgs::Now::of(log);
            prompt_walk::nearest(&index, &here, |item| log.items.get(item).is_some_and(|row| edit_box::editable(row, &now)))
        };
        let Some((item, in_sight)) = picked else {
            let busy = self.terminal.read(cx).chat().is_some_and(|log| chat_msgs::Now::of(log).busy);
            self.quiet_once(why_none_can_be_edited(busy).at(Spot::Note), cx);
            return false;
        };
        if !in_sight {
            self.go_to_message(item, cx);
        }
        self.open_edit(item, window, cx)
    }

    /// The last message of the person that can be edited where it stands now (`edit_box::editable`, the condition of the arrow back under it): none where the agent is down or at work,
    /// or where nothing was said that can be taken back. A message that a line stands for (the words of a spoken call, `call_fold.rs`) has no row to open a box in, so it is not one of them.
    pub(super) fn last_editable(&self, cx: &App) -> Option<usize> {
        let log = self.terminal.read(cx).chat()?;
        let now = chat_msgs::Now::of(log);
        log.items.iter().enumerate().rposition(|(at, item)| self.talk.binary_search(&at).is_err() && edit_box::editable(item, &now))
    }

    /// Escape twice on the empty field of a Thread whose agent has no window of its own to go back with (the double Escape of Claude Code and of Cursor): the last message of the
    /// person is opened as the box that edits it, and the list is taken to it first where it is not in sight. Whether a box was opened: the key is taken only then.
    pub(super) fn open_edit_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.last_editable(cx) else { return false };
        let in_sight = {
            let here = self.here(cx);
            here.rows.iter().any(|&(row, _, bottom)| row == ix && bottom > here.landing)
        };
        if !in_sight {
            self.go_to_message(ix, cx);
        }
        self.open_edit(ix, window, cx)
    }

    /// The box lets go of its message, which is shown as it was said; if its words were changed (and not emptied on purpose),
    /// they stay as that message's edit draft for when it is edited again. Where a window is at hand the keyboard goes back to
    /// the field under the conversation.
    pub(super) fn close_edit(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.sync_open_edit_draft(cx);
        press_began_away(false);
        let Some(edit) = self.editing.take() else { return };
        self.picture_places.forget_edit();
        self.draft_save_now(cx);
        if self.revert_ask.as_ref().is_some_and(|ask| ask.ix == edit.ix && ask.then == Then::Send) {
            self.revert_ask = None;
        }
        if self.revert_confirm.as_ref().is_some_and(|(at, _, _)| *at == edit.ix) {
            self.revert_confirm = None;
        }
        self.remeasure_message(edit.ix, cx);
        if let Some(window) = window {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The row of the message at `ix` is measured again: what it shows changed its height (a box opened, grew with its words, or went).
    pub(super) fn remeasure_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(rows) = self.list_rows_of(ix) {
            self.list.update(cx, |list, cx| list.remeasure_items(rows, cx));
        }
    }

    /// The words in the box changed: it is as high as they are now, and Send is lit or muted by whether anything is left to say.
    pub(super) fn edit_changed(&mut self, cx: &mut Context<Self>) {
        // The words that the box's Undo or Redo brought back are those of an x on a picture: its file goes with them (`edit_files_follow`).
        self.edit_files_follow(cx);
        self.sync_open_edit_draft(cx);
        self.draft_touch(cx);
        if let Some(ix) = self.editing.as_ref().map(|edit| edit.ix) {
            self.remeasure_message(ix, cx);
        }
        cx.notify();
    }

    /// A file is taken off the message in the box (the `x` of its chip): it does not go along when the words are said again.
    pub(super) fn edit_drop(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.as_mut().filter(|edit| at < edit.files.len()) else { return };
        let before = edit.files.len();
        let path = edit.files.remove(at);
        let ix = edit.ix;
        // The words of the message name its files by number (`inline_media`): the label of the file that went goes out of them, and the labels after it count one less.
        self.edit_unlabel(ix, before, at, path, cx);
        self.sync_open_edit_draft(cx);
        self.draft_save_now(cx);
        self.remeasure_message(ix, cx);
        cx.notify();
    }

    /// Whether the words and the files in the box are as that message was said: nothing in it was changed. A box that is not open is not unchanged.
    pub(super) fn edit_is_unchanged(&self, cx: &App) -> bool {
        let Some(edit) = &self.editing else { return false };
        let words = edit.field.read(cx).value().to_string();
        self.terminal.read(cx).chat().and_then(|log| log.said_at(edit.ix)).is_some_and(|(orig_text, orig_files)| words == orig_text && edit.files == orig_files)
    }

    /// A press that began away from the box that edits a message was let go away from it. The box has no Cancel (his A1037b), so a press away is how it is left with the
    /// pointer: where its words and its files are as the message was said, the box is let go of; where they were changed it stays, for a stray press must not take what was
    /// written out of sight (Escape closes it either way, and what was changed stays as that message's edit draft). It does nothing for a press that began in the box (a drag
    /// along its words that ends outside it is a selection), for a press on the menu of the model's chip (the menu is the box's own), nor while the question about the files
    /// stands under the box (its buttons are the answer). Where the keyboard was in the box's words it goes back to the field under the conversation, as Escape does; a press
    /// that took it elsewhere is not undone.
    pub(super) fn edit_left_by_a_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !PRESS_BEGAN_AWAY.with(|began| began.replace(false)) {
            return;
        }
        let Some(ix) = self.editing.as_ref().map(|edit| edit.ix) else { return };
        let asked = self.revert_ask.as_ref().is_some_and(|ask| ask.ix == ix) || self.revert_confirm.as_ref().is_some_and(|(at, _, _)| *at == ix);
        if self.placing.menu || asked || !self.edit_is_unchanged(cx) {
            return;
        }
        let in_words = self.editing.as_ref().is_some_and(|edit| gpui_kit::Focusable::focus_handle(&edit.field, cx).is_focused(window));
        self.close_edit(in_words.then_some(window), cx);
    }

    /// The chip of the model for the box that edits a message (his A1037b): the field's own chip, made by the same function with the same menu (`model_chip`), so what a press on it
    /// opens and what a choice there sets are the field's own (the model of the Thread, with the words that the field has for an agent that cannot change it in a Thread that has begun),
    /// and the field's chip says the same name afterwards. It is the model that the answer will be asked of, since the words are said again to the Thread's agent as it is now. None where
    /// the agent says nothing of its model; an agent with no other model shows its name with no caret and no menu, as the field's chip does.
    pub(super) fn edit_model_chip(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let frame = self.footer_frame(cx);
        let control = frame.setup.footer.model.as_ref()?;
        let (live, view) = (self.card_theme.clone(), cx.entity().downgrade());
        let at = frame.setup.settings.iter().position(|setting| setting.id == control.id).unwrap_or(frame.setup.settings.len());
        self.model_list_seen(cx, control);
        let mark = frame.setup.mark();
        Some(self.model_chip(cx, control, at, super::view_hunks::Chip::Whole, &frame.extras, mark.as_ref(), &live, &view))
    }

    /// The `+` of the box: the system's own dialog asks which files are to go along with the message that is edited, as the `+` of the field asks for the next one (`pick_files`).
    /// What is picked is put on the box by `edit_attach`.
    pub(super) fn edit_pick_files(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.editing.as_ref().map(|edit| edit.ix) else { return };
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(tr!("Attach").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                this.update(cx, |this, cx| this.edit_attach(ix, &paths, cx)).ok();
            }
        })
        .detach();
    }

    /// Files that go along with the message in the box: the rules of the field's own (`attach`): only files, each once, not so many (`MOST_FILES`), and nothing that the agent cannot be
    /// given (a file over the most that goes with a message, a picture where the agent takes none: a line says so). They are put on the box and never on the field under the
    /// conversation, and only while the box is still the one that asked: a box that was closed since, or another message's, takes none.
    pub(crate) fn edit_attach(&mut self, ix: usize, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !self.local || !self.editing.as_ref().is_some_and(|edit| edit.ix == ix) {
            return;
        }
        let (who, no_images) = self.terminal.read(cx).chat().map_or((String::new(), false), |log| (log.who.clone(), log.no_images));
        let mut added = false;
        for path in paths {
            let Some(text) = path.to_str() else { continue };
            // The disk is asked on a thread of its own and waited for a moment (`metadata_in_time`): a folder that does not answer is said so, and the files after it go on. Any other failure goes with nothing, as it did.
            let meta = match metadata_in_time(path) {
                Ok(meta) => meta,
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut => {
                    let words = not_attached_words(&called_in_words(path), &crate::io_words::why_at(path, &error));
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                    continue;
                }
                Err(_) => continue,
            };
            if !meta.is_file() {
                continue;
            }
            let name = called_in_words(path);
            if let Some(words) = refusal_words(&name, meta.len(), no_images && is_picture(path), &who) {
                self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                continue;
            }
            let Some(edit) = self.editing.as_mut() else { return };
            // The elements that were picked on a page are not files of the project: they have a most of their own (`annotation_chip`).
            let held = edit.files.iter().filter(|held| !crate::browser::annotate::is_file(held, &chat::context_dir())).count();
            if held < MOST_FILES && !edit.files.iter().any(|file| file == text) {
                edit.files.push(text.to_string());
                added = true;
            }
        }
        if added {
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            self.remeasure_message(ix, cx);
        }
        cx.notify();
    }

    /// Whether the box has something to say: words, or files that were left on it.
    pub(super) fn edit_has_words(&self, cx: &App) -> bool {
        self.editing.as_ref().is_some_and(|edit| !edit.files.is_empty() || !edit.field.read(cx).value().trim().is_empty())
    }

    /// Send in the box, by its button or by Return in its words: what is written there, with the files that are left on it, goes to
    /// `edit_send`. Nothing while the question about the files is open: its buttons are the answer, and Return does not pick one of them.
    pub(super) fn send_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ix, words, files)) = self.editing.as_ref().map(|edit| (edit.ix, edit.field.read(cx).value().to_string(), edit.files.clone())) else {
            return;
        };
        if self.revert_ask.as_ref().is_some_and(|ask| ask.ix == ix) || self.revert_confirm.as_ref().is_some_and(|(at, _, _)| *at == ix) {
            return;
        }
        self.edit_send(ix, words, files, window, cx);
    }

    /// Send, as the box means it: the words are said again from where the message stood. Where the turns that the cut takes kept the files that
    /// they changed, and the files are on this computer, the person is asked about them first, under the box (`ask_files`: put them back,
    /// keep them, or let it be); else the list is cut and the words are said at once.
    pub(crate) fn edit_send(&mut self, ix: usize, words: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        // What is said again keeps the indent of its first line of words, as the message did when it first went (`with_indent`).
        let words = super::view_draft::with_indent(&words);
        if words.is_empty() && files.is_empty() {
            return;
        }
        let plan = self
            .terminal
            .read(cx)
            .chat()
            .filter(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))))
            .map(|log| edit_box::edit_plan(&log.items, ix, self.local));
        let Some(plan) = plan else {
            // The message is not there to be said again any more (a turn began, the Thread went down, or the list changed under the box). The Thread says which of the first two it is,
            // and the words stay as that message's edit draft for when the box is opened again (`close_edit`).
            let why = self.terminal.read(cx).chat().map(crate::chat_branch::Session::of).and_then(|now| {
                if !now.open {
                    Some(Reason::BackNeedsOpenThread)
                } else if now.busy {
                    Some(Reason::EditNeedsIdleAgent)
                } else {
                    None
                }
            });
            self.close_edit(Some(window), cx);
            if let Some(why) = why {
                self.terminal.update(cx, |terminal, cx| terminal.note(why.at(Spot::Note), cx));
            }
            return;
        };
        if plan.files_at_stake.is_empty() {
            self.edit_commit(ix, words, files, false, false, window, cx);
        } else {
            self.ask_files(ix, Then::Send, plan.files_at_stake, cx);
        }
    }

    /// The person answered the question about the files under the box: what is in the box now is said, and the files go back (`put_back`,
    /// and over the files that were changed since the turns ended when `force_overwrite`) or stay.
    pub(super) fn edit_answer(&mut self, ix: usize, put_back: bool, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        let said = self
            .editing
            .as_ref()
            .filter(|edit| edit.ix == ix)
            .map(|edit| (super::view_draft::with_indent(edit.field.read(cx).value().as_ref()), edit.files.clone()));
        let Some((words, files)) = said.filter(|(words, files)| !words.is_empty() || !files.is_empty()) else { return };
        self.edit_commit(ix, words, files, put_back, force_overwrite, window, cx);
    }

    /// The end of Send, in one step: the files go back or stay, the list is cut before the message (his old message goes with the cut), the
    /// box is gone, and the words are sent as the next message of the same session. No frame comes between them, so none shows the old
    /// message again before what replaces it. Whether it went: where the words cannot be said (too long, or the link to the program is down)
    /// nothing is cut, the box stays as it is, and the chat says why.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn edit_commit(&mut self, ix: usize, words: String, files: Vec<String>, put_back: bool, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let say = chat::Input::Say { text: words.clone(), files: files.clone() };
        if chat::too_long_to_say(&say) {
            self.terminal.update(cx, |terminal, cx| terminal.note(Reason::NotSentTooLong.at(Spot::Note), cx));
            return false;
        }
        // Where the Thread cannot go back (the window has no program to start the agent again), nothing is cut and the box stays as it is: the words are the person's.
        if self.back_refused(ix, cx) {
            return false;
        }
        if put_back {
            // The files go back first, and where git is asked that is off the window's thread: the rest follows when they are (`edit_cut`), and what is true of it is that it is going.
            if self.reverting {
                return false;
            }
            self.revert_files_then(ix, force_overwrite, window, cx, move |this, keep, _files_stay, window, cx| {
                this.edit_cut(ix, keep, words, files, window, cx);
            });
            return true;
        }
        let Some(plan) = self.terminal.read(cx).chat().map(|log| edit_box::edit_plan(&log.items, ix, self.local)) else { return false };
        self.revert_confirm = None;
        self.revert_ask = None;
        self.edit_cut(ix, plan.keep, words, files, window, cx)
    }

    /// The second half of `edit_commit`, once the files are as they are to be: the list is cut at `keep`, the box is gone and the words are said. Whether it went.
    fn edit_cut(&mut self, ix: usize, keep: usize, words: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let say = chat::Input::Say { text: words.clone(), files: files.clone() };
        if self.local {
            self.edit_drafts.remove(&ix);
            self.editing = None;
            self.picture_places.forget_edit();
            let waiting = self.waiting_from(keep, cx);
            self.cut_to(keep, cx);
            self.recall.push(&words, &files);
            window.focus(&self.focus, cx);
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            cx.emit(ChatEvent::RestartFrom { keep, say: Some((words, files)), waiting });
            cx.notify();
            return true;
        }
        // A Thread on another computer is asked nothing about files (`edit_plan`), and those that the turns of this cut kept stay there: the conversation says so before the words go on.
        let files_stay = self.terminal.read(cx).chat().is_some_and(|log| !crate::chat_checkpoint::turns_to_undo(&log.items, keep).is_empty());
        if !self.tell(&chat::Input::Truncate { keep }, cx) {
            return false;
        }
        if files_stay {
            self.say_files_stay(cx);
        }
        self.edit_drafts.remove(&ix);
        self.editing = None;
        self.picture_places.forget_edit();
        self.cut_to(keep, cx);
        if !self.tell(&say, cx) {
            // The cut went and the words did not: they are not lost, they are in the field to be said again.
            self.add_text(&words, window, cx);
            return false;
        }
        self.recall.push(&words, &files);
        window.focus(&self.focus, cx);
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        cx.notify();
        true
    }

    /// What a script can see of the question under a message: nothing, `reading`, or what git said (the words that the bar says).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn revert_line(&self) -> String {
        match self.revert_ask.as_ref() {
            None => "revert not asked".to_string(),
            Some(RevertAsk { ix, preview: Preview::Reading, .. }) => format!("revert asked at {ix}: reading"),
            Some(RevertAsk { ix, preview: Preview::Ready(files), .. }) => format!("revert asked at {ix}: {}", crate::chat_checkpoint::preview_words(files)),
            Some(RevertAsk { ix, preview: Preview::Failed(why), .. }) => format!("revert asked at {ix}: failed: {why}"),
        }
    }
}

/// Why the files of the turns that a `Go back` cuts were not put back: files were changed since the turns ended (the pill under his message asks what to do with them), or they could not be (in git's
/// own words, or the program's).
enum Stopped {
    Changed(Vec<String>),
    Failed(String),
}

/// Reads what putting the turns back would do, and puts them back, newest first (`read_many`). This asks git and writes the files, so it is for a thread of its own and never the window's. Files that were
/// changed since a turn ended are asked about before anything is written, unless `force_overwrite` says that they go too, and so are the turns whose checkpoints cannot be read (b5327: a cut would take them
/// from the list and leave their files as the turn left them with nothing to say so); the first turn that cannot be put back stops it, and what it said is why.
fn put_back_turns(turns: &[crate::chat_checkpoint::Turn], force_overwrite: bool) -> Result<(), Stopped> {
    let readings = crate::chat_checkpoint::read_many(turns);
    let mut changed: Vec<String> = Vec::new();
    for (_, reading) in &readings.read {
        for file in &reading.conflicts {
            if !changed.contains(file) {
                changed.push(file.clone());
            }
        }
    }
    if !force_overwrite && !readings.left.is_empty() {
        // One line, so that the pill counts the dirty files by their names and does not count the words about the turns as one more; going on goes back in the Thread only for those turns.
        let left = crate::chat_checkpoint::thread_back_note(&crate::chat_checkpoint::left_words(readings.left.len()));
        return Err(Stopped::Changed(vec![if changed.is_empty() { left } else { format!("{}; {left}", changed.join(", ")) }]));
    }
    if !changed.is_empty() && !force_overwrite {
        return Err(Stopped::Changed(changed));
    }
    for (turn, reading) in readings.read {
        let overwrite = if force_overwrite { reading.conflicts.clone() } else { Vec::new() };
        crate::chat_checkpoint::undo(&turn.root, &reading.start, &reading.end, &overwrite).map_err(Stopped::Failed)?;
    }
    Ok(())
}
