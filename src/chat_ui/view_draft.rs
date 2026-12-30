use super::*;
use crate::reasons::{Reason, Spot};
use crate::design::{Form, Shaped};
use crate::session::Attempt;
#[cfg(test)]
use crate::testkit::alloc::{self as counted, Phase};

/// The key that the draft of the Thread in the pane `pane` of `machine` (`""` is this computer) is kept under, whatever session it is in.
fn pane_draft_key(machine: &str, pane: u32) -> String {
    format!("chat-pane:{machine}:{pane}")
}

/// The key that the draft of the Thread in the pane `pane` of `machine` is kept under where the Thread is an assistant's, `scope` being the assistant and the Project it works in (`Terminal::draft_scope`).
/// The new server gives the numbers out again from the start, so the pane that has this number in the next window may be the Thread of another assistant: it looks under its own scope, and the words
/// that stand under this one are found by none but a Thread of this assistant in this Project, in a pane of this number.
fn scoped_pane_draft_key(machine: &str, pane: u32, scope: &str) -> String {
    format!("chat-pane:{machine}:{pane}:{scope}")
}

/// Session ids are assigned by the provider. They can repeat across assistants even
/// on one computer, and a resumed pane no longer has the old window's live claims.
fn session_draft_key(machine: &str, session: &str, scope: Option<&str>) -> String {
    match scope {
        Some(owner) => format!("chat-session:{machine}:/{owner}/{session}"),
        None => format!("chat-session:{machine}:{session}"),
    }
}

/// The keys that the messages that waited are written under: the session's where it is known, and the number of the pane `pane` (`ChatView::carry_waiting_messages`).
fn keys_for_waiting(machine: &str, pane: u32, session: Option<&str>) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    if let Some(session) = session.filter(|session| !session.is_empty()) {
        keys.push(format!("chat-session:{machine}:{session}"));
    }
    keys.push(pane_draft_key(machine, pane));
    keys
}

#[path = "dropped_queue.rs"]
mod dropped_queue;

/// The keys that the draft of a Thread is read by, in the order that they are read: the one that carries the number of its pane first, then the session's. Two Threads that went back to the same session
/// write the key of the session as well as their own, and the one that wrote it last had it: read first, it gave the words and the files of that Thread to both. What stands under the number of a pane is what that
/// pane wrote; a pane that has nothing under its number (a pane that is new, where a session is taken up) finds what the session was left with, as it did.
#[path = "draft_selection.rs"]
mod draft_selection;
pub(super) use draft_selection::pane_first as own_first;

/// A message as it is written, less the blank lines and the spaces around it, with the indent of its first line of words kept. `trim` took the spaces off that line and left them
/// on the others, so a block that was pasted in from the middle of a file (a function, a block of YAML, a diff) went to the agent with its first line out of line with the rest.
/// A message that begins with a mark that an agent reads as a command of its own (`/`, `!`, `#`) goes without its indent: the agent reads such a mark only where the message begins.
pub(super) fn with_indent(value: &str) -> String {
    let words = value.trim();
    let Some(first) = value.find(|ch: char| !ch.is_whitespace()) else {
        return String::new();
    };
    let line = value[..first].rfind('\n').map_or(0, |at| at + 1);
    let indent = &value[line..first];
    if indent.is_empty() || !indent.chars().all(|ch| ch == ' ' || ch == '\t') || words.starts_with(['/', '!', '#']) {
        return words.to_string();
    }
    format!("{indent}{words}")
}

/// The messages that waited, told as one text of paragraphs in the order they were sent (`take_back_waiting`), and where the pictures that they placed in their words stand in it. A message comes
/// back as `with_indent` has it; where its words name pictures (`[Attachment 1]`, each the file of its own message) they are chips (`inline_media::back_to_draft`) at the places that the
/// words moved to. A message with no sensible labels has no chip, and its files go along after the words as they always did.
pub(super) fn merged_waiting(waiting: &[(String, Vec<String>)]) -> (String, Vec<crate::inline_media::Place>) {
    let mut text = String::new();
    let mut places = Vec::new();
    for (words, files) in waiting {
        let back = crate::inline_media::back_to_draft(words, files);
        let Some(first) = back.text.find(|ch: char| !ch.is_whitespace()) else { continue };
        let shown = with_indent(&back.text);
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        // `with_indent` takes the white space off the ends of the words and puts the indent of the first line back: a chip moves by as much as its words did.
        let moved = text.len() + shown.len() - back.text.trim().len();
        for place in back.places {
            places.push(crate::inline_media::Place { range: place.range.start + moved - first..place.range.end + moved - first, path: place.path });
        }
        text.push_str(&shown);
    }
    (text, places)
}

/// What the files of a saved draft weigh now, by their paths: the size of each one that is still a file and, for a text that is not too long to count, its lines (`count_lines`). The files are asked together, in ONE question on a
/// thread of the disk's own that is waited for a blink (`stuck_disk::among`): a draft is read when a Thread is made, so a window that opens many of them asked one file after another, and a file on a mount that does not
/// answer held the opening of the Thread. A disk that does not answer in that time puts back no file, as one that has lost them does: none is known to be there.
pub(super) fn draft_weights(files: &[String]) -> std::collections::HashMap<String, (u64, Option<usize>)> {
    let paths: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let weights = crate::stuck_disk::among("draft", &paths, |path| {
        let size = std::fs::metadata(path).ok().filter(|meta| meta.is_file())?.len();
        Some((size, count_lines(path, size)))
    });
    files.iter().cloned().zip(weights.unwrap_or_default()).filter_map(|(path, weight)| Some((path, weight?))).collect()
}

/// Whether a file that comes back with a message that waited is there: a file, or a path that the disk did not answer for in a moment, which is not known to be gone (`stash_files_back` reads it the same way).
fn is_there(path: &str) -> bool {
    match metadata_in_time(Path::new(path)) {
        Ok(meta) => meta.is_file(),
        Err(error) => error.kind() == std::io::ErrorKind::TimedOut,
    }
}

impl ChatView {
    /// Puts the caret of the field at the end of `text` and leaves the keyboard where it was. The kit's `set_cursor_position` also focuses the
    /// field, and what calls this is the program speaking (the messages that waited come back after a Stop, a saved draft comes back once the
    /// session is known), which is also the program of a Thread in a tab that is not in front: it took the keyboard to a field that is not
    /// drawn, and every key of the window was dead until a click (found by the window monkey, seed 1016).
    pub(super) fn caret_to_end_quietly(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let kept = window.focused(cx);
        self.composer.update(cx, |input, cx| input.set_cursor_position(end_of(text), window, cx));
        match kept {
            Some(handle) => window.focus(&handle, cx),
            None => window.blur(cx),
        }
    }

