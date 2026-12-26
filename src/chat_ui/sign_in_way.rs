//! Where a sign-in goes when the page that the agent opens ends in a code. A Thread has no place for that code (the owner's words of 2026-11-21: «если бы я через туи был - норм. но в треде то где
//! я вставлю»), so a way that the card of an agent names in `SignInRoute::AtTerminal` signs in at the terminal of the pane by the card's own line, where the code goes in, and the card of its sign-in
//! says so under that way and under no other (`sign_in_opens`, `firstrun::thread_sign_in_words`): a key of the person's own has no page and is not run there. While any other way is gone through by
//! the agent, in the browser, the Thread says so over the field and offers the terminal for a page that asks for a code (`signing_parts`, `Input::SignInAtTerminal`). The route is the card's
//! (`VendorSpec::sign_in_route`); the engine's side is `acp/engine/session.rs`, and it tells the window which ways go to the terminal (`Shape::ways`).

use super::*;

/// What the pill says while the agent signs itself in, in the browser: whose sign-in it is (the agent of the Thread, by its name where it has one).
pub(super) fn signing_words(who: &str) -> String {
    let who = if who.is_empty() { tr!("the agent") } else { who };
    tr_f!("Signing in to {who}\u{2026}", who = who)
}

impl ChatView {
    /// The line for the agent of this Thread that says what happens at the terminal (`firstrun::thread_sign_in_words`), from its card: the one that its start line or its name finds. None where the
    /// Thread has no agent that is known by a card, and where the card sends no way to the terminal.
    pub(super) fn sign_in_card_line(&self, cx: &App) -> Option<String> {
        crate::firstrun::thread_sign_in_words(self.terminal.read(cx).agent_card()?)
    }

    /// What the card says under that line, before the person goes to the agent's own screen, where its card knows that the screen refuses some accounts (`firstrun::thread_sign_in_warning`).
    fn sign_in_card_warning(&self, cx: &App) -> Option<String> {
        crate::firstrun::thread_sign_in_warning(self.terminal.read(cx).agent_card()?)
    }

    /// What the agent's own screen said when it refused the account, once a person is back from it (`sign_in_refused`): Google's sentence as Google's and what is left to do, as two quiet lines of
    /// the card, in the words of the page of the agent in Settings (`firstrun::refused_words`). Nothing where the agent refused nothing, or has come up signed in since.
    pub(super) fn sign_in_refused_notes(&self, spec: &mut ask_card::Spec, cx: &App) {
        let Some(card) = self.terminal.read(cx).agent_card().filter(|card| crate::sign_in_refused::is_refused(card.id)) else {
            return;
        };
        spec.notes.extend(crate::firstrun::refused_words(card));
    }

    /// Puts that line on the card of a sign-in where a way goes to the terminal, and where it does only: under the one button `Sign in` when its one way is that, and as the second line of each row
    /// that is such a way where there are several. The engine says which (`Shape::ways`, `chat::WAY_AT_TERMINAL`, in step with the offers); a key of the person's own is a row that opens
    /// nothing, and the screen of the agent is not said to open for it.
    pub(super) fn sign_in_opens(&self, ask: &chat::Ask, spec: &mut ask_card::Spec, cx: &App) {
        let Some(line) = self.sign_in_card_line(cx) else {
            return;
        };
        let line = match self.sign_in_card_warning(cx) {
            Some(warning) => format!("{line}\n{warning}"),
            None => line,
        };
        let at_terminal = |offer: usize| ask.shape.ways.get(offer).is_some_and(|way| way == chat::WAY_AT_TERMINAL);
        if spec.rows.is_empty() {
            // One way is one button: the line is under it, and only if that way is the terminal's.
            if at_terminal(0) {
                spec.sign_opens = Some(line);
            }
            return;
        }
        for row in spec.rows.iter_mut().filter(|row| at_terminal(row.offer)) {
            row.note = Some(match row.note.take() {
                Some(note) => format!("{note}\n{line}"),
                None => line.clone(),
            });
        }
    }

