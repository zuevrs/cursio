//! What a Thread keeps of itself when it goes on with another agent, on the window's side of one pane (`fix176_thread_across_agents`: t1 the one
//! title, t2 a name is not an answer, t4 the rows that stand above the agent's own session, t8 the folder).
//!
//! A switch of agent makes a new pane with a new program, and everything that the pane's own conversation knew was in the old one. The pieces that
//! must outlive the switch (and a trip to the agent's own screen and back, and a window that is opened again) are kept here, in one struct, so that
//! the lines that `terminal.rs` has for them are calls: `Across` is the state, and the methods are of `Terminal` because they touch its fields.

use super::*;
use crate::chat::{Item, Setting};
use crate::handoff;
use crate::handoff::back::Visits;

/// The Thread's one title (t1). A Thread that went on with another agent has the title it had, or the first one that is a title, and no agent
/// after it names the session again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Title {
    /// No title is kept: what the program says is the title, as it is for a Thread that never went on.
    #[default]
    Free,
    /// This is the title, whatever the program says next.
    Kept(String),
}

/// The rows above a Thread's session, each with the agent that said it, the pointer that waits for the person's first words, and the sessions whose talk the rows carry
/// (`Terminal::held_above`).
pub type HeldAbove = (Vec<(Item, String)>, Option<String>, Vec<String>);

/// What the window keeps of a Thread that went on with another agent.
#[derive(Default)]
pub(super) struct Across {
    /// The rows above the agent's own session, each with the agent that said it (`chat_kept`): what the switch put (`Terminal::chat_put_by`, and the
    /// note of the switch) or what the file of the session gave back. They are put again where the session is told from its beginning.
    pub(super) above: Vec<(Item, String)>,
    /// The sessions whose whole talk `above` carries, the oldest first: the ones this Thread was continued from (`carries_sessions`, `chat_kept::Kept::carried`). The lists of earlier
    /// sessions leave them out while the pane is open (`Terminal::carried_sessions`), as the tab has what was said in them, and offer them again when it is closed.
    carried: Vec<String>,
    /// The file of the session that `load_above` read has no word of the sessions the Thread carries (a build before this wrote it), and the Thread's own first message has not been
    /// heard yet: that message is the pointer to the brief of the switch that made the Thread, and the brief says the last session it went on from (`carried_by_first_message`).
    pub(super) carried_unknown: bool,
    /// The stays of the agents that were in this Thread, each as it left (`handoff::back`): what a switch back to one of them is made from. Filed with `above`.
    visits: Visits,
    /// The session of an agent that this pane was begun in again (`Terminal::goes_back_to`): that session holds its own talk, which `above` carries as well, so no file is made of `above` for it
    /// (it would tell that talk twice to whoever opens the session from a list), and the file that the session already has is its own and is left as it is.
    back_to: Option<String>,
    /// The session whose file holds `above` (a file is written once for each session, and again when the title is settled).
    filed: Option<String>,
    /// The session that `load_above` looked for a file of last, so that it is not looked for twice.
    looked_for: Option<String>,
    /// The Thread went on with another agent (or was restarted from its rows): the new agent's naming of the pointer is no title (`takes_title`).
    switched: bool,
    title: Title,
    /// A name that the agent that went on said before the person had said a word to it: the name of a session that is older than the switch. It is let go of then, and
    /// let go of again when it is told after the person has spoken (`takes_title`), so that the tab does not go from the name it wears to an old one; the agent's own
    /// naming of its first reply is the title. It is filed with the rows above the session (`chat_kept`, `build258`), because a window that is opened again is told the
    /// session from its beginning, its rows first and the same name after them, and a window that did not know it took the name for a rename of the Thread.
    stale: Option<String>,
    /// The words that go first in the person's next message where the switch did not say the pointer to the brief at once (t7, `handoff::quiet_prelude`):
    /// the card of the pointer is in the Thread already, and the words wait here until the echo of that message comes (`pointer_said`).
    pointer: Option<String>,
    /// The field of the Thread has the words of `pointer` already (the switch gave them to it, or a field that was made after a trip to the agent's screen
    /// or a restart took them from here: `pointer_for_a_new_field`), so that a second message sent before the echo comes does not carry them again.
    pointer_in_field: bool,
    /// What the person asked in the agent's own screen, where the pane has no Thread to say it: the words that the agent's hooks gave for the turn
    /// that is at work (`note_asked`, `fix179` t3). Nothing until a turn has begun here.
    asked: Option<String>,
    /// The window's own notes as the file of their session holds them now (`chat::kept_notes`, `b987`): the session and the notes, so that notes that are the same again
    /// are no new write, and the file of a Thread whose last note was taken back is the one that this pane made.
    notes_filed: Option<(String, chat::kept_notes::Notes)>,
    /// The notes that the file of a session gave before the Thread's log was there to take them (`load_notes`): the log that is made next waits for them.
    notes_waiting: Option<(String, chat::kept_notes::Notes)>,
    /// A program that is no shell has been told of the pane (`hears_program`): the line that the pane was made with has run, so a shell that is in front
    /// again is a person's (`own_line_is_next`, t8).
    program_heard: bool,
    /// What the person had picked in the Thread that this pane took the place of (or that the Thread of this pane took the place of a screen with): the agent
    /// they were picked in, and the options as they stood (`carries_picks`, `build176_switch_keeps_the_picks`).
    picks: Option<(String, Vec<Setting>)>,
    /// The options that the person changed in this Thread themselves, by the id the agent gives them (`picked_by_hand`): what the window carries into a Thread from the
    /// one before it (`fork_carry`) leaves these alone from then on, or it would ask the old value over the person's own.
    by_hand: Vec<String>,
    /// The access of this Thread that the person was told a new session cannot be given on this window's word (`Workspace::may_go_on_from`): the same access asked about again is the person's word to go
    /// on, and another one is told once more. Kept in memory only, with the pane.
    access_told: Option<String>,
    /// What the head and the tab of the pane that this one took the place of said when the form of the session was switched (`wears`, build225 item 3):
    /// the session goes on wearing it, whichever form it is in, until a title comes that is a name (`worn_name`).
    worn: Option<String>,
}