    /// What the empty field says: whom it is that is written to. A question that can be answered in words has a field of its own in its
    /// card (see `ask_dock`): the field here is for what the user says to the agent, whatever is asked.
    pub(super) fn address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A link that the person said yes to, or that a sign-in began with (`Event::OpenUrl`), is opened once, by the window that is there when it is told; a window
        // that comes later finds it told already (`link_seq`). The door is the one of every link of the Thread: a few kinds of address, nothing else.
        if let Some((seq, url)) = self.terminal.read(cx).chat().and_then(|log| log.open_url.clone())
            && seq > self.link_seq
        {
            self.link_seq = seq;
            crate::links::clicked(&url, cx);
        }
        // The program would not combine or split the lines of the queue that were picked: said once, here, where the news of the program comes in (`queue_join`).
        self.queue_refusal_said(cx);
        let (has_commands, prefill, dropped) = match self.terminal.read(cx).chat() {
            Some(log) => (!log.commands.is_empty(), log.editor_prefill.clone(), log.dropped_queue.clone()),
            None => Default::default(),
        };
        if let Some((seq, text)) = prefill
            && seq > self.prefill_seq
        {
            self.prefill_seq = seq;
            self.empty = text.trim().is_empty();
            self.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        }
        for (seq, messages) in dropped {
            if seq <= self.dropped_queue_seq {
                continue;
            }
            self.dropped_queue_seq = seq;
            let files: Vec<String> = messages.iter().flat_map(|message| message.files.iter().cloned()).collect();
            let rows = messages.iter().map(|message| (message.text.as_str(), message.files.as_slice()));
            if self.edit_session.is_some() {
                // Sending an edit replaces a different row. Keep the returned
                // requests outside that transaction, including their files.
                let (text, places, _) = dropped_queue::append(String::new(), 0..0, rows);
                self.keep_returned_aside(text, places, files);
            } else {
                let field = self.composer.read(cx);
                let original = field.value().to_string();
                let before = original.len();
                let (draft, places, selected) = dropped_queue::append(original, field.selected_range(), rows);
                if draft.len() != before {
                    let mut chips = prompt_chips::kept(field.tokens(), 0);
                    chips.extend(placing::chips_of(&places));
                    self.composer.update(cx, |input, cx| {
                        input.set_value(prompt_chips::restored(&draft, &chips), window, cx);
                        input.set_selected_range(selected, cx);
                    });
                    self.empty = draft.trim().is_empty();
                }
                self.attach_what_fits(&files, cx);
            }
            self.draft_edited = true;
            self.draft_save_now(cx);
        }
        // The field of a Thread whose agent is on its way says the ordinary words: what is written waits for the agent and goes when it is up
        // (`held`), so nothing in the field says that it is not. Only where the field takes nothing is that said.
        let open = self.takes_words(cx);
        let placeholder = if open {
            // A plan that waits to be approved is answered in the field: the empty field says what Return does (`plan_waits_in_field`). It comes first:
            // a plan that waits is an ask, and no prediction stands in the field while one is asked (`suggestion_now`), so the two never meet. A file in the field (a citation of the plan
            // among them) makes the message one that is sent as it is, which is no approval: the field does not say that Return implements then.
            if self.plan_waits_in_field(cx) && self.files.is_empty() {
                match self.send_choice.with {
                    crate::config::SendWith::Return => tr!("Tell it what to change, or press Enter to implement").to_string(),
                    // Return writes a line here, so it is the key that sends that implements.
                    crate::config::SendWith::CommandReturn => tr_f!("Tell it what to change, or press {} to implement", send_ways::command_return_words()),
                }
            } else if let Some(words) = self.permit_field_words(window, cx) {
                // A permission that waits is answered by Tab and then Return, which nothing else says until the keyboard has been used in its card: the empty field says it
                // (`permit_words`). Return in the field stays dead, so that a stray key never runs a command.
                words
            } else {
                // What the agent says that the person writes next stands in the empty field in the grey of its words (`suggest.rs`), where it has any to say.
                match self.suggestion_now(cx) {
                    Some((_, text)) => suggest::shown_words(&text),
                    None => {
                        // After the first message the empty field says how the next one goes (`field_words`): a follow-up, or a steer into the turn at work.
                        let history = self.terminal.read(cx).chat().is_some_and(|log| log.items.has_user());
                        let facts = self.send_facts(cx);
                        let ways = send_ways::ways(facts);
                        let (working, steers) = (facts.working, ways.plain == send_ways::SendAs::Steer || ways.command == send_ways::SendAs::Steer);
                        let local = self.local;
                        let words = |class| field_words(history, working, steers, has_commands, local, class);
                        // The Thread of an assistant asks for it by name, before and after the first exchange alike (`addressee.rs`): it is one conversation with that assistant. While a turn is
                        // at work the field says how a message goes into it, as in every Thread.
                        match self.addressee(cx).filter(|_| !working) {
                            Some(one) => addressee::ask_words(&one.name),
                            None => words(self.hint_class(window, words)),
                        }
                    }
                }
            }
        } else if self.resumes_on_message(cx) {
            // The band above says how it ended, and the field under it is the way back: a message resumes the Thread (`resume_by_message`, b2415).
            self.resume_field_words(window, cx)
        } else if let Some(log) = self.terminal.read(cx).chat().filter(|log| !log.over && !log.login) {
            // A Thread with no agent has no start to wait for: its field is shut, and says what the line under it says (`shut_field_words`).
            shut_field_words(log.agentless, &log.who, self.machine.as_deref(), self.terminal.read(cx).chat_command())
        } else {
            tr!("Open the Thread first").to_string()
        };
        // A message or the goal that is being changed says so in the empty field, whatever the field would say otherwise (`edit_session`).
        let placeholder = match &self.edit_session {
            Some(session) => session.placeholder().to_string(),
            None => placeholder,
        };
        if placeholder != self.says {
            self.composer.update(cx, |input, cx| input.set_placeholder(placeholder.clone(), window, cx));
            self.says = placeholder;
        }
    }

    /// The family and the size that the code of this Thread is set in (`font.code_family`, `font.code_size`), as the window tells every open Thread when either changes.
    /// Every row is laid out by the size of its code and the list keeps the height that it measured, so every row is measured again (as `set_column_look` does).
    pub fn set_code_look(&mut self, mono: SharedString, percent: f32, cx: &mut Context<Self>) {
        crate::code_look::set(percent);
        self.states.update(cx, |states, cx| states.set_mono(mono.clone(), cx));
        self.mono = mono;
        let rows = self.list.read(cx).item_count();
        self.list.update(cx, |list, cx| list.remeasure_items(0..rows, cx));
        cx.notify();
    }

    /// The family that the code of this Thread is set in now.
    #[cfg(test)]
    pub fn mono(&self) -> &SharedString {
        &self.mono
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        let changed = self.theme != theme;
        self.theme = theme;
        self.card_theme.set(theme);
        self.restyle(cx);
        if let Some(field) = self.model_search.as_ref().and_then(WeakEntity::upgrade) {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        // The Find field is made with the Thread and the answer fields with the rows of the helpers that ask in words: both are kept, and
        // were told of nothing (b304).
        if let Some(field) = &self.assistant_page.search {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        self.find_field.update(cx, |field, cx| field.set_theme(theme, cx));
        self.family_dress(theme, cx);
        self.states.update(cx, |states, cx| states.set_look(look_of(theme), cx));
        if let Some(open) = &self.omp_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
        }
        if let Some(open) = &self.picker_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
        }
        // The new tab's page is a view of its own, kept as the Thread's look is.
        if let Some(state) = &self.page {
            state.page.update(cx, |page, cx| page.set_theme(theme, cx));
        }
        // The menu of a message has rows made in the old inks: it says it is let go, and `close_msg_menu` gives the keyboard back (b329).
        if changed && let Some(menu) = &self.msg_menu {
            menu.popup.update(cx, |_, cx| cx.emit(gpui_kit::DismissEvent));
        }
        if changed {
            self.small_menu_retheme(cx);
        }
        self.side_retheme(theme, cx);
        self.btw_retheme(theme, cx);
        cx.notify();
    }

    /// Says which computer of the settings the agent is on, for the pane's head to name (and the strip under the card while the link is not up); `None` is this one.
    pub fn set_machine(&mut self, machine: Option<String>, cx: &mut Context<Self>) {
        if self.machine != machine {
            self.machine = machine;
            cx.notify();
        }
    }

    /// Says what this Mac is called (`sidebar::this_mac_label`: the name that the settings give it, `This Mac` while there is none), for the row over
    /// the field of an empty Thread to say where the agent runs in the word that the list of tabs and the bar use.
    pub fn set_this_mac(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.this_mac != name {
            self.this_mac = name.to_string();
            cx.notify();
        }
    }

    /// What the error rows say, for the `chat` step of a script (the words of a row are not among the probes): a line for each end of a turn
    /// that failed, with the one thing that the newest offers (the older ones have no button), and the line that counts the failures where the
    /// ends of the tries that were tried again are folded (see `chat::Fold`).
    pub fn errors_describe(&self, cx: &App) -> Vec<String> {
        let Some(log) = self.terminal.read(cx).chat() else {
            return Vec::new();
        };
        let set = chat::folds(&log.items);
        let newest = log.retry().map(|retry| retry.row);
        let now = crate::limits::now();
        // As the card has it, another agent is asked about only where no account of this one is ready to switch to (the dump has never said
        // `Switch account`: it leaves the accounts out, so a line with one ready says what it always said).
        let account_ready = self.account_to_switch_to(&log.who, cx).is_some();
        log.items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| {
                let Item::Footer { how: How::Failed, words, .. } = item else {
                    return None;
                };
                Some(match set[ix] {
                    chat::Fold::Earlier => format!("error {ix}: folded into the line that counts the failures"),
                    chat::Fold::Failures(times) => format!("error {ix}: {}", chat_states::words::failed_times(times)),
                    chat::Fold::Plain | chat::Fold::Again => {
                        // The newest line owns the button, and a limit that no account gets round may offer another agent (`Next`).
                        let next = if newest == Some(ix) && !account_ready { self.next_agent(cx).map(|next| next.vendor) } else { None };
                        let plain = chat_states::plain_error_for(words, None, next, now);
                        let action = plain.action.filter(|_| newest == Some(ix)).map_or("none".into(), |action| action.label());
                        // The second way out of a refusal of the provider stands after the first, as the card draws it.
                        let also = plain.also.filter(|_| newest == Some(ix)).map(|action| format!(", {}", action.label())).unwrap_or_default();
                        format!("error {ix}: {} | {action}{also}{}", plain.line, if plain.details.is_empty() { "" } else { " | more" })
                    }
                })
            })
            .collect()
    }

    /// What the conversation is in, as far as going back to a session goes, in a line (for the scripts).
    pub fn state_line(&self, cx: &App) -> String {
        self.states.read(cx).line(cx)
    }

    /// The setup of the typing meter: `text` is put in the field as one edit, the way `type_text` puts it, and the caret is placed after the first `caret` characters (it stays
    /// at the end where there is none), as a click there would place it.
    #[cfg(feature = "offscreen")]
    pub fn bench_draft(&mut self, text: &str, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.type_text(text, window, cx);
        if let Some(at) = caret {
            let before: String = text.chars().take(at).collect();
            self.composer.update(cx, |input, cx| input.set_cursor_position(end_of(&before), window, cx));
        }
    }

    /// A step of an input method in the field, for the typing meter: the word made up so far (`commit` is false), or the choice that ends it.
    #[cfg(feature = "offscreen")]
    pub fn bench_compose(&mut self, text: &str, commit: bool, window: &mut Window, cx: &mut Context<Self>) {
        let end = text.encode_utf16().count();
        self.composer.update(cx, |input, cx| {
            if commit {
                input.replace_text_in_range(None, text, window, cx);
            } else {
                input.replace_and_mark_text_in_range(None, text, Some(end..end), window, cx);
            }
        });
    }

    /// How many characters the message in the field has, for the typing meter.
    #[cfg(feature = "offscreen")]
    pub fn bench_draft_chars(&self, cx: &App) -> usize {
        self.composer.read(cx).value().chars().count()
    }

    pub fn set_holder_source(&mut self, source: chat_states::HolderSource, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let on_open: chat_states::HolderOpen = std::rc::Rc::new(move |pane, _window, cx| {
            let _ = me.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane)));
        });
        self.states.update(cx, |states, _| states.set_holder_source(source, on_open));
    }

    /// Where the wait of this Thread for a session reads how long ago the session was last written to (`chat_states::cold`).
    pub fn set_age_source(&mut self, source: chat_states::AgeSource, cx: &mut Context<Self>) {
        self.states.update(cx, |states, _| states.set_age_source(source));
    }

    /// Types, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        // The Thread is the new tab's page: the words start the conversation with the agent that has the ring, and are in the field of the Thread that results.
        if self.page_typed(text, window, cx) {
            return;
        }
        // The picker (omp's sessions, its models) is over the Thread: what is typed is for its search.
        if let Some(open) = &self.picker_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.type_text(text, window, cx));
            return;
        }
        // The sheet of omp's settings is over the thread: what is typed is for its search, or for the field that it has open.
        if let Some(open) = &self.omp_sheet {
            open.sheet.update(cx, |sheet, cx| sheet.type_text(text, window, cx));
            return;
        }
        // Where the keyboard is in the field of the card of a side, the words are its question and not the message of the Thread.
        if self.side_type_text(text, window, cx) {
            return;
        }
        // And in the field of the card of a side question of omp.
        if self.btw_type_text(text, window, cx) {
            return;
        }
        // And in the field of the message that a spoken conversation puts together.
        if self.call_field_type_text(text, window, cx) {
            return;
        }
        // Where the keyboard is in the field of a card that asks, the words are for it.
        if self.ask.field.read(cx).focus.is_focused(window) {
            self.ask.field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // Where the keyboard is in the bar of the find, the words are what is looked for.
        if self.find.is_open() && self.find_field.read(cx).focus.is_focused(window) {
            self.find_type(text, window, cx);
            return;
        }
        if let Some(field) = self.assistant_page.search.as_ref().filter(|field| field.read(cx).focus.is_focused(window)) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // And where it is in the field that heads the menu of the model, what is typed is what is searched for, not the message.
        if let Some(field) = self.model_search.as_ref().and_then(WeakEntity::upgrade).filter(|field| field.read(cx).focus.is_focused(window)) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // Where the keyboard is in the box that edits his message, the words are for it, not for the field under the conversation.
        if let Some(field) = self.editing.as_ref().map(|edit| edit.field.clone())
            && gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window)
        {
            let text = text.to_string();
            field.update(cx, |input, cx| input.replace(text, window, cx));
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            return;
        }
        // And where it is in the place to answer a pane that this chat started, the words are that answer.
        if let Some(field) = self.family_field_in_use(window, cx) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        let text = text.to_string();
        self.composer.update(cx, |input, cx| input.replace(text, window, cx));
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// Puts text at the end of what is written, for the person to add to and send from here: a blank line stands
    /// between them when something is written (see `added`), what was written stays, and the caret is after the new
    /// text. When the box that edits an earlier message is open, the words go to that box instead. Nothing is sent,
    /// and what is put there is not an answer to what the agent asked.
    pub fn add_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.put_text(text, true, window, cx);
    }

    /// `add_text` for what the Browser's page gave (a part of it, its console errors, an element that has no chip to stand in): the words end the line they are on, so that a comment that is typed or said
    /// after them has a line of its own and is not the tail of their last one, which is the page's address more often than not. A spoken comment has no Return to begin a line with. The box that edits an
    /// earlier message takes the words as they are: what is written there is one message's, and it is not where a comment on a page is made.
    pub fn add_page_words(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() || text.is_empty() || text.ends_with('\n') {
            self.add_text(text, window, cx);
        } else {
            self.add_text(&format!("{text}\n"), window, cx);
        }
    }

    /// `add_text` for words that come late, after the person went on to write in another pane (a Thread that was started for them, `Workspace::put_on_line_when_up`): they are put in the
    /// same place and the same way, but the field is not given the keyboard, which stays where it is.
    pub fn add_text_apart(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.put_text(text, false, window, cx);
    }

    fn keep_returned_aside(&mut self, text: String, places: Vec<crate::inline_media::Place>, files: Vec<String>) {
        let aside = draft_front::Aside { text, chips: placing::chips_of(&places), files };
        let returned = Self::saved_stash(aside, &Default::default());
        self.stash = Some(match self.stash.take() {
            Some(older) => older.then(returned),
            None => returned,
        });
    }

    /// The messages that waited in the queue of a Thread that a switch of agent let go of come back in the field of the Thread that takes its place: the queue was the old session's own and
    /// the new agent's session knows none of it, so what a person sent while the agent was busy, or while it held the queue back after a turn that failed, is not lost with the switch
    /// (`Workspace::replace_for_agent_switch`), nor with a Thread that is started again from an earlier message (`Workspace::restart_pane_from`). They stand IN FRONT of what is written, a paragraph
    /// for each, in the order they were sent (the other way of a switch does the same, `carry_waiting_messages`), and their files are added after the ones on the field, each once. A message
    /// comes back as the field held it when it was sent, with the indent of its first line (`with_indent`). The keyboard stays where it is.
    ///
    /// A message that placed pictures in its words (`[Attachment 1]`) comes back with each picture as a chip in its place (`inline_media::back_to_draft`), as one that is taken back alone does
    /// (`queue_edit`): the labels count the files of their own message, so two messages that each name `[Attachment 1]` are two chips, and what the field says to the agent counts them from the
    /// first to the last (`inline_media::said`) and does not have two files under one label.
    ///
    /// Letters that an input method has marked in the field stay in it as the letters they are, as they do where the system lets go of a composition: the caret of a composition is the end of its
    /// letters, so the words would be written after them and not in front of what is written.
    pub(crate) fn take_back_waiting(&mut self, waiting: &[(String, Vec<String>)], window: &mut Window, cx: &mut Context<Self>) {
        let (words, places) = merged_waiting(waiting);
        let files: Vec<String> = waiting.iter().flat_map(|(_, files)| files.iter().cloned()).collect();
        if words.is_empty() && files.is_empty() {
            return;
        }
        if self.edit_session.is_some() {
            self.keep_returned_aside(words, places, files);
        } else {
            if !words.is_empty() {
                let (blank, current) = {
                    let value = self.composer.read(cx).value();
                    (value.trim().is_empty(), value.to_string())
                };
                let front = if blank { words } else { format!("{words}\n\n") };
                let selected = self.composer.read(cx).selected_range();
                let moved = selected.start + front.len()..selected.end + front.len();
                if places.is_empty() {
                    self.composer.update(cx, |input, cx| {
                        input.unmark_text(window, cx);
                        input.set_selected_range(0..0, cx);
                        input.insert(front, window, cx);
                        input.set_selected_range(moved, cx);
                    });
                } else {
                    // The chips that the field had move on with its words, behind the ones that come back.
                    let mut chips = placing::chips_of(&places);
                    chips.extend(prompt_chips::kept(self.composer.read(cx).tokens(), front.len()));
                    let whole = format!("{front}{current}");
                    self.composer.update(cx, |input, cx| {
                        input.set_value(prompt_chips::restored(&whole, &chips), window, cx);
                        input.set_selected_range(moved, cx);
                    });
                }
                self.empty = self.composer.read(cx).value().trim().is_empty();
            }
            self.attach_what_fits(&files, cx);
        }
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// Files that come back into the field with messages that were taken out of the queue (`take_back_waiting`, and a queue that the program dropped, `address`). The field takes as many as a message
    /// carries (`MOST_FILES`), each once, as `attach` takes them; the ones past that are not let go of, as `attach` alone would: they are put aside in the slot of the draft (`draft_stash`) after what is
    /// there, in the order the messages were sent, and come into the field once the message that is written is sent, as a draft that was put aside does (`stash_bring`). The most that a message carries is as
    /// it was, and the Thread says that some files were not attached, in the words that `attach` has. A missing file takes no room and blocks sending until resolved.
    pub(super) fn attach_what_fits(&mut self, files: &[String], cx: &mut Context<Self>) {
        if files.is_empty() {
            return;
        }
        // The files of a Thread that is on another computer are not attached from here (`attach`): there is nothing that could be put aside for them either.
        if !self.local {
            let all: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
            return self.attach(&all, cx);
        }
        let dir = context_dir();
        let is_pick = |path: &str| crate::browser::annotate::is_file(path, &dir);
        let rules = draft_front::Rules { most: MOST_FILES, is_pick: &is_pick, room_for_pick: &crate::browser::annotate::room, here: &is_there };
        // What the field holds already is attached again by nobody, and takes no room that it does not take.
        let fresh: Vec<String> = files.iter().filter(|path| !self.files.iter().any(|held| held.path == **path)).cloned().collect();
        let (fit, over) = draft_front::divide(&fresh, (self.plain_files(), self.annotation_files().count()), &rules);
        if !fit.is_empty() {
            let paths: Vec<PathBuf> = fit.iter().map(PathBuf::from).collect();
            let from = self.files.len();
            self.attach(&paths, cx);
            // The queue has already surrendered these paths. A failed
            // attachment must still block sending an incomplete request.
            self.keep_gone_pictures(&fit, &fit, from);
        }
        if over.is_empty() {
            return;
        }
        let count = over.len();
        let weights = draft_weights(&over);
        let aside = draft_stash::Stash {
            text: String::new(),
            chips: Vec::new(),
            files: over
                .into_iter()
                .map(|path| {
                    let (size, lines) = weights.get(&path).copied().unwrap_or((0, None));
                    Attached { path, size, lines, pill: None }
                })
                .collect(),
            selected: 0..0,
            offers: Vec::new(),
        };
        self.stash = Some(match self.stash.take() {
            Some(older) => older.then(aside),
            None => aside,
        });
        let words = tr_n!(
            count,
            "{shown} file was not attached: a message can carry up to {most} files",
            "{shown} files were not attached: a message can carry up to {most} files",
            shown = crate::diff::thousands(count),
            most = MOST_FILES
        );
        self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
    }

    /// `add_text` and `add_text_apart`: where `keyboard` is true the field that takes the words has the keyboard after them, as a caret put in a field gives it (`set_cursor_position`).
    fn put_text(&mut self, text: &str, keyboard: bool, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        if let Some((ix, field)) = self.editing.as_ref().map(|edit| (edit.ix, edit.field.clone())) {
            let draft = field.read(cx).value().to_string();
            let more = added(&draft, text);
            field.update(cx, |input, cx| {
                if keyboard {
                    input.set_cursor_position(end_of(&draft), window, cx);
                } else {
                    input.set_selected_range(draft.len()..draft.len(), cx);
                }
                input.insert(more, window, cx);
                if keyboard {
                    input.focus(window, cx);
                }
            });
            self.sync_open_edit_draft(cx);
            self.draft_save_now(cx);
            self.remeasure_message(ix, cx);
            cx.notify();
            return;
        }
        let draft = self.composer.read(cx).value().to_string();
        let more = added(&draft, text);
        self.composer.update(cx, |input, cx| {
            // At the end, not where the caret is: a draft that is written is added to, not broken into.
            if keyboard {
                input.set_cursor_position(end_of(&draft), window, cx);
            } else {
                input.set_selected_range(draft.len()..draft.len(), cx);
            }
            input.insert(more, window, cx);
        });
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// What was read for the message (the browser's pick, as a card like the `@` mentions have) goes among its files, under a chip with
    /// its name, and not into the words of the field: nothing is said, and the person writes on. Where the box that edits an earlier
    /// message is open the words go into that box as text, as `add_text` puts them (that box has the words of one message and no chips
    /// of its own). True when what was read is in the field or in the box afterwards; false when the message has all the files it takes
    /// (a line says so, as it does for a mention) or the words could not be kept.
    pub fn add_context(&mut self, snapshot: context::Snapshot, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.editing.is_some() {
            self.add_text(&snapshot.text, window, cx);
            return true;
        }
        let kept = self.keep_context(snapshot, cx);
        cx.notify();
        kept
    }

    /// An element that was picked on a page in the browser goes along with the message as a chip named by what was picked, and holds all of
    /// its words; the picture that was cut of it goes as a chip too, where the agent takes pictures and the message has room for both, and
    /// the words then call it by the name of its file. The same element again is the one chip (the file is named by what it holds).
    /// Where there can be no chip (the box that edits an earlier message is open, or the Thread is on another computer, which cannot be given
    /// a file of this one) the words go into the field as text, all of them, as they always did. Nothing is said to the agent. True when the
    /// element is in the field afterwards (see `add_context`).
    pub fn add_element(&mut self, element: &PickedElement, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.editing.is_some() || !self.local {
            self.add_page_words(&element.text(), window, cx);
            return true;
        }
        let shot = self.keep_element_shot(element, cx);
        let snapshot = element.snapshot(shot.as_ref().map(|(_, name)| name.as_str()));
        let kept = self.add_context(snapshot, window, cx);
        if kept && let Some((path, _)) = shot {
            self.attach(std::slice::from_ref(&path), cx);
        }
        kept
    }

    /// The picture of an element as a file of its own among the files of the message: named by what it holds (`shot-` and twelve hex digits)
    /// so that the same picture is the one file, and kept where the other files of the window's making are. None where it cannot go as a
    /// chip: the element has no picture, the agent takes none, the picture is too large to go, the message has no room for it and the words
    /// both, or the file could not be read or kept; the words then say where the picture is.
    fn keep_element_shot(&self, element: &PickedElement, cx: &App) -> Option<(PathBuf, String)> {
        let shot = element.picture.as_ref()?;
        if self.terminal.read(cx).chat().is_some_and(|log| log.no_images) {
            return None;
        }
        let bytes = std::fs::read(&shot.path).ok().filter(|bytes| bytes.len() as u64 <= chat::MOST_FILE)?;
        let path = keep_context_file(&bytes, "shot", "png", &context_dir()).ok()?;
        // A picture that is among the files already takes no place (the same element again, with the same pixels); a new one takes its place
        // beside the words', and where there are not two the words say where it is.
        let known = path.to_str().is_some_and(|text| self.files.iter().any(|file| file.path == text));
        if !known && MOST_FILES.saturating_sub(self.plain_files()) < 2 {
            return None;
        }
        let name = path.file_name()?.to_string_lossy().into_owned();
        Some((path, name))
    }

    /// The buttons that plugins put in the footer of the field: the window tells them when the plugins change and when the chat is made.
    /// They stand at the end of the left of the bar and are the first to go behind its overflow.
    pub fn set_plugin_actions(&mut self, actions: Vec<ComposerAction>, cx: &mut Context<Self>) {
        if self.plugin_actions != actions {
            self.plugin_actions = actions;
            cx.notify();
        }
    }

    /// What is written, for a test to read.
    pub fn draft(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    /// Whether the person has begun to write here: a word in the field, or a file attached to it. A Thread with nothing said in it and nothing
    /// written is one that nobody has used (`Workspace::untouched_first_tab`).
    pub fn has_draft(&self, cx: &App) -> bool {
        self.attach.audio.is_some() || !self.composer.read(cx).value().trim().is_empty() || !self.files.is_empty()
    }

    /// What is written in the open message-edit box (`(message_index, words)`), when one is open.
    pub fn editing_draft(&self, cx: &App) -> Option<(usize, String)> {
        self.editing
            .as_ref()
            .map(|edit| (edit.ix, edit.field.read(cx).value().to_string()))
    }

    /// The Computer that the words of this Thread are kept for (`""` is this one): the one the window said (`set_machine`), and until it says, the one whose server holds the pane.
    /// A Thread is made, and reads its words, before the window can tell it where it is (`Workspace::chat_changed_with` says so after `ChatView::new`), and every server numbers its
    /// panes from 1: read under this Mac's keys, the first words of pane 7 of a Computer were those of pane 7 here, and the Thread then kept writing and letting go under them.
    pub(super) fn draft_machine(&self, cx: &App) -> String {
        self.machine.clone().or_else(|| self.terminal.read(cx).computer()).unwrap_or_default()
    }

    pub(super) fn current_draft_keys(&self, cx: &App) -> Vec<String> {
        let machine = self.draft_machine(cx);
        let machine = machine.as_str();
        let term = self.terminal.read(cx);
        let mut keys = Vec::new();
        if let Some(session) = term.session().filter(|s| !s.is_empty()) {
            keys.push(session_draft_key(machine, session, term.draft_scope_for(Some(session))));
        }
        keys.push(match term.draft_scope() {
            Some(scope) => scoped_pane_draft_key(machine, term.pane_id(), scope),
            None => pane_draft_key(machine, term.pane_id()),
        });
        if let Some(scope) = term.draft_scope() {
            self.draft_owner.bind_assistant(scope, term.session(), || self.assistant_draft_profile(cx));
        } else {
            self.owned_drafts(machine, &mut keys, cx);
        }
        if keys.len() == 2 {
            let is_resumed = term.resumed_from().is_some()
                || term.revive.is_some()
                || term.chat().is_some_and(|log| log.resumed.is_some());
            if !claim_session_draft_key(&keys[0], term.pane_id(), is_resumed, &self.terminal, cx) {
                keys.remove(0);
            }
        }
        if term.draft_scope().is_none()
            && let Some(state) = crate::scrollsave::draft_state_dir()
            && draft_owner::blocked(&state, &pane_draft_key(machine, term.pane_id()))
        {
            keys.retain(|key| !key.starts_with("chat-pane:"));
        }
        keys
    }

    /// Whose work the Thread is, as the window said it before the Thread was made: an assistant and the Project it works in, none for a Thread that is no assistant's.
    fn draft_scope(&self, cx: &App) -> Option<String> {
        self.terminal.read(cx).draft_scope().map(str::to_string)
    }

    /// The keys that a draft is read by (`own_first` for a Thread that is no assistant's). The Thread of an assistant that has its session reads that key alone: the number of a pane
    /// is no name for a conversation, and a pane that was given the number of another conversation's pane after a restart must not show the words that were left under it, whoever's they were.
    /// Without a session (the agent has not said which conversation it is) the Thread reads the key of its pane, which carries the assistant and the Project (`scoped_pane_draft_key`).
    fn draft_read_keys(&self, keys: &[String], cx: &App) -> Vec<String> {
        let term = self.terminal.read(cx);
        draft_selection::read_keys(keys, self.draft_scope(cx).is_some(), term.session().is_some_and(|id| !id.is_empty()))
    }

    /// The words that the Threads of the window before left under the numbers their panes had go to the numbers the panes have now, ALL AT ONCE (`Workspace::restore`,
    /// before any Thread is up to read a key): `made` is each old number with the number of the pane that was made from it. The server of the new window gives the numbers out
    /// again from the start, so the number of one pane is very often the number that ANOTHER pane had (a hole where a tab was closed, a split in front of another tab), and a
    /// Thread that looked under its old number when it came up found, in the order the Threads came up in, either the words of that other pane under its own number (it read
    /// them first) or nothing, its own having been let go of by the pane that read them (found by the walks of build258, F7's other way). Done here, every key is read before
    /// any is written, so the order of the Threads is no matter, and each number that a pane had is let go of unless a pane now has it: the next new tab is given a number too,
    /// and a field that read a key that another Thread's words were left under showed them (F7, build254).
    ///
    /// A number that a pane was given and that holds words of a pane that is gone (a tab that was closed leaves its draft) is cleared as well: whatever stands under the number of
    /// a pane that was made again is its own words or none. A draft that could not be written keeps its old key.
    pub(crate) fn carry_drafts_of_a_restart(machine: &str, made: &[(u32, u32)]) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let panes = made.iter().map(|&(old, new)| (pane_draft_key(machine, old), pane_draft_key(machine, new)));
        let _ = draft_owner::restart(&state_dir, panes);
    }

    /// The words and the files that were in the field of the pane `from` go on to the pane `to`, which takes its place when its agent is switched
    /// to its other form (`Workspace::replace_for_switch`). The pane that takes the place has an id of its own, and where the agent had written
    /// nothing to go back to, the Thread that comes back is in a session of its own too: no key that the draft was saved under
    /// (`current_draft_keys`) would be met again, and the field would come back empty. So what the pane had saved when it was let go of is put
    /// under the key of the pane that follows, and taken from the old one: the Thread of that pane finds it there, once, and what it does with it
    /// (sends it, empties the field) is what the key holds afterwards. A Thread that goes back to its session finds the same words under the
    /// session as it did. What belongs to the conversation that is left (the edits of its messages, and the one that is open) is not carried: the
    /// Thread that comes back is not that conversation, and the message that an edit is of is not in it.
    pub(crate) fn carry_draft(machine: &str, from: u32, to: u32) {
        Self::carry_under(&[pane_draft_key(machine, from)], &[pane_draft_key(machine, to)]);
    }

    /// The words that were left in the field of a Thread that nobody spoke in when its tab was closed are kept under its session (`Workspace::drop_pane_as` lets go of the number of its
    /// pane only), and the tab that is brought back begins a new Thread, whose session is another one: it would never look under that key. They go to the number of the pane `to` that
    /// the new Thread has, where it looks for them as it comes up, and are let go of under the old session once that key has them (`reopen_closed_tab`, b5957).
    pub(crate) fn carry_session_draft(machine: &str, session: &str, to: u32, agent: &str, folder: &Path) {
        let Some(state) = crate::scrollsave::draft_state_dir() else { return };
        // A closed tab knows the agent and project it is reopening. A session
        // number alone says nothing about whose words should leave that slot.
        let mut keys = [format!("chat-session:{machine}:{session}"), pane_draft_key(machine, to)];
        draft_owner::for_switch(&state, &mut keys, machine, agent, folder);
        let [old, new] = keys;
        Self::carry_one(&state, old, new);
    }

    /// What the draft under the keys `from` holds goes under the keys `to`, and is let go of under `from`. What belongs to the conversation that is left (the edits of its messages, and
    /// the one that is open) is not carried.
    fn carry_under(from: &[String], to: &[String]) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let ([source], [target]) = (from, to) else { return };
        for (old, new) in draft_owner::moves(&state_dir, source.clone(), target) {
            Self::carry_one(&state_dir, old, new);
        }
    }

    fn carry_one(state: &Path, old: String, new: String) {
        let from = std::slice::from_ref(&old);
        let Some(mut draft) = crate::scrollsave::read_chat_draft_in(state, from) else { return };
        draft.edits.clear();
        draft.open_edit = None;
        if !draft.is_empty() && crate::scrollsave::write_chat_draft_in(state, &[new], &draft).is_ok() {
            crate::scrollsave::clear_draft_in(state, from);
        }
    }

    /// The words that were half typed in the box of the agent's own screen (`vendors::draft_frame::read`) go into the draft of the pane `to`,
    /// which takes the place of that screen as a Thread: after what the draft already holds, on a new line (what `carry_draft` brought from the
    /// Thread that went to the screen stays, and so do its files). The draft is written under the keys that the Thread reads it by, the session's
    /// as well where the session is known, so that an older draft of that session does not stand in front of the words. Nothing is typed into the
    /// agent: the words are copied from its screen into our field, once, and the Thread's view finds them where it finds any draft.
    pub(crate) fn carry_screen_words(machine: &str, to: u32, session: Option<&str>, words: &str, agent: &str, cwd: &Path) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let mut keys: Vec<String> = Vec::new();
        if let Some(session) = session.filter(|session| !session.is_empty()) {
            keys.push(format!("chat-session:{machine}:{session}"));
        }
        keys.push(pane_draft_key(machine, to));
        draft_owner::for_switch(&state_dir, &mut keys, machine, agent, cwd);
        draft_owner::message_keys(&state_dir, &mut keys, session, false, true);
        let mut draft = crate::scrollsave::read_chat_draft_in(&state_dir, &keys).unwrap_or_default();
        let text = crate::vendors::draft_frame::joined(&draft.text, words);
        if text == draft.text {
            return;
        }
        draft.text = text;
        let _ = crate::scrollsave::write_chat_draft_in(&state_dir, &keys, &draft);
    }

    /// The messages that the agent of the Thread in a pane held in its own queue when a switch breaks its turn off (`waiting`: the words and the files of each, in the order they were
    /// sent) go into the draft of the pane `to`, IN FRONT of what the draft holds, a paragraph for each: the queue ends with the adapter that the pane ran, and a stop gives the same words back
    /// in the field (`dropped_queue`), so what a person sent while the agent was busy is not lost with the switch. A file is attached once. The draft is written under the keys that the Thread
    /// reads it by, the session's as well where the session is known (`carry_screen_words`), and the Thread that comes back finds the words in its field where it finds any draft. What the draft holds
    /// is read the way a Thread reads its own (`own_first`): the number of the pane before the session's key, which a Thread of the same session that wrote it later holds the words of.
    ///
    /// The messages come back as `take_back_waiting` has them (`merged_waiting`): the indent of the first line of a message is kept, and a picture that a message placed in its words is a chip at its place. What
    /// the draft holds stays as it was, to the byte, and its chips and the places of its words move on with what came in front of them (`draft_waiting::put_first`).
    ///
    /// These words are the one copy of the messages that outlives the Thread, so they are written whole or not at all (`write_chat_draft_whole_in`): where the words and the messages together are more than a draft
    /// holds, or a folder cannot be written, nothing is cut and nothing is left half done (`NotKept`), and the draft that was there is as it was. `Ok(true)` is that they were written, `Ok(false)` that
    /// nothing came to be put in front (every message blank, with no file) and nothing was.
    #[cfg(test)]
    pub(crate) fn carry_waiting_messages(machine: &str, to: u32, session: Option<&str>, waiting: &[(String, Vec<String>)]) -> Result<bool, crate::scrollsave::NotKept> {
        Self::carry_waiting_of(machine, to, session, waiting, None)
    }

    pub(crate) fn carry_waiting_of(machine: &str, to: u32, session: Option<&str>, waiting: &[(String, Vec<String>)], source: Option<(&str, &Path)>) -> Result<bool, crate::scrollsave::NotKept> {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return Ok(false);
        };
        let mut keys = keys_for_waiting(machine, to, session);
        if let Some((agent, cwd)) = source {
            draft_owner::for_switch(&state_dir, &mut keys, machine, agent, cwd);
        }
        draft_owner::message_keys(&state_dir, &mut keys, session, false, true);
        let saved = crate::scrollsave::read_chat_draft_in(&state_dir, &own_first(&keys)).unwrap_or_default();
        Self::keep_waiting_in(&state_dir, &keys, saved, waiting)
    }

    /// `carry_waiting_messages` for the draft that this Thread holds in its field, before the Thread is let go of: the messages that wait are put in front of it and written under every key the Thread
    /// saves its words by (and the session's and the pane `pane`'s), so that a form switch can be refused while nothing is lost (`Workspace::switch_form_with`). What the Thread saves of its own field as it
    /// goes is the same words without the messages, and does not take the place of these (`draft_kept_for_switch`). The edits of the messages of the conversation that is left are not carried, as `carry_draft`
    /// has them. Where the draft is not written (`NotKept`) nothing was changed, the Thread included.
    pub(crate) fn keep_waiting_for_switch(&mut self, machine: &str, pane: u32, session: Option<&str>, waiting: &[(String, Vec<String>)], cx: &App) -> Result<(), crate::scrollsave::NotKept> {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return Ok(());
        };
        let mut keys = match self.terminal.read(cx).draft_scope_for(session) {
            Some(scope) => {
                let mut keys = vec![scoped_pane_draft_key(machine, pane, scope)];
                if let Some(session) = session.filter(|s| !s.is_empty()) {
                    keys.push(session_draft_key(machine, session, Some(scope)));
                }
                keys
            }
            None => {
                let mut keys = keys_for_waiting(machine, pane, session);
                self.owned_drafts(machine, &mut keys, cx);
                keys
            }
        };
        let current = self.draft_keys_all(cx);
        let assistant = self.terminal.read(cx).draft_scope_for(session).is_some();
        if assistant {
            for key in &mut keys {
                *key = self.draft_owner.assistant_key(&state_dir, key);
            }
        }
        for key in current {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        draft_owner::message_keys(&state_dir, &mut keys, session, assistant, true);
        let mut live = self.draft_now(cx);
        live.edits.clear();
        live.open_edit = None;
        if Self::keep_waiting_in(&state_dir, &keys, live, waiting)? {
            self.draft_kept_for_switch = true;
        }
        Ok(())
    }

    /// The switch that `keep_waiting_for_switch` was made for did not let go of the Thread: it goes on with its own words again, written as they stand in its field now.
    pub(crate) fn let_go_of_kept_waiting(&mut self, cx: &App) {
        if std::mem::take(&mut self.draft_kept_for_switch) {
            self.draft_save_now(cx);
        }
    }

    /// `waiting` put in front of `saved` and written whole under `keys` (`carry_waiting_messages`).
    fn keep_waiting_in(state_dir: &std::path::Path, keys: &[String], saved: crate::scrollsave::ChatDraft, waiting: &[(String, Vec<String>)]) -> Result<bool, crate::scrollsave::NotKept> {
        let (words, places) = merged_waiting(waiting);
        let files: Vec<String> = waiting.iter().flat_map(|(_, files)| files.iter().cloned()).collect();
        let Some(draft) = draft_waiting::put_first(saved, &words, placing::chips_of(&places), &files) else {
            return Ok(false);
        };
        if keys.is_empty() {
            return Err(crate::scrollsave::NotKept::Failed(std::io::ErrorKind::NotConnected.into()));
        }
        crate::scrollsave::write_chat_draft_whole_in(state_dir, keys, &draft)?;
        Ok(true)
    }

    /// What the field tells of a change, and what is read again where the library told nobody (`composer_settle`, `composer_let_go`): the field is empty or not, the draft is to be
    /// kept and the menu of what is written (`/`, `@`) follows the word at the caret.
    pub(super) fn composer_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.handover_words.as_ref().is_some_and(|words| words != &self.draft(cx)) {
            self.handover_words = None;
        }
        // A letter typed is the last step now: Undo takes it back, and not the chip that was taken off before it, nor the chip that a paste made; and Redo is the field's own, not the chip that Undo took away.
        self.detached.clear();
        self.pasted = None;
        self.taken_paste = None;
        // And not the rewrite that a plugin made of the draft: it is the last step only until the draft is written in.
        self.acts.let_go_of_change();
        self.placing_follows(cx);
        // A picture that the x took off comes back with its chip, where the field's Undo gives the chip back (`pictures_return`).
        self.pictures_return(cx);
        self.together_follows(cx);
        let empty = self.composer.read(cx).value().trim().is_empty();
        if empty != self.empty {
            // A first letter put away what the agent predicted (it is not shown again for the same prediction, though the field is emptied again), and the field says
            // its ordinary words (`address`).
            self.suggestion_typed_over(cx);
            self.empty = empty;
            self.address(window, cx);
            cx.notify();
        }
        self.draft_edited = true;
        // The Backspace that empties the field and the repeat of that same held key are one thing and not two (`take_back_chip`).
        self.last_typed = Some(widgets::now());
        self.draft_touch(cx);
        self.offer(cx);
    }

    /// Whether the input method has letters marked in the field, as the field last told of a step (`composing`): every step of a composition draws the field again, and the end of one
    /// that the system lets go of does not. A composition that was cancelled over words that were selected tells nobody either, and the words that its letters took are gone: where that leaves
    /// the field empty or not against what the Thread took it for, it is read as the change it is (`composer_changed`), as Escape stops a turn over an empty field and not over words.
    pub(super) fn composing_follows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let marked = self.composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some();
        let was = self.composing.replace(marked);
        if was && !marked && self.composer.read(cx).value().trim().is_empty() != self.empty {
            self.composer_changed(window, cx);
        }
    }

    /// A composition that the system let go of (`unmarkText`: a switch of input source, a click away) leaves its letters in the field and tells nobody, so that the field would be
    /// called empty, the draft would not be kept and the menu would not see the word until the next letter: Escape stops the turn over an empty field, as it should not over letters.
    /// They are read as the change they are before the key that comes after is dealt with, while the keyboard is in the field and no letters are marked any more.
    pub(super) fn composer_settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.composing.get() || !self.focus.is_focused(window) {
            return;
        }
        if self.composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some() {
            return;
        }
        self.composing.set(false);
        self.composer_changed(window, cx);
        self.restyle(cx);
    }

    /// The keyboard left the field in the middle of a composition: the letters stay in the field as they are, and are read as the change they are.
    pub(super) fn composer_let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing.replace(false) {
            self.composer_changed(window, cx);
            self.restyle(cx);
        }
    }

    pub(super) fn draft_touch(&mut self, cx: &mut Context<Self>) {
        if self.draft_task.is_some() {
            return;
        }
        self.draft_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let _ = this.update(cx, |this, cx| {
                this.draft_task = None;
                this.draft_save_later(cx);
            });
        }));
    }

    /// Writes the draft now where the pause in the typing has not written it yet: the window goes before the pause is over (`Workspace::keep_drafts`), and the pause goes with the view. Where no pause
    /// is waiting nothing is written: a Thread that has not read its draft back yet must not let go of it for a field that is empty, and what the last pause asked of the thread of the drafts is on its way.
    pub(crate) fn keep_draft(&mut self, cx: &App) {
        if self.draft_task.take().is_some() {
            self.draft_save_now(cx);
        }
    }

    /// A keystroke as the field takes it, for tests: the words are in the field, the field says it changed, and the pause in the typing begins. Nothing is written until the pause is over.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn typed_apart(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        self.composer_changed(window, cx);
    }

    /// The keys that `draft_save_now` writes the draft by: the ones this Thread has now, and every one it has looked under before.
    pub(crate) fn draft_keys_all(&self, cx: &App) -> Vec<String> {
        let mut keys = self.current_draft_keys(cx);
        // Once the pane announces a reserved session, a bare key from its
        // first frame cannot provide queued or scheduled messages for it.
        let terminal = self.terminal.read(cx);
        let assistant = terminal.draft_scope().is_some();
        if !keys.is_empty() && !assistant {
            for old in &self.draft_keys {
                if self.owned_before(old) && !keys.contains(old) {
                    keys.push(old.clone());
                }
            }
        }
        if let Some(state) = crate::scrollsave::draft_state_dir() {
            if assistant {
                for key in &mut keys {
                    *key = self.draft_owner.assistant_key(&state, key);
                }
            }
            draft_owner::message_keys(&state, &mut keys, terminal.session(), assistant, false);
        }
        keys
    }

    /// Recheck live claims at the point of saving. A session that this
    /// field read before another window claimed it is no longer writable.
    fn composer_write_keys(&self, cx: &App) -> Vec<String> {
        let mut keys = self.current_draft_keys(cx);
        self.draft_owner.writable(&mut keys);
        keys
    }

    /// A pending remote slot is only a crash copy. It cannot restore a field until its owner is known.
    pub(crate) fn restart_field(&self, cx: &App) -> Option<(Vec<String>, crate::scrollsave::ChatDraft)> {
        if self.draft_kept_for_switch {
            return None;
        }
        let draft = self.draft_now(cx);
        if draft.is_empty() && self.draft_task.is_none() {
            return None;
        }
        Some((self.composer_write_keys(cx), draft))
    }

    pub(crate) fn draft_save_now(&self, cx: &App) {
        if self.draft_kept_for_switch {
            return;
        }
        let mut keys = self.composer_write_keys(cx);
        let draft = self.draft_now(cx);
        if let Some(state_dir) = crate::scrollsave::draft_state_dir() {
            if keys.is_empty() && let Some(slot) = self.pending_draft(&state_dir, cx) {
                keys.push(slot);
            }
            if self.draft_owner.promote(&state_dir, &keys, &draft) { return }
            let _ = crate::scrollsave::write_chat_draft_in(&state_dir, &keys, &draft);
        }
    }

    /// The same words saved at a pause in the typing: taken here, written by the thread of the drafts (`scrollsave::later`), so that a disk that is busy with something else does not
    /// hold the next key up. Whatever reads or takes away a draft waits for it first, and `draft_save_now` (the field is let go of, the tab is closed, the window ends) has it on the disk when it returns.
    fn draft_save_later(&self, cx: &App) {
        if self.draft_kept_for_switch {
            return;
        }
        let mut keys = self.composer_write_keys(cx);
        let draft = self.draft_now(cx);
        if let Some(state_dir) = crate::scrollsave::draft_state_dir() {
            if keys.is_empty() && let Some(slot) = self.pending_draft(&state_dir, cx) {
                keys.push(slot);
            }
            if self.draft_owner.promote(&state_dir, &keys, &draft) { return }
            crate::scrollsave::write_chat_draft_later(state_dir, keys, draft);
        }
    }

    /// What stands in front of the field's own words in the draft that is saved, in the order that `draft_now` puts it: the draft that is put aside, what waits for the agent, and the draft that stood in the
    /// field before a message was taken back to be changed. None where nothing does. It is kept with the draft, so that a draft that no field can hold whole is read back as the places it was (`draft_front`).
    fn kept_in_front(&self) -> Option<crate::scrollsave::Front> {
        let (text, files) = self.with_apart(String::new(), Vec::new());
        let (text, files) = self.with_held(text, files);
        let (text, files) = self.with_stash(text, files);
        (!text.trim().is_empty() || !files.is_empty()).then_some(crate::scrollsave::Front { text, files })
    }

    /// What the field of this Thread holds now, as `draft_save_now` writes it: the words, the files, what waits for the agent, the draft that is put aside, the chips and the edits.
    pub(super) fn draft_now(&self, cx: &App) -> crate::scrollsave::ChatDraft {
        let text = self.composer.read(cx).value().to_string();
        let files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let words = text.len();
        let front = self.kept_in_front();
        // A message that is being changed has the field to itself (`edit_apart`): the draft that stood there before it is saved with it, in front, and comes back into the field.
        let (text, files) = self.with_apart(text, files);
        // What waits for the agent is not lost with the window: it is saved as part of the draft, and comes back into the field (`with_held`).
        let (text, files) = self.with_held(text, files);
        // A draft that is put aside (`draft_stash`) is not lost with the window either: its words stand in front of these, and come back into the field.
        let (text, files) = self.with_stash(text, files);
        // The words of a draft that is put aside come first (`with_stash`), so its chips keep the places they have in the slot; what goes in front of the words of the field moves the chips of
        // the field as far on as the words went.
        let mut chips = self.stash.as_ref().filter(|stash| !stash.text.trim().is_empty()).map(|stash| stash.chips.clone()).unwrap_or_default();
        if let Some(prefix) = &front {
            self.save_apart_chips(&prefix.text, &mut chips);
        }
        chips.extend(prompt_chips::kept(self.composer.read(cx).tokens(), text.len().saturating_sub(words)));
        let mut edits_map = self.edit_drafts.clone();
        let mut open_edit = None;
        if let Some(edit) = &self.editing {
            let ix = edit.ix;
            let words = edit.field.read(cx).value().to_string();
            let edit_files = edit.files.clone();
            let orig = self.terminal.read(cx).chat().and_then(|log| log.said_at(ix));
            let unchanged = orig.is_some_and(|(orig_text, orig_files)| words == orig_text && edit_files == orig_files);
            if (words.trim().is_empty() && edit_files.is_empty()) || unchanged {
                edits_map.remove(&ix);
            } else {
                edits_map.insert(ix, crate::scrollsave::SavedEdit { ix, text: words, files: edit_files });
                open_edit = Some(ix);
            }
        }
        crate::scrollsave::ChatDraft {
            text,
            files,
            edits: edits_map.into_values().collect(),
            open_edit,
            chips,
            front,
        }
    }

    /// The words that a tab that is closed has to carry in its record, when the Thread has no session to keep them under: the draft is found under the session where there is one
    /// (`current_draft_keys`), and under the number of the pane alone otherwise, which a closed pane lets go of (`draft_forget_pane_number`). None for a Thread whose words are kept
    /// by its session and for a field with nothing in it.
    pub(crate) fn draft_to_carry(&self, cx: &App) -> Option<crate::scrollsave::ChatDraft> {
        if self.draft_keys_all(cx).iter().any(|key| key.starts_with("chat-session:")) {
            return None;
        }
        Some(self.draft_now(cx)).filter(|draft| !draft.is_empty())
    }

    /// The words that a closed tab carried (`draft_to_carry`) go back under the number of the pane `pane` of `machine` (`""` is this computer), which a tab that is brought back keeps:
    /// the Thread that comes up in it looks there for them.
    pub(crate) fn put_words_back(machine: &str, pane: u32, draft: &crate::scrollsave::ChatDraft) {
        if let Some(state_dir) = crate::scrollsave::draft_state_dir() {
            let _ = crate::scrollsave::write_chat_draft_in(&state_dir, &[pane_draft_key(machine, pane)], draft);
        }
    }

    /// What the field of this Thread has kept on disk, under every key that `draft_save_now` writes it by, is let go of. The words in it went on as the first message
    /// of the Thread that takes its place (`Workspace::isolation_go_on`), and a draft that stayed would come back, unsent, in the pane that is given this number in the
    /// next window of the same folder of data, and in a Thread that is given this session.
    pub(crate) fn draft_forget(&self, cx: &App) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else { return };
        let keys = self.composer_write_keys(cx);
        crate::scrollsave::clear_draft_in(&state_dir, &keys);
    }

    /// What the field of this Thread has kept under the NUMBER of its pane is let go of, and what it kept under its session stays. For a Thread whose pane is gone (a tab that is closed:
    /// `Workspace::drop_pane`; a Thread that is put aside for a shell: `replace_with_shell`): the session is what a tab that is brought back and a Thread that is resumed look under, but
    /// nothing looks under the number of a pane that is gone except the first new tab that is given it after a restart (the new server numbers the panes again from the start), and
    /// that tab would show words that are not its own.
    pub(crate) fn draft_forget_pane_number(&self, cx: &App) {
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else { return };
        let numbers: Vec<String> = self.draft_keys_all(cx).into_iter().filter(|key| key.starts_with("chat-pane:")).collect();
        let mut fields = numbers.clone();
        self.draft_owner.writable(&mut fields);
        crate::scrollsave::clear_draft_in(&state_dir, &fields);
        // The messages that the agent may not have are the same: the session's file keeps them for the Thread that is resumed, the number's file would be read by a pane that is given the number.
        crate::sends_kept::clear_in(&state_dir, &numbers);
    }

    pub(super) fn restore_pending_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.pending_open_edit else { return };
        if self.editing.is_some() {
            self.pending_open_edit = None;
            return;
        }
        let can_open = self
            .terminal
            .read(cx)
            .chat()
            .is_some_and(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))));
        if can_open {
            self.pending_open_edit = None;
            self.open_edit(ix, window, cx);
        }
    }

    /// A saved draft as this field takes it. Where its files do not all find room in the field (a message carries `MOST_FILES`) the draft is cut where it was kept with a mark (`draft_front`): what stood in front
    /// comes back aside, in the slot that Control-S fills, and the field has what was its own; without a mark the files that have no room are aside. No file is let go of for want of room, nothing is sent, and a
    /// message that is sent from the field carries none of the files that are aside. A file that is gone since takes no room (`weights` has the ones that are there) and is not let go of: it stays in
    /// the field or in the slot with the others (`draft_missing`).
    fn set_apart_what_crowds(
        &self,
        saved: crate::scrollsave::ChatDraft,
        weights: &std::collections::HashMap<String, (u64, Option<usize>)>,
    ) -> (crate::scrollsave::ChatDraft, Option<draft_stash::Stash>) {
        let dir = context_dir();
        let is_pick = |path: &str| crate::browser::annotate::is_file(path, &dir);
        let here = |path: &str| weights.contains_key(path);
        let rules = draft_front::Rules { most: MOST_FILES, is_pick: &is_pick, room_for_pick: &crate::browser::annotate::room, here: &here };
        let (field, aside) = draft_front::place(saved, &rules);
        let aside = aside.map(|aside| Self::saved_stash(aside, weights))
            .filter(|stash| !stash.text.trim().is_empty() || !stash.files.is_empty());
        (field, aside)
    }

    fn saved_stash(aside: draft_front::Aside, weights: &std::collections::HashMap<String, (u64, Option<usize>)>) -> draft_stash::Stash {
        // A file that is not there stays in the slot with no size, and the slot is saved with it: it is told by name when the draft comes back into the field (`stash_files_back`), and the next save
        // before that does not forget it.
        let files: Vec<Attached> = aside
            .files
            .into_iter()
            .map(|path| {
                let (size, lines) = weights.get(&path).copied().unwrap_or((0, None));
                Attached { path, size, lines, pill: None }
            })
            .collect();
        let end = aside.text.len();
        draft_stash::Stash { text: aside.text, chips: aside.chips, files, selected: end..end, offers: Vec::new() }
    }

    /// The person started typing between the remote Hello and its account declaration.
    /// Keep the field intact, put the confirmed account's prior words aside with their
    /// attachments, and retire the crash copy only once the combined record is safe.
    fn keep_early_remote_words(&mut self, cx: &App) {
        let Some(state) = crate::scrollsave::draft_state_dir() else { return };
        let Some(slot) = self.confirmed_slot(cx) else { return };
        let mut keys = self.current_draft_keys(cx);
        if keys.is_empty() { return }
        if self.draft_now(cx).is_empty() {
            if self.draft_edited { self.retire_pending(&state, &slot); }
            return;
        }
        // Waking the same pane can declare the same account again. The saved
        // words then belong to the field already, not a second draft.
        if !keys.iter().any(|key| self.draft_keys.contains(key))
            && let Some(saved) = self.read_composer(&state, &self.draft_read_keys(&keys, cx))
        {
            if !saved.text.trim().is_empty() || !saved.files.is_empty() {
                let weights = draft_weights(&saved.files);
                let aside = draft_front::Aside { text: saved.text, files: saved.files, chips: saved.chips };
                let before = Self::saved_stash(aside, &weights);
                self.stash = Some(match self.stash.take() {
                    Some(own) => before.then(own),
                    None => before,
                });
            }
            for edit in saved.edits {
                self.edit_drafts.entry(edit.ix).or_insert(edit);
            }
        }
        self.draft_keys.extend(keys.iter().cloned());
        self.draft_owner.writable(&mut keys);
        if !keys.is_empty() && crate::scrollsave::write_chat_draft_whole_in(&state, &keys, &self.draft_now(cx)).is_ok() {
            self.retire_pending(&state, &slot);
        }
    }

    pub(crate) fn can_restore_assistant_draft(&self, cx: &App) -> bool {
        !self.draft_edited && self.empty && self.editing.is_none() && self.stash.is_none()
            && self.held.is_empty() && self.files.is_empty() && self.draft_now(cx).is_empty()
    }

    pub(crate) fn restore_assistant_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft_restore(window, cx);
        cx.notify();
    }

    pub(super) fn draft_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_early_remote_words(cx);
        self.restore_pending_edit(window, cx);
        // What waits for the agent stands in the strip, and the draft is saved with it for a window that is gone before the agent is up (`with_held`): read back into
        // this field while it waits, it would be in the field AND told, and stay in the field after it went.
        if self.draft_edited || !self.empty || !self.files.is_empty() || !self.held.is_empty() {
            return;
        }
        // The words of a draft that is put aside are in the saved draft too (`with_stash`): read back, they would be in the field AND in the slot.
        if self.stash.is_some() {
            return;
        }
        let keys = self.current_draft_keys(cx);
        if keys.is_empty() { return }
        if keys.iter().all(|k| self.draft_keys.contains(k)) {
            return;
        }
        for key in &keys {
            if !self.draft_keys.contains(key) {
                self.draft_keys.push(key.clone());
            }
        }
        let Some(state_dir) = crate::scrollsave::draft_state_dir() else {
            return;
        };
        let read = self.draft_read_keys(&keys, cx);
        let mut saved = self.read_composer(&state_dir, &read);
        // An external editor can replace a file too. Give it only aliases
        // this field is allowed to recover, after preserving unknown bytes.
        let mut editor = read.clone();
        self.draft_owner.editor_keys(&state_dir, &mut editor);
        if !editor.is_empty() && crate::draft_editor::left::adopt(&state_dir, &editor) {
            saved = self.read_composer(&state_dir, &read);
        }
        let Some(saved) = saved
            .or_else(|| self.legacy_resume_text(&state_dir, &read, cx)) else {
            return;
        };
        self.restore_saved_field(saved, window, cx);
    }

    /// Keep a retry in the composer. Never promote it to a held message or
    /// bring edits indexed by rows of the earlier conversation.
    pub(crate) fn field_for_resume(&self, cx: &App) -> Option<crate::scrollsave::ChatDraft> {
        if self.editing.is_some() || self.stash.is_some() || !self.has_draft(cx) {
            return None;
        }
        // begin_again_keeping_held transfers the queue exactly once. Snapshot
        // just the live input, with chip positions relative to its own bytes.
        let input = self.composer.read(cx);
        Some(crate::scrollsave::ChatDraft {
            text: input.value().to_string(),
            files: self.files.iter().map(|file| file.path.clone()).collect(),
            chips: prompt_chips::kept(input.tokens(), 0),
            ..Default::default()
        })
    }

    pub(crate) fn restore_resume_field(&mut self, saved: crate::scrollsave::ChatDraft, window: &mut Window, cx: &mut Context<Self>) {
        // The replacement can already hold the independent queue. Only the
        // untouched field is available, even if a newer reply was typed and erased.
        if self.draft_edited || !self.composer.read(cx).value().is_empty() || !self.files.is_empty()
            || self.editing.is_some() || self.stash.is_some() || !self.edit_drafts.is_empty() || self.pending_open_edit.is_some() {
            return;
        }
        self.restore_saved_field(saved, window, cx);
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    fn restore_saved_field(&mut self, saved: crate::scrollsave::ChatDraft, window: &mut Window, cx: &mut Context<Self>) {
        let weights = draft_weights(&saved.files);
        // A draft that no field can hold whole (more files than a message carries) comes back as the places that it was, and no file is let go of for want of room (`draft_front`).
        let (saved, aside) = self.set_apart_what_crowds(saved, &weights);
        if let Some(aside) = aside {
            self.stash = Some(aside);
        }
        if !saved.text.trim().is_empty() {
            self.composer.update(cx, |input, cx| input.set_value(prompt_chips::restored(&saved.text, &saved.chips), window, cx));
            self.caret_to_end_quietly(&saved.text, window, cx);
            self.empty = false;
        }
        for path_str in saved.files {
            if self.files.iter().any(|file| file.path == path_str) {
                continue;
            }
            // A file that is gone since the draft was kept (or is a folder now) is not put back as a chip that has a size: the agent could not read it, and the chip would say it could. It does not
            // go either: it stays in the field as the card of a file that is not there, and the next save keeps its path, so that the person sees what was lost, takes it off or attaches
            // the file again, and no message goes without it unknown to them (`draft_missing`).
            let Some(&(size, lines)) = weights.get(&path_str) else {
                self.keep_missing(path_str);
                continue;
            };
            if !self.room_for(&path_str) {
                continue;
            }
            self.files.push(Attached { path: path_str, size, lines, pill: None });
        }
        // A chip of a picture whose file the draft does not name (an earlier build kept the chip and let go of a file that was gone) is not left without one: the file is attached again where it is back,
        // and stands as the card of a file that is not there where it is not. The words and the places of the chips are as they were kept (`heal_chips_without_files`).
        self.heal_chips_without_files(cx);
        for edit in saved.edits {
            self.edit_drafts.entry(edit.ix).or_insert(edit);
        }
        if saved.open_edit.is_some() && self.editing.is_none() {
            self.pending_open_edit = saved.open_edit;
        }
        self.restore_pending_edit(window, cx);
    }

    /// What the list is told when the conversation changes: rows that came, and rows that are not as they
    /// were.
    pub(super) fn sync(&mut self, cx: &mut Context<Self>) {
        #[cfg(test)]
        let _in = counted::phase(Phase::Sync);
        // A stop that the person asked for is kept for as long as its subagent is in the roster: the id of one that left it and comes again is another job's, and is not shown stopped.
        if !self.cancelled_subagents.is_empty() {
            let roster: HashSet<String> = self.terminal.read(cx).chat().map(|log| log.subagents.iter().map(|sub| sub.id.clone()).collect()).unwrap_or_default();
            self.cancelled_subagents.retain(|id| roster.contains(id));
        }
        // The end of a turn is the moment that the prompt cache was last used: it is noticed as the program's news comes, with the tab in front or not (`cache_hint`).
        self.cache_look(cx);
        // The pictures that the agent's calls of computer use brought go to the card of the windows it looks at, as they come (`computer_card.rs`). It is read from the data before any early
        // return below, so that what the rows are ready for or what is drawn of them never decides what the card is given.
        self.feed_computer_card(cx);
        // A refusal of the last ask of the sessions' window is answered first, so that its red note is a quiet line by the time the rows are read
        // (`notes/new_tab.rs`, `fix198` t2).
        self.open_refused_by_itself(cx);
        // The folder that the rows say a file from is the one the engine last said (b777): a word compared, and the disk asked only when it changed.
        self.folder_forms_sync(cx);
        // The cards of the reviews that an earlier window kept for this Thread's session are read once, as soon as the session is known (`reviewer::kept`).
        self.verdicts_load(cx);
        // What was said while the agent was on its way goes in the frame in which it is up, before anything below can return. What a Thread that
        // came before this one left waiting (`Try again`) is taken first, so that it goes the same way.
        self.adopt_pending_words(cx);
        // What the Task has cost is looked at here too: an agent that was at work when the budget ran out is stopped in the moment its cost is told (`budget_guard.rs`).
        self.budget_look(cx);
        self.flush_held(cx);
        // The offer of `Continue where it stopped` is for the Thread as it came back, and is put down once a turn runs or a message is said in it.
        self.settle_continue_offer(cx);
        // What was said and is not yet in the rows is asked of them once they are to be read, and the file of it is written when it changed (`unsent.rs`).
        self.sends_follow(cx);
        self.follow_login(cx);
        // The message that was set for a later moment is taken in from its file, once, and the file is written when it changed (`later_send.rs`).
        self.later_follow(cx);
        // A change of the model or of the effort that the agent makes by itself is said in the Thread at once (`model_change.rs`).
        self.watch_the_model(cx);
        // The card that asks before a switch of agent ends what it left running goes when there is nothing left to ask about (`leaving.rs`).
        self.settle_leaving(cx);
        // The card that shows what another agent would receive goes where a turn began, and is made again where the Thread changed under it (`handoff_preview.rs`).
        self.settle_handoff_preview(cx);
        // The card that shows a run of messages to be copied is made again where the Thread changed under it, and says so where the run is gone (`range_copy.rs`).
        self.settle_range_copy(cx);
        // The box that edits his message holds only while its message is still one that can be edited (a turn that began, or a list that was
        // cut under it, closes it).
        if let Some(ix) = self.editing.as_ref().map(|edit| edit.ix) {
            let holds = self
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.items.get(ix).is_some_and(|item| edit_box::editable(item, &chat_msgs::Now::of(log))));
            if !holds {
                self.close_edit(None, cx);
            }
        }
        // While a session replay is still in progress (`State::Loading`), the list of messages is hidden by `States`
        // (`hides_the_list`), so we skip rebuilding `slots`, `tree` and `sigs` on intermediate batches and run once
        // when `Hello { ready: true }` arrives.
        if self.states.read(cx).hides_the_list(cx) {
            return;
        }
        // What the person had open in this Thread when the window last had it is opened again, once the conversation is told from its session (`open_rows`).
        self.open_rows_restore(cx);
        // The links to issues and pull requests that came with the last answers are told to the window, once, when the Thread rests (`g5`).
        self.links_look(cx);
        let Some(log) = self.terminal.read(cx).chat() else {
            return;
        };
        // The rows of a preview are drawn at once, though the agent is not up: they are what the Thread has to show while it starts. So are the rows
        // that a switch of agent carried over from the one before (`ChatLog::voices`, put by the window with the agent that said each): they are
        // the Thread's own, and the new agent has told nothing yet that could change them (build81 b6: a switch is drawn in its first frame). So is the
        // first message that the person said before the agent was up (`ChatLog::early_row`): it is not the agent's to tell, and it is on the screen in the
        // frame it was said.
        if !log.ready
            && !log.over
            && !log.login
            && !log.who.is_empty()
            && !log.previewing()
            && log.voices.is_empty()
            && log.early_row().is_none()
            && log.items.iter().any(|item| !matches!(item, Item::Note { .. }))
        {
            return;
        }
        // The rows that were shown were replaced whole (the agent is up and told the session, or it was told that there is none to tell): the
        // list is made again from the top, and nothing of the old rows is looked at again (`rebuild_after_swap`).
        if log.swaps != self.swaps {
            self.rebuild_after_swap(cx);
            return;
        }
        if log.ready && !log.over {
            self.restarting = false;
        }
        // The words of a spoken call that a line stands for have no row (`call_fold.rs`): which they are is read off the log each time, so that a mark that was just put on a message (`sends_follow`), a call that
        // began or ended and a call whose words were asked for all show here, with no change in what the agent told.
        let talk = self.talk_now(log);
        let talk_moved = talk != self.talk;
        // A step of the pace of the answer that is being written changes what is in view with no change in the log (see `reveal`).
        if log.told == self.told && !talk_moved && !std::mem::take(&mut self.reveal.dirty) {
            return;
        }
        let told = log.told;
        let away = self.reader_is_away(cx);
        // The answer that is being written, whether it is paced or not, is not whole: the beginning of a printed call at its end is held back (`code_blocks::blocks_held`). A message
        // that waits behind it is not its end (`ChatLog::writing_item`).
        self.said_blocks.set_writing(log.writing_item());
        self.reveal.advance(log, &self.said_blocks, away, reveal::allowed(), reveal::clock(cx));
        // The row of the answer that is let into view grows with the rows that came after it below it: the end of the list begins at it for a moment (`glide`).
        self.glide.pace_looked(self.reveal.paced_item(), widgets::now());
        // Whom it is with, and where the head of an agent is wanted: ONE rule, read off the log each time (`heads::of`), so that a Thread has the same
        // heads however it came to be. A list that only grew (another agent began to speak) has the new place drawn from here on; one that changed any
        // other way (a second agent came where there was one, so the first has a head now) is made again whole: the slots that were set before it
        // know nothing of the head.
        if !log.who.is_empty() && log.who != self.who {
            self.who = log.who.clone();
        }
        let heads = heads::of(log);
        if heads != self.heads {
            let grown = !self.heads.is_empty() && heads.starts_with(&self.heads);
            self.heads = heads;
            if !grown && !self.sigs.is_empty() {
                self.rebuild_after_swap(cx);
                return;
            }
        }
        let initial_long = self.sigs.is_empty() && self.from == 0 && log.items.len() > chat_msgs::FIRST;
        let initial_target = initial_long.then(|| chat_msgs::first_from(&log.items));
        let from = initial_target.unwrap_or(self.from);
        let seen = if initial_long { 0 } else { self.from + self.sigs.len() };
        let grew_cleanly = log.items.len() >= self.slots.len() && self.waiting == 0;
        // The slots of the turns that were kept are of the history that they were set with: when the Thread is told that more of its first items
        // were told again (`Event::Resumed` comes after them), the turns that were set as ones that go on are set again, from the first.
        // The turns before the last are as they were only where the same words are left out of them: a change of that sets all of the slots again, as a change of the history does.
        let turn_cut = if grew_cleanly && !self.slots.is_empty() && log.history == self.history && !talk_moved {
            let last = log.items[..self.slots.len()].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).unwrap_or(0);
            // The turn is set from the message that opened it: a message that was steered into a turn that goes on is a part of it (b5053), and the calls that its permissions are paired
            // with, and the tasks that its end counts, may stand before it.
            let last = super::list_slots::turn_opening(&log.items, log.history, last);
            // A question that says again the one before it is set with the tries before it: their ends are folded by what comes after.
            chat::first_try(&log.items, last)
        } else {
            0
        };
        #[cfg(test)]
        counted::switch(Phase::Tree);
        // The turns before the last are as they were: what was made of them is kept where it stands and is not copied for each word that comes (`of_from_taking`, `slots_hiding_in`).
        self.tree = chat_tools::Tree::of_from_taking(&log.items, turn_cut, std::mem::take(&mut self.tree));
        // What goes on after the turn that began it is at work in a turn that is over (`ChatLog::going_on`).
        self.tree.carry(&log.items, &log.going_on);
        #[cfg(test)]
        counted::switch(Phase::Slots);
        let mut slots = std::mem::take(&mut self.slots);
        let was = slots_hiding_in_talk(self.hide_calls, self.thought_rows, self.calls, log.history, &log.items, &self.heads, &self.tree, &talk, turn_cut, &mut slots, self.read_mark);
        self.history = log.history;
        self.talk = talk;
        #[cfg(test)]
        counted::switch(Phase::Signs);
        let prev_last_plan = self.render_summary.last_plan;
        let prev_last_footer = self.render_summary.last_footer;
        self.render_summary = RenderSummary::compute_from(log, &self.tree, turn_cut, &self.render_summary);
        let now_last_plan = self.render_summary.last_plan;
        let now_last_footer = self.render_summary.last_footer;
        let can_incremental_from_cut = grew_cleanly
            && turn_cut > from
            && self.sigs.len() > turn_cut - from
            && prev_last_plan == now_last_plan
            && prev_last_footer == now_last_footer;
        // The signatures of the turns before the last stay where they are, and are not copied for each word that comes (`signatures_updated`).
        let was_sigs = if can_incremental_from_cut {
            signatures_updated(log, &slots, from, &self.tree, turn_cut, &mut self.sigs, now_last_plan)
        } else {
            let whole = signatures_from_with_tree(log, &slots, from, &self.tree);
            WasSigns::whole(std::mem::replace(&mut self.sigs, whole))
        };
        #[cfg(test)]
        counted::switch(Phase::Sync);
        let waiting = std::mem::replace(&mut self.waiting, waiting_at_end(log));
        // The rows are those of the items from `from` on, so that the ones that came are the items from here.
        if widgets::moves() && !initial_long {
            let now = widgets::now();
            note_arrivals(&mut self.arrived, was_sigs.len(), &self.sigs, now);
            // A message that waited and was taken has a row now, where it has no more than the line over the field before.
            note_taken_from(&mut self.arrived, &log.items, &was.slots, was.at, &slots, from, &self.sigs, now);
        }
        // The end of a turn that comes now is stamped with the time it came, whether it is that of this turn or of a replay; so is what the
        // user says (the time of day in the pill that shows over it while it is pointed at). The moment is the one that the row reads as now
        // (`when::wall`, which carries a script's tick too), so that a stamp made after a night is of today and not of a day the window never lived.
        let stamp_from = if grew_cleanly { turn_cut.max(from) } else { from };
        sync_stamps_from(&mut self.stamps, &log.items, stamp_from, when::wall());
        // What the agent told again from the session's own history was not said now, and the moment it was loaded is no time of its words
        // (b570): its stamps, made before `Event::Resumed` said that it is a replay, are taken away, and `ChatLog::told_time` is what shows.
        let replayed = log.history.max(log.preview_rows());
        if replayed > 0 {
            self.stamps.retain(|&at, _| at >= replayed);
        }
        // The time of a message is the moment it was seen to come, which a replay, a burst and the first moments of the view are not (see `when`).
        self.moments.whens.look(&log.items, stamp_from, log.history.max(log.preview_rows()), widgets::now(), when::wall());
        if let Some(new_items) = log.items.get(seen..) {
            if new_items.len() > MOST_RECALLED {
                let mut recent: Vec<(&str, &[String])> = Vec::with_capacity(MOST_RECALLED);
                for item in new_items.iter().rev() {
                    if let Item::User { text, files, queued: false } = item {
                        let trimmed = text.trim();
                        if (!trimmed.is_empty() || !files.is_empty()) && recent.last().copied() != Some((trimmed, files.as_slice())) {
                            recent.push((trimmed, files.as_slice()));
                            if recent.len() == MOST_RECALLED {
                                break;
                            }
                        }
                    }
                }
                for (text, files) in recent.into_iter().rev() {
                    self.recall.push(text, files);
                }
            } else {
                for item in new_items {
                    if let Item::User { text, files, queued: false } = item {
                        self.recall.push(text, files);
                    }
                }
            }
        }
        // What belongs to a message that is gone is let go of: a handle of the focus for each message that ever had its buttons drawn
        // would be kept for good, and the tick of Copied would be on the message that has its place now.
        if log.items.len() < seen {
            self.strips.borrow_mut().retain(|at, _| *at < log.items.len());
            self.said_blocks.borrow_mut().retain(|at, _| *at < log.items.len());
            if self.copied.is_some_and(|(at, _)| at >= log.items.len()) {
                self.copied = None;
            }
        }
        if !self.took.is_empty() || log.working.is_some() {
            note_times_from(&mut self.took, &log.items, stamp_from);
            if log.working.is_none() {
                let now = std::time::Instant::now();
                for seen in self.took.values_mut() {
                    if seen.took.is_none() {
                        seen.took = Some(seen.at_work(now));
                    }
                }
            }
        }
        // The look at what each helper's card holds, to know when a helper last spoke (a helper whose call never ends goes quiet, and the row says so).
        subagent_card::note_words(&mut self.helper_spoke, &log.items, &self.tree, &self.took, std::time::Instant::now());
        // What the agent wrote since the last look, and any message taken from the queue into the transcript, count for a reader who is away
        // from the end of the conversation: away is further than `scroller::RETAKE` from it, the measure of the way back to the latest (see `motion::at_the_end`). A turn that the reader sent straight
        // into the transcript goes to the end whatever they were reading; a message taken from the queue and what the agent does go there only
        // while the reader is at the end.
        let (came, arrived, took_queued) = motion::arrived_drawn(&log.items, seen.max(from), waiting, self.waiting);
        // The message that the reader sent, once it is among the items, is no longer in flight (see `latest`).
        self.rest.latest.arrived(&log.items);
        // The end that the reader is at is the end of the list, as far below its box as the way back to the latest counts it (`below`): the same for a last row that is drawn and for one that is
        // laid out for its overdraw only, and for an item that has no row (a message that waits, a question).
        let goes = motion::goes_to_end(came, Some(self.list.read(cx).below()));
        self.told = told;
        let scrolled_up = self.reader_is_away(cx);
        // What waited was taken back: only the rows from the first that is not as it was are told as new, and what was opened stays
        // open. Any other loss of rows is that it began again.
        let shrank = self.sigs.len() < was_sigs.len();
        let kept = if shrank { was_sigs.kept(&self.sigs) } else { 0 };
        // A note of the window's own that was taken off the end (`retracted`) is taken back as a message that waited is: nothing that was open shuts.
        // The rows that went are counted, not the rows from the first that is not as it was: a row before the note may be drawn another way with the
        // note gone (an answer's copy line stands in the room above the next row, `Slot::over`), and that is no sign that the Thread began again.
        let retracted = std::mem::take(&mut self.retracted);
        let taken_back = shrank && (was_sigs.len() - kept <= waiting || (retracted > 0 && was_sigs.len() - self.sigs.len() <= retracted + waiting));
        self.unread = if shrank && !taken_back {
            0
        } else {
            motion::unread_after(self.unread, arrived, scrolled_up && !goes)
        };
        let at_end = !scrolled_up;
        let window_active = cx.active_window().is_some() || std::env::var_os("CURSIO_SCRIPT").is_some();
        let mark = if shrank && !taken_back {
            log.items.len()
        } else {
            let prev = self.read_mark.unwrap_or(log.items.len()).min(log.items.len());
            if log.items.len() != seen || came == motion::Came::You {
                unread::mark_after(prev, log.items.len(), at_end, window_active, came)
            } else {
                prev
            }
        };
        self.read_mark = Some(mark);
        let began = shrank && !taken_back || initial_long || (was_sigs.len() == 0 && from == 0 && log.items.len() > chat_msgs::FIRST);
        // The rows that are left out are looked for again when it began again, and when the conversation has grown to twice what is
        // built while the reader is at its end and has not asked for more: the top is let go, as it is far from sight (see `window`).
        let target = initial_target
            .or_else(|| (began || (!self.widened && self.sigs.len() >= 2 * chat_msgs::FIRST)).then(|| chat_msgs::first_from(&log.items)));
        // The reader is at the end (or has not looked yet: the list that has not been laid out is not following anything, and is not
        // scrolled up either).
        let moves_on = !began && target.is_some_and(|target| target > from) && !self.list.read(cx).is_scrolled_up();
        let view_from = target.filter(|_| began || moves_on).unwrap_or(from);
        let fresh_at = unread::first_unread(&log.items, mark).map(|first| unread::carrier(&log.items, &slots, first).max(view_from));
        let again = log.retry().map(|retry| retry.row);
        for at in 0..slots.len() {
            let wanted = fresh_at == Some(at);
            if slots[at].fresh != wanted {
                slots[at].fresh = wanted;
                if at >= from
                    && let Some(sig) = self.sigs.get_mut(at - from)
                {
                    *sig = signature_at(log, &slots, &self.tree, at, &log.items[at], again, now_last_plan);
                }
            }
        }
        // The fresh line is the same in the turns before the cut as it was: the slots then were as many as the cut, and the same of them were fresh.
        let cut_fresh_same = turn_cut <= was.at + was.slots.len()
            && slots.get(..turn_cut).is_some_and(|new| was.fresh_before.iter().copied().eq(new.iter().enumerate().filter(|(_, slot)| slot.fresh).map(|(at, _)| at)));
        #[cfg(test)]
        counted::switch(Phase::Rows);
        let rebuilt = target.filter(|_| began || moves_on).map(|target| {
            let rows = if target == from && self.sigs.len() == log.items.len().saturating_sub(from) {
                std::mem::take(&mut self.sigs)
            } else if target > from && self.sigs.len() == log.items.len().saturating_sub(from) {
                self.sigs[target - from..].to_vec()
            } else {
                signatures_from_with_tree(log, &slots, target, &self.tree)
            };
            (target, rows)
        });
        self.slots = slots;
        // The row that is the way to the earlier ones is the first of the list while rows are left out.
        let lead = usize::from(from > 0);
        if let Some((target, rows)) = rebuilt {
            if shrank && !taken_back {
                // It began again: all of it is to be told as new, and what was opened is shut.
                self.flipped.clear();
                self.began_again();
                self.folds.clear();
                self.stamps.clear();
                self.moments.whens.restart(log.items.len(), widgets::now());
                self.strips.borrow_mut().clear();
                self.said_blocks.borrow_mut().clear();
                self.copied = None;
                self.moves.get_mut().clear();
                self.widened = false;
                self.hunk_states.clear();
                self.kept_turns.clear();
                self.revert_confirm = None;
                self.revert_ask = None;
                self.cancelled_subagents.clear();
            }
            self.arrived.clear();
            self.from = target;
            self.sigs = rows;
            // What was made for the rows that are above the built ones now (the blocks of their answers, the stops of the keyboard that their rows asked for) is let go of: it is made again where
            // the person asks for those rows (`widen_to`), and a Thread that is lived in for a day does not keep a copy of every answer it said and a handle for every row it showed.
            self.said_blocks.borrow_mut().retain(|at, _| *at >= target);
            self.strips.borrow_mut().retain(|at, _| *at >= target);
            self.let_go_of_stops_above(target);
            self.rows = build_rows_range(log, &self.slots, &self.sigs, target, target..log.items.len(), now_last_footer, &self.said_blocks);
            let count = self.rows.len() + usize::from(target > 0);
            self.list.update(cx, |list, cx| list.reset(count, cx));
            return;
        }
        // The rows of the turns before the last stay where they are, as their signatures do (`shared` of them): what stood from the cut on is what the list is told about.
        let (shared, before_rows) = if can_incremental_from_cut && cut_fresh_same {
            let keep_rows = self.rows.partition_point(|entry| entry.ix < turn_cut);
            let old = self.rows.split_off(keep_rows);
            self.rows.reserve(log.items.len() - turn_cut);
            self.rows.extend(build_rows_range(log, &self.slots, &self.sigs, from, turn_cut..log.items.len(), now_last_footer, &self.said_blocks));
            (keep_rows, old)
        } else {
            let now_rows = build_rows_range(log, &self.slots, &self.sigs, from, from..log.items.len(), now_last_footer, &self.said_blocks);
            (0, std::mem::replace(&mut self.rows, now_rows))
        };
        let old_len = shared + before_rows.len();
        if taken_back {
            let kept_rows = shared + before_rows.iter().zip(&self.rows[shared..]).take_while(|(a, b)| a.same_layout(**b)).count();
            self.list.update(cx, |list, cx| list.splice(lead + kept_rows..lead + old_len, self.rows.len() - kept_rows, cx));
            return;
        }
        if self.rows.len() >= old_len
            && before_rows.iter().zip(&self.rows[shared..]).all(|(a, b)| a.ix == b.ix && a.part == b.part)
        {
            let mut changed_ranges: Vec<std::ops::Range<usize>> = Vec::new();
            for (r, (old, now)) in before_rows.iter().zip(&self.rows[shared..]).enumerate() {
                if !old.same_layout(*now) {
                    let row = lead + shared + r;
                    if let Some(last) = changed_ranges.last_mut().filter(|range| range.end == row) {
                        last.end = row + 1;
                    } else {
                        changed_ranges.push(row..row + 1);
                    }
                }
            }
            let added = self.rows.len() - old_len;
            if added > 0 {
                // The rows that are added to the parts of an answer that was cut into rows already are rows that came (see `glide`).
                self.glide.grew(super::glide::parts_that_came_from(shared, &before_rows, &self.rows, lead, |ix| self.said_blocks.first_cut_of(ix)), widgets::now());
            }
            if added > 0 || !changed_ranges.is_empty() {
                self.list.update(cx, |list, cx| {
                    if added > 0 {
                        list.append(added, cx);
                    }
                    for range in changed_ranges {
                        list.remeasure_items(range, cx);
                    }
                    // The reader is a scroll of less than a row from the end, or has said something: the list goes with what came.
                    if (added > 0 || took_queued) && scrolled_up && goes {
                        list.scroll_to_end(cx);
                    }
                });
            }
        } else {
            let kept_rows = shared + before_rows.iter().zip(&self.rows[shared..]).take_while(|(a, b)| a.same_layout(**b)).count();
            let new_len = self.rows.len();
            // The turn ended while the last words of its answer were being let out: the next block of the answer is put in above the footer, and comes by the glide (see `glide`).
            let came = super::glide::parts_that_came_before_rows_from(shared, &before_rows, &self.rows, lead, |ix| self.said_blocks.first_cut_of(ix));
            if !came.is_empty() {
                self.glide.grew(came, widgets::now());
            }
            self.list.update(cx, |list, cx| {
                list.splice(lead + kept_rows..lead + old_len, new_len - kept_rows, cx);
                if scrolled_up && goes {
                    list.scroll_to_end(cx);
                }
            });
        }
    }

    /// Sends what is written to the agent. A question that waits is let go of first (`Skipped`) and the words go on as a steer: the card
    /// has its own field for an answer in words (see `ask_dock`).
    pub(super) fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send_with(send_ways::SendKey::Plain, window, cx)
    }

    /// `send`, for what is written by the window around the Thread: the words of a dictation that ended with a send word are sent as Return sends them.
    pub fn send_written(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send(window, cx)
    }

    /// `send`, as the key that asked does it. Command and Return, while a turn is at work and the agent takes a message into it, sends the
    /// message in at once as `Send now` on a message that waits does; in every other state it is what Return is (`send_ways`).
    pub(super) fn send_with(&mut self, key: send_ways::SendKey, window: &mut Window, cx: &mut Context<Self>) {
        self.send_inner(key, false, window, cx);
    }

    pub(super) fn send_reviewed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send_inner(send_ways::SendKey::Plain, true, window, cx);
    }

    fn send_inner(&mut self, key: send_ways::SendKey, reviewed: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.stop_audio(true, cx) { return }
        let audio = self.attach.audio.is_some();
        if audio && (!self.audio_current(cx) || self.edit_session.is_some() || self.restarting
            || self.terminal.read(cx).picks_wait || self.terminal.read(cx).pointer_waits
            || self.isolation_now(cx).is_some_and(|isolation| isolation.worktree || isolation.making.is_some())
            || self.terminal.read(cx).chat().is_none_or(|log| log.working.is_some() || waiting_at_end(log) > 0 || log.asked().is_some())) {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Send the attached draft when the Thread is ready."), cx));
            return;
        }
        // The spent budget of the Task stands over the field: nothing is said until it is answered, and what was written stays in the field
        // (`budget_guard.rs`: the cost is read again here, for another Thread of the Task may have spent it since).
        self.budget_look_again(cx);
        if self.words_wait() {
            return;
        }
        if let Some(edit_session::Subject::Message { owner, .. }) = self.edit_session.as_ref().map(|session| &session.subject) {
            let now = self.who_now(cx);
            if let Some(reason) = held::queue_change(owner, &now) {
                self.quiet_once(reason, cx);
                return;
            }
        }
        if self.files.is_empty() {
            self.handover_check = None;
        } else if self.handover_check.as_ref().is_some_and(|check| !check(cx, &self.attached())) {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Attachment review expired. Remove the files and hand them over again."), cx));
            return;
        }
        if !reviewed && self.review_mentions(window, cx) {
            return;
        }
        // What is written on the page of an assistant goes on into its conversation, which is this Thread's own: the page gives way to the list, and no other Thread is begun (`assistant_space.rs`). It gives
        // way before anything can refuse the press, for a refusal is said in the Thread (a file that is not there, a goal that is too long) and the page stands in front of the Thread: the person
        // would find the field as it was and no word of why. Nothing of the field changes by it.
        if self.blocked_command(self.composer.read(cx).value().as_ref(), cx) {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Blocked in assistant settings"), cx));
            return;
        }
        let from_page = self.space_is_up() && (!self.composer.read(cx).value().trim().is_empty() || !self.files.is_empty());
        if from_page {
            self.leave_space(cx);
        }
        // The goal is being written again (`edit_session`): what Send does here is make it again with these words.
        // A file of the draft that was not there when it came back is still in the field, as a card that says so: the message does not go without it, whatever the Thread is waiting for, and the
        // words and the other files stay as they are. The person takes the card off or attaches the file again (`draft_missing`).
        if self.finish_goal_edit(window, cx) || self.refuses_missing(cx) {
            // Nobody was reading the Thread while the page stood in front of it, and the place that the list was left at (or came back to by a restart) is not what the person is to find: what the
            // press was told is at its end.
            if from_page {
                self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            }
            return;
        }
        let (ready, over) = self.terminal.read(cx).chat().map_or((false, true), |log| (log.ready, log.over));
        // A message typed in a Thread whose agent ended is the way back (b2415): the Thread begins again in this place, going back to its session, and the words go the moment
        // the agent is ready. With nothing typed the press is the band's button.
        if over && self.resumes_on_message(cx) {
            return self.resume_with_message(window, cx);
        }
        // The options that the person picked are still to be asked of an agent that is up (`Terminal::picks_wait`), or the window has first words of its own for it that are not settled yet
        // (`Terminal::pointer_waits`: the pointer of a switch, the brief of a return): what is said waits for them as it waits for an agent that is not up, and `flush_held` tells it after them.
        let ready = ready && !self.terminal.read(cx).picks_wait && !self.terminal.read(cx).pointer_waits;
        // The agent is on its way: what is said waits for it in the window and goes when it is up (`held`). A person is never refused for the
        // time that an agent takes to start.
        let waits = !ready && !over && self.takes_words(cx);
        if (!ready && !self.restarting && !waits) || over {
            // A Thread that did not open takes typing in its field like any other, so Enter has to say where it went: the card above the field
            // has the way on (`Try again`), and one grey line under its buttons says that this is why nothing was sent. Only a press that
            // had nothing that could wait is told so: what waits stays in the strip, and `Try again` sends it (`carry_over`).
            let wrote = !self.composer.read(cx).value().trim().is_empty() || !self.files.is_empty();
            if wrote && self.held.is_empty() && self.terminal.read(cx).chat().is_some_and(chat_states::did_not_open) {
                self.terminal.update(cx, |terminal, cx| terminal.note(tr!(chat_states::NOT_SENT_NOT_OPEN), cx));
            }
            return;
        }
        // What the field says to the agent: its words, with a label where a picture of the files stands in them, and the files in the order that the labels count (`placing.rs`). Where no picture
        // stands in the words this is the words as they are, and the files as they were put in.
        let raw = self.composer.read(cx).value().to_string();
        let told = self.said_now(&raw, cx);
        let text = told.text.trim().to_string();
        // Before the agent is up the windows of its screen cannot open (they read what it has told): the Thread says so.
        if !ready && self.answer_sheet_before_up(&text, window, cx) {
            return;
        }
        // `/settings` in a Thread of an agent that has a sheet is that agent's settings, in this window: it is not said to the agent. The
        // exact word and the typed one (words after it, files with it, any case: `Said::Sheet`) are ONE door, `open_settings_by_command`.
        if ready && text == "/settings" && !audio && self.files.is_empty() && self.settings_door(cx).is_some() {
            self.leave_the_command(window, cx);
            self.open_settings_by_command(window, cx);
            return;
        }
        // What a mention names is still being read: the message waits for it, as it is not to go without what it names.
        if !self.mentions.reading.is_empty() {
            return;
        }
        // A plan that waits to be approved is answered in the field (b2058): Return on an empty field implements it, as the field says. Words are not this: they let the
        // question go and go on as a steer, below.
        if text.is_empty() && !audio && self.files.is_empty() && self.plan_waits_in_field(cx) {
            self.ask_act(ask_card::Act::Allow, window, cx);
            return;
        }
        // Files alone can be sent. When the field is empty and queued messages wait while the agent is idle (for instance, a queue that
        // came back on `session/load` after a crash), Return or Send starts the front queued message; not while a question waits (the
        // card has the keyboard then).
        if text.is_empty() && !audio && self.files.is_empty() {
            let first_waiting = self.terminal.read(cx).chat().and_then(|log| {
                if log.asked().is_some() || log.working.is_some() {
                    return None;
                }
                log.items.iter().find_map(|item| match item {
                    Item::User { text, queued: true, .. } => Some(text.clone()),
                    _ => None,
                })
            });
            match first_waiting {
                Some(queued_text) => {
                    if self.tell(&chat::Input::SendNow { at: 0, text: queued_text }, cx) {
                        cx.notify();
                    }
                }
                // Nothing to send and nothing that waits: Command and Return is `Keep all` of the card at the end of the turn that ended (b3611). Return alone is not it.
                None if key == send_ways::SendKey::Command => {
                    self.keep_last_turn(cx);
                }
                None => {}
            }
            return;
        }
        // A command of the window's own (`/model`, `/new`) is run here and is not said to the agent, which would take it for words. Before the
        // agent is up there is none to run (`chat_offer::said` says `The Thread is not ready yet.`), and the agent's own words wait with the rest.
        if !audio && self.files.is_empty() && self.run_typed(&text, window, cx) {
            return;
        }
        // The screen control of this Thread hears typed words first, as it hears spoken ones: what it takes (a stop, a point at the error) is no message to the agent (`screen_share.rs`).
        if ready && !audio && self.files.is_empty() && self.hear_typed(&text, window, cx) {
            return;
        }
        // A command of the agent's screen with files in the message is not words for the model either (`hold_screen_command`).
        if (audio || !self.files.is_empty()) && self.hold_screen_command(&text, window, cx) {
            return;
        }
        // Files in the message are no words for the screen control to read, but it is the person talking to the agent all the same: a window that is lent to this Thread waits (`talked_typed`).
        if ready && (audio || !self.files.is_empty()) {
            self.talked_typed(cx);
        }
        // What is written leaves the field only once it was sent: while the link to the session server is down or being mended it
        // stays where it is, with its files, and the chat says so (see `tell`).
        if !self.ask_gives_way(cx) {
            return;
        }
        // The first message of a Thread that is to work in a worktree of its own is not said to the agent that is up in the folder: the window makes the
        // worktree, and the Thread goes on in it with this message (`isolation`). Until then the words stay where they are.
        // What goes on, to the worktree's Thread or to the agent that is up, keeps the indent of its first line of words (`with_indent`); the gates above read the words alone.
        let typed = with_indent(&raw);
        let text = with_indent(&told.text);
        if self.isolation_takes(&text, &raw, &told.files, cx) {
            return;
        }
        // What waits for the agent to come up is in the strip and not in the conversation, as what waits for a turn is; but for the first message of
        // a Thread that begins, which has its row at once (`show_first_words`, below). That row has no page either, as a message that waits has none: it
        // is the first row of a list that has nothing above it to put out of sight.
        let waits = !ready
            || self
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.working.is_some() || waiting_at_end(log) > 0);
        let items_before = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        // Command and Return into a turn that is at work, with an agent that takes a message into it: the message is told as one that waits and
        // then pressed `Send now`, at the place that it takes in the strip (`Engine::send_now` finds it there by its words).
        let steer_at = (ready && send_ways::ways(self.send_facts(cx)).of_key(key) == send_ways::SendAs::Steer)
            .then(|| self.terminal.read(cx).chat().map_or(0, waiting_at_end));
        // A message that was taken back to be changed (`edit_session`) is told as any said while a turn works, to wait at the end of the queue, and is moved from there to the place that it
        // had; a steer goes in at once and has no place to go back to.
        // A queue keeps paths alone. Leave reviewed attachments in the editable
        // draft until this Thread can dispatch them immediately.
        if waits && self.handover_check.is_some() {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Send the attached draft when the Thread is ready."), cx));
            return;
        }
        let put_back = if ready && waits && steer_at.is_none() {
            self.edit_session.as_ref().and_then(edit_session::Session::queue_place).map(|place| (place, self.terminal.read(cx).chat().map_or(0, waiting_at_end)))
        } else {
            None
        };
        // The words that are told, which the moves back to that place name (`queue_put_back`): they are what the program finds the message by.
        let mut put_words = String::new();
        let sent = {
            // The files go in the order that the labels of the words count; the field keeps them in the order they were put in, which is what a draft or a recall brings back.
            let files: Vec<String> = told.files.clone();
            let said_files: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
            self.take_up_the_pointer(cx);
            let saved_prelude = self.restart_prelude.clone();
            let outbound = crate::chat_restart::take_prelude(&mut self.restart_prelude, &text);
            let sent = if !ready {
                if chat::too_long_to_say(&chat::Input::Say { text: outbound.clone(), files: files.clone() }) {
                    self.terminal.update(cx, |terminal, cx| terminal.note(Reason::NotSentTooLong.at(Spot::Note), cx));
                    false
                } else {
                    // The brief of a restart is not taken into the message yet: it goes with whichever message is told first (`flush_held`),
                    // and a message that is taken back or moved leaves it where it was.
                    self.restart_prelude = saved_prelude.clone();
                    self.hold(text.clone(), files, cx);
                    // The first message said before the agent is up stands in the conversation as a row and not in the strip.
                    self.show_first_words(cx);
                    true
                }
            } else {
                let (outbound, share) = crate::shell::strip_voice::shared_turn(&self.share_owner(cx), outbound);
                let steered = steer_at.map(|at| (at, outbound.clone()));
                let attempt = Attempt::next();
                // The pane's book follows the message from here, and its file has it BEFORE the line is asked: the words as the field holds them, the chips that stand in them and the paths of the
                // files (`unsent.rs`). A line that refuses takes the record back, and the words stay in the field.
                let (words, chips) = {
                    let field = self.composer.read(cx);
                    (field.value().to_string(), prompt_chips::kept(field.tokens(), 0))
                };
                self.keep_request(crate::send_policy::Origin::Typed, attempt, words, chips, said_files.clone(), 0, cx);
                if put_back.is_some() {
                    put_words = outbound.clone();
                }
                let input = if audio {
                    let Some(input) = self.audio_input(outbound, files, cx) else {
                        self.let_go_of_request(attempt, cx);
                        self.restart_prelude = saved_prelude;
                        self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Send the attached draft when the Thread is ready."), cx));
                        return;
                    };
                    input
                } else { self.say_input(outbound, files) };
                let said = self.tell_followed(&input, attempt, cx);
                if said { self.share_turn_sent(share, cx); }
                if said && !waits && self.edit_session.is_none() {
                    self.assistant_prompt(&input, cx);
                }
                if !said {
                    self.let_go_of_request(attempt, cx);
                }
                if said && let Some((at, text)) = steered {
                    self.tell(&chat::Input::SendNow { at, text }, cx);
                }
                said
            };
            if sent {
                self.remove_audio(cx);
                self.files.clear();
                self.handover_check = None;
                self.detached.clear();
                self.pasted = None;
                self.taken_paste = None;
                self.path_offers.clear();
                self.recall.push(&typed, &said_files);
                // The chips of the words are kept with them, for the arrow to bring them back as chips.
                let field = self.composer.read(cx);
                self.recall.keep(field.value().as_ref(), prompt_chips::kept(field.tokens(), 0));
            } else {
                self.restart_prelude = saved_prelude;
            }
            sent
        };
        if !sent {
            return;
        }
        if let Some((place, end)) = put_back {
            self.queue_put_back(place, end, &put_words, cx);
        }
        // A message that was taken back to be changed leaves with this send: the draft that stood in the field before it came is held by its session (`edit_apart`) and is brought back below.
        let apart = self.edit_session.take().and_then(|session| session.apart);
        self.clear_field(window, cx);
        // What was said straight into the conversation is at the end of it; what waits in the strip above the field leaves a
        // scrolled-up reader where they are. Either way, whatever was above has been seen enough to reply to.
        if let Some(len) = self.terminal.read(cx).chat().map(|log| log.items.len()) {
            let prev = self.read_mark.unwrap_or(len).min(len);
            self.read_mark = Some(unread::mark_after(prev, len, true, true, motion::Came::You));
        }
        // A message that is sent goes to the top of the list when it comes into the Thread, with the room for the answer under it (see `send_top`): the list is not moved before, so that
        // the one move that the reader sees is the page turning, and the message is never drawn at the foot first.
        let from_end = !self.list.read(cx).is_scrolled_up();
        self.rest.latest.sent(from_end, waits, items_before);
        self.rest.top.sent(waits, items_before);
        self.sync(cx);
        self.empty = true;
        // The draft that stood in the field before a message was taken back into it comes back now that the message is gone, and a draft that was put aside (`draft_stash`) stays aside. Where the field
        // had nothing in it, what was put aside comes back into the field, as after any send.
        match apart.filter(|apart| !apart.is_empty()) {
            Some(apart) => self.bring_apart_back(apart, window, cx),
            None => {
                self.stash_bring(window, cx);
            }
        }
        cx.notify();
    }

    /// The field is emptied, and its draft with it: what was written was sent, or was run as a command (`slash`).
    pub(super) fn clear_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.handover_words = None;
        // What was being changed went with the words (`edit_session`): the session is over.
        self.edit_session = None;
        self.recall.let_go();
        self.draft_task = None;
        self.acts.let_go_of_change();
        // The words that a picture on its way was to go into are gone with this.
        self.picture_places.forget();
        let held = self.composer.read(cx).value().len();
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        // A very long message that was in the field is freed now, and the window asks the allocator for its pages a little after (`field_freed`).
        super::field_freed::emptied(held);
        self.empty = true;
        self.draft_save_now(cx);
        self.draft_edited = false;
    }

    /// The arrow up or down: it brings back what was sent, with the files that went along with it, or goes forward again from there
    /// (see `Recall`). Whether the key was the history's; when it was not, it is the editor's, and moves the caret.
    pub(super) fn recall_step(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (field, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        // A message that the line lost after it was taken comes back before the history does, and only into a field that holds nothing (`send_recovery`).
        if older && field.is_empty() && self.bring_back_unsent(window, cx) {
            return true;
        }
        let held = self.recall.shown(&field).is_some();
        let next = if older { self.recall.older(&field, cursor) } else { self.recall.newer(&field, cursor) };
        let Some(text) = next else { return false };
        // The files that the message on the field brought go with it; the ones that the person put there are not among them, and stay.
        let left = std::mem::take(&mut self.recall.brought);
        if held && !left.is_empty() {
            self.files.retain(|file| !left.contains(&file.path));
            self.draft_edited = true;
            self.draft_save_now(cx);
        }
        let before = self.attached();
        let files: Vec<PathBuf> = self.recall.files().iter().map(PathBuf::from).collect();
        if !files.is_empty() {
            self.attach(&files, cx);
        }
        self.recall.brought = self.attached().into_iter().filter(|path| !before.contains(path)).collect();
        if text != field {
            self.picture_places.forget();
            let content = prompt_chips::restored(&text, self.recall.chips_of(&text));
            self.composer.update(cx, |input, cx| {
                input.set_value(content, window, cx);
                input.set_cursor_position(end_of(&text), window, cx);
            });
            // What is held is not what the offers were for.
            self.empty = text.trim().is_empty();
            self.offering = None;
        }
        cx.notify();
        true
    }

    /// Escape, while what was brought back is in the field: it stays there as it is. Whether the key was the history's;
    /// when it was not, it is Escape as ever (which stops the agent when the field is empty).
    pub(super) fn recall_leave(&mut self, cx: &mut Context<Self>) -> bool {
        let field = self.composer.read(cx).value().to_string();
        self.recall.leave(&field)
    }

    /// What the agent was told in the last turn, which did not end well, is told again, as if it was written and sent once more.
    pub(super) fn retry(&mut self, cx: &mut Context<Self>) {
        self.retry_limit(cx);
    }

    /// The reset and the Retry button share one pending send, even before the user row arrives.
    pub(crate) fn retry_limit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((retry, rows)) = self.terminal.read(cx).chat().and_then(|log| log.retry().map(|retry| (retry, log.items.len()))) else { return false };
        // The button is drawn until the agent takes the message up (it adds a row when it does): a second press before that, a double click,
        // is the first one again and would say the message twice.
        if self.retry_said == Some((retry.row, rows)) {
            return false;
        }
        if self.say_again(retry.text, retry.files, cx) {
            self.retry_said = Some((retry.row, rows));
            true
        } else {
            false
        }
    }

    /// The account of the agent `who` that `Switch account` could move this Thread to: none where the folder the Thread works in is in a project that works on an account of its own. The
    /// switch writes the account in use, which such a Thread is not on, so it would offer a move that changes nothing for it and moves every other folder.
    pub(super) fn account_to_switch_to(&self, who: &str, cx: &App) -> Option<crate::accounts::ProfileInfo> {
        let terminal = self.terminal.read(cx);
        let folder = terminal.cwd.clone().or_else(|| terminal.chat().and_then(|log| log.folder()));
        crate::accounts::product_for_command(&[], who).and_then(|product| crate::accounts::another_ready_profile_for(product, folder.as_deref()))
    }

    /// `Switch account` on the line of a limit (b219): the account that agents are started with changes, and the window is asked to start
    /// this Thread's agent again in this pane's place, as a NEW session (`ChatEvent::CarryOn`, `Workspace::carry_on_in_place`), with a summary
    /// of the Thread in its field, not sent. An account is the environment that a process is given when it STARTS, so the process that hit
    /// the limit cannot take another one: saying the failed turn again to it, as this used to do, ran it as the old account all the same.
    pub(super) fn switch_account_and_carry_on(&mut self, profile: String, cx: &mut Context<Self>) {
        let Some(who) = self.terminal.read(cx).chat().map(|log| log.who.clone()) else { return };
        let summary = self.summary_to_carry(cx).unwrap_or_default();
        let folder = {
            let terminal = self.terminal.read(cx);
            terminal.cwd.clone().or_else(|| terminal.chat().and_then(|log| log.folder()))
        };
        // The account is the one that the button named when it was drawn: it is checked again at the press and nothing else is chosen where it no longer works (`accounts::switch_to_offered_in`).
        let switched = crate::accounts::product_for_command(&[], &who)
            .ok_or_else(|| tr_f!("{who} has no accounts", who = who))
            .and_then(|product| crate::accounts::switch_to_offered(product, folder.as_deref(), &profile));
        if let Err(error) = switched {
            self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("The account did not switch: {error}", error = error), cx));
            return;
        }
        cx.emit(ChatEvent::CarryOn(summary));
    }

    /// `New Thread with summary` on the line of a Thread that is too long (b3401): what was said is longer than the model takes, so the same would be refused again, and the new Thread
    /// that this was an empty one made the person tell the agent again what the work was. The window is asked to start this Thread's agent again in this pane's place, as a NEW
    /// session, with the summary of the Thread in its field, not sent (`ChatEvent::CarryOn`, as `Switch account` does). Nothing is said to the agent here.
    pub(super) fn new_thread_with_summary(&mut self, cx: &mut Context<Self>) {
        let Some(summary) = self.summary_to_carry(cx) else { return };
        cx.emit(ChatEvent::CarryOn(summary));
    }

    /// What a new session of this Thread's agent starts from (`carry_summary`): what was asked and said, and the files. The failure that ended the Thread is not in it: it is the old
    /// Thread's (the limit of the old account, the refusal of a Thread that is too long), and not the new session's. None where the Thread has no log.
    fn summary_to_carry(&self, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let folder = terminal.cwd.clone().or_else(|| log.folder()).unwrap_or_default();
        let mut facts = super::carry_summary::facts_of_rows(&log.items, &log.who, &folder);
        facts.error.clear();
        Some(super::carry_summary::summary_of(&facts).unwrap_or_default())
    }

    /// Words and files that were told once are told again, as a new turn at the end of the conversation: nothing before it is rewritten
    /// (an agent cannot take back what it did). It is what Retry does for a turn that did not end well. Whether it was sent.
    pub(super) fn say_again(&mut self, text: String, files: Vec<String>, cx: &mut Context<Self>) -> bool {
        if !self.tell(&chat::Input::Say { text: text.clone(), files: files.clone() }, cx) {
            return false;
        }
        self.recall.push(&text, &files);
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        true
    }

    /// Says something to the agent. Whether it was sent: when it was not (the link to the session server is down or being mended,
    /// or a sign-in goes on: see `Terminal::send_chat`) the chat says so in a note, and whoever meant to say it keeps what it had.
    pub(super) fn tell(&mut self, input: &chat::Input, cx: &mut Context<Self>) -> bool {
        self.tell_as(input, None, cx)
    }

    /// `tell` for the message of a person that the line follows to the server (`attempt`, see `send_recovery`): what became of it is told afterwards, once.
    pub(super) fn tell_followed(&mut self, input: &chat::Input, attempt: Attempt, cx: &mut Context<Self>) -> bool {
        self.tell_as(input, Some(attempt), cx)
    }

    pub(super) fn blocked_command(&self, text: &str, cx: &App) -> bool {
        match crate::workspace::assistant_toolbox::access::command(text) {
            Some(key) => !self.assistant_permits(&key, cx),
            None => !assistant_room::reviewed_message(self.room_dispatch.as_deref(), text) && !self.assistant_can_answer(cx),
        }
    }

    fn tell_as(&mut self, input: &chat::Input, attempt: Option<Attempt>, cx: &mut Context<Self>) -> bool {
        // The spent budget of the Task stands over the field: no line of the person reaches the agent until it is answered, by whichever road it was sent. `send` has asked already and
        // `flush_held` asks again before the held lines go, so `Say again`, an offer or a slash line wait here as Return does (b2956); the sender keeps what it had.
        let blocked = match input {
            chat::Input::SayAudio { text, .. } | chat::Input::Say { text, .. } | chat::Input::SayAgain { text, .. } | chat::Input::SendNow { text, .. }
            | chat::Input::SendNowStopping { text, .. } => {
                self.blocked_command(crate::chat_restart::displayed_user_text(text).as_ref(), cx)
            }
            _ => self.blocked_answer(input, cx),
        };
        if blocked {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Blocked in assistant settings"), cx));
            return false;
        }
        if self.words_wait() && matches!(input, chat::Input::SayAudio { .. } | chat::Input::Say { .. } | chat::Input::SayAgain { .. } | chat::Input::SendNow { .. } | chat::Input::SendNowStopping { .. }) {
            return false;
        }
        #[cfg(all(test, feature = "offscreen"))]
        {
            window_tests::told(input);
            window_tests::told_by(self.terminal.read(cx).chat().and_then(|log| log.session.clone()), input);
        }
        // What the program cannot take as one command is not sent: it would be dropped there, and the words would be gone from the field.
        if chat::too_long_to_say(input) {
            self.terminal.update(cx, |terminal, cx| terminal.note(Reason::NotSentTooLong.at(Spot::Note), cx));
            return false;
        }
        // A setting that the person sets is theirs (`model_change.rs`): the agent's telling it back is that pick and no fallback.
        self.mark_what_the_person_sets(input);
        let taken = match attempt {
            Some(attempt) => self.terminal.read(cx).send_chat_marked(input, attempt),
            None => self.terminal.read(cx).send_chat(input),
        };
        if taken {
            // Every road of a person's pick (a chip, the slider, `/plan`, omp's sheet) comes through here, and the window's own asks for what a Thread carries do not: what the
            // person set is theirs, and the Thread is not asked for the old value over it (`Workspace::carry_options_into`).
            if let chat::Input::Set { id, .. } = input {
                self.terminal.update(cx, |terminal, _| terminal.picked_by_hand(id));
            }
            return true;
        }
        let why = if self.terminal.read(cx).signing_in() { NOT_SENT_SIGNING_IN } else { NOT_SENT_RECONNECTING };
        self.terminal.update(cx, |terminal, cx| terminal.note(tr!(why), cx));
        false
    }
}

