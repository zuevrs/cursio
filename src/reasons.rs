//! Why a press that does nothing says so, in ONE sentence each.
//!
//! A key, a drop, a paste, a send or a palette command that a state refuses must not be silent: it says why in one sentence, where the
//! eye already is (the second line of a quiet palette row, the note of a Thread, the notice of the window, the foot of a page), and where
//! there is one thing to do it says that too. This is the table of those sentences, one row for each state that is said through it
//! (`Reason`), with the spots that show it (`Spot`): the Russian window finds its words in `i18n/ru.tsv` by the English sentence, as it
//! does for every text.
//!
//! A refusal that is the meaning of a control (an arrow at the end of a list that stops) stays quiet and has no row. Older sentences of
//! the same kind sit next to the state that makes them (`float::CAP_WORDS`, `ask::NO_AGENT`): they have the same form and are not
//! moved. A state that is added goes in this table first, and its test is the one at the foot: each row has a sentence of its own, the
//! Russian window has its words for it, it says more than a bare "not available", and it is one line.

use crate::i18n;

/// Where the eye already is when a press does nothing: the spot that says the reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The note under the field of a Thread.
    Note,
    /// The notice line of the window, at the foot of the pane that has the keyboard.
    Notice,
    /// The line in red under the field of the card that asks the person something.
    Card,
    /// The second line of a quiet row of the palette (`Entry::off`), which the press of that row says as well.
    Row,
    /// The line under the buttons at the foot of the tray that the context ring opens, which waits as long as the reason does.
    Tray,
}