impl Across {
    /// The rows are put in a log that is made new, with each agent that said them, and the window's own notes that a file of the session gave wait in it.
    pub(super) fn make_log(&mut self, seam: Option<String>) -> ChatLog {
        let mut log = ChatLog { seam, ..ChatLog::default() };
        for (item, by) in &self.above {
            log.put_by(item.clone(), by);
        }
        if let Some((session, notes)) = self.notes_waiting.take() {
            log.wait_for_notes(&session, notes);
        }
        log
    }
}

/// The words of a message of the person's side of the conversation (what the person said, and the pointer, which is said as theirs).
fn user_text(item: &Item) -> Option<&str> {
    match item {
        Item::User { text, .. } => Some(text.as_str()),
        _ => None,
    }
}

impl Terminal {
    // ---- build225 item 3: one name through both forms -----------------------------------------------------------------------------

    /// The pane took the place of the other form of the same session (the Thread of an agent's screen, or the screen of a Thread), which its head and
    /// its tab called `name`: the session wears that name in this form too. What the program says of itself in a form is mostly what every session says
    /// (`π > zuevrs`, `✳ Claude Code`, the agent's own name for a Thread), so a name that changed at each press was only the shape of the form.
    pub fn wears(&mut self, name: String) {
        self.across.worn = Some(name.trim().to_string()).filter(|name| !name.is_empty());
    }

    /// The name that the pane wears through a switch of its form, if it wears one (what a layout keeps of it: `SavedAgent::worn`).
    pub fn worn(&self) -> Option<&str> {
        self.across.worn.as_deref()
    }

    /// The name that the pane wears through a switch of its form, if it still does: while it holds an agent (a program that is no shell, or a
    /// conversation) and the title that the program or the agent says now is none, or is only what an agent says of every session
    /// (`tabs::is_default_title`). A title that is a name takes the place of it, and a shell that is in front again is its own program's word.
    pub(super) fn worn_name(&self, title: Option<&str>, folder: Option<&str>, agent_here: bool) -> Option<&str> {
        let worn = self.across.worn.as_deref()?;
        (agent_here && title.is_none_or(|title| crate::tabs::is_default_title(title, folder))).then_some(worn)
    }

    /// A title that is a name has been taken (`title`): it is the name that the pane wears from then on, so a title that goes away, or goes back to what every
    /// session says, leaves the name that the person last saw. Not where the program's titles are not looked at (`tab_title = generated`).
    pub(super) fn settle_worn(&mut self) {
        if self.across.worn.is_none() || !matches!(self.tab_title, crate::config::TabTitle::Shell) {
            return;
        }
        let folder = self.folder();
        if let Some(title) = self.title.as_deref().filter(|title| !crate::tabs::is_default_title(title, folder.as_deref())) {
            self.across.worn = Some(title.to_string());
        }
    }