// ---- the Stop of a turn that runs

/// What the Stop at the right end of the bar says, in its tip and to a screen reader (the button itself has no word, only the square):
/// `Stop`, and `Stopping\u{2026}` from a press until the turn is over.
pub(super) fn stop_words(stopping: bool) -> &'static str {
    if stopping { tr!("Stopping\u{2026}") } else { tr!("Stop") }
}

/// What the Stop says once the agent has not heard it for `STOP_WAIT`: the press now is the second stop, which ends a program that does not stop.
pub(super) const FORCE_STOP: &str = tr_const!("Force stop");

/// How long a Stop of this window may stand, with the turn still at work, before the Thread says that the agent has not stopped and the button
/// offers the second stop. It is the wait of the engine (`CANCEL_TAKES`, ten seconds), after which the engine's own screen says that the agent is not
/// stopping and that a second Stop leaves; a Thread does not show that screen, so it says it in its own words. A test reads the engine's line, so that
/// the two do not part.
pub(super) const STOP_WAIT: Duration = Duration::from_secs(10);

/// When the first Stop of the turn that runs was sent, on the window's motion clock (`widgets::now`, which a test moves by hand), so that the wait
/// of `STOP_WAIT` is plain data. It is read only while a Stop of this window stands (`ChatView::stop_asked`), and what an earlier turn left in it is
/// written over by the first Stop of the next one (`sent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StopWait {
    since: Option<Instant>,
}

