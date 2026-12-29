//! A pane that is started with the line of a Thread shows the Thread from its first frame.
//!
//! The line is typed into a login shell, and until the program that it starts has said its first word (a shell takes a third of a second to
//! most of a second to come up, the adapter after it) the pane used to be a bare shell: an empty screen with a cursor, and then the line that was
//! typed, echoed across it. A Thread opened in a new tab did that, and a switch from the agent's own screen hid it behind a card. Now the pane
//! is a Thread at once (`Terminal::begin_thread_view`): its field to write in, the words of the wait, and where it goes back to a session
//! of an agent whose file Cursio reads, the last of what was said in it, read here while the shell starts. What is written in the field waits
//! for the agent and goes when it is up (`chat_states::takes_words_while_starting`); nothing of it is lost and none of it is sent into a link
//! that is not there. The program's own first word says the same and takes the place of this one.
//!
//! An agent whose record is not read (Cursor Agent says what it has only when asked, OpenCode's database is read only where it has made one and `sqlite3` is, and a Thread on
//! another computer has no file here) has no rows to show before its own replay, which is as long as the agent takes to load the session. The Thread
//! that went to the agent's own screen leaves the last of what was said in it (`keep_words`), and the Thread that comes back takes it (`take_words`) and shows it as the
//! rows of its preview, which the agent's replay takes the place of as it does for the rows of a file.
//! Where the record is read and says nothing (a database of a shape that was not seen, a session that is not in it) the same words are shown after the read.
//!
//! Whose words they are: the Thread's own, found by the computer, the session and the pane that the Thread has been in since it left (`hand_on` moves the number with each switch of form,
//! as `ChatView::carry_draft` does for the field), so that two Threads in one session, or one id on two computers, each get their own tail back and never the other's. A Thread that
//! left nothing of its own (one opened from the list of sessions) takes the latest that its session was left with on its computer: that is history that the session really has.
//!
//! Where nothing was sent into the agent while its screen was up (`words_are_whole`, b2528) those words are the whole of the session, so they are its rows and not old words: the
//! Thread does not say, after a few seconds, that the agent is reading what was done on its screen, when nothing was done there. Where a line was sent, the words are older than the
//! session and are marked as old words (`Terminal::show_old_words`), as they always were.

use super::*;
use crate::chat::{Item, PreviewRow};
use crate::sessions::{self, Product};
use crate::switch_timeline::Stage;

