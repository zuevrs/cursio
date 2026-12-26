//! The return trip in the window (`handoff::back`).
//!
//! A switch of the Thread to an agent that was in it before begins that agent's own session again, where its card, the id it left, the file of the session and the rows of the Thread
//! allow it, and tells it only what happened in the work after it left. Where they do not, or the agent does not open the session, the switch is what it always was: a new session and
//! the whole brief, with a quiet note that says which it was and why. What is chosen is `handoff::back`; this file is what the window looks up for it and what it does with the answer.

use super::*;
use crate::chat;
use crate::handoff::back;
use crate::handoff::{self, Where};
use crate::sessions::Product;

/// How long an agent that was started in an old session is waited for before nothing is said to it: as the first message of a hand-off is (`handoff::UP_WITHIN`).
const UP_WITHIN: Duration = Duration::from_secs(90);

/// How often the agent is looked at: a look is a few reads of memory, and what is said goes in the frame after the agent says it is up.
const LOOK: Duration = Duration::from_millis(50);

/// How the record of stays names an agent: by its product where it is one that Cursio knows (a card and a catalogue spell a name in small ways of their own), else by its name in lower case.
pub(super) fn agent_key(name: &str) -> String {
    Product::named(crate::agents::plain(name)).map(|product| product.key().to_string()).unwrap_or_else(|| name.trim().to_lowercase())
}

/// Whether the agent that `line` starts can be asked to open a session that it had: its card says that it comes back (`vendors::wake`), and the line does not drive it by its own rpc words.
/// The agent says at its start whether it does in fact (`Engine::can_load`); one that says it does not is begun in a new session, which is seen as a session that is not the one asked for.
pub(super) fn can_go_back(line: &str, agent: &str) -> bool {
    super::asleep::card_of(Some(line), agent).comes_back() && !back::speaks_own_rpc(line)
}

/// Whether the file of `session` is there for the agent to open, where the agent keeps its sessions in files that Cursio knows of on the account of the destination folder.
/// It reads the disk: it is asked off the window's thread.
pub(super) fn file_is_there(agent: &str, session: &str, folder: Option<&std::path::Path>) -> bool {
    Product::named(crate::agents::plain(agent)).is_none_or(|product| super::carry_on::session_exists_in(|| crate::sessions::Homes::here_kept_for(folder), product, session))
}

/// The line that begins `agent` in the session `session` that it had, holding what the Thread has (`--held`: the window has every row of that session already, so the agent does not tell them again, and
/// an agent that does not open it begins a new one). None where the line has no place for it.
pub(super) fn line_back(line: &str, agent: &str, session: &str) -> Option<String> {
    let resumed = super::carry_on::resume_in_place_line(Some(line), agent, Some(session))?;
    Some(resumed.replacen(" -- ", " --held -- ", 1))
}

/// What the window found out about a switch before it made the pane (`Workspace::continue_in_place`): the stays of the Thread with the one that the switch ends, what the switch begins with
/// and what the agent is told then, where the brief of what it has not seen was kept, and when the switch was made, in seconds since the Unix epoch.
pub(super) struct Trip {
    pub visits: back::Visits,
    pub plan: back::Plan,
    pub delta_saved: Option<PathBuf>,
    pub now: i64,
}

/// What the Thread in a pane that was begun in an agent's old session does once the agent is up and has said which session it is in.
pub(super) struct Return {
    /// The agent as the record names it (`agent_key`).
    pub key: String,
    /// The session that was asked for.
    pub asked: String,
    /// The note of a return that came back (`back::back_note`), and the one of a new session that was begun in its place (`back::fresh_note`).
    pub back_note: String,
    pub fresh_note: String,
    /// What the agent is told when its session came back: the pointer to the brief of what it has not seen, and the words that say where the brief is if it was not sent in time. None where
    /// nothing happened in the work since it left, which needs no word.
    pub delta: Option<(String, String)>,
    /// What it is told when it began a new session: the pointer to the whole brief, as a switch always began, and the same words.
    pub whole: (String, String),
    /// The pointer waits for the person's first words (`quiet_switch`) and does not go by itself.
    pub quiet: bool,
}

