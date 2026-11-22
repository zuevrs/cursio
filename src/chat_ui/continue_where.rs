//! `Continue where it stopped` (`build156_when_things_go_away`, D5; the study of Tern and omp: an omp that died in the middle of a turn comes back with
//! `Resume Thread` and its rows, and nothing says that its last turn never ended).
//!
//! omp refuses `--restore` together with `--mode`, so no flag starts it in the middle of a turn. D5 first built the press on omp's own `/retry`, and a real
//! omp showed that this is not the word for it: `/retry` runs again a turn that FAILED (an error stop), not one that was cut off inside a tool. What a real
//! omp did on 2026-11-05 (the r191 binary, three runs, one fresh dead turn each: a Thread of omp ran `sleep 40` with its shell
//! tool, the omp program was killed while the tool ran, and the Thread was resumed by the session's id, so the rows came back and the last assistant message of
//! the session file ended in a tool call with no result): `/retry` answered `Nothing to retry.` and did nothing, and a second `/retry` in the same Thread said the
//! same; the plain words `Continue where you stopped.`, sent as the person's own message, made omp run the tool again and answer, and the turn ended.
//!
//! So the press says those words, as a message and never as a command (one way, not the command and the words both, and the session's file is not read to
//! choose). A Thread that was opened again from an omp that died in a turn (`Workspace::resume_thread_here` sets `Terminal::continue_offer`) shows ONE quiet
//! strip over the field, a line that says so and the button; the press sends the words through the door of the field (`ChatView::tell`), as the person's own
//! message. It waits until the agent is up and has told its rows, and it is gone the moment a turn runs or anything is said in the Thread: one press, or the
//! person's own words, is one try.
//!
//! A restart cuts the turn of EVERY agent that was in one (`build288_restart_tells_the_truth`, the study of what survives a restart): the layout says that the Thread was in a
//! turn (`SavedAgent::in_turn`), and the Thread that the carry-on brings back offers the same strip, with the line that says the restart cut it
//! (`Terminal::restart_cut`, `CUT_BY_RESTART`). The press says `GO_ON_WORDS` to any agent but omp, whose own words stay (`press_words`), and nothing is ever sent by itself.
//! What was cut in the middle of a turn of an agent that tells no rows of its session is offered too: the agent remembers it.

use super::*;
use crate::chat::ChatLog;
use crate::sessions::Product;

/// The button: the last turn is run again from where omp left it.
pub(crate) const CONTINUE: &str = tr_const!("Continue where it stopped");

/// The line beside it: what happened to the turn above, in the Thread's own word for it.
pub(crate) const STOPPED: &str = tr_const!("The last turn did not finish.");

/// The line beside it where a restart cut the turn (`Terminal::restart_cut`, `SavedAgent::in_turn`), and not the agent's program that died: the Thread's own words, which are
/// as true here, with the cause that the person did not see added to them. It is the one quiet line that a Thread carried on after a restart adds to the strip.
pub(crate) const CUT_BY_RESTART: &str = tr_const!("The last turn did not finish: the restart cut it.");

/// The line of the strip: the cause where a restart cut the turn (`Terminal::restart_cut`), the Thread's own word where the agent's program died in it.
pub(crate) fn strip_words(cut_by_restart: bool) -> &'static str {
    if cut_by_restart { tr!(CUT_BY_RESTART) } else { tr!(STOPPED) }
}

/// What the press says to every agent but omp (b2412): to go on, and to check before it repeats. The plain word `continue` that stood here made a real omp run its cut tool again
/// (`WORDS`), and any agent may do the same with a command that its cut turn began and that finished, or still runs, while nobody looked: it is asked to check that the step did not
/// take effect and is not still running before it repeats one that changes anything, and to say so where it cannot tell (T3 Code words its continuation after a restart so). It is the
/// person's own message in the Thread, as the plain word was, and never a command.
pub(crate) const GO_ON_WORDS: &str = tr_const!(
    "Continue where you stopped. Your last turn was cut short, so a command or other step that it started may have finished or may still be running. Before you repeat one that changes anything, check that it did not take effect and is not still running; if you cannot tell, say so instead of repeating it."
);

/// What the press says to the agent of this Thread: omp has its own plain words (`WORDS`), which a real omp ran the cut tool again for; every other agent is told `GO_ON_WORDS`.
pub(crate) fn press_words(who: &str) -> &'static str {
    if matches!(Product::named(who), Some(Product::Omp)) { tr!(WORDS) } else { tr!(GO_ON_WORDS) }
}

