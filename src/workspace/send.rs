use super::*;

/// Who takes the words of an ask made in a pane. It is decided from plain facts (`taker`), and the door and the row of the pane's menu
/// read the same answer: the row says "Ask agent" or "Ask agent…" by it, and is greyed when nobody can take the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Taker {
    /// This agent: the nearest one in the pane's own tab, else the one the keyboard is in or the only one there is.
    Pane(PaneId),
    /// Several agents and none in the tab: one is picked from a list.
    Pick,
    /// No agent at all, and a thread can be started: it is, and the words go on its line.
    NewThread,
    /// Nobody can take them.
    Nobody,
}

/// Who takes the words: `near` is the agent nearest the pane in its own tab, `who` and `first` are what `Workspace::who` says of all
/// the agents (and the first of them), and `can_start` says whether a thread can be started where there is none.
pub(super) fn taker(near: Option<PaneId>, who: &Who, first: Option<PaneId>, can_start: impl FnOnce() -> bool) -> Taker {
    if let Some(pane) = near {
        return Taker::Pane(pane);
    }
    match (who, first) {
        (Who::Here(_) | Who::One(_), Some(pane)) => Taker::Pane(pane),
        (Who::Many, _) => Taker::Pick,
        _ if can_start() => Taker::NewThread,
        _ => Taker::Nobody,
    }
}

/// How long the words of an ask wait for the thread that was started for them to be up.
const THREAD_UP_WITHIN: Duration = Duration::from_secs(90);

/// A step of that wait.
enum Waited {
    On,
    Done,
}

