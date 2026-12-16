//! The beat of a second that a Thread has for what is counted on its screen: the seconds that a turn has been at work, every third second the time that each program it left
//! running has been there (the tray), the seconds of a long start (dsh, Hermes Agent), and the answer, once it is old, of the port of the server that the chip over the field names
//! (`port_watch`), and the seconds of a worktree that is made for the first message (`counts_a_making`). It runs only while one of them is there to count. A Thread that stands at rest, and a Thread in a tab that nobody looks at is mostly one, keeps no clock: it was woken once a second, each Thread, for
//! as long as the window lived, to find that there was nothing to count. What starts to count starts the beat (the Thread hears something: `keep_time` is asked at each thing
//! it hears, when the view is made, and when an answer about a port comes), and the first beat that finds nothing to count ends it.

use super::*;

/// How old a start must be before its seconds are counted by the beat: the age at which the page of a session that opens says its first words (`wait_ladder::SAYS_AT`), so that the words are there in
/// the frame that they are due in, whether or not the spinner beside them asks for frames (a run with no motion has a dot that stands still), and the count that follows them is on the beat already.
const WAIT_SEEN_AFTER: Duration = crate::wait_ladder::SAYS_AT;

impl ChatView {
    /// Whether anything is counted by the beat now: a turn at work, a program left running, the start of an agent whose card names a long one, an answer of the port that has yet to be old. A view that is kept
    /// as a picture counts nothing.
    fn counts_time(&self, cx: &App) -> bool {
        !self.still
            && (self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || !log.running.is_empty())
                || self.counts_a_start(cx)
                || self.counts_a_wait(cx)
                || self.ports.counts_time()
                || self.counts_a_helper(cx)
                || self.counts_a_making(cx))
    }

    /// Whether the first message waits for a worktree that is being made: the line under the field says how long it has gone on (`isolation::making_words`), and the beat draws it each second.
    /// It is asked last, as it asks the window for the Thread's room and the others ask nothing.
    fn counts_a_making(&self, cx: &App) -> bool {
        self.isolation_busy(cx)
    }

    /// Whether a helper that has a card is at work, so that its row may say `Quiet for 10m` when it has said nothing for that long (`helper_quiet`): the notice is a look at the clock that nothing
    /// else draws once the turn is over, and a helper can outlive its turn. A helper that waits for an answer is waited for and says so, and one that ended has nothing to count.
    fn counts_a_helper(&self, cx: &App) -> bool {
        let Some(log) = self.terminal.read(cx).chat() else { return false };
        self.helper_spoke.keys().any(|&ix| {
            let Some(Item::Tool(tool)) = log.items.get(ix) else { return false };
            let state = subagent_card::lifecycle_state(&log.items, &self.tree, ix, self.tree.state(&log.items, ix));
            let asking = state == ToolState::Running && subagent_card::asks_here(&log.items, &self.tree, ix);
            let stopped = self.cancelled_subagents.contains(subagent_card::sub_of(tool));
            subagent_card::Phase::of(state, ix < log.history, stopped, asking) == subagent_card::Phase::Working
        })
    }

    /// Whether a wait that says how long it has gone on is going on: the link to the server is picked up again, or the agent has been on its way up (or a session has been read) for `WAIT_SEEN_AFTER`
    /// (`wait_ladder`). A start that is younger keeps no beat: it is over before a second line could be said, and a Thread that opens keeps no clock for it. Nor does the first install of the agent's adapter,
    /// which counts its own seconds (`Event::Preparing` comes each second and is a frame of the window) and has no second line: the beat would draw the same card again.
    fn counts_a_wait(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        terminal.reconnecting || (terminal.chat().is_some_and(|log| log.is_starting() && log.preparing.is_none()) && terminal.start_age() >= WAIT_SEEN_AFTER)
    }

    /// Whether the beat draws the view each second for the wait of a start (`counts_a_wait`): then the line of the start asks for no look of its own at the change of its count (`cards::SoFar::beat`), as the one of the beat
    /// is enough. A view that is kept as a picture has no beat, and the line keeps asking for its looks.
    pub(super) fn beat_draws_the_wait(&self, cx: &App) -> bool {
        !self.still && self.counts_a_wait(cx)
    }

    /// Whether the agent is on its way up and its card names a long first start (dsh, Hermes Agent): the line over the rows tells the seconds that it has gone on (`live_line::start_is_counted`), and
    /// the first beat after the agent is up, or has failed, finds nothing to count.
    fn counts_a_start(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        terminal.chat().is_some_and(|log| super::live_line::start_is_counted(log, terminal.chat_command()))
    }

    /// Starts the beat of a second when something is counted by it and it is not running; it ends itself at the first beat that has nothing left to count. A Thread in a tab behind the
    /// one in front keeps none: nobody sees its seconds, and the window asks for it again when the Thread is in front (`set_in_front`).
    pub(super) fn keep_time(&mut self, cx: &mut Context<Self>) {
        if self.clock || self.reveal.is_behind() || !self.counts_time(cx) {
            return;
        }
        self.clock = true;
        cx.spawn(async move |this, cx| {
            let mut second = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                second = second.wrapping_add(1);
                let more = this.update(cx, |this, cx| {
                    // The Thread went behind the tab in front while the beat ran: it ends here, with no draw, and begins again where the Thread comes to the front.
                    if this.reveal.is_behind() {
                        this.clock = false;
                        return false;
                    }
                    // A Thread that is kept as a picture counts nothing (`still`). One that stands at rest is drawn again when what it knows of the server of its chip is old (`port_watch`).
                    // The quiet notice of a helper counts minutes, so a third second is often enough to draw it in the second it is due. How long a command has been there is said only by the list
                    // of what was left running, so it is drawn again for that only while that list is open.
                    let listed = this.pills.foot.hold.is_open(super::foot_row::Kind::Running);
                    let counting = this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || (tray::is_read_second(second) && listed && !log.running.is_empty()))
                        || this.counts_a_start(cx)
                        || (tray::is_read_second(second) && this.counts_a_helper(cx));
                    let waiting = this.counts_a_wait(cx);
                    if !this.still && (counting || waiting || this.counts_a_making(cx) || this.ports.wake(widgets::now())) {
                        // The room that says a wait for a session is a view of its own: it is drawn again with the Thread, or it says the second that it said before.
                        if waiting {
                            this.states.update(cx, |_, cx| cx.notify());
                        }
                        cx.notify();
                    }
                    this.clock = this.counts_time(cx);
                    this.clock
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether the beat is running, for a test.
    #[cfg(test)]
    pub(super) fn keeps_time(&self) -> bool {
        self.clock
    }
}
