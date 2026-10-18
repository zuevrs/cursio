use super::*;

impl Workspace {
    // ---- asking an agent, and the menu of a pane ---------------------------

    /// The agents that something can be put on the line of, the one the
    /// keyboard is in first when it is one, then those in the same tab as they
    /// stand, then those in other tabs: the one that asks something of the
    /// user before the one that was lately at something.
    pub(super) fn agent_choices(&self, cx: &gpui_kit::App) -> Vec<Recipient> {
        let Some(tab) = self.tabs.get(self.active) else {
            return Vec::new();
        };
        let agents = self.agents(cx);
        let choice = |agent: &rail::Agent| Recipient {
            pane: agent.key.1,
            name: agent.title().to_string(),
            place: agent.place.clone(),
            tint: agent.tint(),
            face: match (agent.mark.glyph_path(), agent.logo()) {
                (Some(path), _) => widgets::Face::Glyph(path),
                (None, Some(path)) => widgets::Face::Logo(path),
                (None, None) => widgets::Face::Initials(agent.monogram()),
            },
            look: agent.look,
        };
        let leaves = tab.root.leaves();
        let at = leaves.iter().position(|id| *id == tab.focused).unwrap_or(0);
        let mut out: Vec<Recipient> = (0..leaves.len())
            .filter_map(|step| {
                let id = leaves[(at + step) % leaves.len()];
                agents.iter().find(|agent| agent.key.1 == id).map(&choice)
            })
            .collect();
        let mut others: Vec<&rail::Agent> = agents.iter().filter(|agent| !tab.root.contains(agent.key.1)).collect();
        others.sort_by_key(|agent| (agent.look != rail::Look::Waiting, agent.for_secs));
        out.extend(others.into_iter().map(choice));
        out
    }

    // ---- the quick-entry bar (`quick_entry_ui`): words sent without the window coming forward ------------------

    /// What the folder of the tab in front is called, where a new chat from the quick-entry bar starts: the project it is in, else the
    /// folder itself. None where the tab has no folder.
    pub fn quick_project(&self, cx: &gpui_kit::App) -> Option<String> {
        let folder = self.current_directory(cx)?;
        let root = projects::find(&folder, crate::procinfo::home().as_deref()).map_or(folder, |found| found.root);
        Some(projects::name_of(&root))
    }

    /// Says words to the agent of a pane and brings nothing forward. A conversation takes them as a message of its own (an agent at work
    /// keeps it for its turn, as its own field does); a program in a terminal is typed into, unless its screen shows a menu: what is typed
    /// over a menu would answer it. Why it was not sent comes back as one line, for whoever sent it to keep the words.
    ///
    /// Files go with the words: those in `carry.attach` with the message of a conversation, as its own field sends them, and those in
    /// `carry.typed` written after the words as an agent is mentioned a file (from the folder the pane is in). Words may be left out when
    /// there are files.
    pub fn say_to_agent(
        &mut self,
        id: PaneId,
        text: &str,
        carry: &crate::quick_entry::Carry,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(pane) = self.panes.get(&id) else {
            return Err("That agent is not there any more".to_string());
        };
        let terminal = pane.terminal.clone();
        let base = terminal.read(cx).cwd.clone().or_else(start_directory).unwrap_or_default();
        let owned = crate::quick_entry::typed_words(text, &carry.typed, &base);
        let text = owned.as_str();
        if let Some(log) = terminal.read(cx).chat() {
            if log.over {
                return Err("That thread has ended".to_string());
            }
            if !log.ready {
                return Err("That thread is not ready for a message yet".to_string());
            }
            let files = carry.attach.iter().map(|path| path.to_string_lossy().into_owned()).collect();
            let input = crate::chat::Input::Say { text: text.to_string(), files };
            if crate::chat::too_long_to_say(&input) {
                return Err("That is too long to send as one message".to_string());
            }
            if terminal.read(cx).send_chat(&input) {
                return Ok(());
            }
            return Err(if terminal.read(cx).signing_in() {
                "The agent is signing in: try again in a moment".to_string()
            } else {
                "Reconnecting: try again when it is back".to_string()
            });
        }
        if crate::menu::find(&terminal.read(cx).screen_text_marked()).is_some() {
            return Err("It is asking something on its screen: answer that first".to_string());
        }
        if text.contains('\n') && !self.keeps_pastes(id, cx) {
            return Err("That program would run each line as a command: send one line".to_string());
        }
        self.reply_to(id, text, cx);
        Ok(())
    }