thread_local! {
    /// What was said last in each Thread whose pane went to the agent's own screen, for the Thread that comes back to take, and whether those words are the whole of the session
    /// (`words_are_whole`). A window is one thread, so this is one list for each app, with every window and every computer in it (`Left` says whose each entry is); an entry goes when it
    /// is taken, and only the last few are kept.
    static LEFT: std::cell::RefCell<Vec<Left>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many Threads leave their words at the most: one for each that went to its agent's own screen and has not come back.
const LEFT_AT_MOST: usize = 8;

/// What one Thread left when its pane went to the agent's own screen.
struct Left {
    /// The computer whose Thread it was (`""` for this Mac): a session's id means nothing on another computer, and a pane's number is only the one that its own computer gave it.
    machine: String,
    session: String,
    /// The pane that the Thread has been in since it left: the screen that took its place, and the Thread that takes the place of that screen (`hand_on`). Two Threads in one session
    /// (two windows, or a stand-in that hands out one id twice) each have words of their own, and the tail of one is not the other's.
    pane: PaneId,
    words: Vec<PreviewRow>,
    whole: bool,
}

impl Left {
    fn is_of(&self, machine: &str, session: &str, pane: PaneId) -> bool {
        self.machine == machine && self.session == session && self.pane == pane
    }
}

/// Keeps what was said last in the Thread that is in `pane`, in `session` (or lets go of what an earlier trip of that Thread kept, when there is none). What another Thread of the same
/// session left is that Thread's own, and is not touched.
pub(super) fn keep_words(machine: &str, session: &str, pane: PaneId, words: Vec<PreviewRow>) {
    LEFT.with(|left| {
        let mut left = left.borrow_mut();
        left.retain(|kept| !(kept.machine == machine && kept.pane == pane));
        if !words.is_empty() {
            if left.len() == LEFT_AT_MOST {
                left.remove(0);
            }
            left.push(Left { machine: machine.to_string(), session: session.to_string(), pane, words, whole: false });
        }
    });
}

/// The pane `from` was let go of for `to` (the agent was switched to its other form, or back): what its Thread left goes on with the pane, as the words in its field do
/// (`ChatView::carry_draft`). The pane that takes the place has a number of its own, and what the Thread comes back to look for is under the number that it has.
pub(super) fn hand_on(machine: &str, from: PaneId, to: PaneId) {
    LEFT.with(|left| {
        for kept in left.borrow_mut().iter_mut().filter(|kept| kept.machine == machine && kept.pane == from) {
            kept.pane = to;
        }
    });
}

/// The words that the Thread in `pane` left are the whole of what its session holds: nothing was sent into the agent while its screen was up, so what the Thread said is all that was
/// said, and the agent's replay adds only what the agent did by itself. A Thread that kept nothing is left as it is. So are words that another Thread (or an earlier trip whose screen
/// was closed) left in the same session: that nothing was sent on THIS screen says nothing of them.
pub(super) fn words_are_whole(machine: &str, session: &str, pane: PaneId) {
    LEFT.with(|left| {
        if let Some(entry) = left.borrow_mut().iter_mut().find(|kept| kept.is_of(machine, session, pane)) {
            entry.whole = true;
        }
    });
}

/// What was kept for the Thread in `pane`, in `session`, once: it is gone after it is taken. A Thread that kept nothing of its own (one that was opened from the list of sessions, or after a
/// window was made again) takes the latest of what its session was left with on that computer, which is as much its history as any Thread's of that session. With the words, whether they are the
/// whole of the session (`words_are_whole`).
pub(super) fn take_kept(machine: &str, session: &str, pane: PaneId) -> Option<(Vec<PreviewRow>, bool)> {
    LEFT.with(|left| {
        let mut left = left.borrow_mut();
        let at = left
            .iter()
            .position(|kept| kept.is_of(machine, session, pane))
            .or_else(|| left.iter().rposition(|kept| kept.machine == machine && kept.session == session))?;
        let kept = left.remove(at);
        Some((kept.words, kept.whole))
    })
}

/// What was kept for the Thread in `pane`, in `session`, once, as the tests of the list ask for it: the words alone.
#[cfg(all(test, feature = "offscreen"))]
pub(super) fn take_words(machine: &str, session: &str, pane: PaneId) -> Option<Vec<PreviewRow>> {
    take_kept(machine, session, pane).map(|(words, _)| words)
}

/// Shows the words that a Thread left as the rows of the preview: as they are where they are the whole session, and as old words where the screen has moved the session on.
fn show_left(terminal: &mut Terminal, (words, whole): (Vec<PreviewRow>, bool), cx: &mut Context<Terminal>) {
    if whole {
        terminal.show_preview(words, cx);
    } else {
        terminal.show_old_words(words, cx);
    }
}

/// The words of a Thread as the rows of a preview: what the person asked and what the agent said, as text and nothing else, the last exchanges of
/// them and cut as a file's are (`sessions::tail::last_of`). They have no time: the window never puts the moment that it read them in its place.
/// A message that still waits for the turn before it to end (`queued`) was not said to the agent yet, and is no part of its session.
pub(super) fn words_of(items: &[Item]) -> Vec<PreviewRow> {
    let rows = items
        .iter()
        .filter_map(|item| match item {
            // A prompt that another agent sent has its mark in front of its words (`control::tagged`): the preview says the words, and the head over the real row says who sent them.
            Item::User { text, queued: false, .. } => {
                let words = crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words).trim();
                (!words.is_empty()).then(|| PreviewRow { user: true, text: words.to_string(), at: None })
            }
            Item::Said(text) if !text.trim().is_empty() => Some(PreviewRow { user: false, text: text.trim().to_string(), at: None }),
            _ => None,
        })
        .collect();
    sessions::tail::last_of(rows, sessions::tail::EXCHANGES)
}