/// How an agent stands in a list that a person picks one from: its name, where it works, its mark and how it is now. The list that something is sent to one of and the switcher of
/// recent agents (`recent_agents.rs`) are made of these.
pub(super) fn recipient_of(agent: &rail::Agent) -> Recipient {
    Recipient {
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
    }
}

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
        let choice = recipient_of;
        let leaves = self.float.panes(tab);
        let at = leaves.iter().position(|id| *id == tab.focused).unwrap_or(0);
        let mut out: Vec<Recipient> = (0..leaves.len())
            .filter_map(|step| {
                let id = leaves[(at + step) % leaves.len()];
                agents.iter().find(|agent| agent.key.1 == id).map(choice)
            })
            .collect();
        let mut others: Vec<&rail::Agent> = agents.iter().filter(|agent| !self.float.holds(tab, agent.key.1)).collect();
        others.sort_by_key(|agent| (agent.look != rail::Look::Waiting, agent.for_secs));
        out.extend(others.into_iter().map(choice));
        out
    }

    // ---- the quick-entry bar (`quick_entry_ui`): words sent without the window coming forward ------------------

    /// What the folder of the tab in front is called, where a new chat from the quick-entry bar starts: the project it is in, else the
    /// folder itself (`folder_label`: for the folder that Cursio made for one assistant alone, what the assistant is called now). None where the tab has no folder.
    pub fn quick_project(&self, cx: &gpui_kit::App) -> Option<String> {
        let folder = self.current_directory(cx)?;
        let root = projects::find_in_time(&folder, None, crate::procinfo::home().as_deref()).map_or(folder, |found| found.root);
        Some(self.folder_label(&root))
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
            return Err(tr!("That agent is not there any more").to_string());
        };
        let terminal = pane.terminal.clone();
        let base = terminal.read(cx).cwd.clone().or_else(start_directory).unwrap_or_default();
        let owned = crate::quick_entry::typed_words(text, &carry.typed, &base);
        let text = owned.as_str();
        if let Some(log) = terminal.read(cx).chat() {
            if log.over {
                return Err(tr!("That Thread has ended").to_string());
            }
            if carry.attach.is_empty() && (log.working.is_some() || !log.ready || terminal.read(cx).lost)
                && self.queue_worker_message(id, text, cx)? {
                return Ok(());
            }
            if !log.ready {
                return Err(tr!("That Thread is not ready for a message yet").to_string());
            }
            let files = carry.attach.iter().map(|path| path.to_string_lossy().into_owned()).collect();
            let input = crate::chat::Input::Say { text: text.to_string(), files };
            if crate::chat::too_long_to_say(&input) {
                return Err(tr!("That is too long to send as one message").to_string());
            }
            if terminal.read(cx).send_chat(&input) {
                return Ok(());
            }
            return Err(if terminal.read(cx).signing_in() {
                tr!("The agent is signing in: try again in a moment").to_string()
            } else if terminal.read(cx).lost {
                tr!(crate::chat_states::LOST_WAY_BACK).to_string()
            } else {
                tr!("Reconnecting: try again when it is back").to_string()
            });
        }
        if crate::menu::find(&terminal.read(cx).screen_text_marked()).is_some() {
            return Err(tr!("It is asking something on its screen: answer that first").to_string());
        }
        if text.contains('\n') && !self.keeps_pastes(id, cx) {
            return Err(tr!("That program would run each line as a command: send one line").to_string());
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
            return Err(tr!("That agent is not there any more").to_string());
        };
        let Some(ask) = terminal.read(cx).chat().and_then(|log| log.asked().map(|ask| ask.id)) else {
            return Err(tr!("That question is not asked any more").to_string());
        };
        if terminal.read(cx).send_chat(&crate::chat::Input::Reply { ask, text: text.trim().to_string() }) {
            return Ok(());
        }
        Err(if terminal.read(cx).signing_in() {
            tr!("The agent is signing in: try again in a moment").to_string()
        } else if terminal.read(cx).lost {
            tr!(crate::chat_states::LOST_WAY_BACK).to_string()
        } else {
            tr!("Reconnecting: try again when it is back").to_string()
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
            return Err(tr!("The Thread could not be opened").to_string());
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
                                this.say_error(id, tr_f!("Not sent: {why}. Your words: {words}", why = why, words = words), cx);
                            }
                        });
                        return;
                    }
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.say_error(id, tr_f!("The Thread did not start in time. Your words: {words}", words = words), cx);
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
            Send::Ask(text) | Send::Hunk(text) | Send::Review(text) | Send::Picture(text, ..) => text.clone(),
            // The words as an ask would put them: for a pane that cannot take the quote as a chip (a Terminal where an agent runs, a Thread that cannot keep a file).
            Send::Excerpt(capture) => ask::text_for(ask::Matter::Selection(&capture.text)).unwrap_or_default(),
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
        // Words from one Project do not go to a Thread that works in another until the same press says so again.
        if let Send::Excerpt(capture) = &send
            && !self.quote_goes(pane, capture, cx)
        {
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
                Send::Picture(_, picture, about) => chat.update(cx, |chat, cx| {
                    chat.attach(std::slice::from_ref(picture), cx);
                    let attached = chat.attached().iter().any(|file| Path::new(file) == picture.as_path());
                    // What the window is goes along with its picture as ONE chip (b2604); a chat that cannot keep one has the picture alone.
                    if attached && let Some(about) = about {
                        chat.add_window(about, cx);
                    }
                    attached
                }),
                // The comments of a review go along with the next message as ONE chip, `Review`, over the very words that tell them to the agent; where they cannot be
                // one (the agent is on another computer, or a message is being edited) they are put in the field as text, as they always were.
                Send::Review(words) => chat.update(cx, |chat, cx| chat.add_review(words, cx)),
                // The quote is ONE chip that holds exactly the selected words, with the record of where they came from beside it; no words are typed into the field.
                Send::Excerpt(capture) => chat.update(cx, |chat, cx| chat.add_excerpt(capture, cx)),
                _ => false,
            };
            if attached {
                if matches!(send, Send::Picture(..)) {
                    said = tr!("Picture attached to the message: say what about it");
                }
            } else {
                // A Thread that cannot keep the quote as a chip has the words typed in, as an ask has them: that is what is said.
                if matches!(send, Send::Excerpt(_)) {
                    said = Send::Ask(String::new()).said();
                }
                chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
            }
        } else if let Some(found) = self.panes.get(&pane) {
            found.terminal.update(cx, |terminal, _| terminal.paste(&text));
        }
        self.say_for(pane, said.to_string(), false, SETTLED, cx);
        match send {
            Send::Hunk(_) => self.close_peek(window, cx),
            Send::Review(_) => {
                // The notes that went say to whom: the name the agent has on its tab.
                let who = self.agent_choices(cx).into_iter().find(|choice| choice.pane == pane).map_or_else(|| tr!("the agent").to_string(), |choice| choice.name);
                self.review_sent(&who, window, cx)
            }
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

    /// Asks an agent about what is selected in the pane in front: the keys and the palette's command come here. The door is `ask_agent_in`.
    pub fn ask_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.ask_agent_in(from, window, cx);
    }

    /// Asks an agent about what is selected in `from` (the words of its Thread while the pane shows one, else those of its screen: `selected_in`), the first of the three ways in to
    /// `ask_agent_with`: the bar over the selection, the row of the pane's menu and the keys all come here, and what goes on the line is what `ask::text_for` makes of the selection.
    pub(super) fn ask_agent_in(&mut self, from: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let selected = self.selected_in(from, cx);
        self.ask_agent_about(from, selected, window, cx)
    }

    /// `ask_agent_in` for words that were taken already: the menu of a Thread keeps the words that were selected when it opened (`Workspace::hold_the_words`), for the press on one of
    /// its lines lets go of the selection. With no words the foot line of `from` says that nothing is selected.
    pub(super) fn ask_agent_about(&mut self, from: PaneId, selected: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(text) = selected.and_then(|selected| ask::text_for(ask::Matter::Selection(&selected))) else {
            self.say_for(from, ask::NOTHING_SELECTED.to_string(), true, TROUBLED, cx);
            return false;
        };
        self.ask_agent_with(from, text, window, cx)
    }

    /// The one door: puts `text` (made by `ask::text_for`) on the line of the agent that takes it, for the person to add words and press
    /// Enter. Nothing is sent and the clipboard is not touched. Who takes it is `taker_for`; whether it went (or a list to pick from was
    /// opened) comes back.
    pub(super) fn ask_agent_with(&mut self, from: PaneId, text: String, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let taker = self.taker_for(from, cx);
        self.hand_to(taker, from, text, window, cx)
    }

    /// What the door does once it is known who takes the words: they go on that agent's line; or a list of the agents is opened to pick
    /// one; or, with no agent at all, a thread is started with the default agent and the words go on its line when it is up; or the foot
    /// line of `from` says there is nobody to ask.
    pub(super) fn hand_to(&mut self, taker: Taker, from: PaneId, text: String, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.hand_send_to(taker, from, Send::Ask(text), window, cx)
    }

    /// `hand_to` for what is to be sent: the words of an ask, or the quote of a Terminal's words (`quote_terminal_with`). Who takes it, the list to pick one from and the thread that is started
    /// where there is none are the same for both.
    fn hand_send_to(&mut self, taker: Taker, from: PaneId, send: Send, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match taker {
            Taker::Pane(pane) => {
                self.deliver(pane, send, window, cx);
                true
            }
            Taker::Pick => {
                let (_, choices) = self.who(cx);
                self.open_pick(send, choices, window, cx);
                true
            }
            Taker::NewThread => {
                let before = self.tabs.len();
                self.new_chat(window, cx);
                let started = (self.tabs.len() > before).then(|| self.tabs.get(self.active).map(|tab| tab.focused)).flatten();
                match (started, send) {
                    (Some(pane), Send::Excerpt(capture)) => {
                        self.quote_when_up(pane, *capture, window, cx);
                        true
                    }
                    (Some(pane), Send::Ask(text)) => {
                        self.put_on_line_when_up(pane, text, window, cx);
                        true
                    }
                    _ => false,
                }
            }
            Taker::Nobody => {
                self.say_for(from, ask::NO_AGENT.to_string(), true, TROUBLED, cx);
                false
            }
        }
    }

    /// Quotes what is selected in the Terminal in front: the palette's `Quote selection in Thread` comes here. Ask agent is not this: it puts the words on the line as text. The door is `quote_terminal_in`.
    pub fn quote_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        self.quote_terminal_in(from, window, cx);
    }

    /// Quotes what is selected on the screen of `from` as ONE chip of the message that is written in the Thread that takes it (`taker_for`, as an ask is taken): exactly the selected words, and where the
    /// shell marked the command that printed them, a record of which command and which of its lines, so that the chip can go back to them. A second quote is a second chip. Where nothing is selected, the
    /// selection is too long for a quote, or the pane is no Terminal, the foot line of `from` says so. Whether the quote went (or a list to pick the Thread from was opened) comes back.
    pub(super) fn quote_terminal_in(&mut self, from: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.panes.get(&from).filter(|pane| !pane.shows_chat() && pane.browser.is_none()) else {
            self.say_for(from, tr!("Select words in a Terminal to quote them").to_string(), true, TROUBLED, cx);
            return false;
        };
        let project = pane.project.as_ref().map(|found| found.root.to_string_lossy().into_owned());
        match pane.terminal.read(cx).excerpt_of_selection(project) {
            Ok(capture) => self.quote_terminal_with(from, capture, window, cx),
            Err(crate::excerpt::Refusal::Nothing) => {
                self.say_for(from, ask::NOTHING_SELECTED.to_string(), true, TROUBLED, cx);
                false
            }
            Err(crate::excerpt::Refusal::TooLong(letters)) => {
                let said = tr_f!("{letters} letters are selected and a quote keeps {most}: select less", letters = letters, most = crate::excerpt::MOST);
                self.say_for(from, said, true, TROUBLED, cx);
                false
            }
        }
    }

    /// `quote_terminal_in` for words that were taken already: they go to the Thread that takes them, which is where an ask from `from` would go.
    pub(super) fn quote_terminal_with(&mut self, from: PaneId, capture: crate::excerpt::Capture, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let taker = self.taker_for(from, cx);
        self.hand_send_to(taker, from, Send::Excerpt(Box::new(capture)), window, cx)
    }

    /// Puts the quote in the Thread of `pane`, which was only just started, once it is up (`when_thread_up`, as `put_on_line_when_up` waits for an ask).
    fn quote_when_up(&mut self, pane: PaneId, capture: crate::excerpt::Capture, window: &mut Window, cx: &mut Context<Self>) {
        self.when_thread_up(
            pane,
            tr!("The Thread did not start: select the text and quote it again"),
            move |this, chat, window, cx| {
                let kept = chat.update(cx, |chat, cx| chat.add_excerpt(&capture, cx));
                if !kept && let Some(text) = ask::text_for(ask::Matter::Selection(&capture.text)) {
                    chat.update(cx, |chat, cx| chat.add_text(&format!("{text} "), window, cx));
                }
                let said = if kept { Send::Excerpt(Box::new(capture)).said() } else { Send::Ask(String::new()).said() };
                this.say_for(pane, said.to_string(), false, SETTLED, cx);
            },
            window,
            cx,
        );
    }

    /// Who takes the words of an ask made in `from` (see `taker`): what the row of the pane's menu reads to say "Ask agent" or
    /// "Ask agent…", and whether it can be taken, and what the door does.
    pub(super) fn taker_for(&self, from: PaneId, cx: &gpui_kit::App) -> Taker {
        let (who, choices) = self.who(cx);
        taker(self.agent_near(from, cx), &who, choices.first().map(|first| first.pane), || self.can_start_thread())
    }

    /// The agent nearest to `from` in the tab it is in: an agent, or a pane that shows a conversation, the one on the right when two
    /// are as near.
    fn agent_near(&self, from: PaneId, cx: &gpui_kit::App) -> Option<PaneId> {
        let leaves = self.float.panes(self.tabs.iter().find(|tab| self.float.holds(tab, from))?);
        let mut candidates: Vec<PaneId> = self.agents(cx).into_iter().map(|agent| agent.key.1).collect();
        for (&id, pane) in &self.panes {
            if pane.chat.is_some() && !candidates.contains(&id) {
                candidates.push(id);
            }
        }
        super::panes::nearest_agent_pane_in_tab(from, &leaves, &candidates)
    }

    /// Whether a thread can be started with the default agent (the one `new_chat` would start). Which one is named does not matter to
    /// this: there is one where any agent that speaks ACP can start, so no project's own default is asked for. An agent stands as the window's own place has it (`standing_in_window`).
    fn can_start_thread(&self) -> bool {
        let merged = crate::catalogue::merged(&self.config);
        let state_of = |entry: &crate::catalogue::Entry| self.standing_in_window(entry);
        crate::catalogue::default_of(&merged.entries, None, &state_of).is_some()
    }

    /// Puts `text` on the line of the thread in `pane`, which was only just started: the pane has no field until the program in it begins to
    /// tell a conversation, so the words wait for it (a minute and a half at the most, then the foot line says the thread did not start).
    pub(super) fn put_on_line_when_up(&mut self, pane: PaneId, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = if text.ends_with('\n') { text } else { format!("{text} ") };
        self.when_thread_up(
            pane,
            tr!("The Thread did not start: select the text and ask again"),
            move |this, chat, window, cx| {
                // The person may have gone on to write in another pane while the Thread started (or opened a menu there): the words are in the field of the Thread all the same, and the keyboard
                // stays where it is, for a caret put in a field takes it.
                let keyboard_here = this.panes.get(&pane).is_some_and(|found| found.holds_keyboard(window, cx));
                chat.update(cx, |chat, cx| {
                    if keyboard_here {
                        chat.add_text(&text, window, cx);
                    } else {
                        chat.add_text_apart(&text, window, cx);
                    }
                });
                this.say_for(pane, Send::Ask(String::new()).said().to_string(), false, SETTLED, cx);
            },
            window,
            cx,
        );
    }

    /// Does `then` with the Thread in `pane`, which was only just started, once it is up (the wait of `put_on_line_when_up`): it is done once, and where the Thread does not start in time or
    /// is over, `not_started` is said in the corner of the pane instead.
    pub(super) fn when_thread_up(
        &mut self,
        pane: PaneId,
        not_started: &'static str,
        then: impl FnOnce(&mut Self, &Entity<ChatView>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let began = Instant::now();
            let mut then = Some(then);
            loop {
                let waited = began.elapsed();
                let step = this.update_in(cx, |this, window, cx| {
                    let Some(found) = this.panes.get(&pane) else { return Waited::Done };
                    let over = found.terminal.read(cx).chat().is_some_and(|log| log.over);
                    if let Some(chat) = found.chat.clone().filter(|_| !over) {
                        if let Some(then) = then.take() {
                            then(this, &chat, window, cx);
                        }
                        return Waited::Done;
                    }
                    if over || waited >= THREAD_UP_WITHIN {
                        this.say_for(pane, not_started.to_string(), true, TROUBLED, cx);
                        return Waited::Done;
                    }
                    Waited::On
                });
                match step {
                    Ok(Waited::On) => cx.background_executor().timer(Duration::from_millis(200)).await,
                    Ok(Waited::Done) | Err(_) => return,
                }
            }
        })
        .detach();
    }

    /// Copies a packaged prompt to the system clipboard before announcing that it was copied. (Not what asking an agent does: that never
    /// touches the clipboard.)
    pub(super) fn copy_prompt_to_clipboard(prompt: &str, cx: &mut gpui_kit::App) {
        cx.write_to_clipboard(ClipboardItem::new_string(prompt.to_string()));
    }

    /// Puts where a picture is on the line of an agent, for it to look at it:
    /// the pane the keyboard is in when that is one, the only agent there is,
    /// or, with several, the one that is picked from a list (`choose`) or else
    /// the one in front of the others in the list. With no agent it is put on
    /// the line of the pane in front, as a path is.
    pub fn show_agent(&mut self, typed: &str, picture: &Path, choose: bool, window: &mut Window, cx: &mut Context<Self>) -> Shown {
        self.show_agent_with(typed, picture, None, choose, window, cx)
    }

    /// `show_agent` for the picture of a window that a key took (b2604): what the window is (`about`) goes along with the picture as one chip beside it.
    pub fn show_agent_with(&mut self, typed: &str, picture: &Path, about: Option<crate::glimpse::Glimpse>, choose: bool, window: &mut Window, cx: &mut Context<Self>) -> Shown {
        let (who, choices) = self.who(cx);
        let send = || Send::Picture(typed.to_string(), picture.to_path_buf(), about.clone());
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

    /// The keys of the list of agents: the arrows move, Home and End go to its ends, PageUp and PageDown by a page, Enter picks, and a number picks that one.
    pub(super) fn pick_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.pick.as_mut() else { return };
        match event.keystroke.key.as_str() {
            key @ ("down" | "tab" | "j" | "up" | "k" | "home" | "end" | "pageup" | "pagedown") => {
                pick.cursor = pick_cursor(key, pick.cursor, pick.choices.len(), event.is_held);
            }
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

/// Where a key that moves in the list of agents leaves its cursor: the arrows (and Tab, J and K) a place at a time, coming round at the ends as the arrows of every list do and
/// stopping there while the key is `held` (`controls::walk`), the end keys and the pages as `controls::step` has them.
fn pick_cursor(key: &str, at: usize, len: usize, held: bool) -> usize {
    let arrow = match key {
        "tab" | "j" => "down",
        "k" => "up",
        other => other,
    };
    match arrow {
        "down" | "up" => controls::walk(arrow, at, len, held).unwrap_or(at),
        _ => controls::step(at, key, len, controls::PAGE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mended to the NEW fact: the arrows of this list stopped at its ends, and now come round there as the arrows of every list do (`controls::walk`). A key that is held
    // still stops, and the pages stop at the ends as they do everywhere.
    #[test]
    fn the_list_of_agents_goes_a_place_at_a_time_comes_round_at_its_ends_for_a_press_and_stops_there_for_a_held_key() {
        // (key, from, to) in a list of twenty-five agents, for a key that is pressed.
        for (key, at, to) in [
            ("down", 0, 1),
            ("down", 24, 0),
            ("tab", 3, 4),
            ("tab", 24, 0),
            ("j", 3, 4),
            ("j", 24, 0),
            ("up", 3, 2),
            ("up", 0, 24),
            ("k", 3, 2),
            ("k", 0, 24),
            ("home", 9, 0),
            ("end", 9, 24),
            ("pagedown", 9, 19),
            ("pagedown", 20, 24),
            ("pageup", 9, 0),
            ("pageup", 19, 9),
        ] {
            assert_eq!(pick_cursor(key, at, 25, false), to, "{key} from {at}");
        }
        // The same keys held: a finger that stays on a key is not thrown round and round.
        for (key, at, to) in [("down", 3, 4), ("down", 24, 24), ("tab", 24, 24), ("j", 24, 24), ("up", 0, 0), ("k", 0, 0), ("up", 3, 2)] {
            assert_eq!(pick_cursor(key, at, 25, true), to, "{key} held from {at}");
        }
        assert_eq!(pick_cursor("end", 0, 0, false), 0, "a list of none has only the place 0");
        assert_eq!(pick_cursor("down", 0, 0, false), 0, "and no arrow takes it anywhere");
    }

    #[test]
    fn the_nearest_agent_of_the_tab_takes_the_words_then_the_one_the_keyboard_is_in_or_the_only_one_then_a_list_then_a_new_thread() {
        let name = |text: &str| text.to_string();
        let no_thread = || false;
        let thread = || true;
        // An agent in the pane's own tab wins over everything else, however many agents there are in the window.
        assert_eq!(taker(Some(7), &Who::Many, Some(3), no_thread), Taker::Pane(7));
        assert_eq!(taker(Some(7), &Who::Nobody, None, thread), Taker::Pane(7));
        // None in the tab: the agent the keyboard is in, or the only one there is, wherever it is.
        assert_eq!(taker(None, &Who::Here(name("Claude")), Some(3), no_thread), Taker::Pane(3));
        assert_eq!(taker(None, &Who::One(name("Codex")), Some(4), no_thread), Taker::Pane(4));
        // Several, none of them in the tab: one is picked from a list.
        assert_eq!(taker(None, &Who::Many, Some(3), thread), Taker::Pick);
        // None at all: a thread is started when one can be, and nobody takes it when not.
        assert_eq!(taker(None, &Who::Nobody, None, thread), Taker::NewThread);
        assert_eq!(taker(None, &Who::Nobody, None, no_thread), Taker::Nobody);
        // Whether a thread can be started is asked only where it matters.
        let asked = std::cell::Cell::new(0);
        let counted = || {
            asked.set(asked.get() + 1);
            true
        };
        assert_eq!(taker(Some(1), &Who::Nobody, None, counted), Taker::Pane(1));
        assert_eq!(taker(None, &Who::Many, Some(2), counted), Taker::Pick);
        assert_eq!(asked.get(), 0, "an agent that is there is not a reason to look for the default one");
    }
}