/// Whether anything but a note stands after the rows that the agent told at the load (`history`): a message of the person's, or a turn that ran since. The notes that the
/// window and the agent add when a Thread comes back are no word said, so they do not take the offer away.
fn said_since_back(log: &ChatLog) -> bool {
    log.items.get(log.history..).unwrap_or(&[]).iter().any(|item| !matches!(item, Item::Note { .. }))
}

/// What the press says to omp, as the person's own message: plain words, which omp takes as it takes any message, and which made a real omp run again the tool
/// that was cut off (2026-11-05). Not its `/retry`, which runs again a turn that failed and said `Nothing to retry.` there, and not a flag: omp refuses
/// `--restore` together with `--mode`.
pub(crate) const WORDS: &str = tr_const!("Continue where you stopped.");

/// Whether the rows lived in a Thread end in a turn that began and never ended: the last thing that the person's messages and the footers say is a message
/// that the agent took (not one that waits in the queue) with no footer after it. The rows that the agent told at the load (`history`) are not asked: they
/// say what was said and done, and not how a turn ended.
pub(crate) fn ends_in_a_turn(items: &[Item], history: usize) -> bool {
    for item in items.get(history..).unwrap_or(&[]).iter().rev() {
        match item {
            Item::Footer { .. } => return false,
            Item::User { queued: false, .. } => return true,
            _ => {}
        }
    }
    false
}

/// Whether this is the Thread of an omp whose program ended in the middle of a turn: the only agent that the offer is made for where it is the program that died
/// (where a restart cut the turn it is made for every agent: `SavedAgent::in_turn`).
pub(crate) fn died_in_a_turn(log: &ChatLog) -> bool {
    log.over && matches!(Product::named(&log.who), Some(Product::Omp)) && ends_in_a_turn(&log.items, log.history)
}

/// The second button of the strip, where two or more Threads stand cut by a restart: how many it goes on in, this one among them (b2414).
pub(crate) fn all_words(count: usize) -> String {
    tr_f!("Continue all {n}", n = count)
}

/// Whether the offer stands now for the pane of `terminal`: it was set for this pane, the agent is up and has gone back to its session (omp has told what was said before;
/// after a restart any agent has, whether it tells the rows or not), nothing waits to be answered, no turn runs, and the person has said nothing here since. It asks the
/// terminal alone, so that the window can count the Threads that stand so without reading the one that is being drawn.
pub(crate) fn offered_to_go_on(terminal: &Terminal) -> bool {
    terminal.continue_offer
        && terminal.chat().is_some_and(|log| {
            log.ready
                && !log.over
                && log.working.is_none()
                && log.asked().is_none()
                && log.resumed.is_some_and(|(loaded, _)| loaded || terminal.restart_cut)
                && !said_since_back(log)
        })
}

/// Whether the offer stands for the pane of `terminal` and it was a restart that cut the turn: what the window counts for `Continue all` (b2414).
pub(crate) fn cut_and_offered(terminal: &Terminal) -> bool {
    terminal.restart_cut && offered_to_go_on(terminal)
}

impl ChatView {
    /// Whether the offer stands now for this Thread (`offered_to_go_on`).
    fn continue_offered(&self, cx: &App) -> bool {
        offered_to_go_on(self.terminal.read(cx))
    }