impl StopWait {
    /// The wait after a Stop that was sent at `now`. `standing` is whether a Stop of this turn stood already: the first Stop begins the wait, and a
    /// second one (Escape, a press on Force stop) leaves it as it was, so that it never begins ten seconds again.
    pub(super) fn sent(self, standing: bool, now: Instant) -> StopWait {
        if standing && self.since.is_some() { self } else { StopWait { since: Some(now) } }
    }

    /// Whether a Stop that stands (`standing`) has gone unheard for `STOP_WAIT` at `now`: the turn goes on, and the next Stop is the second one.
    pub(super) fn unheard(self, standing: bool, now: Instant) -> bool {
        standing && self.since.is_some_and(|since| now.saturating_duration_since(since) >= STOP_WAIT)
    }

    /// How many whole seconds ago the Stop that stands (`standing`) was sent, at `now`: what the live line counts from the press (b2055). None where no Stop of this window stands.
    pub(super) fn secs(self, standing: bool, now: Instant) -> Option<u64> {
        self.since.filter(|_| standing).map(|since| now.saturating_duration_since(since).as_secs())
    }
}

/// What the button at the right end of the bar is while a turn runs: the Stop that asks, the Stopping of a stop that is on its way, and the Force
/// stop that a stop becomes when the agent has not heard it for `STOP_WAIT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StopLook {
    Stop,
    Stopping,
    Force,
}

