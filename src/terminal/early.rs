//! A Thread that is shown before the program that tells it has said a word: the pane's half of `Workspace::thread_at_once`.

use super::*;
use std::path::Path;

/// Whether a Thread that a layout brought back is asked for its rows now: it waits to be (`waiting`), the server has told the key of its conversation (`key_told`: the pane runs a Thread
/// and it is not over), a program and not the shell is in front, and the window has no word of the program yet (`spoke`: a conversation of the pane, or a word of the program heard).
pub(super) fn asks_again_now(waiting: bool, key_told: bool, process: Option<&str>, spoke: bool) -> bool {
    waiting && key_told && !spoke && process.is_some_and(|process| !is_shell(process))
}

impl Terminal {
    /// The layout says that this pane was a Thread whose program had spoken: it is asked to say all of it again as soon as the server tells that its conversation is on, and not by its
    /// first word. That is its next beat, a second apart, three once it has rested for a minute and five while it sleeps (`acp::engine`), so a window that came back to Threads that
    /// had rested showed each one's own screen for up to that long before its Thread (a window that is made on a pane that it started has no use for it: it hears the program from the start).
    pub fn expect_thread_again(&mut self) {
        self.asks_when_told = true;
    }

    /// The server's word about the pane has come (`apply_info`): a Thread that waits to be asked is asked now, with what a late window answers the first word of a program with
    /// (`hear_chat`, `Next::Ask`): the program says it all again from its first row, and what comes before that is not taken.
    pub(super) fn ask_thread_again_if_told(&mut self) {
        let spoke = self.chat.is_some() || self.heard_chat;
        // The program spoke by itself first, or the pane keeps its own screen: there is nothing to ask for.
        if spoke || self.tsp {
            self.asks_when_told = false;
            return;
        }
        if !asks_again_now(self.asks_when_told, self.sink.knows_chat_key(), self.process.as_deref(), spoke) || !self.chat_hearing.ask_now() {
            return;
        }
        self.asks_when_told = false;
        self.heard_chat = true;
        self.starting_record = None;
        self.write(chat::input_command(&chat::Input::Resend).into_bytes());
        crate::start_log::note("thread_asked", self.id);
    }

    /// The Thread of a pane that was started with the line of one, shown from the pane's first frame: what the program's own first `Hello`
    /// says (who it is with as the line names it, and the folder) with no agent ready. The pane is a Thread, with a field to write in and the
    /// words of the wait, and not a bare shell for as long as the shell takes to start, with the line that is typed into it echoed across the
    /// screen. It is no word of the program's: it is not heard (`heard_chat` stays false), and the session it goes back to is left for the
    /// program to say, because a Thread that is asked for a session and ends before its first word is told as one that stopped, not as one
    /// that did not open (`chat_states::did_not_open`), as it always was. The program's own `Hello` says the same and takes its place. The shell
    /// is asked for at once (`launch`), because the screen of a Thread is never drawn to be measured. Whether the Thread was made here: not for
    /// a pane that has heard its program, one that was not started with the line of a Thread, or one that keeps its own screen (`tsp`).
    pub fn begin_thread_view(&mut self, cx: &mut Context<Self>) -> bool {
        if self.chat.is_some() || self.heard_chat || self.tsp {
            return false;
        }
        let Some(command) = self.chat_command.clone() else {
            return false;
        };
        let who = crate::chat_states::who_of_command(&command)
            .or_else(|| {
                let program = crate::agents::acp_command_of(&command)?.split_whitespace().next()?;
                Some(crate::os_paths::last_part(program).to_string())
            })
            .unwrap_or_default();
        let hello = chat::Event::Hello { who, cwd: tidy_folder(self.cwd.as_deref()), ready: false, session: None };
        let mut log = self.across.make_log(self.pending_seam.take());
        log.apply(hello);
        self.chat = Some(log);
        // A pane that was a Terminal for an hour and becomes a Thread starts now: the quiet of a start is counted from here.
        self.start_began = crate::widgets::now();
        self.slow_shell = false;
        self.awaiting = None;
        self.launch();
        cx.emit(TerminalEvent::Chat);
        cx.notify();
        true
    }

    /// A Thread whose program ended before it said a word, in a pane that the server kept while the window was away: the layout says the pane was a Thread that nobody spoke in, and the
    /// shell is in front, so the program is gone, and with it the words that would have told the conversation. The pane would stand as its own screen with the program's last lines,
    /// and the band that names the reason (a folder that is gone) would never be reached. It is made the Thread that ended, as one that ends in front of the window is (`thread_ended`),
    /// with the folder it was asked to start in (`asked_in`) so that the band can say that the folder is gone. `command` is the line that began it. Nothing for a pane that has a
    /// Thread already, has heard its program, or has ended its Thread.
    pub fn ended_before_it_spoke(&mut self, command: &str, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.chat.is_some() || self.heard_chat || self.ended.is_some() || self.tsp {
            return;
        }
        let Some(line) = crate::agents::fresh_chat_command(command) else {
            return;
        };
        self.chat_command = Some(line);
        // The layout that the window writes next keeps the Thread by the line that began it.
        self.initial_command.get_or_insert_with(|| command.to_string());
        self.asked_in = folder;
        self.thread_ended(None, cx);
    }

