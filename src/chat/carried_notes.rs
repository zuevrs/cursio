//! The window's own quiet notes across a replay (`b968`). A session that is told again from its beginning (`Event::Reset`: a window that finds the
//! link to its pane again, a Thread that was moved to another session) is the agent's own history, and the lines that the window wrote itself
//! (`Model set to Claude Opus 4.1.`, `Thinking set to Low.`, what `ChatLog::put` made) never were in it, so the replay used to take them out with
//! the rows. They are kept with the number of the person's messages that stood before each, and put back where the replay has said as many.
//!
//! The way a replay comes is `Reset`, `Hello` (the agent is up), the settings and the rest of the state, and only then the rows (`Engine::window_resend`),
//! so the end of a replay is not a word of its own: a note comes back at the first of three places (`put_carried_back`), the message of the person that
//! it stood before, the footer that ends the turn it stood after, or the `Hello` that is told while no message has been told yet.

use super::{ChatLog, Item};
use crate::handoff;

/// The notes that a replay took out of a log and has not given back yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Carried {
    /// The session they were put in: what is told of another session is not theirs (`ChatLog::carried_for`).
    session: Option<String>,
    /// Their words, each with how many messages of the person stood before it, in the order of the Thread (so the counts never go down).
    pub(super) notes: Vec<(usize, String)>,
}

impl ChatLog {
    /// How many messages of the person the Thread has told so far. What waits for its turn is not counted: it stands after everything.
    fn told_messages(&self) -> usize {
        self.items.iter().filter(|item| matches!(item, Item::User { queued: false, .. })).count()
    }

    /// The notes that the window put in this log, for the replay that is about to take the rows out (`Event::Reset`). Not the note of a switch of
    /// agent (the `seam` has its own way back), and not the rows of an agent before this one that stand above the session (`voices`: the pane puts
    /// those again itself, `Terminal::put_above_again`). The ones that an earlier replay has not given back yet come last: no message that was told
    /// since has put them back, so none stands after their place.
    pub(super) fn notes_to_carry(&self) -> Carried {
        let above = self.voices.last().map_or(0, |(end, _)| *end);
        let mut users = 0;
        let mut notes = Vec::new();
        for (at, item) in self.items.iter().enumerate() {
            match item {
                Item::User { queued: false, .. } => users += 1,
                Item::Note { text, bad: false }
                    if at >= above
                        && self.put_notes.contains(text)
                        && !text.starts_with(handoff::CONTINUED)
                        && self.seam.as_deref() != Some(text.as_str()) =>
                {
                    notes.push((users, text.clone()));
                }
                _ => {}
            }
        }
        notes.extend(self.carried.notes.iter().cloned());
        let mut carried = Carried { session: self.session.clone().or_else(|| self.carried.session.clone()), notes };
        // While a preview stands the replay is put together behind it (`Preview::behind`), and the notes that wait for their places wait there too.
        if let Some(preview) = &self.preview {
            let Carried { session, notes } = preview.behind.notes_to_carry();
            carried.session = carried.session.or(session);
            carried.notes.extend(notes);
            carried.notes.sort_by_key(|(users, _)| *users);
        }
        carried
    }

    /// What a file of the Thread holds now (`kept_notes`, `b987`): the session, and the notes that a replay would carry, each with the messages before it. None
    /// until the log knows its session, which is the name of the file; an empty list is a Thread whose last note was taken back, and takes the file away.
    pub(crate) fn notes_to_keep(&self) -> Option<(String, Vec<(usize, String)>)> {
        let Carried { session, notes } = self.notes_to_carry();
        Some((session?, notes))
    }

    /// The log has notes that the window put (or that wait to come back after a replay): the ones that a file of the Thread would hold.
    pub(crate) fn has_notes_of_its_own(&self) -> bool {
        !self.notes_to_carry().notes.is_empty()
    }

    /// The notes that the file of `session` gave (`kept_notes`) wait to be put back where they stood, as the notes of a replay do: at the message of the person
    /// that each stood before, at the footer of the turn it stood after, or at the `Hello` that is told while no message has been (`put_carried_back`). Nothing is
    /// put now, so a log that is made before the program says a word keeps its first rows for the preview (`preview_with`), which then holds them. A log that has notes
    /// of its own or that wait already takes none: those are the Thread's, and the file is of an earlier time. A log that was told rows of the session takes none
    /// either, for they would stand after all of them. It says whether it took them.
    pub(crate) fn wait_for_notes(&mut self, session: &str, mut notes: Vec<(usize, String)>) -> bool {
        let above = self.voices.last().map_or(0, |(end, _)| *end);
        let told_rows = self.preview.is_some() || self.items.iter().skip(above).any(|item| !matches!(item, Item::Note { .. }));
        if notes.is_empty() || told_rows || self.has_notes_of_its_own() {
            return false;
        }
        // The counts never go down (`put_carried_back` takes the notes whose place has come from the front): a file that was written by hand may not say so.
        notes.sort_by_key(|(users, _)| *users);
        self.carried = Carried { session: Some(session.to_string()), notes };
        true
    }

    /// The session that the log is told is `session` (`Event::Hello`): the notes that wait to come back are of the session the log was in before, and
    /// are let go of when it is another one (the Thread was moved to it, `swap_done`), where they would say what was done to a conversation that is not
    /// this. A session that one side does not say is taken to be the same.
    pub(super) fn carried_for(&mut self, session: Option<&str>) {
        if let (Some(was), Some(now)) = (self.carried.session.as_deref(), session)
            && was != now
        {
            self.carried = Carried::default();
        }
    }

    /// Puts back the notes whose place has come: the ones with no more messages of the person before them than the Thread has told. Called where a replay
    /// reaches such a place, before the message of the person that a note stood before, after the footer that ends the turn it stood after, and when the agent
    /// is up (a note that stood before every message comes before the first one).
    pub(super) fn put_carried_back(&mut self) {
        if self.carried.notes.is_empty() {
            return;
        }
        let told = self.told_messages();
        let due = self.carried.notes.iter().take_while(|(users, _)| *users <= told).count();
        let back: Vec<(usize, String)> = self.carried.notes.drain(..due).collect();
        if self.carried.notes.is_empty() {
            self.carried = Carried::default();
        }
        for (_, text) in back {
            self.put(Item::Note { text, bad: false });
        }
    }
}