    // ---- t1: one title ------------------------------------------------------------------------------------------------------------

    /// The Thread is in a new pane after a switch, and carries the title it had (none when it had none). Everything that the new agent names the
    /// session after is then no title: the head, the tab, the rail and the notices say what they said (`takes_title`).
    pub fn carries_title(&mut self, title: Option<String>) {
        self.across.switched = true;
        if let Some(title) = title.map(|title| title.trim().to_string()).filter(|title| !title.is_empty()) {
            self.title = Some(title.clone());
            self.across.title = Title::Kept(title);
        }
    }

    /// The Thread has a title that it carries (the one it had when it went on, or the first one that is a title): what an agent keeps for its own session
    /// is not the Thread's, so the title that the agent says is neither written down nor put back (`keep_thread_title`, `fix179` t2). The file of the switch
    /// (`save_above`) holds the carried title, and `load_above` gives it back.
    pub(super) fn carries_a_title(&self) -> bool {
        matches!(self.across.title, Title::Kept(_))
    }

    /// Whether the program's word for the title is taken (`None` is a title taken away). A Thread that went on keeps the title it has; one that had
    /// none takes the first title that is one: what the new agent names the session after the pointer alone is not (it says `Continue Claude Code
    /// handoff`), nor is anything that comes before the person has said a word of their own to it.
    pub(super) fn takes_title(&mut self, said: Option<&str>) -> bool {
        if let Title::Kept(_) = self.across.title {
            return false;
        }
        if !self.across.switched {
            return true;
        }
        let Some(said) = said else {
            return true;
        };
        // A name that was said before the person spoke to this agent is a name of an older session and stays one: told again after the person has spoken, it renames
        // nothing (the tab would go from the name it wears to that one), and the agent's own first reply is what titles the Thread.
        if self.across.stale.as_deref() == Some(said.trim()) {
            return false;
        }
        if !self.person_spoke_here() {
            if !crate::thread_title::of_a_pointer(said) && !self.cuts_the_pointer(said) {
                let stale = Some(said.trim().to_string()).filter(|said| !said.is_empty());
                if stale != self.across.stale {
                    self.across.stale = stale;
                    self.save_above();
                }
            }
            return false;
        }
        if crate::thread_title::of_a_pointer(said) || self.cuts_the_pointer(said) {
            return false;
        }
        self.across.title = Title::Kept(said.to_string());
        self.save_above();
        true
    }

    /// Whether `title` is a cut of a pointer that a switch of this Thread made (`handoff::is_cut_of_a_pointer`, b715): an agent that names a session after
    /// its first message takes the first letters of it, and the first message of a Thread that went on is the pointer, alone or with the person's first
    /// words after it. The pointers are the messages that `handoff::carried_from` reads as one among the rows above the session, the words that wait for
    /// the person's first message and the Thread's own messages; a message of the person's that merely begins with the same words is none of them.
    pub(super) fn cuts_the_pointer(&self, title: &str) -> bool {
        let said = self.chat().into_iter().flat_map(|log| log.items.iter());
        let items = self.across.above.iter().map(|(item, _)| item).chain(said);
        let waiting = self.across.pointer.as_deref().and_then(handoff::pointer_of_prelude);
        handoff::is_cut_of_a_pointer(title, items.filter_map(user_text).chain(waiting))
    }

    /// The person said something of their own in this Thread since the switch: a message that is not the pointer.
    fn person_spoke_here(&self) -> bool {
        let Some(log) = self.chat() else { return false };
        log.items
            .iter()
            .rev()
            .take_while(|item| !matches!(item, Item::Note { text, bad: false } if handoff::is_seam(text)))
            .any(|item| matches!(item, Item::User { text, queued: false, .. } if handoff::carried_from(text).is_none()))
    }

    // ---- t2: a name is not an answer ----------------------------------------------------------------------------------------------