/// The rows of the table: the name of the state, the spots that say it, and its sentence in English (the key of its Russian row). The
/// sentence is written through `tr_const!` where the row stands, for the checks that keep the table of a language and the code together.
macro_rules! table {
    ($($(#[$doc:meta])* $name:ident: [$($spot:ident),+] $english:expr;)*) => {
        /// A state that refuses a press, and with it the sentence that says why.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Reason {
            $($(#[$doc])* $name,)*
        }

        impl Reason {
            /// Every row, for the test that walks the table.
            #[cfg(test)]
            pub(crate) const ALL: &'static [Reason] = &[$(Reason::$name,)*];

            /// The sentence in English, which is also the key of its Russian row.
            fn english(self) -> &'static str {
                match self {
                    $(Reason::$name => $english,)*
                }
            }

            /// The spots that say it: a state that is said in two spots (a key and a palette row) is one row, so that the two say the same words.
            fn spots(self) -> &'static [Spot] {
                match self {
                    $(Reason::$name => &[$(Spot::$spot),+],)*
                }
            }
        }
    };
}

table! {
    /// Command-/ over a Thread whose chip opens no menu (a label, or one list where one agent only is ready), and the palette's `Change model, effort or mode` given a key over a pane with none.
    NoModelMenu: [Note, Notice] tr_const!("There is no model menu to open here");
    /// Shift-Command-/ over a Thread whose agent has one level of how much it thinks, or whose levels its own settings force: there is no next one to go to.
    NoOtherLevel: [Note] tr_const!("This agent has no other thinking level to go to");
    /// Shift-Command-I while the agent is at work or a question waits: the arrow back under a message is not offered then either (`chat_msgs::actions`), and the key is its twin.
    EditNeedsIdleAgent: [Note] tr_const!("The agent is at work: wait or stop it first");
    /// Shift-Command-I where no message of the person can be taken back: none was said yet, or the agent is not up.
    NothingToEdit: [Note] tr_const!("There is no message of yours to edit here");
    /// `Go back to here`, or Send in the box that edits a message, over a Thread that the window has no program to start again (a Thread that was restored without its line, an agent that was taken away): going back
    /// would end the session that the Thread has and begin none, so nothing is cut and the field keeps what it holds (`chat_branch::Refusal::NoProgram`).
    NoWayBack: [Note] tr_const!("This agent cannot be started again here, so nothing was taken back");
    /// The same where the Thread is not up: its program is starting or has ended, and it says what it can do only when it is up (`chat_branch::Refusal::NotUp`).
    BackNeedsOpenThread: [Note] tr_const!("The Thread is not up yet: go back to a message once it is ready");
    /// A message of more than half of what the program takes as one command (`chat::too_long_to_say`), from the field, the box of an edit, a held first message or the card's answer: it stays in the field.
    NotSentTooLong: [Note, Card] tr_const!("Not sent: too long for one message, cut it or attach it as a file");
    /// A press on a link of a Thread whose address is of a kind that Cursio does not start (an application's own scheme such as `shortcuts://` or `smb://`): it opens nothing.
    LinkNotOpened: [Note] tr_const!("That link was not opened: Cursio opens web, mail and file links only");
    /// A press on a link of a Thread to a file that is not there to show: it is gone, or it is on another Computer than this one.
    FileNotThere: [Note] tr_const!("That file was not opened: it is gone, or it is on another Computer");
    /// A file or a picture dropped on the field of a Thread, or a picture pasted into a Thread or a Terminal pane, in a window that shows another Computer: the files are here and the agent is there.
    NoFilesToAnotherComputer: [Note, Notice] tr_const!("This window shows another Computer, so pictures and files cannot go to it");
    /// Option-Command-U over a pane that rings already: an agent that finished while nobody looked, or a pane that was marked. The mark is on.
    UnreadAlready: [Notice] tr_const!("This pane is already marked as unread");
    /// Option-Command-U over an agent at work: it has said nothing yet that could be read.
    UnreadAtWork: [Notice] tr_const!("The agent is at work: mark it as unread once it has said something");
    /// Option-Command-U over an agent that asks the person something or has failed, and does not ring: what it is in is its own mark.
    UnreadNeedsYou: [Notice] tr_const!("The agent waits for you or has failed: there is nothing to mark as unread");
    /// Option-Command-U over the page of a new tab: nothing was chosen on it.
    UnreadBlankTab: [Notice] tr_const!("A new tab has nothing to mark as unread until something is started in it");
    /// The palette's `Resume when the limit resets` pressed (by a key that was given to the row) where the limit line of the Thread offers no `Resume at`: the Thread is not at a stop whose reset the
    /// agent said, the page's switch has every Thread go on already, the agent may do everything without asking, or the Thread was asked already. The line offers nothing, and so does the row.
    NoResumeOffered: [Notice] tr_const!("The limit line of this Thread offers no Resume at now");
    /// The palette's `Compact context`, quiet in the list and pressed all the same, and the tray's `Compact context` and `Context breakdown` (off, with this under them, and in a Thread's note where one was
    /// pressed from a tray that was drawn before it went off), over a Thread whose agent has the command but has a turn at work: it takes the command once it is done.
    CompactNeedsIdleAgent: [Notice, Note, Tray] tr_const!("The agent is at work: try again once it is done");
    /// The same where the agent is not connected: its program is not up yet, its sign-in goes on, or the link to its Computer is being mended.
    CompactNeedsConnection: [Notice, Note, Tray] tr_const!("The agent is not connected yet: try again once it is ready");
    /// The same where the session has ended: nothing more can be asked of it.
    CompactAgentEnded: [Notice, Note, Tray] tr_const!("This session has ended, so there is no agent to ask");
    /// The same while the agent is compacting its context, as it says or as the press that this window sent a moment ago is still waiting for: a second one is not sent.
    CompactUnderWay: [Notice, Note, Tray] tr_const!("The agent is already compacting its context");
    /// The palette's `Compact context` pressed (by a key that was given to the row) where there is no agent to tell `/compact` or `/compress`: a pane that is no Thread, or an agent that has neither command. Also
    /// the tray's button pressed after the Thread was given to another agent than the one it was drawn for.
    NoAgentToCompact: [Notice, Note] tr_const!("There is no agent here with a command to compact its context");
    /// The palette's `Fix CI`, `Merge` or `Bring back` pressed (by a key that was given to the row) where no card of the Board has the button: the Board is shut, or the card that its keys are on does not
    /// offer it (its checks do not fail, its pull request is not ready, no helper of its family is over). Said on the card when the Board is open, and in the pane in front when it is not.
    NoBoardCardForThis: [Notice] tr_const!("No card of the Board offers this now");
    /// Option-Command-L over a Thread that has neither a plan nor a goal: the key opens the card that the chip of the plan opens, and there is no chip.
    NoPlanToShow: [Note] tr_const!("There is no plan or goal to show in this Thread right now");
    /// Find a file (Shift-Command-B) in the window of a Computer that is not connected yet: the files are searched over there, and nothing is there to search until the link is up.
    FindFileNotConnected: [Notice] tr_const!("This Computer is not connected yet, so there are no files to search");
    /// A command of the palette that works on the computer that runs Cursio only (a dialog, a folder, the command line, a session of its server), in a window that shows another Computer: its row
    /// stays, quiet, and says so. No name of a system is in it: a window of a PC shows another Computer as a window of a Mac does.
    ThisMacOnly: [Row, Notice] tr_const!("Not available while this window shows another Computer");
    /// A file picked in the search (its name goes on the line of the pane in front) or a line of the shell's history, where that pane is the Browser, which has no field and no screen to put it on, or
    /// where the window has no tab at all: the press had nowhere to go and said nothing.
    NoPaneToTakeIt: [Notice] tr_const!("There is no Thread or Terminal here to put that in");
    /// `Combine` on lines of the queue that were picked, where one of them is not in the queue any more: the agent took it up, or it was taken back, since the pick was made.
    QueueJoinGone: [Note] tr_const!("Nothing was combined: one of those messages is not waiting any more");
    /// The same where the lines are not next to each other any more: another line came between them, or one was moved away.
    QueueJoinApart: [Note] tr_const!("Nothing was combined: those messages are not next to each other");
    /// The same where a wake-up message of the agent's own stands between them: it is not the person's and is not carried into a message of theirs.
    QueueJoinWake: [Note] tr_const!("Nothing was combined: a wake-up message of the agent stands between them");
    /// The same where one of them was pressed `Send now` and is on its way, or is the one the agent is begun again with.
    QueueJoinSending: [Note] tr_const!("Nothing was combined: one of those messages is already being sent");
    /// The same where the agent keeps a copy of one of them in its own queue (omp's follow-up): a combination would leave the copy to be said as well.
    QueueJoinProvider: [Note] tr_const!("Nothing was combined: the agent keeps its own copy of one of those messages");
    /// The same where one of them is a command (it begins with a slash or an exclamation mark): a command is said alone.
    QueueJoinCommand: [Note] tr_const!("Nothing was combined: a command stays a message of its own");
    /// The same where one of them is a combination whose words were changed: it is split first, which puts the change away.
    QueueJoinEdited: [Note] tr_const!("Nothing was combined: split the message that was changed first");
    /// The same where the words of all of them together are more than one message can hold in the Thread.
    QueueJoinTooLong: [Note] tr_const!("Nothing was combined: together they are too long for one message");
    /// The same where their files together are more than one message takes.
    QueueJoinTooManyFiles: [Note] tr_const!("Nothing was combined: together they carry more files than one message takes");
    /// The same where a file of one of them is gone since it was attached, or cannot be given to the agent now.
    QueueJoinFileGone: [Note] tr_const!("Nothing was combined: a file of one of them is gone or cannot be sent now");
    /// `Split apart` on a line that is no combination any more: it was sent, taken back or split already.
    QueueSplitGone: [Note] tr_const!("Nothing was split: that message is not a combination that waits any more");
    /// The same where the combination is on its way.
    QueueSplitSending: [Note] tr_const!("Nothing was split: that message is already being sent");
    /// Files let go on a tab of the strip or the list that holds several panes, where the drop names none of them (its chip, its row, the gap between its cards): they go onto ONE Thread, and which one is the person's to say, so none is guessed.
    DropSeveralPanes: [Notice] tr_const!("This tab has several panes: drop the files on a Thread's card");
    /// Files let go on a tab or a pane that is not in the window any more by the time they are let go: it was closed, or the pane was moved out of that tab.
    DropTabGone: [Notice] tr_const!("That tab or pane is gone, so nothing was added");
    /// Files let go on a pane that is a Terminal, the Browser, or has no Thread: there is no message to put them on.
    DropNoThread: [Notice] tr_const!("That pane is not a Thread, so it has no message to put files on");
    /// Files let go on the page of a new tab, where no agent is chosen yet.
    DropNoAgent: [Notice] tr_const!("No agent is chosen in that tab yet: choose one there, then drop the files");
    /// Files let go on a Thread that shows the agent's own screen: its message is not drawn, so the files would be put where nobody sees them.
    DropThreadHidden: [Notice] tr_const!("That Thread is behind the agent's own screen: show the Thread to add files");
    /// Files let go on a Thread while it is being switched to the other form or continued in a project.
    DropThreadBusy: [Notice] tr_const!("That Thread is being switched or moved just now: drop the files again in a moment");
    /// Files and folders let go together on a tab: files go onto a Thread and folders open as tabs, and a drop is one of them or none.
    DropMixed: [Notice] tr_const!("Nothing was added or opened: drop files on a Thread, or folders on the tabs, not both");
    /// Files let go on a tab that are not there any more (moved or deleted since they were picked up).
    DropGone: [Notice] tr_const!("Those files are gone, so nothing was added");
    /// Files let go on a tab while the disk they are on does not answer within a blink: nothing is known of them.
    DropDiskSilent: [Notice] tr_const!("The disk did not answer in time, so nothing was added: drop the files again");
}

impl Reason {
    /// The sentence in the language of the window, as it is said at `spot`. The spot is one that the table lists for the state, which a debug build checks, so that a state is not said
    /// somewhere that the table does not know.
    pub(crate) fn at(self, spot: Spot) -> &'static str {
        debug_assert!(self.spots().contains(&spot), "{self:?} is said at {spot:?}, which the table does not list for it");
        i18n::text(self.english())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::testkit::i18n::forced;
    use std::collections::BTreeSet;

    /// The most characters that a sentence has, in either language: what the narrowest spot that says one shows on a line without wrapping it.
    const ONE_LINE: usize = 100;

    /// What a refusal that says nothing says: the words that tell a person that it is refused and not why.
    const BARE: &[&str] = &["not available", "unavailable", "disabled", "not allowed", "not possible", "nothing happened", "refused", "error", "failed"];

    fn russian(english: &'static str) -> &'static str {
        let _speaking = forced::speak(Lang::Ru);
        i18n::text(english)
    }

    #[test]
    fn every_reason_is_a_sentence_of_its_own_that_says_more_than_a_bare_refusal() {
        let mut seen = BTreeSet::new();
        for &reason in Reason::ALL {
            let english = reason.english();
            assert!(seen.insert(english), "{reason:?} says what another row of the table says: {english}");
            assert!(english.split_whitespace().count() >= 4, "{reason:?} is a bare word or two and not a reason: {english}");
            let plain = english.trim().trim_end_matches('.').to_lowercase();
            assert!(!BARE.contains(&plain.as_str()), "{reason:?} says only that it is refused: {english}");
        }
    }

    #[test]
    fn every_reason_has_its_russian_words_and_both_are_one_sentence_on_one_line() {
        for &reason in Reason::ALL {
            let english = reason.english();
            let words = russian(english);
            assert_ne!(words, english, "{reason:?} has no Russian row in i18n/ru.tsv: {english}");
            for (language, text) in [("English", english), ("Russian", words)] {
                let text = text.trim();
                assert!(text.chars().count() <= ONE_LINE, "{reason:?} is more than a line in {language}: {text}");
                assert!(!text.contains('\n'), "{reason:?} runs over two lines in {language}: {text}");
                assert!(!text.ends_with('.') && !text.contains(". ") && !text.contains('!'), "{reason:?} is more than one sentence, or ends with a stop, in {language}: {text}");
            }
        }
    }
}
