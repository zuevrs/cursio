//! What the session of a Thread lets it do from one of its messages: branch a new Thread from it (`Fork from here`) and take the Thread back to it (`Go back to here`).
//!
//! The strip under a message, the menu of a pane and the arrow's own refusals all ask here, so that each of them offers, refuses and explains the same. THE SESSION THAT IS UP
//! NOW IS THE ONE THAT SAYS: what an agent said it can do (`Event::Forkable`, `Event::Rewindable`) counts while its session is up and not a moment before. A program that begins
//! again is a new one, and the words of the one before it are no word of its own: a log keeps them through `Event::Reset` because the program does not say them again with the
//! conversation (`ChatLog::apply`), which is why a door reads them through `Session::of` and never from the log by itself.
//!
//! Where the session cannot do it, the window may still do something like it with a summary of the Thread, in a new session of the agent (a brief). That is not the same thing and
//! is said as another (`Way::Summary`), where the way is shown, before the press that takes it. Nothing here touches a window: the pure rule is tested on its own.

use crate::chat::ChatLog;

/// How one of the two moves would be made, from the one that keeps the most to the one that keeps the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The agent does it in its own session: its fork of the whole session, or its rewind of it. It remembers what was said, word for word.
    Itself,
    /// The agent forks its own session at one message of it (`fork_at_a_message`): the branch remembers what came before that message, word for word, and nothing after it.
    AtAMessage,
    /// A new session of the agent is told a summary of the Thread up to the message (a brief). It knows what the summary says and not what was said word for word.
    Summary,
}

/// Why a move cannot be made now. Nothing has been changed when it is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The session is not up: its program is starting, or it ended.
    NotUp,
    /// The agent is at work, or a question of its waits for an answer: nothing is taken back, or branched from, while a turn goes on.
    AtWork,
    /// The window has no program to start the agent again with, so a summary has nowhere to go and taking the Thread back would end the session it has and begin none.
    NoProgram,
}

/// What the window knows of a session, as far as branching and going back go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// The program is up and the conversation goes on.
    pub open: bool,
    /// The agent is at work, or a question waits.
    pub busy: bool,
    /// The session has an id that a fork can name: the agent says which once it has one.
    pub named: bool,
    /// The agent of this session said that it can fork it (`Event::Forkable`). Counted only while it is up.
    pub forks: bool,
    /// The agent of this session said that it takes its own session back to an earlier message (`Event::Rewindable`). Counted only while it is up.
    pub rewinds: bool,
    /// The agent's card says that its bridge forks a session at one message of it (`fork_at_a_message`).
    pub at_a_message: bool,
    /// The window has a program to start the agent again in a new session.
    pub starts: bool,
}

/// Where in the Thread a move is made, and how much of it goes along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    /// The message is in the last turn of the Thread, and the agent that answered it is the one the Thread is with now: the session as it stands is the history up to it, word for word. After a switch of
    /// agent the last answer may be the other's, which this session was told in a brief and does not hold (`fork_at::is_own_history`).
    pub last: bool,
    /// Everything goes along (the bar over the field says `Everything`): less than all is always a summary.
    pub whole: bool,
    /// The message can be named for a fork at a message: the agent said something before the cut, and it was its own words.
    pub named_point: bool,
}

impl At {
    /// A move at the end of a Thread that carries everything.
    #[cfg(any(test, test_support))]
    pub const END: At = At { last: true, whole: true, named_point: true };
}

/// What only the window knows about the place of a session: it is the window that starts programs, reads the agents' cards and keeps what Settings say goes along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowFacts {
    /// The agent's card says that its bridge forks a session at one message of it, and the Thread has the way to fork over ACP (`Workspace::can_fork_at`).
    pub at_a_message: bool,
    /// There is a program to start the agent again with (`Workspace::restart_command`).
    pub starts: bool,
    /// How much goes along where the person chose nothing on the bar over the field: what Settings say.
    pub default_mode: crate::handoff::HandoffMode,
    /// The account in use is no longer the one that this run of the agent began on (`Workspace::account_moved_lately`): its next message begins the agent again in a new session, so a fork of the session it has
    /// now would be asked under the other account.
    pub account_moved: bool,
    /// A fork of this session was asked of the agent in a tab of this window and the agent has no method for it (`Workspace::fork_refused_for`): its own fork is not the way, whatever it said it can do.
    pub fork_refused: bool,
}

impl Session {
    /// The facts of a log with the window's put to them. An account that moved under the run, and an agent that was asked for a fork of this session and has no such method, take the session's own fork away: what is
    /// left of the way is a summary of the Thread, and the strip says so before the press.
    pub fn with(self, window: WindowFacts) -> Session {
        Session { at_a_message: window.at_a_message, starts: window.starts, forks: self.forks && !window.account_moved && !window.fork_refused, ..self }
    }