    /// The offer is put down for good once a turn runs or a message was said here: it was for the Thread as it came back, and a later reload of the
    /// session's rows must not bring it again. Asked from `sync`, where what the log is told lands. The rows that arrive while the session is being gone back to are the
    /// load's, whatever they say, so nothing is read out of them before the agent says it is done (`Resumed`).
    pub(super) fn settle_continue_offer(&mut self, cx: &mut Context<Self>) {
        if !self.terminal.read(cx).continue_offer {
            return;
        }
        let said = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || (log.resumed.is_some() && said_since_back(log)));
        if said {
            self.terminal.update(cx, |terminal, _| terminal.continue_offer = false);
        }
    }

    /// The strip over the field: one dim line and one button, drawn only while the offer stands and no card of a question takes the place.
    pub(super) fn continue_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-continue");
        if asking || !self.continue_offered(cx) {
            return None;
        }
        let theme = self.theme;
        let press = named(
            widgets::button("chat-continue", tr!(CONTINUE), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.continue_where_it_stopped(cx))),
            || "chat-continue".to_string(),
        );
        // Where two or more Threads stand cut by a restart, one press goes on in all of them (b2414): after an update with five Threads at work it was five presses. It is a press,
        // never by itself, and it is not for a Thread whose own program died in its turn: that one is alone in what happened to it.
        let all = Some(self.cut_together(cx)).filter(|&count| count >= 2 && self.terminal.read(cx).restart_cut).map(|count| {
            named(
                widgets::button("chat-continue-all", all_words(count), widgets::Kind::Secondary, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::ContinueAllCut))),
                || "chat-continue-all".to_string(),
            )
        });
        let strip = div()
            .w_full()
            .min_w_0()
            .pb(px(S2))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(S3))
            .child(div().text_size(px(META)).text_color(theme.text_dim).child(strip_words(self.terminal.read(cx).restart_cut)))
            .child(press)
            .children(all);
        Some(named(strip, || "chat-continue-strip".to_string()).into_any_element())
    }

    /// `Continue` on the last `Stopped` line (b2045): the same words as the strip's press (`press_words`), told to the agent as the person's own message, which makes the
    /// agent look at whether its last step finished and go on from there. It stands where `Try again` stands (`ChatLog::retry` is what says that this is the last turn and
    /// that it is over), and the press is one try, as `retry`'s is: the button is drawn until the agent takes the message up (it adds a row), so a second press before that is
    /// the first again.
    pub(super) fn continue_after_stop(&mut self, cx: &mut Context<Self>) {
        let Some((who, retry, rows)) = self.terminal.read(cx).chat().and_then(|log| log.retry().map(|retry| (log.who.clone(), retry, log.items.len()))) else { return };
        if self.retry_said == Some((retry.row, rows)) {
            return;
        }
        if self.tell(&chat::Input::Say { text: press_words(&who).to_string(), files: Vec::new() }, cx) {
            self.retry_said = Some((retry.row, rows));
        }
        cx.notify();
    }

    /// The press: the agent is told its words (`press_words`: omp's `WORDS`, every other agent's `GO_ON_WORDS`) as the person's own message. The offer goes with the press when
    /// the words went; a Thread that could not send them (the computer is reconnecting) says so, as it does for every message, and keeps the button for the next press.
    fn continue_where_it_stopped(&mut self, cx: &mut Context<Self>) {
        self.go_on(cx);
    }

    /// The press of the strip, made for this Thread by the window's `Continue all` (b2414): the same words, told in the same way, and only while the strip stands, so that a Thread
    /// whose person went on by hand, or whose agent is not up any more, is told nothing. Whether the words went.
    pub(crate) fn go_on_after_restart(&mut self, cx: &mut Context<Self>) -> bool {
        cut_and_offered(self.terminal.read(cx)) && self.go_on(cx)
    }

    /// The words of the press are told to the agent, and the offer goes where they went. Whether they did.
    fn go_on(&mut self, cx: &mut Context<Self>) -> bool {
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        let said = self.tell(&chat::Input::Say { text: press_words(&who).to_string(), files: Vec::new() }, cx);
        if said {
            self.terminal.update(cx, |terminal, _| terminal.continue_offer = false);
        }
        cx.notify();
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::How;

    fn user(text: &str, queued: bool) -> Item {
        Item::User { text: text.into(), queued, files: Vec::new() }
    }

    fn footer() -> Item {
        Item::Footer { how: How::Fine, words: String::new(), secs: 3 }
    }

    fn note() -> Item {
        Item::Note { text: "the agent ended (exit code 1)".into(), bad: true }
    }

    #[test]
    fn a_turn_that_began_and_has_no_footer_is_one_that_died() {
        let items = vec![user("fix the build", false), Item::Said("looking".into()), note()];
        assert!(ends_in_a_turn(&items, 0));
        let later = vec![user("one", false), Item::Said("done".into()), footer(), user("two", false), Item::Thought("hm".into()), note()];
        assert!(ends_in_a_turn(&later, 0), "the second turn never ended, whatever the first one did");
    }

    #[test]
    fn a_turn_with_a_footer_a_message_that_waited_or_nothing_lived_is_not() {
        assert!(!ends_in_a_turn(&[user("one", false), Item::Said("done".into()), footer(), note()], 0), "the turn ended: it has a footer");
        assert!(!ends_in_a_turn(&[user("one", false), Item::Said("done".into()), footer(), user("two", true)], 0), "a message that still waits in the queue began nothing");
        assert!(!ends_in_a_turn(&[note()], 0), "no message, no turn");
        assert!(!ends_in_a_turn(&[], 0));
    }

    #[test]
    fn the_rows_told_at_the_load_are_not_asked_how_their_turns_ended() {
        // The agent's replay says what was said, and gives no footer to a turn: the first three rows are history, whatever they look like.
        let items = vec![user("old", false), Item::Said("old answer".into()), note()];
        assert!(!ends_in_a_turn(&items, 3), "nothing was lived here: the rows are all history");
        assert!(!ends_in_a_turn(&items, 9), "a history longer than the rows is no panic");
        let mut lived = items.clone();
        lived.push(user("new", false));
        assert!(ends_in_a_turn(&lived, 3), "a message said after the load, with no footer, is a turn that died");
        lived.push(footer());
        assert!(!ends_in_a_turn(&lived, 3));
    }

    #[test]
    fn only_omp_that_ended_is_offered_to_go_on() {
        let mut log = ChatLog { who: "omp".into(), items: vec![user("fix the build", false), note()], over: true, ..ChatLog::default() };
        assert!(died_in_a_turn(&log));
        log.who = "Claude Code".into();
        assert!(!died_in_a_turn(&log), "the offer is for omp's Thread alone");
        log.who = "omp".into();
        log.over = false;
        assert!(!died_in_a_turn(&log), "a program that is still there did not die");
        log.who = String::new();
        log.over = true;
        assert!(!died_in_a_turn(&log), "an agent that is not known is not offered one");
    }

    #[test]
    fn the_words_are_the_threads_and_the_press_is_plain_words_and_no_command() {
        assert_eq!(CONTINUE, "Continue where it stopped");
        // Mended from `/retry` (2026-11-05, a real omp): `/retry` runs again a turn that failed and said `Nothing to retry.` to one cut off inside a tool.
        assert_eq!(WORDS, "Continue where you stopped.", "plain words: omp refuses `--restore` with `--mode`, so there is no flag, and its `/retry` is for a failed turn");
        assert!(!WORDS.starts_with('/'), "a message, never a command: omp reads a `/` at the start of one as a command");
        assert!(!STOPPED.to_lowercase().contains("chat"));
    }

    #[test]
    fn omp_is_told_its_own_words_and_every_other_agent_is_asked_to_check_before_it_repeats() {
        assert_eq!(press_words("omp"), WORDS);
        for who in ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "Gemini CLI", "an agent of the person's own", ""] {
            let words = press_words(who);
            // Mended to the new fact (b2412): the plain `continue` is gone for every agent but omp; the words go on and ask the agent to check what its cut turn began.
            assert!(words.starts_with("Continue where you stopped."), "{who}: it still says to go on: {words}");
            assert!(words.contains("did not take effect") && words.contains("still running"), "{who}: it asks to check that what the cut turn began is not done or running: {words}");
            assert!(words.contains("say so instead of repeating it"), "{who}: and to say so where it cannot tell: {words}");
            assert!(!words.starts_with('/'), "{who}: a message, never a command: the press never types a command into an agent");
        }
        assert!(!WORDS.contains("repeat"), "omp's words stay its own: a real omp ran its cut tool again for them, and were not worded again");
    }

    #[test]
    fn the_second_button_says_how_many_threads_it_goes_on_in() {
        assert_eq!(all_words(2), "Continue all 2");
        assert_eq!(all_words(12), "Continue all 12");
    }

    #[test]
    fn the_strip_says_the_restart_cut_the_turn_only_where_it_did() {
        assert_eq!(strip_words(true), CUT_BY_RESTART);
        assert_eq!(strip_words(false), STOPPED, "an omp that died in a turn keeps the words it had");
        assert!(CUT_BY_RESTART.to_lowercase().contains("restart"), "it names the cause");
        assert!(CUT_BY_RESTART.starts_with(STOPPED.trim_end_matches('.')), "and keeps the Thread's own words, which are as true after a restart");
        assert!(!CUT_BY_RESTART.to_lowercase().contains("chat"), "the words of the window say Thread, never chat");
    }

    #[test]
    fn a_note_after_the_load_is_no_word_said_and_anything_else_is() {
        let mut log = ChatLog { items: vec![user("old", false), Item::Said("old answer".into())], history: 2, ..ChatLog::default() };
        assert!(!said_since_back(&log), "nothing stands after the rows that the load told");
        log.items.push(note());
        assert!(!said_since_back(&log), "a note of the start is no word said, so it does not take the offer away");
        log.items.push(user("go on", false));
        assert!(said_since_back(&log), "the person's own words are");
        let ran = ChatLog { items: vec![Item::Said("told".into()), Item::Said("new".into()), footer()], history: 1, ..ChatLog::default() };
        assert!(said_since_back(&ran), "so is a turn that ran since the load");
        let long = ChatLog { items: vec![Item::Said("told".into())], history: 9, ..ChatLog::default() };
        assert!(!said_since_back(&long), "a history longer than the rows is no panic");
    }
}