impl Workspace {
    /// The pane `id`, which was just started with the line of a Thread, is a Thread. It runs after the code that made the pane has said all it
    /// is to say of it (the session it goes back to, what it carries from the pane it replaces), and before the first frame.
    pub(super) fn thread_at_once(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        let local = self.machine.is_none();
        let machine = self.machine.clone().unwrap_or_default();
        let (made, preview, kept) = pane.terminal.update(cx, |terminal, cx| {
            let made = terminal.begin_thread_view(cx);
            let preview = if made && local { preview_source(terminal) } else { None };
            // What this Thread left when its pane went to the agent's own screen (else what its session was left with on this computer): taken in any case, so that
            // none is left to be taken by a Thread that is not this one. It is shown now where there is no record to read, and where there is one it waits for the
            // read, to be shown if the read finds nothing.
            let left = if made { terminal.thread_goes_back_to().and_then(|session| take_kept(&machine, &session, id)) } else { None };
            let kept = match (&preview, left) {
                (Some((product, _, _)), left) => {
                    terminal.expect_preview();
                    // The four agents whose files are read are as they were: a file that says nothing shows nothing. Only a record that the card reads has the words to fall back to.
                    left.filter(|_| sessions::tail::card_reads(*product))
                }
                (None, Some(words)) => {
                    show_left(terminal, words, cx);
                    None
                }
                (None, None) => None,
            };
            (made, preview, kept)
        });
        if !made {
            return;
        }
        // The card of a switch to a Thread is there to keep a bare shell from being seen, and there is none: the Thread is what the pane shows.
        if let Some(held) = self.panes.get_mut(&id).and_then(|pane| pane.switching.as_mut())
            && held.to == Form::Chat
        {
            held.cardless = true;
        }
        let Some((product, cwd, session)) = preview else {
            return;
        };
        let read = cx.background_executor().spawn(async move { sessions::tail::preview_here(product, &cwd, &session) });
        cx.spawn(async move |this, cx| {
            let rows = read.await;
            let _ = this.update(cx, |this, cx| {
                // What the agent's own record says is what was said. Where it says nothing (no database, a shape that was not seen, no `sqlite3`, a session that
                // it does not hold) the Thread shows the words that it left, as one of an agent that has no record does.
                let from_record = !rows.is_empty();
                let counted = rows.len();
                let shown = this.panes.get(&id).is_some_and(|pane| {
                    pane.terminal.update(cx, |terminal, cx| {
                        if from_record {
                            terminal.show_preview(rows, cx);
                        } else {
                            show_left(terminal, kept.unwrap_or_default(), cx);
                        }
                        terminal.chat().is_some_and(|log| log.previewing())
                    })
                });
                if from_record && shown {
                    Workspace::mark_start(id, Stage::TailShown);
                    crate::start_log::note("thread_rows", counted);
                }
            });
        })
        .detach();
        // A read that takes longer than the hold lets the wait of the Thread be drawn when the hold is over: nothing else asks for a frame then.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(crate::terminal::PREVIEW_HOLD).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(pane) = this.panes.get(&id) {
                    pane.terminal.update(cx, |_, cx| cx.notify());
                }
            });
        })
        .detach();
    }
}

/// What the file of the session that a Thread goes back to is read by: the agent (when Cursio reads its files), the folder it works in, and the session.
fn preview_source(terminal: &Terminal) -> Option<(Product, PathBuf, String)> {
    let session = terminal.thread_goes_back_to()?;
    let command = terminal.chat_command()?;
    let who = crate::chat_states::who_of_command(command).unwrap_or_default();
    let words: Vec<String> = crate::agents::acp_command_of(command)?.split_whitespace().map(str::to_string).collect();
    let product = crate::accounts::product_for_command(&words, &who).filter(|product| sessions::tail::has_preview(*product))?;
    Some((product, terminal.cwd.clone()?, session))
}
