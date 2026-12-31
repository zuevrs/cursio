use super::*;

/// The first lines of what a conversation says of itself to a script: which view is in front, who the agent is and where, and, once it has
/// said that it is ready for a first message, the line `ready: yes`. The words of the `agent:` line are the same in both states (a
/// `(starting)` only follows them), so a script cannot wait on them for the agent: it waits on this line (`wait_for chat 30000 ready: yes`)
/// and not for the 2.5 or 3.5 s that a stand-in takes on a quiet machine.
fn chat_head(shows_chat: bool, who: &str, cwd: &str, ready: bool) -> String {
    let (view, state) = (if shows_chat { "chat" } else { "screen" }, if ready { "\nready: yes" } else { " (starting)" });
    format!("view: {view}\nagent: {who} in {cwd}{state}\n")
}

impl Workspace {
    // ---- what the test harness needs ------------------------------------

    /// The project of the pane in front where no panel keeps a tree on its folder (`sessions_root` needs one): the same root worked out from the pane, so that what a script reads of the running
    /// agents does not wait on a panel being open.
    fn root_without_tree(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        if self.machine.is_some() {
            return None;
        }
        if let Some(found) = self.focused_pane().and_then(|pane| pane.project.as_ref()) {
            return Some(found.root.clone());
        }
        let home = crate::procinfo::home();
        let root = projects::files_root_of(&self.current_directory(cx)?, self.projects.recents.list(), home.as_deref());
        Some(projects::main_project_of(&root, home.as_deref()))
    }

