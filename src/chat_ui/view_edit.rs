use super::*;

impl ChatView {
    // ---- what is done with a message (see `chat_msgs`) ----

    /// The message at `ix` goes to the clipboard as the words it shows, and its button says so for a moment.
    pub(super) fn copy_message(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(item) = self.terminal.read(cx).chat().and_then(|log| log.items.get(ix)) else { return };
        // What has not come into view is not copied: the answer that is being written comes into view by steps (see `reveal`).
        let shown = match (item, self.said_blocks.cut()) {
            (Item::Said(text), Some((paced, bytes))) if paced == ix && bytes < text.len() && text.is_char_boundary(bytes) => {
                Some(Item::Said(text[..bytes].to_string()))
            }
            _ => None,
        };
        let Some(text) = chat_msgs::copy_text(shown.as_ref().unwrap_or(item)) else { return };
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
    /// halves with his words between them: the files (`revert_files`), his words into the field, and the cut of the list (`cut_to`).
    /// The edit box (`edit_send`) takes the same two halves and says its own words after them instead.
    pub(crate) fn revert_to_here(&mut self, ix: usize, force_overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.read(cx).chat().is_some_and(|log| !log.over && (log.working.is_some() || log.asked().is_some())) {
            if self.local {
                cx.emit(ChatEvent::RestartFrom { keep: ix, say: None });
            }
            return;
        }
        // What he said is read before anything is changed: the cut takes it from the list.
        let user_restore = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
        let Some(keep) = self.revert_files(ix, force_overwrite, cx) else { return };
        self.editing = None;
        if let Some((text, files)) = user_restore {
            self.prior_draft = Some(self.draft(cx));
            self.attach(&files.iter().map(PathBuf::from).collect::<Vec<_>>(), cx);
            self.composer.update(cx, |input, cx| {
                input.replace_all(text.clone(), window, cx);
                input.set_cursor_position(end_of(&text), window, cx);
            });
            self.empty = text.trim().is_empty();
        }
        self.cut_to(keep, cx);
        if self.local {
            cx.emit(ChatEvent::RestartFrom { keep, say: None });
        } else {
            let _ = self.terminal.read(cx).send_chat(&chat::Input::Truncate { keep });
        }
    }

    /// The first half of taking the conversation back to the message at `ix`: the files of the turns that are cut go back to how they were
    /// before it (from the checkpoints of the turns; where there are none, from the hunks of what the agent edited), on this computer.
    /// Where dirty files would be overwritten and `force_overwrite` is not said, nothing is changed and the pill that asks is shown instead.
    /// The place where the list is cut (`keep`) once the files are done, and the questions are let go of; none where a question was put,
    /// or where there is no conversation.
    pub(super) fn revert_files(&mut self, ix: usize, force_overwrite: bool, cx: &mut Context<Self>) -> Option<usize> {
        let (cwd, keep, checkpoints, patch_hunks) = self.terminal.read(cx).chat().map(|log| {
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
        })?;

        if self.local {
            if !checkpoints.is_empty() {
                // Check checkpoints from newest to oldest, accounting for changes undone by newer turns in the batch.
                let readings = crate::chat_checkpoint::read_many(&checkpoints);
                let mut all_conflicts = Vec::new();
                for (_, reading) in &readings {
                    for c in &reading.conflicts {
                        if !all_conflicts.contains(c) {
                            all_conflicts.push(c.clone());
                        }
                    }
                }
                if !all_conflicts.is_empty() && !force_overwrite {
                    self.revert_confirm = Some((ix, keep, all_conflicts));
                    cx.notify();
                    return None;
                }
                for (turn, reading) in readings {
                    let overwrite = if force_overwrite { reading.conflicts.clone() } else { Vec::new() };
                    let _ = crate::chat_checkpoint::undo(&turn.root, &reading.start, &reading.end, &overwrite);
                }
            } else if !patch_hunks.is_empty() {
                let any_exists = patch_hunks.iter().any(|(fallback, hunk)| {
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
                            self.revert_confirm = Some((ix, keep, vec![format!("{err} (Go back in the Thread only)")]));
                            cx.notify();
                            return None;
                        }
                    } else {
                        let _ = chat_tools::revert_nonconflicting_turn_hunks(&cwd, &patch_hunks);
                    }
                }
            }
        }

        self.revert_confirm = None;
        self.revert_ask = None;
        Some(keep)
    }