    /// The facts of a log. What the agent said it can do counts while its session is up (`open`): before that the log may hold what an earlier program said.
    pub fn of(log: &ChatLog) -> Session {
        let open = log.ready && !log.over;
        Session {
            open,
            busy: log.working.is_some() || log.asked().is_some(),
            named: log.session.is_some(),
            forks: open && log.can_fork,
            // The agent takes its session back by counting the messages that it was told, and a Thread that went on with it after another agent shows rows that it was never told.
            rewinds: open && log.can_rewind && !crate::chat_restart::fork_at::went_on_after_another(log),
            at_a_message: false,
            starts: true,
        }
    }

    /// How `Fork from here` would branch at a message, or why it cannot now.
    pub fn fork(&self, at: At) -> Result<Way, Refusal> {
        self.settled()?;
        if self.forks && self.named {
            if at.whole && at.last {
                return Ok(Way::Itself);
            }
            if at.whole && self.at_a_message && at.named_point {
                return Ok(Way::AtAMessage);
            }
        }
        self.by_summary()
    }

    /// How `Go back to here` would take the Thread back to before a message, or why it cannot now.
    pub fn back(&self, at: At) -> Result<Way, Refusal> {
        self.settled()?;
        if self.rewinds {
            return Ok(Way::Itself);
        }
        if self.forks && self.named && at.whole && self.at_a_message && at.named_point {
            return Ok(Way::AtAMessage);
        }
        self.by_summary()
    }

    fn settled(&self) -> Result<(), Refusal> {
        if !self.open {
            return Err(Refusal::NotUp);
        }
        if self.busy {
            return Err(Refusal::AtWork);
        }
        Ok(())
    }

    fn by_summary(&self) -> Result<Way, Refusal> {
        if self.starts { Ok(Way::Summary) } else { Err(Refusal::NoProgram) }
    }
}

/// What the window would do for each of the two moves at one message: the strip and the pre-flight of the arrow read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ways {
    pub fork: Result<Way, Refusal>,
    pub back: Result<Way, Refusal>,
}

impl Ways {
    pub fn of(session: &Session, fork_at: At, back_at: At) -> Ways {
        Ways { fork: session.fork(fork_at), back: session.back(back_at) }
    }
}