impl StopLook {
    /// `stopping` is whether a stop is on its way (`ChatView::stopping`) and `unheard` whether the one of this window has gone unheard for `STOP_WAIT`.
    pub(super) fn of(stopping: bool, unheard: bool) -> StopLook {
        if unheard {
            StopLook::Force
        } else if stopping {
            StopLook::Stopping
        } else {
            StopLook::Stop
        }
    }

    /// What its tip says and what a screen reader is told.
    pub(super) fn words(self) -> &'static str {
        match self {
            StopLook::Stop => stop_words(false),
            StopLook::Stopping => stop_words(true),
            StopLook::Force => tr!(FORCE_STOP),
        }
    }
}

impl ChatView {
    /// How many messages of the person have had their turn: the turn that runs is the one of the last of them.
    fn turns_begun(&self, cx: &App) -> usize {
        self.terminal.read(cx).chat().map_or(0, |log| log.items.sent_users())
    }

    /// Whether the Stop that this window said is of the turn that runs. It is over with the turn it stopped, and the frame that sees the turn over clears it (`render`); a turn that ended and a next one that began
    /// with no such frame between (the message that waited began it, and a Thread told again after a break of the link shows both at once) is a turn that nobody stopped.
    pub(super) fn stop_stands(&self, cx: &App) -> bool {
        self.stop_asked && self.stop_turn == self.turns_begun(cx)
    }