    /// What is carried over when the pane's chat session is replaced in-place (`switch_agent_in_pane` / `restart_pane_from`).
    /// What waits for the agent to come up (`held`) goes on too: a Thread that did not open and is tried again, or is switched, tells those
    /// messages to the agent that does come up.
    pub(crate) fn carry_over(&self, cx: &App) -> (String, Option<String>, Vec<PathBuf>, Recall, Vec<held::Held>) {
        (
            self.draft(cx),
            self.prior_draft.clone(),
            self.files.iter().map(|f| PathBuf::from(&f.path)).collect(),
            self.recall.clone(),
            self.held.clone(),
        )
    }

    pub(crate) fn restore_after_restart(
        &mut self,
        carry: (String, Option<String>, Vec<PathBuf>, Recall, Vec<held::Held>),
        prelude: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (draft, prior_draft, files, recall, held) = carry;
        self.held = held;
        self.restarting = true;
        self.restart_prelude = prelude;
        self.prior_draft = prior_draft.clone();
        self.draft_edited = true;
        self.recall = recall;
        if !files.is_empty() {
            self.attach(&files, cx);
        }
        self.composer.update(cx, |input, cx| {
            if let Some(prior) = prior_draft {
                input.set_value(prior, window, cx);
                input.replace_all(draft.clone(), window, cx);
            } else {
                input.set_value(draft.clone(), window, cx);
            }
            input.set_cursor_position(end_of(&draft), window, cx);
        });
        self.empty = draft.trim().is_empty();
        self.sync(cx);
        self.address(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The second half: the list is cut before the item `keep` in the window at once, as the program is told to cut its own (the
    /// `Truncate` that says so is sent by whoever calls this, which knows what to do when it cannot be: the arrow goes on, the box stops).
    pub(super) fn cut_to(&mut self, keep: usize, cx: &mut Context<Self>) {
        self.kept_turns.retain(|&t, _| t < keep);
        self.edit_drafts.retain(|&at, _| at < keep);
        self.cached_mcp_servers = (0, Vec::new());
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
        let turns = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| crate::chat_checkpoint::turns_to_undo(&log.items, Self::turn_keep_for_revert(&log.items, ix)))
            .unwrap_or_default();
        if !self.local || turns.is_empty() {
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
        self.editing = Some(Edit { ix, field, files, keyed: false, _listening: listening });
        if self.edit_drafts.contains_key(&ix) {
            self.draft_save_now(cx);
        }
        self.remeasure_message(ix, cx);
        cx.notify();
        true
    }

    /// The box lets go of its message, which is shown as it was said; if its words were changed (and not emptied on purpose),
    /// they stay as that message's edit draft for when it is edited again. Where a window is at hand the keyboard goes back to
    /// the field under the conversation.
    pub(super) fn close_edit(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.sync_open_edit_draft(cx);
        let Some(edit) = self.editing.take() else { return };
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
        edit.files.remove(at);
        let ix = edit.ix;
        self.sync_open_edit_draft(cx);
        self.draft_save_now(cx);
        self.remeasure_message(ix, cx);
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
        let words = words.trim().to_string();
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
            // The message is not there to be said again any more (a turn began, or the list changed under the box).
            self.close_edit(Some(window), cx);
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
            .map(|edit| (edit.field.read(cx).value().trim().to_string(), edit.files.clone()));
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
            self.terminal.update(cx, |terminal, cx| terminal.note(NOT_SENT_TOO_LONG, cx));
            return false;
        }
        let keep = if put_back {
            match self.revert_files(ix, force_overwrite, cx) {
                Some(keep) => keep,
                None => return false,
            }
        } else {
            let Some(plan) = self.terminal.read(cx).chat().map(|log| edit_box::edit_plan(&log.items, ix, self.local)) else { return false };
            self.revert_confirm = None;
            self.revert_ask = None;
            plan.keep
        };
        if self.local {
            self.edit_drafts.remove(&ix);
            self.editing = None;
            self.cut_to(keep, cx);
            self.recall.push(&words, &files);
            window.focus(&self.focus, cx);
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            cx.emit(ChatEvent::RestartFrom { keep, say: Some((words, files)) });
            cx.notify();
            return true;
        }
        if !self.tell(&chat::Input::Truncate { keep }, cx) {
            return false;
        }
        self.edit_drafts.remove(&ix);
        self.editing = None;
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