impl Way {
    /// The line that the tip of `Fork from here` says when this is the way, where it says more than it always does. A branch that is the agent's own has nothing to add.
    pub fn fork_note(self) -> Option<&'static str> {
        match self {
            Way::Itself | Way::AtAMessage => None,
            Way::Summary => Some(tr!("The new Thread starts from a summary of this one up to this turn: the agent does not remember it word for word")),
        }
    }

    /// The line that the tip of `Go back to here` says when this is the way, and the line that the question under the message says before it is answered. The agent that
    /// takes its own session back has nothing to add.
    pub fn back_note(self) -> Option<&'static str> {
        match self {
            Way::Itself => None,
            Way::AtAMessage => Some(tr!("The agent keeps what was said before this message and forgets what came after it")),
            Way::Summary => Some(tr!("This agent cannot go back in its own session: it starts again here from a summary of what was said before this message")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session of an agent that forks and rewinds, up, at rest, with an id and a program to start again.
    const FULL: Session = Session { open: true, busy: false, named: true, forks: true, rewinds: true, at_a_message: false, starts: true };
    /// The agent that can do neither: it is up, and the window can only begin a new session from a summary.
    const PARTIAL: Session = Session { forks: false, rewinds: false, ..FULL };
    /// The session is not up (starting, or its program ended): whatever the log still holds of what an earlier program said does not count.
    const DOWN: Session = Session { open: false, ..FULL };

    const EARLIER: At = At { last: false, whole: true, named_point: false };

    #[test]
    fn a_session_that_forks_branches_by_itself_at_the_end_and_a_session_that_does_not_by_a_summary() {
        assert_eq!(FULL.fork(At::END), Ok(Way::Itself));
        assert_eq!(PARTIAL.fork(At::END), Ok(Way::Summary));
        // An agent that forks its session in whole cannot be asked for the session as it stood at an earlier message: that is a summary, unless its bridge forks at a message.
        assert_eq!(FULL.fork(EARLIER), Ok(Way::Summary));
        let at_a_message = Session { at_a_message: true, ..FULL };
        assert_eq!(at_a_message.fork(At { named_point: true, ..EARLIER }), Ok(Way::AtAMessage));
        assert_eq!(at_a_message.fork(EARLIER), Ok(Way::Summary), "a message that cannot be named cannot be forked at");
    }

    #[test]
    fn less_than_everything_is_a_summary_whatever_the_session_can_do() {
        let less = At { whole: false, ..At::END };
        assert_eq!(FULL.fork(less), Ok(Way::Summary));
        assert_eq!(Session { at_a_message: true, ..FULL }.back(less), Ok(Way::Itself), "the agent's own rewind keeps what the session holds: it is not a brief");
        assert_eq!(Session { rewinds: false, at_a_message: true, ..FULL }.back(less), Ok(Way::Summary));
    }

    #[test]
    fn going_back_is_the_agents_own_rewind_then_its_fork_at_a_message_then_a_summary() {
        assert_eq!(FULL.back(EARLIER), Ok(Way::Itself));
        let forks_at_a_message = Session { rewinds: false, at_a_message: true, ..FULL };
        assert_eq!(forks_at_a_message.back(At { named_point: true, ..EARLIER }), Ok(Way::AtAMessage));
        assert_eq!(forks_at_a_message.back(EARLIER), Ok(Way::Summary), "nothing was answered before the cut: there is no message to fork at");
        assert_eq!(PARTIAL.back(EARLIER), Ok(Way::Summary));
    }

    #[test]
    fn a_session_that_is_not_up_or_is_at_work_is_refused_before_anything_else_is_asked() {
        for at in [At::END, EARLIER] {
            assert_eq!(DOWN.fork(at), Err(Refusal::NotUp));
            assert_eq!(DOWN.back(at), Err(Refusal::NotUp));
            assert_eq!(Session { busy: true, ..FULL }.fork(at), Err(Refusal::AtWork));
            assert_eq!(Session { busy: true, ..FULL }.back(at), Err(Refusal::AtWork));
            // Not up is said first: a program that has not come up yet has no turn to wait for.
            assert_eq!(Session { busy: true, ..DOWN }.back(at), Err(Refusal::NotUp));
        }
    }

    #[test]
    fn a_summary_needs_a_program_to_begin_the_new_session_with() {
        let none = Session { starts: false, ..PARTIAL };
        assert_eq!(none.fork(At::END), Err(Refusal::NoProgram));
        assert_eq!(none.back(EARLIER), Err(Refusal::NoProgram));
        // The agent's own ways need no program of the window's.
        assert_eq!(Session { starts: false, ..FULL }.fork(At::END), Ok(Way::Itself));
        assert_eq!(Session { starts: false, ..FULL }.back(EARLIER), Ok(Way::Itself));
    }

    #[test]
    fn what_an_earlier_program_said_does_not_count_until_the_new_session_is_up() {
        use crate::chat::Event;
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "First".into(), cwd: "/p".into(), ready: true, session: Some("s1".into()) });
        log.apply(Event::Forkable { can: true });
        log.apply(Event::Rewindable { can: true });
        assert_eq!(Session::of(&log).fork(At::END), Ok(Way::Itself));
        assert_eq!(Session::of(&log).back(EARLIER), Ok(Way::Itself));
        // A program that begins again says what it can do when it is up. Until then the log holds the words of the one before, and they are no one's now.
        log.apply(Event::Reset);
        log.apply(Event::Hello { who: "Second".into(), cwd: "/p".into(), ready: false, session: Some("s2".into()) });
        assert!(log.can_fork && log.can_rewind, "the log keeps what the program said through a reset (`what_the_agent_says_it_can_do_is_kept_through_a_conversation_that_begins_again`)");
        let held = Session::of(&log);
        assert!(!held.forks && !held.rewinds, "{held:?}");
        assert_eq!(held.fork(At::END), Err(Refusal::NotUp));
        assert_eq!(held.back(EARLIER), Err(Refusal::NotUp));
        // The new session says it cannot fork, and is up: the old word is gone for good.
        log.apply(Event::Forkable { can: false });
        log.apply(Event::Rewindable { can: false });
        log.apply(Event::Hello { who: "Second".into(), cwd: "/p".into(), ready: true, session: Some("s2".into()) });
        assert_eq!(Session::of(&log).fork(At::END), Ok(Way::Summary));
        assert_eq!(Session::of(&log).back(EARLIER), Ok(Way::Summary));
    }

    #[test]
    fn only_a_summary_is_explained_before_the_press_and_the_agents_own_ways_say_nothing_more() {
        assert_eq!(Way::Itself.fork_note(), None);
        assert_eq!(Way::AtAMessage.fork_note(), None);
        assert!(Way::Summary.fork_note().is_some_and(|words| words.contains("summary")));
        assert_eq!(Way::Itself.back_note(), None);
        assert!(Way::AtAMessage.back_note().is_some());
        assert!(Way::Summary.back_note().is_some_and(|words| words.contains("summary")));
    }

    /// What an agent tells a Thread that it begins: it forks and takes its session back, and it said one message of the Thread.
    fn told_by(log: &mut ChatLog, who: &str, session: &str) {
        use crate::chat::Event;
        log.apply(Event::Hello { who: who.into(), cwd: "/p".into(), ready: true, session: Some(session.into()) });
        log.apply(Event::Forkable { can: true });
        log.apply(Event::Rewindable { can: true });
        log.apply(Event::User { text: "one".into(), queued: false, files: Vec::new() });
        log.apply(Event::Said { text: "ONE".into(), fresh: true });
    }

    #[test]
    fn a_thread_that_went_on_with_an_agent_after_another_is_not_taken_back_in_the_agents_own_session() {
        use crate::chat::Event;
        // The agent takes its session back and all that the Thread shows is what it was told: the way back is its own.
        let mut alone = ChatLog::default();
        told_by(&mut alone, "Second", "s2");
        assert!(Session::of(&alone).rewinds);
        assert_eq!(Session::of(&alone).back(EARLIER), Ok(Way::Itself));
        // The Thread went on with it after another agent: the rows above are the first's, which it was told in a brief, and a row of the Thread is not a place in its session (`Input::Truncate` names a row).
        let comes_up = |log: &mut ChatLog, who: &str, session: &str| {
            log.apply(Event::Hello { who: who.into(), cwd: "/p".into(), ready: true, session: Some(session.into()) });
            log.apply(Event::Forkable { can: true });
            log.apply(Event::Rewindable { can: true });
        };
        let mut gone_on = ChatLog::default();
        told_by(&mut gone_on, "First", "s1");
        comes_up(&mut gone_on, "Second", "s2");
        let held = Session::of(&gone_on);
        assert!(held.open && held.forks && !held.rewinds, "{held:?}");
        assert_eq!(held.back(EARLIER), Ok(Way::Summary));
        // The first agent comes back after the second spoke: the second's words are among the rows, so it is the same. Had the second said nothing, every row would be the first's again.
        let mut spoke = gone_on;
        spoke.apply(Event::User { text: "two".into(), queued: false, files: Vec::new() });
        spoke.apply(Event::Said { text: "TWO".into(), fresh: true });
        comes_up(&mut spoke, "First", "s1");
        assert!(!Session::of(&spoke).rewinds, "{:?}", Session::of(&spoke));
        let mut silent = ChatLog::default();
        told_by(&mut silent, "First", "s1");
        comes_up(&mut silent, "Second", "s2");
        comes_up(&mut silent, "First", "s1");
        assert!(Session::of(&silent).rewinds, "{:?}", Session::of(&silent));
    }

    #[test]
    fn an_account_that_moved_takes_the_sessions_own_fork_away_and_leaves_the_summary() {
        let facts = |account_moved| WindowFacts { at_a_message: true, starts: true, default_mode: crate::handoff::HandoffMode::Full, account_moved, fork_refused: false };
        let named = At { named_point: true, ..EARLIER };
        let still = FULL.with(facts(false));
        assert_eq!((still.fork(At::END), still.fork(named)), (Ok(Way::Itself), Ok(Way::AtAMessage)));
        // The next message begins the agent again, in a new session: the one it has now is of the account that left, and what is left of the way is a summary.
        let moved = FULL.with(facts(true));
        assert!(!moved.forks && moved.rewinds, "{moved:?}");
        assert_eq!((moved.fork(At::END), moved.fork(named)), (Ok(Way::Summary), Ok(Way::Summary)));
        assert_eq!(moved.back(EARLIER), Ok(Way::Itself), "an agent that takes its session back does it in the session that it has");
        assert_eq!(Session { rewinds: false, ..FULL }.with(facts(true)).back(named), Ok(Way::Summary), "and its fork at a message is a fork of that session too");
        assert_eq!(Session { rewinds: false, ..FULL }.with(facts(false)).back(named), Ok(Way::AtAMessage));
    }

    #[test]
    fn a_fork_that_the_agent_has_no_method_for_takes_the_sessions_own_fork_away_and_leaves_the_summary_and_the_way_back() {
        let facts = |fork_refused| WindowFacts { at_a_message: true, starts: true, default_mode: crate::handoff::HandoffMode::Full, account_moved: false, fork_refused };
        let named = At { named_point: true, ..EARLIER };
        let refused = FULL.with(facts(true));
        assert!(!refused.forks && refused.rewinds, "{refused:?}");
        assert_eq!((refused.fork(At::END), refused.fork(named)), (Ok(Way::Summary), Ok(Way::Summary)), "a summary is what is left, and the strip says so before the press");
        assert_eq!(refused.back(EARLIER), Ok(Way::Itself), "taking the session back is no fork: the agent that refused the one still does the other");
        assert_eq!(Session { rewinds: false, ..FULL }.with(facts(true)).back(named), Ok(Way::Summary), "and a fork at a message was a fork of the session");
        // Asked again and made, the refusal is gone with the pane that said it: the fork is the agent's own again.
        assert_eq!(FULL.with(facts(false)).fork(At::END), Ok(Way::Itself));
    }
}