    /// The session that the line this pane was started with goes back to: what the pane was told it resumes, or else what the line says
    /// (`--resume ID`).
    pub fn thread_goes_back_to(&self) -> Option<String> {
        let asked = self.resumed_from.clone().or_else(|| self.initial_command.as_deref().and_then(session_of_line))?;
        (!self.thread_identity.announced || self.session() == Some(asked.as_str())).then_some(asked)
    }

    /// Whether this is a Thread that the program has not yet told (`begin_thread_view`) and whose line goes back to a session: it waits for
    /// that session from its first frame, as a pane that was told that it resumes one (`resumes`) does, and not only once the program's own
    /// `Hello` carries the session. Without it a Thread with nothing in it stands its field in the middle for the moments before that word and
    /// sends it down to the foot after them.
    pub fn waits_for_a_session_unheard(&self) -> bool {
        self.chat.is_some() && !self.heard_chat && self.thread_goes_back_to().is_some()
    }

    /// The rows of a preview of the session that the Thread goes back to, read from the agent's own file by the window while the shell starts
    /// (`ChatLog::preview_with` takes them as the first rows of a Thread that has nothing yet; the preview that the program tells after is no
    /// second one, and the replay takes their place as it does for that one).
    pub fn show_preview(&mut self, rows: Vec<chat::PreviewRow>, cx: &mut Context<Self>) {
        // The read is over, with rows or without: what the Thread says of its wait is no longer held back.
        self.preview_wait = None;
        if rows.is_empty() {
            cx.notify();
            return;
        }
        let Some(log) = self.chat.as_mut() else {
            return;
        };
        log.apply(chat::Event::Preview { rows });
        cx.notify();
    }

    /// The words that the Thread of this session said before its pane went to the agent's own screen, shown as the rows of the preview where the agent's record has no rows to
    /// give (`ChatLog::mark_preview_old`): the same as `show_preview`, and marked as old words where they are what stands, so that the Thread says that the agent is reading what
    /// was done on its screen. A preview that stood already (the agent's own, told while the window waited) is left as it was.
    pub fn show_old_words(&mut self, rows: Vec<chat::PreviewRow>, cx: &mut Context<Self>) {
        let stood = self.chat.as_ref().is_some_and(|log| log.previewing());
        self.show_preview(rows, cx);
        if !stood && let Some(log) = self.chat.as_mut() {
            log.mark_preview_old();
        }
    }

    /// The window has begun to read the rows of the preview. Until it has them (or, at the most, `PREVIEW_HOLD`) the Thread does not draw the
    /// card of its wait: the rows are there in a few tens of milliseconds, and a card that goes in two frames is a flash.
    pub fn expect_preview(&mut self) {
        self.preview_wait = Some(crate::widgets::now());
    }

    /// Whether the rows of the preview are being read and it is early enough to wait for them (`expect_preview`, `PREVIEW_HOLD`).
    pub fn preview_pending(&self) -> bool {
        self.preview_wait.is_some_and(|since| crate::widgets::now().saturating_duration_since(since) < PREVIEW_HOLD)
    }

    /// The notes of the server say that the shell which starts the agent was slow to start (`switch_timeline::shell_was_slow`): the line is typed to it when the
    /// wait for it is over and read when it has got through its startup files, so the agent starts late whatever it does. The card of the start says so
    /// (`cards::SLOW_SHELL`) until the agent is up.
    pub fn set_slow_shell(&mut self, cx: &mut Context<Self>) {
        if !self.slow_shell {
            self.slow_shell = true;
            cx.notify();
        }
    }

    /// Whether the shell that starts the agent of this pane was slow (`set_slow_shell`), for the start that is going on.
    pub fn slow_shell(&self) -> bool {
        self.slow_shell
    }

    /// How long the link to the session server has been picked up again, on the clock that the window's waits are counted on: none while it is up. The Thread says it as a count beside
    /// `Reconnecting`, and offers `Reconnect now` once it is old (`wait_ladder`).
    pub fn reconnecting_for(&self) -> Option<std::time::Duration> {
        self.reconnecting.then(|| self.reconnect_began.map_or(std::time::Duration::ZERO, |began| crate::widgets::now().saturating_duration_since(began)))
    }

    /// What the start of the agent waits for now (`awaiting`), as the window read it from the notes of the pane: the line of the start names it once its count has begun
    /// (`chat_ui::cards::awaiting_words`). A change draws the line again, and a look that finds the same stage changes nothing.
    pub fn set_awaiting(&mut self, awaiting: Option<crate::switch_timeline::Awaiting>, cx: &mut Context<Self>) {
        if self.awaiting != awaiting {
            self.awaiting = awaiting;
            cx.notify();
        }
    }

    /// What the start waits for, when the window has read it (`set_awaiting`).
    pub fn awaiting(&self) -> Option<crate::switch_timeline::Awaiting> {
        self.awaiting
    }