    /// Applies any incoming terminal, notice, or chat events that have arrived in the panes' inboxes without waiting
    /// for their 3-millisecond batching timers.
    pub fn flush_terminals(&mut self, cx: &mut Context<Self>) {
        let terminals: Vec<Entity<Terminal>> = self.panes.values().map(|held| held.terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx));
        }
    }

    /// The notes that a switch of agent is told were written down for the work come from another keeper: a script gives a file of its own (`recall` in `harness.rs`), and `off` is none.
    #[cfg(feature = "offscreen")]
    pub(crate) fn keep_notes_with(&mut self, keeper: std::sync::Arc<dyn crate::handoff::recall::Keeper>) {
        self.assistants.keeper = keeper;
    }

    /// A script cannot hold a spoken conversation, which needs a microphone: it puts the strip of one into the Thread in front, as the window does while one goes (`voice_set_bar`), with the gear
    /// that a conversation gives it (`voice_set_gear`) or without it (`callgear` in `harness.rs` makes what it is given), so that the strip and the menu of its gear can be looked at in the app.
    /// No conversation is held, so a row of the menu changes nothing.
    #[cfg(feature = "offscreen")]
    pub(crate) fn put_call_strip(&mut self, model: crate::call_panel::Model, gear: Option<crate::call_panel::Gear>, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.voice_set_bar(pane, Some(model), cx);
        self.voice_set_gear(pane, gear, cx);
    }

    /// The strip that `put_call_strip` put is put away, as the end of a conversation puts it away (`voice_set_bar`), with its gear.
    #[cfg(feature = "offscreen")]
    pub(crate) fn put_call_strip_away(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.voice_set_bar(pane, None, cx);
        self.voice_set_gear(pane, None, cx);
    }

    /// A script cannot hold a spoken conversation, which needs a microphone: it puts the line that one leaves into the Thread in front, through the same call that the end of one makes
    /// (`voice_say_end`), so that the line, the way to the words and the way back can be looked at in the app.
    ///
    /// `first` says which of the person's messages the call began at (the first of the Thread is 1), as the conversation hands it over when it ends; 0 is a call with no message to go back to, which
    /// is how the line stands where the Thread was told again and its rows are not the ones that were counted. The words of that message are the ones that its row says.
    #[cfg(feature = "offscreen")]
    pub(crate) fn put_call_end(&self, secs: u64, messages: usize, first: usize, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let began = self.panes.get(&pane).and_then(|found| found.terminal.read(cx).chat()).and_then(|log| {
            let words = log.items.iter().filter_map(|item| if let crate::chat::Item::User { text, .. } = item { Some(text.clone()) } else { None }).nth(first.checked_sub(1)?)?;
            Some((first, words))
        });
        self.voice_say_end(pane, crate::chat::call_note::Ended { secs, messages }, began, cx);
    }

    /// Types as the input method would: into whatever has the keyboard.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(palette) = self.palette.clone() {
            palette.update(cx, |palette, cx| palette.type_text(text, window, cx));
            return;
        }
        if let Some(field) = self.renaming.as_ref().map(|renaming| renaming.field.clone()) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The name of a view of the Board, in the line of its list, when the keyboard is there.
        if let Some(field) = self.view_name_field()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        if self.assistants.persona.is_some() {
            self.persona_type(text, window, cx);
            return;
        }
        // An open sheet owns input even between fields. Never type through it into the Thread.
        if self.assistants.sheet.is_some() {
            self.assistant_sheet_type(text, window, cx);
            return;
        }
        // A decision belongs to the assistant's card. Even between fields, never send its words to the pane behind it.
        if let Some(card) = self.assistants.notes.card.as_ref() {
            let fields = [&card.draft, &card.when, &card.what].into_iter()
                .chain(card.edit.as_ref().map(|edit| &edit.field))
                .chain(card.inbox_reply_field());
            if let Some(field) = fields.into_iter().find(|field| field.read(cx).focus.is_focused(window)).cloned() {
                field.update(cx, |field, cx| field.type_text(text, window, cx));
            }
            return;
        }
        // The sheet that writes one reply for several Threads, when the keyboard is in its text area.
        if self.reply_type(text, window, cx) {
            return;
        }
        // The page of the window with no tab has the keyboard: the words start the conversation of the tab that it opens (`start_tab`). The page asks this window for its tiles, and
        // the window is being updated now, so the words are given to the page when that update is over.
        if self.is_empty_window()
            && self.empty_focus.is_focused(window)
            && let Some(page) = self.empty_page.as_ref().map(|held| held.page.clone())
        {
            let text = text.to_string();
            let presses = crate::controls::stop_here(window).is_some();
            cx.defer(move |cx| {
                page.update(cx, |page, cx| {
                    // Words that no agent can take are kept for the agent that is chosen next, as the keys of the page keep them.
                    if !page.typed(&text, cx) {
                        page.keep(&text, presses, cx);
                    }
                });
            });
            return;
        }
        // The filter of the strip's project menu, when the keyboard is there.
        if let Some(field) = self.scope_field().or_else(|| {
            self.sidebar.menu.as_ref().filter(|menu| menu.layer == "assistant-search").and_then(|menu| menu.field.clone())
        })
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The name in the mark menu, when the keyboard is there.
        if let Some(field) = self.mark_menu.as_ref().map(|menu| menu.name.clone())
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The filter at the foot of the list of tabs, when the keyboard is there.
        if let Some(field) = self.sidebar.foot.clone()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The place a file is looked for in, when the keyboard is there.
        if let Some(field) = self.files.search.clone()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The place a comment on a line of a change is typed in, when the keyboard is there.
        if let Some(field) = self.files.card.comment_field_here(window, cx) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The bar of the find over a change that is looked at, when the keyboard is there.
        if self.peek_find_type(text, window, cx) {
            return;
        }
        // The place a session is named in.
        if let Some(field) = self.files.card.naming_field_here() {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The place the sessions are filtered in, when the keyboard is there.
        if let Some(field) = self.files.card.filter_field().cloned()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The box over a long list of changed files, when the keyboard is there.
        if self.changes_filter_type(text, window, cx) {
            return;
        }
        // The text of a file that is changed where it is read, when the keyboard is in it.
        if self.preview_edit_type(text, window, cx) {
            return;
        }
        // The message of a commit and the words of a pull request, when the keyboard is there.
        if self.ship_type(text, window, cx) {
            return;
        }
        // The page of the browser or its address bar, when the keyboard is there.
        if self.browser_type(text, window, cx) {
            return;
        }
        // The field of a plugin's panel at the right, when the keyboard is there: what is after its Return is the pane's.
        let after_plugin = self.plugin_type(text, window, cx);
        let text = match after_plugin.as_deref() {
            Some("") => return,
            Some(rest) => rest,
            None => text,
        };
        let Some(pane) = self.focused_pane() else {
            return;
        };
        // The sheet of omp's settings over omp's screen: what is typed is for its search, or for the field that it has open.
        if let Some(door) = pane.omp_sheet.as_ref().filter(|_| !pane.shows_chat()) {
            door.type_text(text, window, cx);
            return;
        }
        // The conversation, when that is what is shown, has the field to write to the agent in.
        if let Some(chat) = pane.chat.clone().filter(|_| pane.shows_chat()) {
            chat.update(cx, |chat, cx| chat.type_text(text, window, cx));
            return;
        }
        // The field of a document that the window draws, when the keyboard is there: what is after its Return is the pane's.
        let left = pane.tsp.update(cx, |tsp, cx| tsp.type_into_field(text, window, cx));
        let text = match left.as_deref() {
            Some("") => return,
            Some(rest) => rest,
            None => text,
        };
        let view = pane.view.clone();
        if view.update(cx, |view, cx| view.type_into_find(text, window, cx)) {
            return;
        }
        if view.update(cx, |view, cx| view.type_into_prompt_bar(text, window, cx)) {
            return;
        }
        view.update(cx, |view, cx| view.type_input(text, cx));
    }

    /// Deliver both stages of a scripted IME sequence to the actual input handler.
    /// A visible Thread covers the Terminal even when its field has lost focus.
    fn ime_thread(&self, text: &str, marked_caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use gpui_kit::EntityInputHandler;
        let Some(pane) = self.focused_pane().filter(|pane| pane.shows_chat()) else {
            return false;
        };
        if let Some(chat) = pane.chat.as_ref() {
            let field = chat.read(cx).composer.clone();
            if gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window) {
                field.update(cx, |input, cx| match marked_caret {
                    Some(caret) => input.replace_and_mark_text_in_range(None, text, Some(caret..caret), window, cx),
                    None => input.replace_text_in_range(None, text, window, cx),
                });
            }
        }
        true
    }

    pub fn compose_text(&mut self, text: &str, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let end = caret.unwrap_or_else(|| text.encode_utf16().count());
        if !self.ime_thread(text, Some(end), window, cx)
            && let Some(view) = self.focused_pane().map(|pane| pane.view.clone())
        {
            view.update(cx, |view, cx| view.compose_input(text, caret, window, cx));
        }
    }

    pub fn commit_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ime_thread(text, None, window, cx)
            && let Some(view) = self.focused_pane().map(|pane| pane.view.clone())
        {
            view.update(cx, |view, cx| view.commit_input(text, window, cx));
        }
    }

    /// Puts files on the message being written in the conversation of the pane in front, as if they were dropped
    /// there.
    pub fn attach_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if let Some(chat) = self.focused_pane().and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.attach(paths, cx));
        }
    }

    /// The conversation in front, for a step that must press into it from outside the window's own update (`plugindraft`): the press asks the window which plugins offer a line, and that cannot be read while
    /// the window is being updated.
    #[cfg(feature = "offscreen")]
    pub fn chat_in_front(&self) -> Option<Entity<ChatView>> {
        self.focused_pane().and_then(|pane| pane.chat.clone())
    }

    /// Types into the Find bar of the conversation in front, as the input method would.
    pub fn chat_find_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self.focused_pane().and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.find_type(text, window, cx));
        }
    }

    /// What the conversation of the pane in front is, for tests: which view is shown, what is written, and a
    /// line for each thing said.
    pub fn chat_report(&self, cx: &gpui_kit::App) -> String {
        let Some(pane) = self.focused_pane() else {
            return String::new();
        };
        let Some(log) = pane.terminal.read(cx).chat() else {
            // omp's own screen tells no conversation: the sheet of its settings over it, when it is open, is what there is to say.
            let mut out = "no conversation\n".to_string();
            if let Some(door) = &pane.omp_sheet {
                out.push_str(&door.report(cx));
            }
            return out;
        };
        let mut out = chat_head(pane.shows_chat(), &log.who, &log.cwd, log.ready);
        // What the tip of the Thread's path says of the folders of its Project, as its engine told them: the same sentences, so that a script reads what a person reads.
        for sentence in pane.terminal.read(cx).project_folder_words() {
            out.push_str(&format!("project folders: {sentence}\n"));
        }
        // Whether the program took the session up again (`loaded`) and how many rows it told, for a script that has to know a Thread was resumed and not begun anew.
        if let Some((loaded, told)) = log.resumed {
            out.push_str(&format!("resumed: loaded={loaded} told={told}\n"));
        }
        if let Some(chat) = &pane.chat {
            out.push_str(&format!("draft: {:?}\n", chat.read(cx).draft(cx)));
            // Where the Thread is read: the item at the top of the list, and whether a place waits or is filed for the next window (`chat_ui::reading_place`).
            if let Some(line) = chat.read(cx).reading_describe(cx) {
                out.push_str(&line);
            }
            if let Some(line) = chat.read(cx).find_line() {
                out.push_str(&line);
                if let Some(took) = chat.read(cx).find_took_line() {
                    out.push_str(&took);
                }
            }
            if let Some((ix, words)) = chat.read(cx).editing_draft(cx) {
                out.push_str(&format!("editing #{ix}: {words:?}\n"));
            }
            // What is said about going back to a session, when something is (see `chat_states`).
            let state = chat.read(cx).state_line(cx);
            if state != "plain" {
                out.push_str(&format!("state: {state}\n"));
            }
            // What the line under `Starting` says, once it is drawn (its words are not among the probes).
            if crate::probe::drawn_of("chat-starting-silent").is_some()
                && let Some(words) = chat.read(cx).silent_describe(cx)
            {
                out.push_str(&format!("silent start: {words}\n"));
            }
            // What the line of the start says, once it is drawn: where the adapter of the agent is being put on this computer for the first
            // time it says so (fix105).
            // Over a conversation it is the quiet line under the last row (`chat-live-line`, `live_line::start_facts`).
            if (crate::probe::drawn_of("chat-starting").is_some() || crate::probe::drawn_of("chat-start").is_some() || crate::probe::drawn_of("chat-live-line").is_some())
                && let Some(words) = chat.read(cx).starting_describe(cx)
            {
                out.push_str(&format!("start line: {words}\n"));
            }
            // What was said before the agent was up and waits for it (`chat_ui::held`).
            let held = chat.read(cx).held_words();
            if !held.is_empty() {
                out.push_str(&format!("held: {held:?}\n"));
            }
            let attached = chat.read(cx).attached();
            if !attached.is_empty() {
                out.push_str(&format!("attached: {attached:?}\n"));
            }
            // The models starred for this Thread's agent, in the order they were starred (`chat_ui::model_stars`).
            let stars = chat.read(cx).star_values(cx);
            if !stars.is_empty() {
                out.push_str(&format!("stars: {stars:?}\n"));
            }
            // What Return and Command and Return do while a turn is at work, which the tip of the send button says in the same words (`chat_ui::send_ways`).
            if let Some(words) = chat.read(cx).send_describe(cx) {
                out.push_str(&format!("send: {words}\n"));
            }
            // The new tab's page: how it is cut for the pane, which tile is lit and which has the ring (`chat_ui::start_page`).
            if let Some(words) = chat.read(cx).page_describe(cx) {
                out.push_str(&format!("start page: {words}\n"));
            }
            // What the error rows say in words, which are not among the probes (`chat_ui`).
            for line in chat.read(cx).errors_describe(cx) {
                out.push_str(&line);
                out.push('\n');
            }
            // The citations under the field, the card of what another agent would receive and the card of a run of messages to be copied (`chat_ui::view_cite`, `chat_ui::handoff_preview`, `chat_ui::range_copy`).
            for line in chat.read(cx).cited_describe().into_iter().chain(chat.read(cx).handoff_describe()).chain(chat.read(cx).range_describe()) {
                out.push_str(&line);
            }
            // What the folded card of a Thread that went on with another agent says (`chat_ui::carried`).
            for line in chat.read(cx).carried_describe(cx) {
                out.push_str(&line);
                out.push('\n');
            }
            // What the line of each run says, and how many of its calls failed (the line does not: Cursor's way, `chat_ui::list_slots`).
            for line in chat.read(cx).runs_describe(cx) {
                out.push_str(&line);
                out.push('\n');
            }
            // What the cards of pasted pictures call them, in the field and on the messages that were sent.
            for line in chat.read(cx).pasted_lines(cx) {
                out.push_str(&format!("pasted: {line}\n"));
            }
            // The bar over the field of a chat that started panes: how they stand and the latest event of each (`family_bar`).
            for line in chat.read(cx).family_describe(cx) {
                out.push_str(&line);
                out.push('\n');
            }
            if let Some((rows, at)) = chat.read(cx).offers() {
                out.push_str(&format!("offers: {rows:?} chosen {at}\n"));
            }
            // The sheet of omp's settings, when it is open over the thread.
            if let Some(sheet) = chat.read(cx).omp_settings_report(cx) {
                out.push_str(&sheet);
            }
        }
        if !log.commands.is_empty() {
            out.push_str(&format!("commands: {:?}\n", log.commands.iter().map(|command| command.name.as_str()).collect::<Vec<_>>()));
        }
        for line in log.describe() {
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    /// Whether the conversation in front is ready (`ready`, `working`, `items.len()`, and `state_line`), for `bench` steps.
    #[cfg(feature = "offscreen")]
    pub fn chat_bench_state(&self, cx: &gpui_kit::App) -> Option<(bool, bool, usize, String)> {
        let pane = self.focused_pane()?;
        let log = pane.terminal.read(cx).chat()?;
        let state = pane
            .chat
            .as_ref()
            .map(|chat| chat.read(cx).state_line(cx))
            .unwrap_or_else(|| "plain".to_string());
        Some((log.ready, log.working.is_some(), log.items.len(), state))
    }

    /// The setup of a key run (`bench keys ... fill=`): the message in the field of the conversation in front is `text`, put there as one edit, and the caret is
    /// at the character `caret` (the end where there is none). Whether there is a conversation in front is the answer.
    #[cfg(feature = "offscreen")]
    pub fn chat_bench_draft(&mut self, text: &str, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.focused_pane().and_then(|pane| pane.chat.clone()) else {
            return false;
        };
        chat.update(cx, |chat, cx| chat.bench_draft(text, caret, window, cx));
        true
    }

    /// One step of an input method in the field of the conversation in front, for a key run (`letters=compose`): the word made up so far, or the choice that ends it.
    #[cfg(feature = "offscreen")]
    pub fn chat_bench_compose(&mut self, text: &str, commit: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.focused_pane().and_then(|pane| pane.chat.clone()) else {
            return false;
        };
        chat.update(cx, |chat, cx| chat.bench_compose(text, commit, window, cx));
        true
    }

    /// How many characters the message in the field of the conversation in front has, for a key run.
    #[cfg(feature = "offscreen")]
    pub fn chat_bench_draft_chars(&self, cx: &gpui_kit::App) -> Option<usize> {
        let chat = self.focused_pane()?.chat.clone()?;
        Some(chat.read(cx).bench_draft_chars(cx))
    }

    /// Rings the bell in the focused pane, as a program would.
    pub fn ring(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.bell(id, window, cx);
        }
    }

    /// Cuts the connection to the session server.
    pub fn sever(&self) {
        self.session.sever();
    }

    /// The step `procs` (b949): what the pane in front runs is the sample that `words` say (`proc_seed::parse`), from now on and as it stands,
    /// so that the card of its programs, the word in its head and the card of its tab are drawn from the same words in every draw. A Thread says what
    /// runs in it from the list its engine keeps (b2647), and a scripted run has no engine to keep one, so the Thread is told the programs of the words
    /// as that list (`proc_seed::left_of`): its tray, the line of its menu, its card and the card of its tab then read them as they read an engine's.
    /// Gives how many programs it holds, or what is wrong with the words.
    #[cfg(feature = "offscreen")]
    pub fn seed_procs(&mut self, words: &str, cx: &mut Context<Self>) -> Result<usize, String> {
        let procs = proc_seed::parse(words)?;
        let id = self.tabs.get(self.active).map(|tab| tab.focused).ok_or_else(|| "no pane is in front".to_string())?;
        let count = procs.len();
        if let Some(pane) = self.panes.get(&id).filter(|pane| pane.shows_chat()) {
            let items = proc_seed::left_of(&procs, crate::chat_ui::now_secs());
            pane.terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items }], cx));
        }
        panes::pin_pane_procs(self.hud_key(id), procs);
        cx.notify();
        Ok(count)
    }

    /// The pane in front is told that its session server is gone for good (`Incoming::Lost`), so a script can draw the card of a lost pane: the real server's absence mends itself in a moment.
    #[cfg(feature = "offscreen")]
    pub fn seed_lost(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, cx| {
                terminal.lost = true;
                cx.notify();
            });
        }
        cx.notify();
    }

    pub fn screen_text(&self, cx: &gpui_kit::App) -> String {
        self.focused_pane()
            .map(|pane| pane.terminal.read(cx).screen_text())
            .unwrap_or_default()
    }

    pub fn selection_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.focused_pane()?.terminal.read(cx).selection_text()
    }

    /// How much of its history each terminal holds, and whether it has let go of most of it: a line
    /// for each pane, for tests.
    pub fn history_report(&self, cx: &gpui_kit::App) -> String {
        let mut out = String::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            for id in self.float.panes(tab) {
                if let Some(pane) = self.panes.get(&id) {
                    let terminal = pane.terminal.read(cx);
                    out.push_str(&format!(
                        "tab {ix} pane {id}: {} lines{}\n",
                        terminal.history(),
                        if terminal.is_light() { ", let go of" } else { "" }
                    ));
                }
            }
        }
        out
    }

    /// What each tab says of itself, one line each, for tests: the words that the strip, the sidebar and the lists draw.
    pub fn tab_names_report(&self, cx: &gpui_kit::App) -> String {
        // The line under a Thread's row is said only for `list_rows = "with_model"`, so that every other report is what it was.
        let rows = self.config.list_rows.shows_model().then(|| self.sidebar_rows(cx));
        (0..self.tabs.len())
            .map(|ix| {
                let (title, folder) = self.tab_label_plain(ix, cx);
                let model = rows.as_ref().and_then(|rows| rows.iter().find(|row| row.place == ix)).and_then(|row| self.side_model_line(row, cx));
                format!(
                    "tab {ix}: {title}{}{}\n",
                    folder.map(|folder| format!(" | {folder}")).unwrap_or_default(),
                    model.map(|line| format!(" [model line: {line}]")).unwrap_or_default()
                )
            })
            .collect()
    }

    /// One line per tab and pane, for tests.
    pub fn describe(&self, cx: &gpui_kit::App) -> String {
        let mut out = String::new();
        let tints = self.tab_tints();
        for (ix, tab) in self.tabs.iter().enumerate() {
            out.push_str(&format!(
                "{} tab {ix}{}{}{}{}{}{}{}\n",
                if ix == self.active { ">" } else { " " },
                if ix == self.active { " (active)" } else { "" },
                tab.name
                    .as_ref()
                    .map(|name| format!(" \"{name}\""))
                    .unwrap_or_default(),
                // The colour of its project, when the tabs show colours.
                tints
                    .get(ix)
                    .copied()
                    .flatten()
                    .map(|tint| format!(" [colour: {}]", mark::TINTS[tint].0))
                    .unwrap_or_default(),
                // The project it was kept with.
                tab.kept_with
                    .as_deref()
                    .map(|root| format!(" [kept with: {}]", self.config.project_label(root)))
                    .unwrap_or_default(),
                // Pinned to the start of the row.
                if tab.pinned { " [pinned]" } else { "" },
                // A pane fills it: its chip has a small dot.
                if layout::keep_zoom(tab.zoomed, &tab.root).is_some() { " [zoom dot]" } else { "" },
                // The colour the person gave its project.
                self.project_colour_word(tab).map(|word| format!(" [project colour: {word}]")).unwrap_or_default(),
            ));
            for id in self.float.panes(tab) {
                let (heading, link) = self
                    .panes
                    .get(&id)
                    .map(|pane| {
                        let terminal = pane.terminal.read(cx);
                        let mut link = if terminal.lost {
                            " [lost]".to_string()
                        } else if terminal.reconnecting {
                            " [reconnecting]".to_string()
                        } else {
                            String::new()
                        };
                        if let Some(status) = &terminal.status {
                            link.push_str(&format!(" [{}", status.state.word()));
                            if let Some(message) = &status.message {
                                link.push_str(&format!(": {message}"));
                            }
                            let helpers = status.subagents.iter().filter(|sub| !sub.done).count();
                            if helpers > 0 {
                                link.push_str(&format!(" | {helpers} subagent{}", if helpers == 1 { "" } else { "s" }));
                            }
                            link.push(']');
                        }
                        if self.session.is_manager(id) {
                            link.push_str(" [manager]");
                        }
                        // The computer has said nothing for a few seconds while a key waits for it (the pane's quiet chip).
                        if self.session.is_quiet() {
                            link.push_str(" [no answer]");
                        }
                        if self.suggestion(id).is_some() {
                            link.push_str(" [looks like an agent]");
                        }
                        match self.panes.get(&id).and_then(|pane| pane.seen) {
                            Some(Seen::Working) => link.push_str(" [seen: working]"),
                            Some(Seen::Asking) => link.push_str(" [seen: asking]"),
                            None => {}
                        }
                        if let Some(note) = self.panes.get(&id).and_then(|pane| pane.note.as_ref()) {
                            link.push_str(&format!(" [note{}: {}]", if note.bad { " (trouble)" } else { "" }, note.text));
                        }
                        if let Some(text) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).composing().map(str::to_owned)) {
                            link.push_str(&format!(" [composing: {text:?}]"));
                        }
                        // What stands ahead of the host on a pane of another computer, and what is only kept in mind (`echo_ahead`).
                        if let Some(words) = terminal.ahead().describe(std::time::Instant::now()) {
                            link.push_str(&format!(" [echo: {words}]"));
                        }
                        if let Some((hint, why)) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).hint_now(cx)) {
                            link.push_str(&format!(" [hint: {hint:?}] [hint from: {}]", crate::typeahead::words::origin(&why)));
                        }
                        if let Some(list) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).offer_text()) {
                            link.push_str(&format!(" [tab menu: {list}]"));
                        }
                        if let Some(find) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).find.clone()) {
                            link.push_str(&format!(" [find: {}]", find.read(cx).describe()));
                        }
                        if terminal.is_light() {
                            link.push_str(&format!(" [light: {} lines held]", terminal.history()));
                        }
                        // The rows of a Thread that lie in a file while nobody reads them (`chat::Rows`).
                        if let Some(note) = terminal.chat().and_then(|log| log.items.dump_note()) {
                            link.push_str(&note);
                        }
                        if let Some(mark) = self.panes.get(&id).map(|pane| pane.mark).filter(|mark| !mark.is_empty()) {
                            link.push_str(&format!(" [mark: {}]", mark.words()));
                        }
                        if let Some(project) = self.panes.get(&id).and_then(|pane| pane.project.as_ref()) {
                            link.push_str(&format!(
                                " [project: {}{}]",
                                self.config.project_label(&project.root),
                                project.branch.as_ref().map(|branch| format!(" on {branch}")).unwrap_or_default()
                            ));
                        }
                        if tab.zoomed == Some(id) {
                            link.push_str(" [zoomed]");
                        }
                        if let Some(float) = self.float.get(tab.id, id) {
                            link.push_str(&format!(" [floating {}{}]", float.corner.word(), if float.minimized { ", minimized" } else { "" }));
                        }
                        // The Browser kind (`browser_view::pane`): the pane says what it is, the shell under it being nobody's.
                        if self.is_browser_pane(id) {
                            link.push_str(&format!(" [browser: {}]", self.browser_name()));
                        }
                        // What a pane that is being switched shows in the place of what it is (see `switch_cover`).
                        if let Some(report) = self.switching_report(id, cx) {
                            link.push_str(&format!(" [{report}]"));
                        }
                        (terminal.heading(), link)
                    })
                    .unwrap_or_default();
                out.push_str(&format!(
                    "    {} pane {id}: {heading}{link}\n",
                    if id == tab.focused { "*" } else { " " }
                ));
            }
        }
        out.push_str(&self.look_report());
        out.push_str(&self.buttons_report());
        out.push_str(&self.zoom_report());
        out.push_str(&self.park_report(cx));
        out.push_str(&self.float_report());
        out.push_str(&self.task_report(cx));
        out.push_str(&self.isolation_report());
        out.push_str(&self.plugins_report());
        out.push_str(&self.pill_report());
        out.push_str(&self.notice_report());
        out.push_str(&self.chain_hint_report());
        out.push_str(&self.key_mode_report());
        out.push_str(&self.key_run_report());
        // The sheet of a picture, while it is open: what it holds, for a script that cannot read the picture of it.
        if let Some(viewer) = &self.viewer {
            out.push_str(&viewer.read(cx).describe());
        }
        if let Some(gallery) = &self.picture_gallery {
            out.push_str(&gallery.read(cx).describe());
        }
        out.push_str(&self.fade_report());
        // What hangs from the bar, while it is open: what it lists, for a script that cannot read the picture of it.
        if let Some(open) = &self.schedules_open {
            out.push_str("schedules popover: open\n");
            out.extend(open.view().read(cx).describe(crate::schedule_words::unix_now()).lines().map(|line| format!("  {line}\n")));
        }
        // What the strip of tabs shows: where it is, and how far it is moved. Its place, not the box it clips to, which is wider by the room for shadows.
        let strip = self.tab_scroll.bounds();
        let room = self.strip_shadow_room_real();
        out.push_str(&format!(
            "strip: {:.0} {:.0} {:.0} {:.0}, scrolled {:.0}\n",
            f32::from(strip.origin.x) + room,
            f32::from(strip.origin.y),
            f32::from(strip.size.width) - 2.0 * room,
            f32::from(strip.size.height),
            -f32::from(self.tab_scroll.offset().x),
        ));
        out.push_str(&self.describe_sidebar(cx));
        // The page of the window with no tab, when it is the one shown: the same words as the page of a tab (`start_tab`).
        if self.is_empty_window()
            && let Some(words) = self.empty_page.as_ref().and_then(|held| held.page.read(cx).describe(cx))
        {
            out.push_str(&format!("start page: {words}\n"));
        }
        // The tabs that were closed lately, and the ones still being drawn on their way out (none while motion is off).
        if !self.closed.is_empty() {
            let home = crate::procinfo::home();
            let listed: Vec<String> = self
                .closed
                .iter()
                .map(|closed| {
                    let (title, detail) = tabs::closed_line(closed, home.as_deref());
                    format!("{title} ({detail}{})", if closed.pinned { ", pinned" } else { "" })
                })
                .collect();
            out.push_str(&format!("closed tabs: {}: {}\n", listed.len(), listed.join(" | ")));
        }
        let closing = self.leaving.iter().filter(|ghost| ghost.going()).count();
        if closing > 0 {
            out.push_str(&format!("closing: {closing}\n"));
        }
        // The projects whose tabs are folded into one chip, and what each chip stands for.
        for item in self.strip_items() {
            if let tabs::Item::Folded { root, tabs: members } = item {
                let asking: usize = members
                    .iter()
                    .filter_map(|ix| self.tabs.get(*ix))
                    .map(|tab| {
                        self.float
                            .panes(tab)
                            .iter()
                            .filter(|pane| {
                                self.panes.get(pane).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
                            })
                            .count()
                    })
                    .sum();
                out.push_str(&format!(
                    "folded: {} ({} tabs{})\n",
                    self.config.project_label(&root),
                    members.len(),
                    if asking > 0 { format!(", {asking} asking") } else { String::new() }
                ));
            }
        }
        // What the chip in the bar says of the project the pane in front is in. A pane in no project has no chip (build130_tab_list_one_list), and no pane has one while the list of
        // tabs stands in the layout (its headings are the projects: build297_sessions_in_the_list), so the line says `none` and not a word the bar does not draw. With the tabs along
        // the top the bar has the strip's chip instead (`strip_scope.rs`, `build311_horizontal_project_chip`: one chip, not two): its line is `strip scope`, below.
        out.push_str(&match self.bar_project().filter(|_| self.files.pop.door.get() != sessions_door::Door::List && self.vertical()) {
            Some(found) => format!(
                "bar: projects chip: {}{}\n",
                self.config.project_label(&found.root),
                found.branch.map(|branch| format!(" on {branch}")).unwrap_or_default()
            ),
            None => "bar: projects chip: none\n".to_string(),
        });
        // The scope of the strip and what it leaves out, and the chip's menu while it is open.
        out.push_str(&self.scope_report(cx));
        // The chips of the helpers of Managers in the strip, and the list of one while it is open.
        out.push_str(&self.strip_helpers_report(cx));
        // The notice that a newer Cursio is out, when there is one: a script waits for this line and not for a guess of how long a start takes.
        if let Some(line) = self.describe_update(cx) {
            out.push_str(&line);
        }
        // And the card that says Cursio was updated, in the same way.
        if let Some(line) = self.describe_whats_new(cx) {
            out.push_str(&line);
        }
        // And the lines of what changed that it lists (b1584).
        out.push_str(&self.describe_whats_new_notes());
        // And the card of a Cursio that runs from a disk image: what it looked at and what it offers.
        out.push_str(&self.describe_image_launch(cx));
        // What the panels beside the panes are on, and what is wrong when they cannot be.
        if self.card_shown() {
            match &self.files.tree {
                Some(tree) => out.push_str(&format!(
                    "files: {}{}{}\n",
                    tree.root().display(),
                    tree.branch().map(|branch| format!(" on {branch}")).unwrap_or_default(),
                    if tree.is_waiting() { " (reading)" } else { "" },
                )),
                None => out.push_str("files: no folder\n"),
            }
            if let Some(tree) = &self.files.tree
                && tree.changed() > 0
            {
                let rows = tree.changed_rows();
                let named: Vec<String> = rows
                    .iter()
                    .filter_map(|row| match row {
                        files::Row::Item { entry, .. } => {
                            Some(format!("{} {}", entry.name, tree.mark_of(&entry.path).map_or("?", files::Mark::letter)))
                        }
                        _ => None,
                    })
                    .collect();
                out.push_str(&format!(
                    "files changes: {}{}: {}\n",
                    tree.changed(),
                    if self.files.changed_only { " (only them shown)" } else { "" },
                    named.join(", ")
                ));
            }
            if let Some(trouble) = &self.files.trouble {
                out.push_str(&format!("files trouble: {}\n", trouble.lines().next().unwrap_or_default()));
            }
            out.push_str(&self.describe_panels());
            if self.sessions_shown() {
                self.card_describe(card::View::Sessions, &mut out, cx);
            }
            if self.files.open {
                self.card_describe(self.files.card.view, &mut out, cx);
            }
        }
        // The running agents say how they stand to each other (the family, its notes and its feed) while no card of the Sessions is drawn, as they did under the panel that is gone (his A1089a):
        // a script reads the window's model, and what keeps the rows on the screen again is the work of the next pack.
        if !self.sessions_shown()
            && let Some(root) = self.sessions_root().or_else(|| self.root_without_tree(cx))
        {
            self.running_family_describe(&root, &mut out, cx);
        }
        if self.browser_shown() {
            self.browser_describe(&mut out);
        }
        if let Some(renaming) = &self.renaming {
            if let Some(section) = &renaming.section {
                out.push_str(&format!("naming: section \"{section}\" as \"{}\"\n", renaming.field.read(cx).text()));
            } else {
                let at = self.tabs.iter().position(|tab| tab.id == renaming.tab).unwrap_or(0);
                out.push_str(&format!("naming: tab {at} \"{}\"\n", renaming.field.read(cx).text()));
            }
        }
        if let Some(menu) = &self.mark_menu {
            out.push_str(&format!("mark menu: open (pane {})\n", menu.pane));
            out.push_str(&format!("mark name: \"{}\"\n", menu.name.read(cx).text()));
        }
        if let Some(door) = self.pane_menu.as_ref().and_then(|menu| menu.door.as_ref()) {
            out.push_str(&self.door_describe(door, cx));
        } else if let Some(menu) = &self.pane_menu {
            out.push_str(&format!("pane menu: open (pane {}): {}\n", menu.pane, menu.says));
        }
        if let Some(pick) = &self.pick {
            let names: Vec<String> = pick
                .choices
                .iter()
                .map(|choice| match &choice.place {
                    Some(place) => format!("{} ({place})", choice.name),
                    None => choice.name.clone(),
                })
                .collect();
            out.push_str(&format!("pick: {}: {}\n", pick.send.question(), names.join(", ")));
        }
        self.loop_describe(&mut out);
        self.overview_describe(&mut out, cx);
        out.push_str(&self.describe_zen());
        if let Some(palette) = &self.palette {
            out.push_str(&palette.read(cx).describe(cx));
        }
        out
    }
}

#[cfg(test)]
mod ready_tests;
