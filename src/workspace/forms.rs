use super::*;
use crate::sessions;

impl Workspace {
    /// A program in the pane began to tell a conversation, or stopped: the conversation is shown, or the
    /// screen is back.
    pub(super) fn chat_changed(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let (has, had) = match self.panes.get(&id) {
            Some(pane) => (pane.terminal.read(cx).chat().is_some(), pane.chat.is_some()),
            None => return,
        };
        let here = self.tabs.get(self.active).is_some_and(|tab| tab.focused == id);
        if has && !had {
            let theme = self.theme;
            let mono = SharedString::from(self.config.font.family.clone());
            let terminal = self.panes[&id].terminal.clone();
            let both = terminal
                .read(cx)
                .chat()
                .is_some_and(|chat| crate::sessions::Product::named(&chat.who).is_some());
            let local = self.machine.is_none();
            let chat = cx.new(|cx| ChatView::new(terminal, theme, mono, local, window, cx));
            let focused = cx.subscribe_in(&chat, window, move |this, _, event: &ChatEvent, window, cx| match event {
                ChatEvent::Focused => this.note_focus(id, cx),
                // What a conversation that could not go back to its session offers (see `chat_states`).
                ChatEvent::OpenTerminal => this.open_in_terminal(id, window, cx),
                ChatEvent::NewChat => this.new_chat_here(id, window, cx),
            });
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat = Some(chat);
                // Its screen is Cursio's own program talking; the agent's is one switch away (see `switch_form`).
                pane.chat_shown = !self.screen_first || both;
                pane._subscriptions.push(focused);
            }
            // The keyboard goes where it will be wanted: to say something to the agent.
            if here {
                self.focus_current(window, cx);
            }
        } else if !has && had {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat = None;
            }
            if here {
                self.focus_current(window, cx);
            }
        } else if has && had {
            // The agent's own sign-in goes on at the terminal of the pane, or is over: the screen is what is shown for it,
            // and the conversation is back after. It is not a choice of the user, so it is not what the next pane shows.
            let signing_in = self.panes[&id].terminal.read(cx).signing_in();
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat_shown = !signing_in;
            }
            if here {
                self.focus_current(window, cx);
            }
        }
        cx.notify();
    }

    /// The conversation is shown, or the screen of the program: what the pane's two words at the top say.
    pub(super) fn show_chat(&mut self, id: PaneId, chat: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        if pane.chat.is_none() || pane.chat_shown == chat {
            return;
        }
        pane.chat_shown = chat;
        // What was chosen is what the next pane that tells a conversation will show.
        self.screen_first = !chat;
        self.touch(cx);
        self.focus_pane(id, window, cx);
    }

    /// What the agent of a pane can be switched to, when it can: the ones that are in a form of their own and
    /// can go back to a session in the other one (see `sessions::Product`).
    pub(super) fn switch_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Switch> {
        use crate::sessions::Product;
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost || terminal.reconnecting {
            return None;
        }
        let (product, from, working) = match terminal.chat() {
            // A conversation, told by `cursio acp`: its agent is what it says it is.
            Some(chat) => (Product::named(&chat.who)?, Form::Chat, chat.working.is_some()),
            // The agent in its own screen: it is the program in front, or says what it is.
            None => {
                let product = terminal
                    .process
                    .as_deref()
                    .and_then(Product::named)
                    .or_else(|| terminal.status.as_ref().and_then(|status| status.agent.as_deref()).and_then(Product::named))?;
                let busy = terminal
                    .status
                    .as_ref()
                    .is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Waiting))
                    || pane.seen.is_some();
                (product, Form::Terminal, busy)
            }
        };
        Some(Switch {
            product,
            from,
            session: terminal.session().map(str::to_string),
            working,
            cwd: terminal.cwd.clone(),
        })
    }

    /// What the agent of a pane is turned to by the two words at the top of it, when it has them.
    pub(super) fn form_to_switch_to(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Form> {
        self.switch_of(id, cx).map(|switch| switch.from.other())
    }

    /// Puts the agent of a pane in its other form: its own screen, or a conversation. It goes back to the session
    /// it is in (the agent says which: see `Terminal::session`), so what was said is there, and the agent goes on
    /// from it; with no session known, the files it wrote are looked at for it, and where there is none the other form starts anew.
    /// A turn that is going on is broken off, which
    /// the user is asked once: the same ask again, in a few seconds, does it.
    pub(super) fn switch_form(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(switch) = self.switch_of(id, cx) else {
            return;
        };
        if switch.working && !self.switching.is_some_and(|(pane, at)| pane == id && at.elapsed() < SWITCH_CONFIRM) {
            self.switching = Some((id, Instant::now()));
            self.say_for(
                id,
                format!(
                    "{} is at work. Switch to the {} again to break it off and go on from where it is.",
                    switch.product.name(),
                    switch.from.other().word(),
                ),
                false,
                SWITCH_CONFIRM,
                cx,
            );
            return;
        }
        self.switching = None;
        // A session that nobody said is looked for by what the agent wrote, so that the other form goes back to it and does not
        // begin another conversation without a word.
        let back = self.back_of(id, &switch, cx);
        let session = back.session().map(str::to_string);
        let command = match switch.from.other() {
            Form::Chat => switch.product.chat(session.as_deref()),
            Form::Terminal => switch.product.terminal(session.as_deref()),
        };
        let Some(command) = command else {
            return;
        };
        let new = self.replace_pane(id, format!("{command}\r"), switch.cwd, session, window, cx);
        // Not found: the chat begins anew, and it says so (the agent in its own screen starts as it does, and is plainly new).
        if back == sessions::Back::New
            && switch.from.other() == Form::Chat
            && let Some(pane) = new.and_then(|new| self.panes.get(&new))
        {
            pane.terminal.update(cx, |terminal, _| terminal.begins_anew());
        }
    }

    /// The agent of a conversation in its own screen, at the session the conversation is of: the way out of one that could not show it.
    fn open_in_terminal(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.switch_of(id, cx).is_some_and(|switch| switch.from == Form::Chat) {
            self.switch_form(id, window, cx);
        }
    }

    /// A conversation with the same agent, new, in the folder and the place of this one: the way out of one that could not go back
    /// to its session. The session it could not go back to is let go of, and kept by the agent as it was.
    fn new_chat_here(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(switch) = self.switch_of(id, cx) else {
            return;
        };
        if let Some(command) = switch.product.chat(None) {
            self.replace_pane(id, format!("{command}\r"), switch.cwd, None, window, cx);
        }
    }

    /// What a switch goes back to: the session of the pane, else the newest that the agent wrote in its folder since it began (not
    /// one that another pane of this window is in). A computer far away keeps its own files, which are not looked into from here.
    fn back_of(&self, id: PaneId, switch: &Switch, cx: &gpui_kit::App) -> sessions::Back {
        sessions::back_to(switch.session.as_deref(), || {
            let cwd = switch.cwd.as_deref().filter(|_| self.machine.is_none())?;
            // The agent began a moment before the pane noticed it, and a file is written as it begins.
            let since = self.panes.get(&id)?.terminal.read(cx).program_began().checked_sub(SWITCH_FOUND_SLACK)?;
            let held: Vec<String> = self
                .panes
                .iter()
                .filter(|(other, _)| **other != id)
                .filter_map(|(_, pane)| pane.terminal.read(cx).session().map(str::to_string))
                .collect();
            sessions::live_here(switch.product, cwd, since, &held)
        })
    }

    /// The agent that was just started in this pane goes back to `session`: the pane knows it from the first moment (see
    /// `Terminal::resumes`), as a pane that was switched does, so that its other form goes back to the same session even when the
    /// agent never says which one it is in.
    pub(super) fn pane_resumes(&mut self, id: PaneId, session: &str, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, _| terminal.resumes(session.to_string()));
        }
    }

    /// A new pane, with `input` typed into its shell, in the place of this one: the same tab, the same room, the
    /// same neighbours, the same mark, and the keyboard where it was. The old one is ended.
    fn replace_pane(
        &mut self,
        id: PaneId,
        input: String,
        cwd: Option<PathBuf>,
        session: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let ix = self.tabs.iter().position(|tab| tab.root.contains(id))?;
        let (mark, project) = match self.panes.get(&id) {
            Some(pane) => (pane.mark, pane.project.clone()),
            None => return None,
        };
        // The old one goes first: a session is not to be in two agents at once.
        self.drop_pane(id, cx);
        let new = self.spawn_pane(cwd, Some(input), window, cx);
        if let Some(created) = self.panes.get_mut(&new) {
            created.mark = mark;
            created.project = project;
            // It goes back to a session that is known, and the pane knows it before the agent says so: the way back
            // to the other form is there from the first moment.
            if let Some(session) = session {
                created.terminal.update(cx, |terminal, _| terminal.resumes(session));
            }
        }
        let tab = &mut self.tabs[ix];
        tab.root.replace(id, new);
        if tab.focused == id {
            tab.focused = new;
        }
        self.card_moved(id, new);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        Some(new)
    }
}

/// How long before the pane noticed the agent that its files may have been written: the time that is looked back from.
const SWITCH_FOUND_SLACK: Duration = Duration::from_secs(5);