    /// A Stop of this window went through: the wait for the agent to hear it begins with the first Stop of the turn that runs (a second one is no new wait, `StopWait`), and the Stop is of that turn.
    pub(super) fn stop_said(&mut self, cx: &App) {
        self.stop_wait = self.stop_wait.sent(self.stop_stands(cx), widgets::now());
        self.stop_asked = true;
        self.stop_turn = self.turns_begun(cx);
    }

    /// Whether a stop is on its way: this window asked for it (`stop`), or the agent says that it is stopping what it does (another window
    /// asked, or the key did).
    pub(super) fn stopping(&self, cx: &App) -> bool {
        self.stop_stands(cx)
            || self
                .terminal
                .read(cx)
                .chat()
                .and_then(|log| log.working.as_ref())
                .is_some_and(|working| working.doing.as_deref() == Some(chat::CANCELLING))
    }

    /// What the Stop button is now: the Stop that asks, the Stopping of a stop that is on its way, or, once the stop of this window has gone unheard
    /// for `STOP_WAIT` and the turn goes on, the Force stop. Another window's or the key's stop is told by the agent and has no clock here.
    pub(super) fn stop_look(&self, cx: &App) -> StopLook {
        StopLook::of(self.stopping(cx), self.stop_wait.unheard(self.stop_stands(cx), widgets::now()))
    }