    /// What the pill on the field's top edge holds while the agent signs itself in, in the browser (`Event::SignInByAgent`): a spinner and the words of it, and, where the card has a line
    /// of its own to sign in by at the terminal of this pane (`escape`), the quiet question that the page may be asking and the button that answers it. A page that asks for a code has
    /// no place in a Thread for it, and the terminal has (`Input::SignInAtTerminal`: the engine gives up the attempt and runs the card's line there).
    pub(super) fn signing_parts(&self, who: &str, escape: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        // The words are cut where the pane is narrow (the pill shrinks, `edge`), and the button that answers is not: it is what the pill is for.
        let mut parts = vec![
            widgets::spinner(12.0, theme.working(), "chat-signing-in-spin"),
            named(div().min_w_0().truncate().child(SharedString::from(signing_words(who))), || "chat-signing-in".to_string()).into_any_element(),
        ];
        if escape {
            let view = cx.weak_entity();
            parts.push(named(div().min_w_0().truncate().child(tr!("Does the browser ask for a code?")), || "chat-signing-in-code".to_string()).into_any_element());
            // The size of the pill that it stands in, and of the words in it (`edge`).
            let button = widgets::button("chat-sign-in-at-terminal", tr!("Sign in at the terminal"), widgets::Kind::Quiet, theme)
                .flex_none()
                .h(px(CHIP))
                .px(px(S2))
                .text_size(px(META))
                .on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| {
                        this.tell(&chat::Input::SignInAtTerminal, cx);
                        cx.notify();
                    })
                    .ok();
                });
            parts.push(named(button, || "chat-sign-in-at-terminal".to_string()).into_any_element());
        }
        // The way out of the wait itself, from the rung of the ladder that gives it (`Wait::SigningIn`), on the clock of the start that this is a part of: a page that nobody goes through is waited for
        // by the engine for a quarter of an hour. The engine takes the press for the stop of a start (`Input::Cancel`), and the Thread is left over, for the card with its ways on.
        let age = self.terminal.read(cx).start_age();
        if crate::wait_ladder::wait_ladder(crate::wait_ladder::Wait::SigningIn, age).ways.contains(&crate::wait_ladder::Way::StopWaiting) {
            parts.push(self.pill_door("chat-sign-in-stop", chat::Input::Cancel, cx));
        }
        parts
    }

    /// The way out of a wait that a pill on the field's top edge holds (`wait_ladder::Way::StopWaiting`): the quiet button of the pill, of its size and the size of its words, which tells the engine `input`.
    pub(super) fn pill_door(&self, name: &'static str, input: chat::Input, cx: &Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        self.pill_button(name, tr!(chat_states::words::STOP_WAITING), move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| {
                this.tell(&input, cx);
                cx.notify();
            })
            .ok();
        })
    }

    /// The way from a pill on the field's top edge to the agent's own screen at the session of the Thread (`wait_ladder::Way::OpenInTerminal`), beside its door: the same button.
    pub(super) fn pill_terminal(&self, name: &'static str, cx: &Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        self.pill_button(name, tr!("Open in Terminal"), move |_: &ClickEvent, _, cx| {
            view.update(cx, |_, cx| cx.emit(ChatEvent::OpenTerminal)).ok();
        })
    }

    /// The way back from the pill of a Thread whose server is gone: `Restart agent` (`ChatView::restart_agent`), a button of the same kind as the doors beside the words of a start.
    pub(super) fn pill_restart(&self, name: &'static str, cx: &Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        self.pill_button(name, tr!("Restart"), move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| {
                this.restart_agent(cx);
                cx.notify();
            })
            .ok();
        })
    }

    /// A quiet button of the size of the pill that it stands in and of the words in it. The kit sets the words of a button by its size class and not by `text_size`, so the class is the small one
    /// (`pill_shape` does the same for the pills of a card): the doors of a pill were a size over its words.
    fn pill_button(&self, name: &'static str, label: &'static str, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
        let button = widgets::button(name, label, widgets::Kind::Quiet, self.theme).with_size(Size::XSmall).flex_none().h(px(CHIP)).px(px(S2)).text_size(px(META)).on_click(press);
        named(button, || name.to_string()).into_any_element()
    }
}

pub(super) mod reconnect;

fn completed_turns(log: &chat::ChatLog) -> usize {
    let start = log.voices.last().map_or(0, |voice| voice.0).max(log.brief_rows).max(log.history);
    if log.items.is_filed() || start >= log.items.len() || log.previewing() {
        return 0;
    }
    // A tool call or a partial reply can precede an authentication failure.
    *log.items.memo_for("login-review", start, move |rows| {
        rows.get(start..).unwrap_or_default().iter()
            .filter(|row| matches!(row, chat::Item::Footer { how: chat::How::Fine, .. }))
            .count()
    })
}

impl ChatView {
    // Use the declared account even when the project default has since moved.
    // The marker is only an affordance. It cannot supply any restart parameter.
    pub(super) fn login_owner(&self, cx: &App) -> Option<std::path::PathBuf> {
        use sha2::{Digest as _, Sha256};
        let term = self.terminal.read(cx);
        let log = term.chat()?;
        let session = term.session().filter(|id| !id.trim().is_empty())?;
        if term.awaiting_assistant_scope() || log.agentless || log.who.is_empty() || log.cwd.is_empty() || !self.local {
            return None;
        }
        let said = log.declared.as_ref()?;
        let machine = self.draft_machine(cx);
        let mut digest = Sha256::new();
        for field in [machine.as_str(), log.cwd.as_str(), log.who.as_str(), said.agent.as_str(),
            said.account.as_str(), term.draft_scope_for(Some(session)).unwrap_or_default(), session]
        {
            digest.update((field.len() as u64).to_le_bytes());
            digest.update(field.as_bytes());
        }
        let name: String = digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        Some(crate::scrollsave::draft_state_dir()?.join("login-review").join(name))
    }