    /// What files can be put with words for the agent of a pane: a conversation takes them with its message (but no pictures, where its agent
    /// takes none), a program in a terminal is typed their paths.
    pub fn quick_lands(&self, id: PaneId, cx: &gpui_kit::App) -> crate::quick_entry::Lands {
        let chat = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).chat().map(|log| !log.no_images));
        match chat {
            Some(pictures) => crate::quick_entry::Lands::Chat { pictures },
            None => crate::quick_entry::Lands::Terminal,
        }
    }

    /// Words that answer the question a chat asks now (a form, or questions one by one), sent to the chat as its own field replies. A
    /// paste into the pane would not answer it. Why it was not sent comes back as one line, for whoever sent it to keep the words.
    pub fn answer_chat_with_words(&mut self, id: PaneId, text: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return Err("That agent is not there any more".to_string());
        };
        let Some(ask) = terminal.read(cx).chat().and_then(|log| log.asked().map(|ask| ask.id)) else {
            return Err("That question is not asked any more".to_string());
        };
        if terminal.read(cx).send_chat(&crate::chat::Input::Reply { ask, text: text.trim().to_string() }) {
            return Ok(());
        }
        Err(if terminal.read(cx).signing_in() {
            "The agent is signing in: try again in a moment".to_string()
        } else {
            "Reconnecting: try again when it is back".to_string()
        })
    }

    /// Opens a chat in the folder of the tab in front without bringing the window, and says `text` in it as soon as the agent is ready
    /// (a minute is the most that is waited: the words are told in the chat then, and are not lost). The pane it is in comes back.
    pub fn new_chat_saying(
        &mut self,
        text: &str,
        carry: crate::quick_entry::Carry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<PaneId, String> {
        let before = self.tabs.len();
        self.new_chat(window, cx);
        if self.tabs.len() == before {
            return Err(crate::controls::no_agent_found_line(crate::controls::AgentKind::Thread, crate::controls::Host::ThisMac));
        }
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return Err("The thread could not be opened".to_string());
        };
        let words = text.trim().to_string();
        cx.spawn(async move |this, cx| {
            for _ in 0..240 {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let Ok(ready) = this.update(cx, |this, cx| {
                    this.panes.get(&id).map(|pane| pane.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over))
                }) else {
                    return;
                };
                match ready {
                    None => return,
                    Some(false) => continue,
                    Some(true) => {
                        let _ = this.update(cx, |this, cx| {
                            if let Err(why) = this.say_to_agent(id, &words, &carry, cx) {
                                this.say_for(id, format!("Not sent: {why}. Your words: {words}"), true, TROUBLED, cx);
                            }
                        });
                        return;
                    }
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.say_for(id, format!("The thread did not start in time. Your words: {words}"), true, TROUBLED, cx);
            });
        })
        .detach();
        Ok(id)
    }

    /// Which agent something goes to when it is sent to "the agent".
    pub(super) fn who(&self, cx: &gpui_kit::App) -> (Who, Vec<Recipient>) {
        let choices = self.agent_choices(cx);
        let here = self.tabs.get(self.active).map(|tab| tab.focused);
        let who = match choices.as_slice() {
            [] => Who::Nobody,
            [first, ..] if Some(first.pane) == here => Who::Here(first.name.clone()),
            [only] => Who::One(only.name.clone()),
            _ => Who::Many,
        };
        (who, choices)
    }

    /// Whether a pane keeps what is put in it as one piece: lines that are
    /// not would run there as commands. The field of a conversation does, whatever its screen would do.
    pub(super) fn keeps_pastes(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&pane).is_some_and(|pane| {
            pane.shows_chat() || pane.terminal.read(cx).mode().contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE)
        })
    }

    /// Puts something on the line of an agent, for the person to add to and
    /// send from there; the agent is brought in front. Nothing is sent. Where
    /// the pane shows a conversation, the line is the field that is written to
    /// the agent in, and the text goes on the end of what is written there;
    /// the screen behind it is not where the person is looking.
    fn deliver(&mut self, pane: PaneId, send: Send, window: &mut Window, cx: &mut Context<Self>) {
        let said = send.said();
        let text = match &send {
            Send::Ask(text) | Send::Hunk(text) | Send::Review(text) | Send::Picture(text, _) => text.clone(),
            Send::Mention(path) => {
                let base = self.current_directory(cx).unwrap_or_default();
                files::mention(path, &base, true)
            }
            // No words for a line: `pane` is the manager that the agent in `child` is put under.
            Send::Adopt(child) => {
                self.adopt_under(*child, pane, cx);
                return;
            }
        };
        // Lines that are not kept as one paste would run there as commands.
        if text.contains('\n') && !self.keeps_pastes(pane, cx) {
            self.say_here(ask::NOT_KEPT.to_string(), true, cx);
            return;
        }
        self.reveal(pane, window, cx);
        // A line is left with a space after it, for what follows.
        let text = if text.ends_with('\n') { text } else { format!("{text} ") };
        let chat = self.panes.get(&pane).filter(|found| found.shows_chat()).and_then(|found| found.chat.clone());
        let mut said = said;
        if let Some(chat) = chat {
            // A picture goes along with the next message as a pasted one does, and no path is typed into the field. A chat
            // that cannot take files (its agent is on another computer) is typed the path, as a terminal is.
            let attached = match &send {
                Send::Picture(_, picture) => chat.update(cx, |chat, cx| {
                    chat.attach(std::slice::from_ref(picture), cx);
                    chat.attached().iter().any(|file| Path::new(file) == picture.as_path())
                }),
                _ => false,
            };
            if attached {
                said = "Picture attached to the message: say what about it";
            } else {
                chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
            }
        } else if let Some(found) = self.panes.get(&pane) {
            found.terminal.update(cx, |terminal, _| terminal.paste(&text));
        }
        self.say_for(pane, said.to_string(), false, SETTLED, cx);
        match send {
            Send::Hunk(_) => self.close_peek(window, cx),
            Send::Review(_) => self.review_sent(window, cx),
            _ => {}
        }
    }

    /// Sends something to "the agent": where the keyboard is when it is one, the
    /// only one there is, or the one that is picked from a list. Whether it
    /// went (or the list was opened) is told.
    pub(super) fn send_to_agent(&mut self, send: Send, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (who, choices) = self.who(cx);
        match who {
            Who::Nobody => {
                self.say_here(ask::NO_AGENT.to_string(), true, cx);
                false
            }
            Who::Here(_) | Who::One(_) => {
                let Some(first) = choices.first() else { return false };
                let pane = first.pane;
                self.deliver(pane, send, window, cx);
                true
            }
            Who::Many => {
                self.open_pick(send, choices, window, cx);
                true
            }
        }
    }

    /// Puts what is selected in the pane in front on the line of an agent, for
    /// the person to ask about it: the question is typed after it, and sent
    /// from there. The agent is brought in front. Nothing is sent.
    pub fn ask_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.selection_text(cx).and_then(|selected| ask::for_agent(&selected)) else {
            self.say_here(ask::NOTHING_SELECTED.to_string(), true, cx);
            return;
        };
        self.send_to_agent(Send::Ask(text), window, cx);
    }

    /// Sends a packaged error block or prompt to the active agent or chat pane, or opens a new chat when none is open.
    pub(super) fn fix_in_chat(&mut self, from_pane: PaneId, prompt: String, window: &mut Window, cx: &mut Context<Self>) {
        let (who, _) = self.who(cx);
        if who != Who::Nobody {
            self.send_to_agent(Send::Ask(prompt), window, cx);
            return;
        }
        let chat_pane = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.root.leaves().into_iter().find(|id| self.panes.get(id).is_some_and(|p| p.chat.is_some())))
            .or_else(|| self.panes.iter().find_map(|(&id, p)| p.chat.is_some().then_some(id)));
        if let Some(target) = chat_pane {
            self.deliver(target, Send::Ask(prompt), window, cx);
            return;
        }
        Self::copy_prompt_to_clipboard(&prompt, cx);
        if std::env::var_os("CURSIO_SCRIPT").is_none() {
            let merged = crate::catalogue::merged(&self.config);
            let dirs = agents::search_dirs();
            let state_of = |entry: &crate::catalogue::Entry| crate::catalogue::standing(entry, &dirs, &self.found);
            if crate::catalogue::default_of(&merged.entries, &self.config, &state_of).is_some() {
                self.new_chat(window, cx);
                if let Some(tab) = self.tabs.get(self.active) {
                    if let Some(chat) = self.panes.get(&tab.focused).and_then(|p| p.chat.clone()) {
                        chat.update(cx, |chat, cx| chat.add_text(&prompt, window, cx));
                    }
                    self.say_for(tab.focused, "Error copied to clipboard for the new thread".to_string(), false, SETTLED, cx);
                }
                return;
            }
        }
        self.say_for(from_pane, "Error packaged for a thread and copied to clipboard".to_string(), false, SETTLED, cx);
    }

    /// Copies a packaged prompt to the system clipboard before announcing that it was copied.
    pub(super) fn copy_prompt_to_clipboard(prompt: &str, cx: &mut gpui_kit::App) {
        cx.write_to_clipboard(ClipboardItem::new_string(prompt.to_string()));
    }

    /// Puts where a picture is on the line of an agent, for it to look at it:
    /// the pane the keyboard is in when that is one, the only agent there is,
    /// or, with several, the one that is picked from a list (`choose`) or else
    /// the one in front of the others in the list. With no agent it is put on
    /// the line of the pane in front, as a path is.
    pub fn show_agent(&mut self, typed: &str, picture: &Path, choose: bool, window: &mut Window, cx: &mut Context<Self>) -> Shown {
        let (who, choices) = self.who(cx);
        let send = || Send::Picture(typed.to_string(), picture.to_path_buf());
        match (who, choices.first().map(|first| first.pane)) {
            (Who::Here(name) | Who::One(name), Some(pane)) => {
                self.deliver(pane, send(), window, cx);
                Shown::Agent(name)
            }
            (Who::Many, Some(pane)) if !choose => {
                let name = choices.first().map(|first| first.name.clone()).unwrap_or_default();
                self.deliver(pane, send(), window, cx);
                Shown::Agent(name)
            }
            (Who::Many, _) => {
                self.open_pick(send(), choices, window, cx);
                Shown::Asking
            }
            _ if self.paste_into_focused_or_chat(typed, window, cx) => Shown::Pane,
            _ => Shown::Nowhere,
        }
    }

    /// Opens the list of agents that something is to be sent to one of, with
    /// the keyboard in it.
    pub(super) fn open_pick(&mut self, send: Send, choices: Vec<Recipient>, window: &mut Window, cx: &mut Context<Self>) {
        let size = crate::scale::viewport(window);
        let at = (f32::from(size.width) / 2.0 - 140.0, f32::from(size.height) * 0.26);
        self.pick = Some(AgentPick { send, choices, cursor: 0, at });
        self.pane_menu = None;
        self.files_menu = None;
        self.mark_menu = None;
        window.focus(&self.pick_focus, cx);
        cx.notify();
    }

    pub(super) fn close_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pick.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// Sends what was to be sent to the agent that is the `ix`th of the list.
    pub(super) fn pick_do(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.pick.take() else {
            return;
        };
        self.focus_current(window, cx);
        let Some(choice) = pick.choices.get(ix) else {
            return;
        };
        if self.panes.contains_key(&choice.pane) {
            self.deliver(choice.pane, pick.send, window, cx);
        }
        cx.notify();
    }

    /// The keys of the list of agents: the arrows move, Enter picks, and a number picks that one.
    pub(super) fn pick_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.pick.as_mut() else { return };
        let last = pick.choices.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "down" | "tab" | "j" => pick.cursor = (pick.cursor + 1).min(last),
            "up" | "k" => pick.cursor = pick.cursor.saturating_sub(1),
            "enter" => {
                let at = pick.cursor;
                cx.stop_propagation();
                self.pick_do(at, window, cx);
                return;
            }
            key => match key.parse::<usize>() {
                Ok(n) if (1..=9).contains(&n) && n <= pick.choices.len() => {
                    cx.stop_propagation();
                    self.pick_do(n - 1, window, cx);
                    return;
                }
                _ => return,
            },
        }
        cx.stop_propagation();
        cx.notify();
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn fix_in_chat_clipboard_fallback_writes_prompt_to_clipboard(cx: &mut TestAppContext) {
        let prompt = "```text\nerror[E0425]: cannot find value `x`\n```";
        cx.update(|cx| {
            Workspace::copy_prompt_to_clipboard(prompt, cx);
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()),
                Some(prompt.to_string())
            );
        });
    }
}

