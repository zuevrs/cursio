//! `Restart agent`: the agent of a Thread is begun again in the same conversation, so that it sees what changed since it started (the tool servers, its skills and plugins, its sign-in). It is the way
//! of an agent that was let go of while the Thread was quiet (`asleep.rs`) with a turn stopped before it and the tool servers read anew, and nothing else: the session is the one the Thread has, asked
//! for by the way the agent goes back to sessions (`session/load`, or `session/resume`), with the servers that are current now. Nothing is sent to the agent by this itself, and what the Thread holds
//! (its rows, its queue, what the person chose) stays.
//!
//! An agent that cannot go back to its session would come up with a session of its own and the conversation would be lost, so it is asked first and told no, in words, before anything of it is let go of: a
//! turn that is at work is not stopped for it either. What runs under an agent that is restarted (a program that one of its commands began) ends with the agent, as it does when the agent is let go of.

use super::*;

impl Engine {
    /// Gives the engine the way to read the tool servers anew when the agent is restarted (`tools::servers_here`), so that the agent that comes back is given the ones that are current now, and not the
    /// list that the Thread began with.
    pub(crate) fn reads_servers_by(&mut self, by: fn(crate::config::ChatTools) -> Vec<super::super::tools::McpServerSpec>) {
        self.servers_by = Some(by);
    }

    /// What is said where the agent is not restarted, and why, before anything of it is let go of; none where it may be. An agent that is still starting has no session to go back to yet, and one that
    /// cannot go back to it (its card says that it does not, it said so at its start, or nobody knows it) would lose the conversation.
    fn restart_refused(&self) -> Option<String> {
        let who = if self.who.trim().is_empty() { tr!("The agent").to_string() } else { self.who.trim().to_string() };
        if matches!(self.phase, Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login) {
            return Some(tr_f!("{who} is still starting, so it was not restarted", who = who));
        }
        if self.session.is_none() || !self.can_wake() {
            return Some(tr_f!("{who} cannot pick this Thread up again, so it was not restarted", who = who));
        }
        None
    }

    /// The window asks for the agent to be begun again (`Input::RestartAgent`). A turn that is at work is stopped first, as a Stop stops it but with what waits kept, and the agent goes when the turn is over
    /// (`next`); an agent that is quiet goes at once; one that was let go of is brought back with the servers that are current. A press while it is on its way is no second one.
    pub(super) fn restart_agent(&mut self, out: &mut Vec<Out>) {
        if !self.chat.on || self.restart_after_stop {
            return;
        }
        // An external login may have finished while the rejected load is
        // sitting at its picker. Only retire that picker, never an approval,
        // an authentication in flight, a fork or a pending account switch.
        if self.phase == Phase::Auth(0) && self.recovery.reviewing && self.signing.is_none()
            && self.opts.auth.is_none() && self.opts.fork.is_none() && self.switching.is_none()
            && self.opts.side.is_none() && self.forked.is_none()
            && (if self.waking {
                self.session.as_deref().is_some_and(|id| !id.trim().is_empty())
            } else {
                self.opts.resume.as_deref().is_some_and(|id| !id.trim().is_empty()
                    && self.session.as_deref().is_none_or(|current| current == id))
            })
            && self.asks.len() == 1 && matches!(self.asks.front().map(|ask| &ask.what), Some(What::SignIn { .. }))
        {
            if self.profile_blocked(out) {
                return;
            }
            if let Some(ask) = self.asks.pop_front() {
                self.window(out, chat::Event::Answered { id: ask.chat_id, label: None, ok: false });
            }
            self.return_pending(out);
            out.push(Out::Restart);
            self.initialize(out);
            return;
        }
        if self.waking {
            return;
        }
        if let Some(words) = self.restart_refused() {
            self.window(out, chat::Event::Note { text: words.clone(), bad: false });
            let shown = self.look.dim(&format!("  {words}"));
            self.note(out, &shown);
            return;
        }
        match self.phase {
            Phase::Turn(_) => {
                self.restart_after_stop = true;
                self.cancel_turn(false, out);
            }
            Phase::Asleep => {
                self.begun_again = true;
                self.read_servers_anew();
                self.wake(out);
            }
            _ => {
                self.restart_now(out);
            }
        }
    }

    /// The turn that was stopped for a restart is over, or the agent was quiet: the program is let go of and begun again for the session that the Thread has, as a Thread that wakes is. What was typed
    /// meanwhile waits in the queue and goes when the agent is up (`woke`). False where nothing was done, and the Thread goes on as it would: the turn that is over may have taken the agent away from where
    /// it could come back.
    pub(super) fn restart_now(&mut self, out: &mut Vec<Out>) -> bool {
        if self.restart_refused().is_some() {
            return false;
        }
        self.begun_again = true;
        self.read_servers_anew();
        out.push(Out::Sleep);
        self.enter(Phase::Asleep);
        self.window(out, chat::Event::Asleep { on: true });
        self.wake(out);
        true
    }

    /// The tool servers that the agent is asked for at its next session request, read from where the person keeps them now.
    fn read_servers_anew(&mut self) {
        // A transport failure suppresses retries in that process. An explicit restart
        // can try the current list again, still bounded by this Thread's tool scope.
        self.servers_refused = false;
        self.doorway = Default::default();
        if let Some(read) = self.servers_by {
            self.opts.mcp_servers = read(self.opts.tools);
        }
    }
}