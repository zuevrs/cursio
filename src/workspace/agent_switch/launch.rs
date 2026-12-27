use super::*;

pub(super) fn link_down() -> &'static str {
    tr!("The connection was lost. Reconnect and choose the agent again.")
}

const RESTORED: &str = tr_const!("The new agent did not start. The original Thread is open. Choose an agent to continue.");

impl Workspace {
    pub(super) fn switch_link_up(&self, terminal: &Terminal) -> bool {
        let closed = terminal.chat().is_some_and(|log| log.over);
        (!terminal.lost || closed) && !terminal.reconnecting && matches!(self.session.condition(), crate::session::Condition::Up)
    }

    pub(super) fn watch_launch(
        &mut self,
        pane: PaneId,
        original: crate::terminal::ClosedThread,
        cwd: Option<PathBuf>,
        agent: String,
        cx: &mut Context<Self>,
    ) {
        let Some(held) = self.panes.get(&pane) else { return };
        let mut launch = recovery::Launch::new(Box::new(original));
        let check = move |this: &mut Self, terminal: Entity<Terminal>, cx: &mut Context<Self>| {
            if !launch.pending() {
                return;
            }
            let current = this.panes.get(&pane).is_some_and(|held| held.terminal.entity_id() == terminal.entity_id());
            let (ready, ended) = {
                let target = terminal.read(cx);
                let ready = target.chat().is_some_and(|log| log.ready);
                (ready, target.lost || target.exited.is_some() || target.ended().is_some())
            };
            match launch.hear(current, ready, ended) {
                recovery::Outcome::Commit => this.note_agent_used(cwd.as_deref(), &agent, cx),
                recovery::Outcome::Restore(mut original) => {
                    // The former transport was closed. Restore a read-only conversation,
                    // never a retry command or a destination for an automatic send.
                    original.log.put(chat::Item::Note { text: tr!(RESTORED).to_string(), bad: true });
                    this.assistants.waiting.retain(|(id, _)| *id != pane);
                    if let Some(chat) = this.panes.get(&pane).and_then(|held| held.chat.clone()) {
                        chat.update(cx, |chat, _| chat.discard_switch_prelude());
                    }
                    terminal.update(cx, |terminal, cx| terminal.restore_closed_thread(*original, cx));
                    this.say_why(pane, tr!(RESTORED).to_string(), true, cx);
                }
                recovery::Outcome::Wait | recovery::Outcome::Gone => {}
            }
        };
        // Observe both protocol changes and transport errors. Some failures
        // only notify the terminal without emitting a chat event.
        let check = std::rc::Rc::new(std::cell::RefCell::new(check));
        let events = check.clone();
        cx.subscribe(&held.terminal, move |this, terminal, event: &TerminalEvent, cx| {
            if matches!(event, TerminalEvent::Chat) {
                events.borrow_mut()(this, terminal, cx);
            }
        }).detach();
        cx.observe(&held.terminal, move |this, terminal, cx| check.borrow_mut()(this, terminal, cx)).detach();
    }
}
