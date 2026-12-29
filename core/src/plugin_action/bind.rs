//! What an answer of a plugin is bound to, and when it is too late for it.
//!
//! A plugin answers after some time, and a person does not wait: they type, switch to another Thread, select other words, or an agent's account is changed. An answer is shown, and later applied, only to
//! the very thing that it was asked about. That thing is a `Binding`, made when the line was picked and made again from the live Thread when the answer is heard and when the person says yes; the two must be
//! equal in everything the plugin's words depend on, or the answer is dropped, quietly and whole, and nothing of the Thread, the draft or the clipboard is touched by it.
//!
//! The binding names the Thread (its session and which start of its agent it is, so that a Thread that went back to its session, was begun again or was switched to another agent is another Thread), the
//! account that the agent was on, the revision of the words that were chosen (a number made of the words and of the chips that stand in them: any letter typed, taken out or put in is another revision) and
//! the stretch of them that was selected. A message's words do not change once the message is complete, but a Thread that was cleared and written again has other words under the same place, so the same
//! number is made for a message and held against it.

use std::ops::Range;

/// A number made of words (and of anything else that is fed to it): FNV-1a, which is all that is wanted of it, that two different texts do not come to one number by chance in a Thread.
#[derive(Clone, Copy, Debug)]
pub struct Revision(u64);

impl Revision {
    pub fn new() -> Revision {
        Revision(0xcbf2_9ce4_8422_2325)
    }

    pub fn bytes(mut self, bytes: &[u8]) -> Revision {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self
    }

    /// A number, as eight bytes, with a separator before it so that `1, 23` and `12, 3` are not one.
    pub fn number(self, number: usize) -> Revision {
        self.bytes(&[0xff]).bytes(&(number as u64).to_le_bytes())
    }

    /// A string, with its length before it.
    pub fn text(self, text: &str) -> Revision {
        self.number(text.len()).bytes(text.as_bytes())
    }

    pub fn done(self) -> u64 {
        self.0
    }
}

impl Default for Revision {
    fn default() -> Revision {
        Revision::new()
    }
}

/// The revision of a draft's words with its chips (where each stands and what it is): the number that a rewrite of the draft is bound to.
pub fn draft_revision(text: &str, chips: &[crate::scrollsave::SavedChip]) -> u64 {
    let mut revision = Revision::new().text(text).number(chips.len());
    for chip in chips {
        revision = revision.number(chip.start).number(chip.end).text(&chip.id);
    }
    revision.done()
}

/// The revision of bare words: what a test binds a line to (a Thread binds a message by its row as well: `plugin_acts::message_revision`).
#[cfg(test)]
pub fn words_revision(words: &str) -> u64 {
    Revision::new().text(words).done()
}

/// What a plugin was asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    /// The Thread: its session, and which start of its agent this is.
    pub thread: String,
    /// The agent and the account that it was on.
    pub account: String,
    /// The revision of the words that were chosen.
    pub revision: u64,
    /// The stretch of the draft that was selected (a rewrite of the selection); none for the whole draft and for the words of a message.
    pub selection: Option<Range<usize>>,
}

/// What is no longer as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stale {
    /// The Thread is another (a session that was left, an agent that was begun again or switched).
    Thread,
    /// The agent is on another account.
    Account,
    /// The words are not the ones that were chosen: the draft was written in, or the message is another.
    Words,
    /// Other words of the draft are selected.
    Selection,
    /// The plugin does not take part any more: it was turned off, taken away, or changed.
    Plugin,
    /// The plugin did not answer in time.
    Slow,
}

impl Stale {
    /// What is said of it to a person, short: the answer was dropped and why.
    pub fn words(self) -> String {
        match self {
            Stale::Thread => tr!("The Thread changed, so the plugin's answer was dropped").to_string(),
            Stale::Account => tr!("The account changed, so the plugin's answer was dropped").to_string(),
            Stale::Words => tr!("The words changed, so the plugin's answer was dropped").to_string(),
            Stale::Selection => tr!("The selection changed, so the plugin's answer was dropped").to_string(),
            Stale::Plugin => tr!("The plugin is not on any more, so its answer was dropped").to_string(),
            Stale::Slow => tr!("The plugin took too long, so nothing was done").to_string(),
        }
    }
}

impl Binding {
    /// What has changed from this binding to `now`, in the order that matters most: the Thread, then the account, then the words, then the selection. None where all is as it was.
    pub fn stale_against(&self, now: &Binding) -> Option<Stale> {
        if self.thread != now.thread {
            Some(Stale::Thread)
        } else if self.account != now.account {
            Some(Stale::Account)
        } else if self.revision != now.revision {
            Some(Stale::Words)
        } else if self.selection != now.selection {
            Some(Stale::Selection)
        } else {
            None
        }
    }
}