/// What a look at the pane of a return decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// The agent is not up yet.
    Wait,
    /// It is up, in the session that was asked for.
    Back,
    /// It is up, in another session or none: the old one was not opened.
    Fresh,
    /// The Thread ended or is gone, or the agent did not come up in time: nothing is said.
    Over,
}

/// What a look decides, from what the pane's conversation says: it ended, it is ready, the session it is in, the one that was asked for, and how long the agent has been waited for.
fn look_of(over: bool, ready: bool, said: Option<&str>, asked: &str, waited: Duration) -> Look {
    if over {
        Look::Over
    } else if ready {
        if back::came_back(asked, said) { Look::Back } else { Look::Fresh }
    } else if waited >= UP_WITHIN {
        Look::Over
    } else {
        Look::Wait
    }
}

impl Workspace {
    /// The stays that the Thread in `pane` keeps of the agents that were in it (`Terminal::visits`).
    pub(super) fn visits_of(&self, pane: PaneId, cx: &gpui_kit::App) -> back::Visits {
        self.panes.get(&pane).map(|held| held.terminal.read(cx).visits().clone()).unwrap_or_default()
    }

    /// The Thread in `pane` keeps `visits`, with the stay that this switch ends: the pane that takes its place carries them on (`replace_chat_in_pane`).
    pub(super) fn keep_visits(&mut self, pane: PaneId, visits: back::Visits, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) {
            terminal.update(cx, |terminal, _| terminal.carries_visits(visits));
        }
    }

    /// The agent in `pane` was started in a session that it had: once it is up, the Thread says which session it is in, and tells the agent what it has not seen where it came back, or the whole
    /// brief where it began a new one. The session that was not opened is marked, so that it is not asked for again, and stays on the record.
    pub(super) fn say_back_when_up(&mut self, pane: PaneId, trip: Return, window: &mut Window, cx: &mut Context<Self>) {
        // What the person says while the agent starts waits until it is settled what the agent is told first (`Terminal::pointer_waits`): the pointer that is said at once, or, for a quiet
        // return, the brief that goes in front of those words. Which it is, and whether there is one, is known only when the agent has said which session it is in, and the look at the
        // pane decides it (`look_at_return`), so the hold begins with the pane: words said after the agent is up but before the look must not go without the brief any more than words said before.
        if let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) {
            terminal.update(cx, |terminal, _| terminal.pointer_waits = true);
        }
        cx.spawn_in(window, async move |this, cx| {
            let began = Instant::now();
            loop {
                let waited = began.elapsed();
                let step = this.update_in(cx, |this, window, cx| this.look_at_return(pane, &trip, waited, window, cx));
                match step {
                    Ok(Look::Wait) => cx.background_executor().timer(LOOK).await,
                    Ok(_) | Err(_) => return,
                }
            }
        })
        .detach();
    }

    fn look_at_return(&mut self, pane: PaneId, trip: &Return, waited: Duration, window: &mut Window, cx: &mut Context<Self>) -> Look {
        let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) else { return Look::Over };
        let look = match terminal.read(cx).chat() {
            Some(log) => look_of(log.over, log.ready, log.session.as_deref(), &trip.asked, waited),
            None => Look::Over,
        };
        let came_back = match look {
            Look::Wait => return Look::Wait,
            Look::Over => {
                self.let_the_pointer_go(pane, cx);
                return Look::Over;
            }
            Look::Back => true,
            Look::Fresh => false,
        };
        terminal.update(cx, |terminal, cx| {
            if !came_back {
                terminal.refuses_visit(&trip.key, &trip.asked);
            }
            let text = if came_back { trip.back_note.clone() } else { trip.fresh_note.clone() };
            terminal.chat_put(chat::Item::Note { text, bad: false }, cx);
        });
        match if came_back { trip.delta.clone() } else { Some(trip.whole.clone()) } {
            // The brief is in front of the first words before they are let go: what waited goes with it, once, and a return that has no brief lets the words go as they are.
            Some((prompt, _)) if trip.quiet => {
                self.hold_pointer_for_first_words(pane, handoff::quiet_prelude(&prompt), cx);
                self.let_the_pointer_go(pane, cx);
            }
            Some((prompt, unsent)) => self.say_files_when_up(pane, prompt, Vec::new(), unsent, window, cx),
            None => self.let_the_pointer_go(pane, cx),
        }
        look
    }

    /// The pointer goes in front of the person's next message (`keep_brief_for_first_words`), for an agent that is up already: its card is put in the Thread now, and the field is left as it is, so
    /// that the words that the person began while the agent started stay where they are.
    fn hold_pointer_for_first_words(&mut self, pane: PaneId, prelude: String, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) {
            terminal.update(cx, |terminal, cx| terminal.waits_with_pointer(&prelude, cx));
        }
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, _| chat.hold_prelude(prelude));
        }
    }

    /// What the person said while the agent started goes now: nothing is told to the agent first, or what is told first is in front of those words already (a quiet return).
    fn let_the_pointer_go(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(terminal) = self.panes.get(&pane).map(|held| held.terminal.clone()) {
            terminal.update(cx, |terminal, cx| {
                if std::mem::take(&mut terminal.pointer_waits) {
                    cx.notify();
                }
            });
        }
    }
}