    /// Whether the program that a press of `Stop waiting` is told to is up: it has said a word (`program_spoke`), which is how a Computer far away is known, whose notes are not here, or the notes of this
    /// computer say that the shell has started it (`awaiting`). A start that waits for the shell has neither, and a press would be typed into the shell.
    pub fn program_is_up(&self) -> bool {
        program_is_up(self.heard_chat, self.awaiting)
    }

    /// A pane whose program has said no word yet, for the tests of what a start says before the program is up: a Thread that a test tells by hand has heard it (`heard_chat`).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn program_not_heard(&mut self) {
        self.heard_chat = false;
    }

    /// How long ago the start of the agent began, on the clock that the window's waits are counted on (`start_began`): the age of the start of a Thread whose
    /// agent is not up yet (`live_line::START_AFTER` and `quiet_start::LOADING_AFTER` are counted on it). The pane is the start: a Thread is shown from its first frame (`begin_thread_view`) and asks
    /// for its agent at once, so the age does not depend on whether anything has drawn the Thread (a tab in the background is as old as it is).
    pub fn start_age(&self) -> std::time::Duration {
        // Nothing starts while the agent is asked which conversation the screen was in: the pane is held, it says that it looks (`finding_the_conversation`), and the start
        // is counted from the moment it is let go (`finish_switch_lookup`), so that it never says that the agent is starting for seconds that were spent asking.
        if self.finding_the_conversation() {
            return std::time::Duration::ZERO;
        }
        crate::widgets::now().saturating_duration_since(self.start_began)
    }
}

/// `Terminal::program_is_up` for the two facts that it is told by: the program has said a word, and what the notes of this computer say that the start waits for.
fn program_is_up(spoke: bool, awaiting: Option<crate::switch_timeline::Awaiting>) -> bool {
    use crate::switch_timeline::Awaiting;
    spoke || awaiting.is_some_and(|stage| stage != Awaiting::Shell)
}

/// How long the card of the wait of a Thread is held back for the rows of its preview. Longer than a read takes on a session of a normal size,
/// shorter than a person waits before they wonder.
pub const PREVIEW_HOLD: std::time::Duration = std::time::Duration::from_millis(200);

/// The folder as the program's own first `Hello` says it: the home folder as `~`.
fn tidy_folder(cwd: Option<&Path>) -> String {
    let Some(cwd) = cwd else {
        return String::new();
    };
    match crate::os_paths::home_var().and_then(|home| cwd.strip_prefix(&home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => crate::os_paths::tilde_form(rest),
        None => cwd.to_string_lossy().into_owned(),
    }
}

/// The session that a line which starts a Thread goes back to: the word after `--resume`, before the first ` -- ` (Cursio's own words are
/// there, and the agent's after it).
fn session_of_line(line: &str) -> Option<String> {
    let line = line.trim();
    crate::agents::acp_command_of(line)?;
    let head = &line[..line.find(" -- ")?];
    let after = head.split_once(" --resume ")?.1.trim_start();
    let word = match after.chars().next()? {
        quote @ ('"' | '\'') => after[1..].split(quote).next()?,
        _ => after.split_whitespace().next()?,
    };
    (!word.is_empty()).then(|| word.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_that_a_line_goes_back_to_is_the_word_after_resume_in_cursios_own_words_only() {
        assert_eq!(session_of_line("cursio acp --name omp --resume s-1 -- omp acp"), Some("s-1".to_string()));
        assert_eq!(session_of_line("\"$CURSIO_BIN\" acp --name \"omp\" --resume \"a b\" -- omp acp"), Some("a b".to_string()));
        assert_eq!(session_of_line("cursio acp --name omp -- omp acp"), None);
        assert_eq!(session_of_line("cursio acp --name omp -- omp acp --resume agents-own"), None, "after the `--` the words are the agent's");
        assert_eq!(session_of_line("omp --resume s-1"), None, "no Thread");
    }

    /// Where a press of `Stop waiting` is heard: the program has spoken, or this computer's notes say the shell started it. The shell stage and what is not known are the two where it would be typed into the shell.
    #[test]
    fn the_program_is_up_when_it_has_spoken_or_the_notes_say_the_shell_started_it_and_in_no_other_case() {
        use crate::switch_timeline::Awaiting;
        for awaiting in [None, Some(Awaiting::Shell), Some(Awaiting::Agent), Some(Awaiting::Session), Some(Awaiting::Replay)] {
            assert!(program_is_up(true, awaiting), "{awaiting:?}: a program that has said a word is up, whatever the notes say, and a Computer far away has no notes here");
            let started = matches!(awaiting, Some(Awaiting::Agent | Awaiting::Session | Awaiting::Replay));
            assert_eq!(program_is_up(false, awaiting), started, "{awaiting:?}");
        }
    }

    #[test]
    fn the_folder_is_said_as_the_program_says_it() {
        assert_eq!(tidy_folder(None), "");
        assert_eq!(tidy_folder(Some(Path::new("/nowhere/at/all"))), "/nowhere/at/all");
    }
}