    /// What the live line is told of a stop (b2055): the press of this window with the seconds since it, or the agent's word that it is stopping what it does (another
    /// window asked, or the key did) with no press to count from, or nothing.
    pub(super) fn stop_standing(&self, cx: &App) -> super::live_line::Stopped {
        use super::live_line::Stopped;
        match self.stop_wait.secs(self.stop_stands(cx), widgets::now()) {
            Some(secs) => Stopped::Pressed(secs),
            None if self.stopping(cx) => Stopped::Told,
            None => Stopped::No,
        }
    }

    /// A press on the Stop button: it asks the agent once, as Escape does (`stop`). While the stop is on its way a press sends nothing, so
    /// that a hand that presses again does not do what a second Escape does, which is to leave a program that does not stop. Once the stop has
    /// gone unheard for `STOP_WAIT` the button is Force stop (`StopLook`), and a press is that second stop on purpose: the engine reads it as leave.
    pub(super) fn press_stop(&mut self, cx: &mut Context<Self>) {
        if self.stop_look(cx) != StopLook::Stopping {
            self.stop(cx);
        }
        cx.notify();
    }

    /// The Stop of a turn that runs, where Send was: the round button that Send is (`SEND` points to click, with the disc of `field::SEND_CIRCLE` drawn in it, a light disc
    /// in the ink of the theme) with the stop square in it, dark, and no word, so that one button becomes the other and nothing moves but its
    /// picture and, where it was lit, its fill (`from` is the fill it came from and `epoch` which change this is: see `Morph`). The keys
    /// are only in its tip. From a press until the turn is over it is the same button with the square in the quieter ink, with no wash
    /// under the pointer, no hand and no press (a stop that takes seconds must look as if it had been heard), and its tip and its label
    /// for a screen reader say `Stopping\u{2026}` (`stop_words`). Where the stop has gone unheard for `STOP_WAIT` it is the live square again
    /// (`chat-force-stop`, the tip and the label say `Force stop`): a press is the second stop (`press_stop`).
    pub(super) fn stop_button(&mut self, colours: widgets::Colours, from: widgets::Colours, epoch: u32, ring: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let look = self.stop_look(cx);
        let stopping = look == StopLook::Stopping;
        // What a script reads as drawn is the state that is drawn: the square of Stop is gone from it once the button is Stopping, and the
        // square of Stopping is gone when the turn is over, the next one begins or the stop has gone unheard (the square is the live one again).
        forget_named(if stopping { "chat-stop-mark" } else { "chat-stopping-mark" });
        if look != StopLook::Force {
            forget_named("chat-force-stop");
        }
        // Stopping is a button of its own to GPUI, so that the tip that the pointer's rest brought up for Stop (`Stop`, `Esc`) is gone at
        // the press and the one of Stopping comes after the usual wait if the pointer stays, and a screen reader meets a new button. Force
        // stop is another one for the same reason.
        let id = match look {
            StopLook::Stop => "chat-stop",
            StopLook::Stopping => "chat-stopping",
            StopLook::Force => "chat-force-stop",
        };
        // Stopping is the quieter ink: the button is not to be pressed until the turn is over.
        let ink = if stopping { stopping_ink(&colours) } else { colours.text };
        let mark = if stopping { "chat-stopping-mark" } else { "chat-stop-mark" };
        // The disc that is seen is `field::SEND_CIRCLE` across (his A1028: the `+`'s size, which fills the box now), in the middle of the box that is clicked, which is `SEND`: the box is
        // the group, and the disc takes the fills of the pointer from it. A button that changed fades, and it is the disc that fades and grows to its size.
        let group = "chat-stop-group";
        let disc = div()
            .id("chat-stop-circle")
            .flex_none()
            .size(px(field::SEND_CIRCLE))
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            .bg(colours.fill)
            .child(named(div().flex_none().child(crate::controls::stop_mark(ink)), || mark.to_string()));
        // A stop that is on its way has no wash under the pointer and no press.
        let disc = if stopping {
            disc
        } else {
            disc.group_hover(group, move |style| style.bg(colours.hover)).group_active(group, move |style| style.bg(colours.press))
        };
        let disc = if epoch == 0 {
            disc.into_any_element()
        } else {
            widgets::eased(widgets::moves(), disc, ("chat-send-fill", epoch as usize), widgets::Dur::FAST, move |disc, time| {
                disc.bg(mix(from.fill, colours.fill, widgets::settle(time))).size(px(widgets::scaled(field::SEND_CIRCLE, SEND_FROM, time)))
            })
        };
        // What is named is the place that the disc ends in, `field::SEND_CIRCLE` across, and not the disc: a box that is named is read as it stands in this frame, and the disc is smaller
        // than that while it grows to its size, so nothing that eases is named (the box that is clicked is the fixed one, as it was).
        let disc = named(div().flex_none().size(px(field::SEND_CIRCLE)).flex().items_center().justify_center().child(disc), || "chat-stop-circle".to_string());
        let button = div()
            .id(id)
            .group(group)
            .relative()
            .size(px(SEND))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Round)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
            })
            .child(disc);
        let button = if stopping {
            button.cursor_default().tooltip(widgets::tip(look.words(), None, None, theme))
        } else {
            // Force stop has no key in its tip: its word says what the press does now, and Escape does the same as ever.
            let key = (look == StopLook::Stop).then(|| tr!("Esc").to_string());
            button
                .cursor_pointer()
                .tooltip(widgets::tip(look.words(), None, key, theme))
                .aria_keyshortcuts("Escape")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.press_stop(cx)))
        };
        // A screen reader is told what the tip says: a button that has no word of its own must still have a name.
        let button = button.role(gpui_kit::Role::Button).aria_label(look.words());
        // A script knows the Force stop by its own name (the Stop and the Stopping are known by the box round them, `chat-stop`).
        let button = if look == StopLook::Force { named(button, || "chat-force-stop".to_string()) } else { button };
        // The keyboard stays on it while it changes from Send to Stop and back.
        super::cards::disc_stop(button, &self.stop_handle("chat-send-stop", cx), "chat-stop", &theme, ring).into_any_element()
    }
}