/// The first message of an agent that is gone back to, from the brief of what it has not seen: the pointer to its file where the brief was kept, or the brief itself.
pub(super) fn delta_prompt(from: &str, folder: &str, markdown: &str, saved: Option<&Path>) -> String {
    match saved {
        Some(path) => back::first_prompt_back(from, folder, Where::File(path)),
        None => back::first_prompt_back(from, folder, Where::Inline(markdown)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_secs(1);

    #[test]
    fn a_look_at_the_agent_of_a_return_says_back_where_it_is_in_the_session_asked_for_and_new_where_it_is_in_another() {
        assert_eq!(look_of(false, false, None, "a1", WAIT), Look::Wait, "not up yet");
        assert_eq!(look_of(false, true, Some("a1"), "a1", WAIT), Look::Back, "up, in the old session");
        assert_eq!(look_of(false, true, Some("a2"), "a1", WAIT), Look::Fresh, "up, in a new one");
        assert_eq!(look_of(false, true, None, "a1", WAIT), Look::Fresh, "up, and it names none");
        assert_eq!(look_of(true, true, Some("a1"), "a1", WAIT), Look::Over, "ended");
        assert_eq!(look_of(false, false, None, "a1", UP_WITHIN), Look::Over, "never came up");
        assert_eq!(look_of(false, true, Some("a2"), "a1", UP_WITHIN), Look::Fresh, "up late is still up");
    }

    #[test]
    fn an_agent_is_begun_in_its_old_session_by_its_own_line_held_to_what_the_thread_has() {
        let line = r#""$CURSIO_BIN" acp --name "Claude Code" --tools all -- npx adapter"#;
        assert_eq!(
            line_back(line, "Claude Code", "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44").as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "Claude Code" --tools all --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 --held -- npx adapter"#)
        );
        assert_eq!(line_back("claude", "Claude Code", "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"), None, "a line that has no place for it is none");
        assert_eq!(line_back(line, "Claude Code", "../not an id"), None, "nor is an id that cannot be typed");
    }

    #[test]
    fn an_agent_is_one_by_its_product_whatever_the_spelling_of_its_name() {
        assert_eq!(agent_key("Claude Code"), agent_key("claude-code"));
        assert_eq!(agent_key("Claude Code (chat)"), agent_key("claude"));
        assert_ne!(agent_key("Claude Code"), agent_key("Codex"));
        assert_eq!(agent_key(" My Own Agent "), "my own agent", "one that is no product's is named as it is, in lower case");
    }
}

// What the first message after a return carries, whichever comes first: the agent saying that it is up, or the window's look at the pane.
#[cfg(all(test, feature = "offscreen"))]
mod first_words_tests;