    /// The status of the pane with the naming of the session taken out of the words that stand for the answer: an agent that names its session
    /// leaves `{"title":"..."}` as the last words that it said (Codex does it after every first message), and the head's grey line says them. The
    /// line is dropped, and the head says what it says without it. A person who asked for such an object (words of theirs that speak of a title)
    /// has it shown, unless it is the very title that the pane has (the naming's own turn is told what to say and speaks of a title too).
    pub(super) fn unnamed(&self, status: Option<PaneStatus>) -> Option<PaneStatus> {
        let mut status = status?;
        let Some(said) = status.message.as_deref() else {
            return Some(status);
        };
        let asked = self.last_asked();
        let known: Vec<&str> = [self.title.as_deref(), self.chat().and_then(|log| log.title.as_deref())].into_iter().flatten().collect();
        if crate::thread_title::is_naming(said, &asked, &known) {
            status.message = None;
        }
        Some(status)
    }

    /// What the person last asked of the agent: what decides whether an object with a `title` in it is the answer to it. In a Thread it is the last
    /// message that the person sent; in the agent's own screen the window has no message to read, and it is what the hooks said the turn at work was
    /// asked (`note_asked`).
    fn last_asked(&self) -> String {
        let Some(log) = self.chat() else {
            return self.across.asked.clone().unwrap_or_default();
        };
        log.items
            .iter()
            .rev()
            .find_map(|item| match item {
                // The pointer of a switch is the window's words and not the person's: what they asked is the message before it.
                Item::User { text, queued: false, .. } if handoff::carried_from(text).is_none() => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// A turn is at work in the agent's own screen: its prompt is what the person asked (`fix179` t3, b696). Only a status of an agent at work says it:
    /// the words of a status that is done are the last prompt that the server heard, which for the hidden turn that names the session is the naming's own
    /// (Codex's notify program tells it), and that one speaks of a title and an object as a request for one does. A pane that has heard no turn at work
    /// has nothing that was asked, and a bare title in its last words is the naming, as before.
    pub(super) fn note_asked(&mut self, status: Option<&PaneStatus>) {
        let Some(status) = status.filter(|status| status.state == AgentState::Working) else { return };
        if let Some(task) = status.task.as_deref() {
            self.across.asked = Some(task.to_string());
        }
    }

    // ---- t7: the pointer that waits for the person's first words -----------------------------------------------------------------

    /// The switch kept the pointer back (`workspace::quiet_switch`): `prelude` is what goes in front of the person's next message, and the card of the
    /// pointer is put in the Thread now, where the message that says it at once would have made it. Both are kept with the rows above the session.
    pub fn waits_with_pointer(&mut self, prelude: &str, cx: &mut Context<Self>) {
        let Some(pointer) = handoff::pointer_of_prelude(prelude) else { return };
        let card = Item::User { text: pointer.to_string(), queued: false, files: Vec::new() };
        self.across.pointer = Some(prelude.to_string());
        // The switch hands the same words to the new Thread's field (`replace_chat_in_pane`).
        self.across.pointer_in_field = true;
        self.chat_put(card.clone(), cx);
        self.keep_above(&card, "");
    }

    /// What goes in front of the person's next message, where the switch kept the pointer back: it waits until the echo of the message that carried it
    /// comes (`pointer_said`), whether it is in the field or only in the pane's record.
    pub fn pending_pointer(&self) -> Option<&str> {
        self.across.pointer.as_deref()
    }

    /// The pointer for a field that is made again (`>_` and back, a window that is opened again: the file of the session gave it back, `load_above`) and has
    /// none yet. It is given once: from then on the field has it, until the message that carries it is said.
    pub fn pointer_for_a_new_field(&mut self) -> Option<String> {
        if self.across.pointer_in_field {
            return None;
        }
        let pointer = self.pending_pointer()?.to_string();
        self.across.pointer_in_field = true;
        Some(pointer)
    }

    /// The message that carried the pointer was said (its echo came): nothing waits any more, and the file of the session says so.
    pub(super) fn pointer_said(&mut self) {
        self.across.pointer_in_field = false;
        if self.across.pointer.take().is_some() {
            self.save_above();
        }
    }

    // ---- t4: the rows above the session -------------------------------------------------------------------------------------------

    /// A row that the window put above the agent's own session (a row of the agent before, and the note of the switch): kept, to be put again
    /// where the session is told from its beginning, and filed with the session.
    pub(super) fn keep_above(&mut self, item: &Item, author: &str) {
        self.across.above.push((item.clone(), author.to_string()));
        self.across.switched = true;
    }

    // ---- the stays of the agents that were in the Thread (`handoff::back`) -----------------------------------------------------------

    /// The stays of the agents that were in this Thread, each as it left: what a switch back to one of them is made from.
    pub fn visits(&self) -> &Visits {
        &self.across.visits
    }

    /// The Thread carries the stays of the pane that it took the place of, with the one that pane's agent made as it left (`Workspace::replace_chat_in_pane`): they are filed with the rows
    /// above the session, so that a window that is opened again, and a trip to the agent's own screen and back, still know them.
    pub fn carries_visits(&mut self, visits: Visits) {
        if visits != self.across.visits {
            self.across.visits = visits;
            self.save_above();
        }
    }

    /// The agent was asked to open `session` again and did not: the stay is marked so that it is not asked again, and the record keeps the id all the same.
    pub fn refuses_visit(&mut self, agent: &str, session: &str) {
        self.across.visits.refuse(agent, session);
        self.save_above();
    }

    /// This pane was begun in `session`, which an agent that was in the Thread had: it holds its own talk, so the rows above are not filed under it (`file_above`).
    pub fn goes_back_to(&mut self, session: &str) {
        self.across.back_to = Some(session.to_string());
    }

    /// The rows above the session and the pointer that waits for the person's first words, for the pane that takes this one's place where the other form begins
    /// anew (`Workspace::switch_form_with`, `Back::New`): no file of the agent holds them and none of the window's is of a session yet, so they go with the pane.
    pub fn held_above(&self) -> Option<HeldAbove> {
        (!self.across.above.is_empty()).then(|| (self.across.above.clone(), self.across.pointer.clone(), self.across.carried.clone()))
    }

    /// What `held_above` gave: the Thread (or the screen that goes back to one) has the rows above its session, and they are put where the log is there and empty
    /// (a log that is made later takes them from `make_log`). They are filed with the session when it is told (`file_above`, at the `Hello`).
    pub fn holds_above(&mut self, (rows, pointer, carried): HeldAbove) {
        self.across.above = rows;
        self.across.pointer = pointer;
        self.across.carried = carried;
        self.across.switched = true;
        self.put_above_again();
    }

    /// The sessions whose whole talk the rows above this pane's session carry, the oldest first: the lists of earlier sessions leave them out while the pane is open.
    pub fn carried_sessions(&self) -> &[String] {
        &self.across.carried
    }

    /// The sessions that a pane which takes this one's place goes on from: the ones this pane carried, and the session it is in itself, whose talk the new pane has from now on.
    pub fn carried_if_replaced(&self) -> Vec<String> {
        let mut ids = self.across.carried.clone();
        if let Some(own) = self.session().map(str::trim).filter(|own| !own.is_empty()) {
            ids.push(own.to_string());
        }
        crate::chat_kept::clean_carried(&ids)
    }

    /// This Thread went on from `sessions` (`Workspace::replace_chat_in_pane`): they are kept with the rows above, so that a window that is opened again, and a pane that this one is
    /// let go of for, still know that the Thread has their talk. Filed with the session when it is told (`file_above`), or now when it is known.
    pub fn carries_sessions(&mut self, sessions: Vec<String>) {
        let sessions = crate::chat_kept::clean_carried(&sessions);
        if sessions != self.across.carried {
            self.across.carried = sessions;
            self.save_above();
        }
    }

    /// The Thread's own first message is heard (`Terminal::hears`), for a Thread whose file says nothing of the sessions it carries (`carried_unknown`): that message is the pointer to
    /// the brief of the switch that made the Thread, and the brief says the session the work came from. The pointers among the rows above name the hops before it; this is the last
    /// one, which no row above names. It is looked at once, whatever it says: what is said after it is the person's own words.
    pub(super) fn carried_by_first_message(&mut self, text: &str) {
        if !std::mem::take(&mut self.across.carried_unknown) {
            return;
        }
        let last = handoff::sessions_before([text], &crate::config::data_dir().join("handoffs"));
        if last.is_empty() {
            return;
        }
        let mut sessions = self.across.carried.clone();
        sessions.extend(last);
        self.carries_sessions(sessions);
    }

    /// The log is told from its beginning again (`Event::Reset`): the rows above the session are put in the log that is made new.
    pub(super) fn put_above_again(&mut self) {
        let rows = self.across.above.clone();
        if let Some(log) = self.chat.as_mut().filter(|log| log.items.is_empty()) {
            for (item, by) in rows {
                log.put_by(item, &by);
            }
        }
    }

    /// The Thread's session is known (`Event::Hello`): the rows above it are filed with it, once, so that a trip to the agent's own screen and
    /// back, and a window that is opened again, find them (`chat_kept`).
    pub(super) fn file_above(&mut self, session: &str) {
        if self.across.above.is_empty() || self.across.filed.as_deref() == Some(session) || self.across.back_to.as_deref() == Some(session) {
            return;
        }
        self.across.filed = Some(session.to_string());
        self.save_above();
    }

    /// The session whose file holds the rows above (`file_above`), or else the one whose file holds the window's own notes (`keep_notes`), for a window that lets
    /// go of the pane for good (`Workspace::forget_kept`).
    ///
    /// Only the session that the Thread is in now (b998): a Thread that went on in a NEW session files its rows under the new one (`file_above` moves `filed`) and its notes
    /// under it as soon as it has any, and the files of the session that it left are that session's own, which goes on in the agent's own list and gets its rows and notes
    /// back when it is resumed from there. They go with the folder's prune (`kept_notes::MOST_FILES`, `MOST_AGE_SECS`; the rows' file is no different), and taking them away
    /// at the close of the Thread that left it would take them from a session that is not closed.
    pub fn kept_session(&self) -> Option<&str> {
        self.across.filed.as_deref().or_else(|| self.across.notes_filed.as_ref().map(|(session, _)| session.as_str()))
    }

    fn save_above(&self) {
        let Some(session) = self.across.filed.as_deref() else { return };
        let title = match &self.across.title {
            Title::Kept(title) => Some(title.clone()),
            Title::Free => None,
        };
        let kept = crate::chat_kept::Kept {
            title,
            pointer: self.across.pointer.clone(),
            stale: self.across.stale.clone(),
            rows: self.across.above.clone(),
            carried: self.across.carried.clone(),
        };
        if let Err(error) = crate::chat_kept::save_with_visits(session, &kept, self.across.visits.as_slice()) {
            eprintln!("cursio: the rows above a Thread could not be kept: {}", crate::io_words::why(&error));
        }
    }

    /// The pane goes back to `session` (`resumes`, `mark_resuming`, `finish_switch_lookup`): the rows that were above it when it began, and the
    /// title it had, are given back from the file of the session, and so are the window's own notes of it (`load_notes`). A file that is not there, or is
    /// not of this session, gives nothing, and the Thread shows what the agent's own session holds.
    pub fn load_above(&mut self, session: &str) {
        self.load_notes(session);
        if self.across.looked_for.as_deref() == Some(session) || !self.across.above.is_empty() {
            return;
        }
        self.across.looked_for = Some(session.to_string());
        let Some((kept, visits)) = crate::chat_kept::load_with_visits(session) else { return };
        self.across.switched = true;
        self.across.filed = Some(session.to_string());
        self.across.visits = Visits::from_saved(visits);
        if let Some(title) = kept.title {
            // A title that an older Cursio filed and that is only a cut of the pointer is no title (b715): the Thread is called by its agent again.
            let pointers = kept.rows.iter().filter_map(|(item, _)| user_text(item)).chain(kept.pointer.as_deref().and_then(handoff::pointer_of_prelude));
            if !handoff::is_cut_of_a_pointer(&title, pointers) {
                self.title = Some(title.clone());
                self.across.title = Title::Kept(title);
            }
        }
        self.across.pointer = kept.pointer;
        // The sessions whose talk the rows carry: what the file says, or, in a file of a build that did not keep them, what the pointers among its rows say (their briefs name the
        // session each switch came from), so that a Thread that went on before this still hides them from the lists.
        self.across.carried_unknown = kept.carried.is_empty();
        self.across.carried = if self.across.carried_unknown {
            let waiting = self.across.pointer.as_deref().and_then(handoff::pointer_of_prelude);
            let said = kept.rows.iter().filter_map(|(item, _)| user_text(item)).chain(waiting);
            crate::chat_kept::clean_carried(&handoff::sessions_before(said, &crate::config::data_dir().join("handoffs")))
        } else {
            kept.carried
        };
        // The name that the window before let go of is let go of by this one too: told again after the rows, it is the session's old name and no rename (`takes_title`).
        self.across.stale = kept.stale;
        // The field of this pane is a new one: it has not been given the words yet (`pointer_for_a_new_field`).
        self.across.pointer_in_field = false;
        self.across.above = kept.rows;
        self.put_above_again();
    }

    // ---- t9: the window's own notes (b987) ----------------------------------------------------------------------------------------

    /// The pane goes back to `session`: the window's own notes of it that a file holds (`chat::kept_notes`) wait for the log, which is not made until the
    /// program says something (`Across::make_log`). A log that is there has its own notes, and a file is not read over them.
    ///
    /// A pane that has a log already takes no file here, and as the callers stand none reaches it so (b998): `resumes`, `mark_resuming` and `finish_switch_lookup` run on a
    /// pane that was just spawned and whose program has not said a word, and the log that `seed_chat_meta` makes early is the one of a new tab or of a switch of agent, which
    /// begins a session of its own and has no file. A log that is there when the program says it is up is given its file by `notes_for_hello`, at the `Hello`.
    fn load_notes(&mut self, session: &str) {
        if self.chat.is_some() || self.across.notes_waiting.as_ref().is_some_and(|(held, _)| held == session) {
            return;
        }
        self.across.notes_waiting = chat::kept_notes::load(session).map(|notes| (session.to_string(), notes));
        if let Some((session, notes)) = &self.across.notes_waiting {
            self.across.notes_filed = Some((session.clone(), notes.clone()));
        }
    }

    /// The program says that it is up with `session` (`Event::Hello`): a Thread that a window attached to (it asked for the conversation again, and was told
    /// `Reset`, `Hello` and then the rows) has none of its notes yet, and the file of the session gives them before the first row comes. A log that has notes
    /// already (the pane's own, those that wait to come back after a replay, or the ones that `load_notes` kept for it) is left as it is.
    pub(super) fn notes_for_hello(&mut self, session: &str) {
        let Some(log) = self.chat.as_mut().filter(|log| !log.has_notes_of_its_own()) else { return };
        let Some(notes) = chat::kept_notes::load(session) else { return };
        if log.wait_for_notes(session, notes.clone()) {
            self.across.notes_filed = Some((session.to_string(), notes));
        }
    }

    /// The window's own notes of the Thread are filed with its session whenever they are not as the file has them (`chat::kept_notes`): a window that is opened
    /// again gives them back. The same notes again are no new write, a Thread whose session is not known has no name to file them by (`Hello` calls this again
    /// when it is), and a Thread whose last note was taken back takes its file away.
    pub(super) fn keep_notes(&mut self) {
        let Some((session, notes)) = self.chat.as_ref().and_then(ChatLog::notes_to_keep) else { return };
        let filed = self.across.notes_filed.as_ref().filter(|(held, _)| *held == session);
        if filed.is_some_and(|(_, was)| *was == notes) || (notes.is_empty() && filed.is_none_or(|(_, was)| was.is_empty())) {
            return;
        }
        match chat::kept_notes::save(&session, &notes) {
            Ok(()) => self.across.notes_filed = Some((session, notes)),
            Err(error) => eprintln!("cursio: the notes of a Thread could not be kept: {}", crate::io_words::why(&error)),
        }
    }

    // ---- t8: the folder -----------------------------------------------------------------------------------------------------------

    /// The folder of the pane while an agent is in front: an agent that moves its own process (omp goes from `~` to `/tmp`) has said where its
    /// session is filed, and nothing of where the Thread is. The pane keeps the folder it had; a shell, and every program that is not an agent,
    /// says where it is as before. The first word with an agent in front, when a SHELL was in front before it, is the exception: it carries the
    /// folder that the shell was in when it started the agent, and `cd ~/work/app && claude` is a line that people type all day, so that folder is
    /// the pane's (r164: the first form of this rule kept the folder from before the `cd`, and the Board lost the project of every card). A pane that
    /// nothing has been said of yet (the server tells what CHANGES, so the first word of a new tab is the program that was started in it) is a shell
    /// when it was made with no command of its own. An agent that is the pane's own program (a Thread's, made with its command, in front of
    /// `cursio acp`) and one that is in front already keep the folder.
    ///
    /// Every pane that a window makes is told the shell before any program (`Server::tell_the_maker`, b950), so the word before the agent's is a shell
    /// for the pane that was made with the agent's own line too, and the rule above took the agent's folder for the folder of a line of a person's. The
    /// agent's own screen after a trip from a Thread is such a pane (`opencode --session ID`), and when the poll that first saw the agent came after the
    /// agent had moved itself to `/tmp` (omp does, at its start) the pane was `/tmp` and the Thread that the way back made was in `/tmp`; a poll a moment
    /// earlier said the project's folder, so a run of `thread_across_agents_gui.sh` passed or failed by the poll's speed (`fix229`). A shell is a person's
    /// again once a program has run in the pane, and the line is no exception where it can have moved the shell itself (`cd FOLDER && agent`, which a
    /// split that goes back to a session types): see `own_line_is_next`.
    pub(super) fn folder_while_agent(&self, process: &str, said: Option<PathBuf>) -> Option<PathBuf> {
        let started_from_a_line = match self.process.as_deref() {
            Some(before) => crate::procinfo::is_shell(before) && !self.own_line_is_next(),
            None => self.initial_command.is_none() && self.chat_command.is_none(),
        };
        match (&self.cwd, crate::vendors::by_binary(process)) {
            (Some(kept), Some(_)) if !started_from_a_line => Some(kept.clone()),
            _ => said,
        }
    }

    /// The line that the window made the pane with has not run yet: the pane has one, it is ONE plain command (nothing in it can have moved the shell that
    /// it is typed into), and no program but the shell has been told of the pane (`hears_program`). The shell in front is then the line's carrier and the
    /// first program is the line's own, which stands where the pane was made.
    fn own_line_is_next(&self) -> bool {
        !self.across.program_heard
            && self.initial_command.as_deref().is_some_and(|line| crate::agents::one_simple_command(line.trim_end_matches(['\r', '\n'])))
    }

    /// Takes note that a program that is no shell has been in front of the pane (for `own_line_is_next`).
    pub(super) fn hears_program(&mut self, process: &str) {
        if !crate::procinfo::is_shell(process) {
            self.across.program_heard = true;
        }
    }

    // ---- the picks of a Thread that goes to the agent's screen and back (build176) --------------------------------------------------

    /// The pane is the other form of an agent whose Thread had these options (`settings`, picked in `agent`: its key): the model, the effort and the rest as the person
    /// left them. The agent's own screen shows nothing of them that the window reads, and a Thread that is still coming up has none yet, so what the pane holds is what a
    /// second switch goes on with. Nothing is held for no options.
    pub fn carries_picks(&mut self, agent: &str, settings: Vec<Setting>) {
        self.across.picks = (!settings.is_empty()).then(|| (agent.to_string(), settings));
    }

    /// What `carries_picks` holds: the agent they were picked in (its key) and the options as they stood.
    pub fn picks(&self) -> Option<(&str, &[Setting])> {
        self.across.picks.as_ref().map(|(agent, settings)| (agent.as_str(), settings.as_slice()))
    }

    /// The person asked this Thread's agent for the option `id` themselves (a chip, the slider, a typed command: `ChatView::tell` says it once the agent was told). The window's
    /// own asks, which carry the options of the Thread before this one (`fork_carry`), are not said here.
    pub fn picked_by_hand(&mut self, id: &str) {
        if !self.across.by_hand.iter().any(|seen| seen == id) {
            self.across.by_hand.push(id.to_string());
        }
    }

    /// The options that the person changed in this Thread themselves (`picked_by_hand`).
    pub fn picks_by_hand(&self) -> &[String] {
        &self.across.by_hand
    }

    /// The person is told that the access `shown` of this Thread cannot be checked from this window, once for each access (`Workspace::may_go_on_from`): whether they were told of it already, and it
    /// is noted now, so that doing the same again goes on.
    pub fn access_told(&mut self, shown: &str) -> bool {
        let told = self.across.access_told.as_deref() == Some(shown);
        self.across.access_told = Some(shown.to_string());
        told
    }

    // ---- what the tests of the window feed ------------------------------------------------------------------------------------------

    /// What the server says is in front of the pane, and where, and the pane's state: the word that the pane's pump gets (for the tests of the window).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn info_is(&mut self, process: &str, cwd: Option<&str>, status: Option<PaneStatus>, cx: &mut Context<Self>) {
        let incoming = Incoming::Info { process: process.to_string(), cwd: cwd.map(str::to_string), status, ports: Vec::new(), password: false };
        self.handle_events(vec![incoming], cx);
    }

    /// A program in the pane sets its title (an escape sequence of the terminal), for the tests of the window.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn title_is(&mut self, title: &str, cx: &mut Context<Self>) {
        self.handle_events(vec![Incoming::Pty(PtyEvent::Title(title.to_string()))], cx);
    }

    /// What the pane is called (the title that it says), for the tests of the window.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn title_now(&self) -> Option<&str> {
        self.title.as_deref()
    }
}
