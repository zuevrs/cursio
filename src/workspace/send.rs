use super::*;

impl Workspace {
    // ---- asking an agent, and the menu of a pane ---------------------------

    /// The agents that something can be put on the line of, the one the
    /// keyboard is in first when it is one, then those in the same tab as they
    /// stand, then those in other tabs: the one that asks something of the
    /// user before the one that was lately at something.
    fn agent_choices(&self, cx: &gpui_kit::App) -> Vec<Recipient> {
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
                    self.say_for(tab.focused, "Error copied to clipboard for the new chat".to_string(), false, SETTLED, cx);
                }
                return;
            }
        }
        self.say_for(from_pane, "Error packaged for chat and copied to clipboard".to_string(), false, SETTLED, cx);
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
    fn open_pick(&mut self, send: Send, choices: Vec<Recipient>, window: &mut Window, cx: &mut Context<Self>) {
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