    pub(super) fn follow_login(&mut self, cx: &App) {
        let Some(owner) = self.login_owner(cx) else { return };
        let term = self.terminal.read(cx);
        let Some(log) = term.chat() else { return };
        let Some(said) = log.declared.as_ref() else { return };
        let challenge = (!log.items.is_filed()).then(|| log.asked()).flatten()
            .filter(|ask| ask.shape.sign_in).map(|ask| ask.id)
            .or_else(|| (log.login || log.agent_signing.is_some()).then_some(0));
        let loaded = log.ready && !log.over && !log.waking && !log.awaiting_declaration
            && !term.lost && !term.reconnecting && log.session.as_deref() == term.session()
            && !log.previewing();
        let replies = if challenge.is_some() || self.login_recovery.pending(Some(&owner)) {
            completed_turns(log)
        } else {
            0
        };
        self.login_recovery.observe(owner, challenge, replies, said.run, loaded);
        if loaded && challenge.is_none() && log.working.is_some() {
            self.login_recovery.turn_started(replies);
        }
    }

    pub(super) fn remember_login(&mut self, cx: &App) {
        self.follow_login(cx);
        if self.login_owner(cx).is_some_and(|owner| self.login_recovery.owner.as_ref() == Some(&owner)) {
            self.login_recovery.require();
        }
    }

    pub(super) fn login_pending(&self, cx: &App) -> bool {
        self.login_recovery.owner.is_some() && self.login_recovery.pending(self.login_owner(cx).as_deref())
    }

    pub(super) fn reconnect_button(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let log = self.terminal.read(cx).chat()?;
        let run = log.declared.as_ref()?.run;
        let owner = self.login_owner(cx)?;
        let ask = log.asked().map(|ask| ask.id);
        if !self.login_recovery.pending(Some(&owner)) || self.login_recovery.checking()
            || !self.can_reconnect_here(cx)
        {
            return None;
        }
        let view = cx.weak_entity();
        Some(self.pill_button("chat-account-reconnect", tr!("Reconnect now"), move |_: &ClickEvent, _, cx| {
            let _ = view.update(cx, |this, cx| this.reconnect_account(&owner, run, ask, cx));
        }))
    }

    fn can_reconnect_here(&self, cx: &App) -> bool {
        let term = self.terminal.read(cx);
        let Some(log) = term.chat() else { return false };
        if !log.watches_accounts() || log.items.is_filed() || log.asleep {
            return false;
        }
        // A restored load can be waiting at its own sign-in picker while
        // history is still a preview. Leave every other question in place.
        let allowed = log.asked().map_or(log.ready && !log.previewing(), |ask| ask.shape.sign_in);
        allowed && self.local && !log.over && !log.login && log.agent_signing.is_none()
            && !log.awaiting_declaration && log.working.is_none()
            && !term.lost && !term.reconnecting && !self.restarting
            && log.session.is_some() && log.session.as_deref() == term.session()
    }

    fn reconnect_account(&mut self, owner: &std::path::Path, run: u32, ask: Option<u64>, cx: &mut Context<Self>) {
        if self.login_owner(cx).as_deref() != Some(owner) || !self.can_reconnect_here(cx) {
            return;
        }
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat() else { return };
        let Some(said) = log.declared.as_ref() else { return };
        let current = said.run == run && log.asked().map(|ask| ask.id) == ask;
        if !self.login_recovery.begin(owner, run, current, || {
            let Some(card) = terminal.agent_card().filter(|spec| spec.key == said.agent) else { return false };
            let Ok(product) = crate::sessions::Product::try_from(card.id) else { return false };
            if !crate::vendors::session_actions::Said::full_account_name(&said.account) {
                return false;
            }
            #[cfg(test)]
            if !crate::testkit::accounts::store_is_named_in_test() {
                return false;
            }
            let base = crate::accounts::accounts_dir();
            let expected = if said.account.is_empty() {
                None
            } else {
                let Ok(name) = crate::accounts::valid_profile_name(&said.account) else { return false };
                let dir = crate::accounts::profile_dir_in(&base, product, name);
                if name != said.account.as_str() || !dir.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
                    return false;
                }
                Some(dir)
            };
            crate::accounts::profile_matches(&base, product, terminal.cwd.as_deref(), expected.as_deref())
        }) {
            if current && !self.login_recovery.checking() {
                self.quiet(tr!("The account changed. Switch back to the original account and resume this Thread."), cx);
            }
            return;
        }
        // The adapter may predate RestartAgent, or decline the request.
        // Re-enable a manual retry if it never acknowledges a new run.
        if self.tell(&chat::Input::RestartAgent, cx) {
            let owner = owner.to_owned();
            cx.spawn(async move |view, cx| {
                cx.background_executor().timer(std::time::Duration::from_secs(12)).await;
                let _ = view.update(cx, |this, cx| {
                    if this.login_recovery.pending(Some(&owner)) && this.login_recovery.checking()
                        && this.terminal.read(cx).chat().and_then(|log| log.declared.as_ref()).is_some_and(|said| said.run == run)
                    {
                        this.login_recovery.require();
                        cx.notify();
                    }
                });
            }).detach();
        } else {
            self.login_recovery.require();
        }
        cx.notify();
    }
}
