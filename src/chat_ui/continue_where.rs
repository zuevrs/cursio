//! `Continue where it stopped` (`build156_when_things_go_away`, D5; the study of Tern and omp: an omp that died in the middle of a turn comes back with
//! `Resume Thread` and its rows, and nothing says that its last turn never ended).
//!
//! omp refuses `--restore` together with `--mode`, so no flag starts it in the middle of a turn. D5 first built the press on omp's own `/retry`, and a real
//! omp showed that this is not the word for it: `/retry` runs again a turn that FAILED (an error stop), not one that was cut off inside a tool. What a real
//! omp did on 2026-11-05 (the r191 binary, `.par/live/omp_dead_turn_real.py`, three runs, one fresh dead turn each: a Thread of omp ran `sleep 40` with its shell
//! tool, the omp program was killed while the tool ran, and the Thread was resumed by the session's id, so the rows came back and the last assistant message of
//! the session file ended in a tool call with no result): `/retry` answered `Nothing to retry.` and did nothing, and a second `/retry` in the same Thread said the
//! same; the plain words `Continue where you stopped.`, sent as the person's own message, made omp run the tool again and answer, and the turn ended.
//!
//! So the press says those words, as a message and never as a command (one way, not the command and the words both, and the session's file is not read to
//! choose). A Thread that was opened again from an omp that died in a turn (`Workspace::resume_thread_here` sets `Terminal::continue_offer`) shows ONE quiet
//! strip over the field, a line that says so and the button; the press sends the words through the door of the field (`ChatView::tell`), as the person's own
//! message. The offer is for omp's Thread alone, it waits until the agent is up and has told its rows, and it is gone the moment a turn runs or anything is
//! said in the Thread: one press, or the person's own words, is one try.

use super::*;
use crate::chat::ChatLog;
use crate::sessions::Product;

/// The button: the last turn is run again from where omp left it.
pub(crate) const CONTINUE: &str = "Continue where it stopped";

/// The line beside it: what happened to the turn above, in the Thread's own word for it.
pub(crate) const STOPPED: &str = "The last turn did not finish.";

/// What the press says to omp, as the person's own message: plain words, which omp takes as it takes any message, and which made a real omp run again the tool
/// that was cut off (2026-11-05). Not its `/retry`, which runs again a turn that failed and said `Nothing to retry.` there, and not a flag: omp refuses
/// `--restore` together with `--mode`.
pub(crate) const WORDS: &str = "Continue where you stopped.";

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

/// Whether this is the Thread of an omp whose program ended in the middle of a turn: the only agent that the offer is made for.
pub(crate) fn died_in_a_turn(log: &ChatLog) -> bool {
    log.over && matches!(Product::named(&log.who), Some(Product::Omp)) && ends_in_a_turn(&log.items, log.history)
}

impl ChatView {
    /// Whether the offer stands now: it was set for this pane, the agent is up and has told what was said before, nothing waits to be answered, no turn
    /// runs, and nothing was said here since (every row is one the agent told at the load).
    fn continue_offered(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        terminal.continue_offer
            && terminal.chat().is_some_and(|log| {
                log.ready
                    && !log.over
                    && log.working.is_none()
                    && log.asked().is_none()
                    && log.resumed.is_some_and(|(loaded, _)| loaded)
                    && log.items.len() <= log.history
            })
    }

    /// The offer is put down for good once a turn runs or a message was said here: it was for the Thread as it came back, and a later reload of the
    /// session's rows must not bring it again. Asked from `sync`, where what the log is told lands.
    pub(super) fn settle_continue_offer(&mut self, cx: &mut Context<Self>) {
        if !self.terminal.read(cx).continue_offer {
            return;
        }
        let said = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.items.len() > log.history);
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
            widgets::button("chat-continue", CONTINUE, widgets::Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.continue_where_it_stopped(cx))),
            || "chat-continue".to_string(),
        );
        let strip = div()
            .w_full()
            .min_w_0()
            .pb(px(S2))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(S3))
            .child(div().text_size(px(META)).text_color(theme.text_dim).child(STOPPED))
            .child(press);
        Some(named(strip, || "chat-continue-strip".to_string()).into_any_element())
    }

    /// The press: omp is told `WORDS` as the person's own message. The offer goes with the press when the words went; a Thread that could not send them
    /// (the computer is reconnecting) says so, as it does for every message, and keeps the button for the next press.
    fn continue_where_it_stopped(&mut self, cx: &mut Context<Self>) {
        let said = self.tell(&chat::Input::Say { text: WORDS.to_string(), files: Vec::new() }, cx);
        if said {
            self.terminal.update(cx, |terminal, _| terminal.continue_offer = false);
        }
        cx.notify();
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
}
