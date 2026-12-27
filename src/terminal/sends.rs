//! The messages that a Thread said to its agent and that the window follows until the Thread is known to have them (`Session::input_marked`).
//!
//! A message leaves the field as soon as the line to the session server has taken it. What happens to it from there is told by two witnesses, and the book keeps it until both are done with it:
//!
//! - the line says, once for each message (`Incoming::Attempt`), that the server read it (and nothing is said of that), that it never left the window, or that the line ended before it was known.
//!   The last two are the ones a person may want to write again, so the words, the chips that stood in them and the files that went with them are kept here, in the pane's own terminal (a message
//!   that was lost on one pane is never offered on another, and it goes with the pane), until the person brings them back (`ChatView::bring_back_unsent`, `unsent.rs`) or the Thread is let go of;
//! - the Thread's rows say whether the agent took the message up. A message that the server read is `Accepted` and no more: it stays here, out of the line's follow, until the rows show it
//!   (`reconcile`, with the one rule of `send_policy::settled`: the rows are counted, never read), so that a window that ends between the server and the agent still has its words. A row that
//!   shows it is the window's own program's word and no proof that the agent wrote it anywhere (a power cut between the two leaves the agent's session without it), so the message is `Taken` and
//!   stays here, out of the card and out of the follow, until the Thread shows the turn that began from it as over (`Held`).
//!
//! What is open is written to a file by the view (`sends_kept`), which asks `records` whenever `rev` moves, and read back by the next window (`adopt`): such a record is `unchecked` until the Thread
//! has been looked at, and offers nothing before. A held message comes back there as one that the server read: the rows of the new window say whether the agent still has it, and one that they do
//! not show is offered as one that may not have arrived. Nothing is sent again by the window: every road out of here is a press of the person's.
//!
//! Which message is which is the attempt that was made for it and the id that it carries (`send_policy::new_id`), never its words: two messages of the same words, with the same files or none,
//! are two attempts.

use super::*;
use crate::scrollsave::SavedChip;
use crate::send_policy::{self, KeptFile, Origin, Pending, Shown, Standing, Who};
use crate::sends_kept::Kept;
use crate::session::{Attempt, Outcome};

/// How many messages of a Thread are kept at once, followed or lost. The line follows no more than this many at a time (`session::sends::MOST_AFLOAT`) and refuses the rest, so that
/// their words stay in the field; past this the book lets go of the oldest, whose words the Up arrow of the field still has, as it has everything that was sent.
pub(crate) const MOST_KEPT: usize = 32;

/// What the line says went wrong with a message, which is also what the person is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    /// It never left the window: the agent cannot have it.
    NotSent,
    /// It left, and the line ended before the server was heard to have read it: the agent may have it, and the window cannot tell.
    Unsure,
}

/// What a message of the person's carries besides its words: who it was said to, where the Thread stood, and where it stands now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trace {
    /// The attempt's name, kept in the file and never made of the words.
    pub(crate) id: String,
    pub(crate) origin: Origin,
    pub(crate) standing: Standing,
    /// How many messages of the person's the Thread showed when this one was handed to the line.
    pub(crate) rows_before: usize,
    /// When it was handed over, in seconds since 1970.
    pub(crate) at: u64,
    /// The Thread it was said in.
    pub(crate) who: Who,
    /// How many times in a row the same words went again by a press: 0 for the first attempt.
    pub(crate) again: u8,
    /// What the files that went with it were, to tell them from another file at the same path.
    pub(crate) marks: Vec<KeptFile>,
    /// It was read from the file of a window before this one.
    pub(crate) earlier: bool,
    /// It was read from the file and the Thread has not been looked at for it yet: it is not offered, and not counted as lost, before.
    pub(crate) unchecked: bool,
    /// The number of the call that said it (`voice::turns::Call`), when it was said by a call of this window: the Thread keeps it with the row, so that a call knows its own words from the ones
    /// that an earlier call said and the agent told late. It is the process's own number and is never written to the file: a message that a file brings has none, and none is a call's.
    pub(crate) call: Option<u64>,
}

/// A message of the person's as the field held it when it was sent: what is needed to write it again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sent {
    pub(crate) attempt: Attempt,
    /// The words as the field held them (not the text that was cut for the agent), and `chips` stood in them.
    pub(crate) words: String,
    /// Where the chips stood in `words` (bytes of the text).
    pub(crate) chips: Vec<SavedChip>,
    /// The paths of the files that went along with the words; the files themselves are not copied, and are looked for where they were when the message is written again.
    pub(crate) files: Vec<String>,
    /// What was told of it, once it was told.
    doubt: Option<Doubt>,
    /// Its place in the order that the messages were handed over in, given by the book.
    seq: u64,
    pub(crate) trace: Trace,
}

impl Sent {
    /// A typed message that the Thread has shown no row for yet, with nothing of the Thread it was said in (the tests' way to make one; the view makes them with `said`).
    #[cfg(test)]
    pub(crate) fn new(attempt: Attempt, words: String, chips: Vec<SavedChip>, files: Vec<String>) -> Sent {
        let marks = files.iter().map(|path| KeptFile { path: path.clone(), size: 0, modified: 0 }).collect();
        let trace = Trace {
            id: send_policy::new_id(),
            origin: Origin::Typed,
            standing: Standing::Sending,
            rows_before: 0,
            at: crate::scrollsave::now(),
            who: Who::default(),
            again: 0,
            marks,
            earlier: false,
            unchecked: false,
            call: None,
        };
        Sent { attempt, words, chips, files, doubt: None, seq: 0, trace }
    }

    /// A message with the trace that the view made for it.
    pub(crate) fn said(attempt: Attempt, words: String, chips: Vec<SavedChip>, files: Vec<String>, trace: Trace) -> Sent {
        Sent { attempt, words, chips, files, doubt: None, seq: 0, trace }
    }

    /// The message that a file holds, as a window finds it: it is `earlier`, and nobody follows it on the line.
    fn from_kept(kept: Kept) -> Sent {
        let doubt = match kept.standing {
            Standing::NotSent => Some(Doubt::NotSent),
            Standing::Unknown => Some(Doubt::Unsure),
            _ => None,
        };
        // What the window before had seen in its rows is no more than what the server read for the window that reads it: these rows are asked again, and the message is open until they show it.
        let standing = if kept.standing.is_taken() { Standing::Accepted } else { kept.standing };
        let files = kept.files.iter().map(|file| file.path.clone()).collect();
        let trace = Trace {
            id: kept.id,
            origin: kept.origin,
            standing,
            rows_before: kept.rows_before,
            at: kept.at,
            who: kept.who,
            again: kept.again,
            marks: kept.files,
            earlier: true,
            unchecked: true,
            call: None,
        };
        Sent { attempt: Attempt::next(), words: kept.words, chips: kept.chips, files, doubt, seq: 0, trace }
    }

    /// The record of it, as the file keeps it.
    pub(crate) fn kept(&self) -> Kept {
        Kept {
            id: self.trace.id.clone(),
            origin: self.trace.origin,
            standing: self.trace.standing,
            words: self.words.clone(),
            chips: self.chips.clone(),
            files: self.trace.marks.clone(),
            rows_before: self.trace.rows_before,
            at: self.trace.at,
            who: self.trace.who.clone(),
            again: self.trace.again,
        }
    }

    /// Where it stands in the order that the messages were handed over in: what a file brought comes before what this window handed over.
    fn order(&self) -> (bool, u64) {
        (!self.trace.earlier, self.seq)
    }

    /// Whether the person is to be offered something for it now: it is not on its way, was not taken up, and the Thread has been looked at for it.
    fn is_offered(&self) -> bool {
        !self.trace.unchecked && send_policy::offer(self.trace.origin, self.trace.standing).is_some()
    }

    /// Whether it was said in the Thread that is `now`. What a file holds of another Thread (the number of a pane that another Thread has now, a conversation that the pane has left) is not
    /// counted against this Thread's rows and is not offered in it, and it stays in the file as it was.
    fn is_of(&self, now: &Who) -> bool {
        self.trace.who.moved_to(now).is_none()
    }

    /// Whether the Up arrow of the field brings it back: the person wrote it there, and it is told as lost.
    fn is_in_the_arrow(&self) -> bool {
        self.doubt.is_some() && !self.trace.unchecked && self.trace.origin.is_in_the_arrow()
    }
}

/// A message that the Thread shows as a row of the person's and whose turn it does not show as over. The agent took it up as far as the rows say, so nothing is offered for it and nobody follows
/// it; its words stay all the same, in the file too, because the row may be all there is of it when the window ends.
struct Held {
    sent: Sent,
    /// Its row among the messages of the person's that the Thread shows (`send_policy::places`): the turn is over when the Thread shows an end of a turn after that row.
    row: usize,
}

/// The messages that one Thread follows, in the order that they were sent.
#[derive(Default)]
pub(crate) struct Sends {
    /// What the line follows and what it told as lost, and what a file brought: nothing here has been seen in the rows.
    kept: VecDeque<Sent>,
    /// What the server read and the rows have not shown yet.
    accepted: VecDeque<Sent>,
    /// What the rows show and the Thread has not shown the turn of as over.
    held: VecDeque<Held>,
    // Keep the result even when a completed row has already left the book.
    standing_attempt: Option<(Attempt, bool)>,
    next_seq: u64,
    /// Counts every change of what is open, so that the view writes the file when it moved and not otherwise.
    rev: u64,
}

impl Sends {
    pub(crate) fn follow_standing(&mut self, attempt: Attempt) {
        self.standing_attempt = Some((attempt, false));
    }

    /// Supply the missing transcript acknowledgement in stand-in window tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn confirm_standing_for_test(&mut self) {
        if let Some((_, taken)) = &mut self.standing_attempt {
            *taken = true;
        }
    }

    pub(crate) fn standing_taken(&self, attempt: Attempt) -> Option<bool> {
        if self.standing_attempt == Some((attempt, true)) {
            return Some(true);
        }
        match self.standing_of(attempt) {
            Some((Standing::Sending | Standing::Accepted, _)) => None,
            _ => Some(false),
        }
    }


    /// How often what is open has changed.
    pub(crate) fn rev(&self) -> u64 {
        self.rev
    }

    /// A message was given to the line: it is followed from now on. When the book is full the oldest message that is already told as lost is let go of first (the arrow up of the
    /// field still has its words, as it has for everything that was sent), then the oldest one that is not.
    pub(crate) fn follow(&mut self, mut sent: Sent) {
        if self.kept.len() >= MOST_KEPT {
            let at = self.kept.iter().position(|kept| kept.doubt.is_some()).unwrap_or(0);
            self.kept.remove(at);
        }
        self.next_seq += 1;
        sent.seq = self.next_seq;
        self.kept.push_back(sent);
        self.rev += 1;
    }

    /// The line refused the message of `attempt`: it never left the window, its words are in the field still, and the book has nothing to follow.
    pub(crate) fn withdraw(&mut self, attempt: Attempt) -> bool {
        let Some(at) = self.kept.iter().position(|sent| sent.attempt == attempt) else { return false };
        self.kept.remove(at);
        self.rev += 1;
        true
    }

    /// What the line says became of the message of `attempt`: nothing is said of one that the server read, and the line lets go of it (it is `Accepted`, and stays in the book
    /// until the rows show it); one that went wrong is kept and told the first time only. It says what the person is to be told, or nothing for a message that is not in the
    /// book (it was let go of, the rows showed it first, or it is another Thread's).
    pub(crate) fn settle(&mut self, attempt: Attempt, outcome: Outcome) -> Option<Doubt> {
        let at = self.kept.iter().position(|sent| sent.attempt == attempt)?;
        let doubt = match outcome {
            Outcome::Heard => {
                let mut sent = self.kept.remove(at)?;
                self.rev += 1;
                // The agent may show no row for a command: what the server read of one is not kept to be looked for in the rows.
                if send_policy::may_show_no_row(&sent.words) {
                    return None;
                }
                sent.trace.standing = sent.trace.standing.heard();
                if self.accepted.len() >= MOST_KEPT {
                    self.accepted.pop_front();
                }
                self.accepted.push_back(sent);
                return None;
            }
            Outcome::NotSent => Doubt::NotSent,
            Outcome::Unsure => Doubt::Unsure,
        };
        let sent = &mut self.kept[at];
        if sent.doubt.is_some() {
            return None;
        }
        sent.doubt = Some(doubt);
        sent.trace.standing = match doubt {
            Doubt::NotSent => sent.trace.standing.never_left(),
            Doubt::Unsure => sent.trace.standing.unsure(),
        };
        self.rev += 1;
        Some(doubt)
    }

    /// Whether some message that the person wrote in the field was told as lost and is still here to be brought back.
    pub(crate) fn has_lost(&self) -> bool {
        self.kept.iter().any(Sent::is_in_the_arrow)
    }

    /// The message that `take_lost` takes, looked at and left in the book: a way back that may be turned away (a file whose folder does not answer) lets go of it only once the field holds it.
    pub(crate) fn first_lost(&self) -> Option<&Sent> {
        self.kept.iter().find(|sent| sent.is_in_the_arrow())
    }

    /// The message that was lost first and has not been brought back: the messages come back in the order that they were written, so that said again they are said in that order.
    pub(crate) fn take_lost(&mut self) -> Option<Sent> {
        let at = self.kept.iter().position(Sent::is_in_the_arrow)?;
        self.rev += 1;
        self.kept.remove(at)
    }

    /// The messages that the person is offered something for in the Thread that is `now`, oldest first.
    pub(crate) fn offered(&self, now: &Who) -> Vec<&Sent> {
        let mut offered: Vec<&Sent> = self.kept.iter().filter(|sent| sent.is_offered() && sent.is_of(now) && (sent.trace.who.account.is_empty() || sent.trace.who.account == now.account)).collect();
        offered.sort_by_key(|sent| sent.order());
        offered
    }

    /// Whether the card has something to offer for any message of any Thread (a cheap question, asked at every frame): who it was said in is asked of the ones that are.
    pub(crate) fn is_offering(&self) -> bool {
        self.kept.iter().any(Sent::is_offered)
    }

    /// The message with this id, taken out of the book: the person put it back, said it again or let it go.
    pub(crate) fn take_by_id(&mut self, id: &str) -> Option<Sent> {
        let at = self.kept.iter().position(|sent| sent.trace.id == id)?;
        self.rev += 1;
        self.kept.remove(at)
    }

    /// The messages that the file of a window before this one held, under the keys of this Thread: they are put in the order that they were handed over in, before any that this window handed
    /// over, and are not offered until the Thread has been looked at (`reconcile`). One that is in the book already (the same id, which the file under a second key of the Thread holds too) is
    /// not taken twice. Whether it took any.
    pub(crate) fn adopt(&mut self, records: Vec<Kept>) -> bool {
        let mut any = false;
        for record in records {
            if self.kept.iter().chain(self.accepted.iter()).chain(self.held.iter().map(|held| &held.sent)).any(|sent| sent.trace.id == record.id) {
                continue;
            }
            let mut sent = Sent::from_kept(record);
            self.next_seq += 1;
            sent.seq = self.next_seq;
            if self.kept.len() >= MOST_KEPT {
                self.kept.pop_front();
            }
            self.kept.push_back(sent);
            any = true;
        }
        if any {
            // What was handed over in this window before the file was read stands after what the file held.
            self.kept.make_contiguous().sort_by_key(Sent::order);
            self.rev += 1;
        }
        any
    }

    /// Whether the rows of the Thread are worth asking: some message may yet be shown in them, or has not been looked for since a file brought it, or the turn of one that they show is not over.
    pub(crate) fn needs_a_look(&self) -> bool {
        !self.held.is_empty() || self.kept.iter().chain(self.accepted.iter()).any(|sent| sent.trace.unchecked || sent.trace.standing.is_open())
    }

    /// Settles every message of the Thread that is `now` that may yet be shown by what the Thread shows (`send_policy::settled`): the ones that the rows show stop being followed, and are held
    /// until the Thread shows the turn after them as over (`Held`: the row is not the agent's disk, and the words are all that a window that ends now would have); one that came from a file and that
    /// the rows do not show becomes what it was not before, a message that may not have arrived (or one that never left, as it was), and is offered from now on. A message of another Thread is
    /// not asked of these rows at all. Whether anything changed.
    pub(crate) fn reconcile(&mut self, shown: Shown, now: &Who) -> bool {
        // Every message, in the order that it was handed over in: (its place in that order, in `accepted`, place).
        let mut order: Vec<((bool, u64), bool, usize)> =
            self.kept.iter().enumerate().filter(|(_, sent)| sent.is_of(now)).map(|(at, sent)| (sent.order(), false, at)).collect();
        order.extend(self.accepted.iter().enumerate().filter(|(_, sent)| sent.is_of(now)).map(|(at, sent)| (sent.order(), true, at)));
        order.sort();
        let pending: Vec<Pending> = order
            .iter()
            .map(|(_, accepted, place)| {
                let sent = if *accepted { &self.accepted[*place] } else { &self.kept[*place] };
                Pending { standing: sent.trace.standing, rows_before: sent.trace.rows_before }
            })
            .collect();
        let (rows, standings) = (send_policy::places(&pending), send_policy::settled(&pending, shown));
        let mut changed = false;
        // What the rows show, as (in `accepted`, place, its row where the turn after it is not over), and the last row that they showed of it.
        let (mut leaving, mut last_shown): (Vec<(bool, usize, Option<usize>)>, usize) = (Vec::new(), 0);
        for ((each, standing), row) in order.iter().zip(standings).zip(rows) {
            let (_, accepted, place) = *each;
            let sent = if accepted { &mut self.accepted[place] } else { &mut self.kept[place] };
            if standing.is_taken() {
                if self.standing_attempt == Some((sent.attempt, false)) {
                    self.standing_attempt = Some((sent.attempt, true));
                }
                last_shown = last_shown.max(row.unwrap_or(0));
                leaving.push((accepted, place, row.filter(|_| standing == Standing::Taken)));
                changed = true;
            } else if sent.trace.unchecked {
                sent.trace.unchecked = false;
                sent.trace.standing = standing.after_a_restart();
                sent.doubt = match sent.trace.standing {
                    Standing::NotSent => Some(Doubt::NotSent),
                    Standing::Unknown => Some(Doubt::Unsure),
                    _ => sent.doubt,
                };
                changed = true;
            }
        }
        // Places are taken out from the back, so that the ones that are still to be taken out stay where they were counted.
        leaving.sort_unstable_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
        for (accepted, place, row) in leaving {
            let went = if accepted { self.accepted.remove(place) } else { self.kept.remove(place) };
            if let (Some(mut sent), Some(row)) = (went, row) {
                sent.trace.standing = Standing::Taken;
                sent.trace.unchecked = false;
                self.held.push_back(Held { sent, row });
            }
        }
        if last_shown > 0 {
            // What was handed over before the rows showed the messages that left keeps its place behind them: it is counted from the rows that the Thread had then, and those messages were not among them.
            for sent in self.kept.iter_mut().chain(self.accepted.iter_mut()) {
                if sent.is_of(now) && sent.trace.standing.is_open() {
                    sent.trace.rows_before = sent.trace.rows_before.max(last_shown);
                }
            }
        }
        let before = self.held.len();
        self.held.retain(|held| !(held.sent.is_of(now) && send_policy::turn_is_over(held.row, shown)));
        changed |= self.held.len() != before;
        self.held.make_contiguous().sort_by_key(|held| held.sent.order());
        while self.held.len() > MOST_KEPT {
            self.held.pop_front();
        }
        if changed {
            self.rev += 1;
        }
        changed
    }

    /// Where the message of `attempt` stands now and the id of its record, for a window that says what became of a message it handed over by a road of its own (a reply to several
    /// Threads). None where the book holds nothing of it: the Thread showed it as a row of the person's and it left the book, or the line refused it and it was let go of.
    pub(crate) fn standing_of(&self, attempt: Attempt) -> Option<(Standing, String)> {
        let found = self.kept.iter().chain(self.accepted.iter()).find(|sent| sent.attempt == attempt)?;
        Some((found.trace.standing, found.trace.id.clone()))
    }

    /// Where the Thread will show the message of `attempt` among the messages of the person's that it shows, counted as `reconcile` counts them (`send_policy::places`): after what the Thread
    /// showed when the message was handed over, and after every open message of this Thread that was handed over before it. A window that says what became of a message that it handed over
    /// asks it right after, while the message is open; with the Thread's own count of what has had its turn, that tells a message that waits from one that has had its turn. None where the
    /// book holds nothing of it, or holds it as one that has no row to come.
    pub(crate) fn place_of(&self, attempt: Attempt, now: &Who) -> Option<usize> {
        let mut order: Vec<((bool, u64), Attempt, Pending)> = self
            .kept
            .iter()
            .chain(self.accepted.iter())
            .filter(|sent| sent.is_of(now))
            .map(|sent| (sent.order(), sent.attempt, Pending { standing: sent.trace.standing, rows_before: sent.trace.rows_before }))
            .collect();
        order.sort_by_key(|(place, ..)| *place);
        let at = order.iter().position(|(_, each, _)| *each == attempt)?;
        let pending: Vec<Pending> = order.iter().map(|(.., pending)| *pending).collect();
        send_policy::places(&pending)[at]
    }

    /// Where the Thread shows the messages of this Thread (the one that is `now`) that were said into a call and that `shown` finds in its rows, counted as `place_of` counts them. Asked right
    /// before `reconcile` lets those messages go: the book has nothing of one afterwards, and what it was said by is what the Thread keeps by the name of its row (`ChatLog::keep_spoken`).
    /// It settles what `reconcile` settles, with the same rule (`send_policy::settled`), so a message that the rows do not show for certain is not named.
    pub(crate) fn spoken_shown(&self, shown: Shown, now: &Who) -> Vec<usize> {
        self.spoken_sent(shown, now).into_iter().map(|(place, _)| place).collect()
    }

    /// `spoken_shown` with the number of the call that said each message (`Trace::call`), for the ones whose call is known: a message that a file brought, or that no call of this window handed
    /// over, is left out. The Thread keeps it beside the name of the row (`ChatLog::keep_spoken_in`), so that a call knows its own words from the ones that an earlier call said.
    pub(crate) fn spoken_calls_shown(&self, shown: Shown, now: &Who) -> Vec<(usize, u64)> {
        self.spoken_sent(shown, now).into_iter().filter_map(|(place, sent)| Some((place, sent.trace.call?))).collect()
    }

    /// The messages that `spoken_shown` names, each with the place that it is named at.
    fn spoken_sent(&self, shown: Shown, now: &Who) -> Vec<(usize, &Sent)> {
        let mut order: Vec<&Sent> = self.kept.iter().chain(self.accepted.iter()).filter(|sent| sent.is_of(now)).collect();
        order.sort_by_key(|sent| sent.order());
        let pending: Vec<Pending> = order.iter().map(|sent| Pending { standing: sent.trace.standing, rows_before: sent.trace.rows_before }).collect();
        let (places, standings) = (send_policy::places(&pending), send_policy::settled(&pending, shown));
        order
            .iter()
            .zip(places.into_iter().zip(standings))
            .filter(|(sent, (_, standing))| sent.trace.origin == Origin::Spoken && sent.trace.standing.is_open() && standing.is_taken())
            .filter_map(|(sent, (place, _))| place.map(|place| (place, *sent)))
            .collect()
    }

    /// The message of `attempt` was said by the call with the number `call` (`Trace::call`); false where the book holds nothing of it. It is told right after the message is put in the book, before
    /// the Thread can show a row for it, and what the file keeps of it is not changed: the number is this process's own.
    pub(crate) fn said_in_call(&mut self, attempt: Attempt, call: u64) -> bool {
        let Some(sent) = self.kept.iter_mut().chain(self.accepted.iter_mut()).find(|sent| sent.attempt == attempt) else { return false };
        sent.trace.call = Some(call);
        true
    }

    /// What is open, as the file keeps it, in the order that it was handed over in: what the line follows, what it told as lost, what the server read and the rows have not shown, and what the
    /// rows show and the Thread has not shown the turn of as over.
    pub(crate) fn records(&self) -> Vec<Kept> {
        let mut all: Vec<&Sent> = self.kept.iter().chain(self.accepted.iter()).chain(self.held.iter().map(|held| &held.sent)).collect();
        all.sort_by_key(|sent| sent.order());
        all.into_iter().map(Sent::kept).collect()
    }

    /// How many messages are in the book, whatever became of them (for the tests): the ones that the line follows and the ones that it told as lost.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.kept.len()
    }

    /// How many messages the server read that the rows have not shown yet (for the tests).
    #[cfg(test)]
    pub(crate) fn accepted_len(&self) -> usize {
        self.accepted.len()
    }

    /// How many messages the rows show and the Thread has not shown the turn of as over (for the tests).
    #[cfg(test)]
    pub(crate) fn held_len(&self) -> usize {
        self.held.len()
    }

    /// The attempts that are in the book, oldest first (for the tests).
    #[cfg(test)]
    pub(crate) fn attempts(&self) -> Vec<Attempt> {
        self.kept.iter().map(|sent| sent.attempt).collect()
    }
}

/// What a person is told of a message that did not leave: the Up arrow in an empty field is the way back to it.
const NOT_SENT: &str = tr_const!("Not sent: the connection broke first, so the Up arrow in an empty field brings it back");
/// What a person is told of a message that left, and that the server was not heard to read before the line ended.
const MAY_NOT_HAVE_ARRIVED: &str = tr_const!("May not have arrived: the connection broke after, so the Up arrow in an empty field brings it back");

impl Terminal {
    /// A message of the person's was given to the line, which follows it (`Session::input_marked`): the window keeps what is needed to write it again until the Thread is known to have it.
    pub(crate) fn follow_send(&mut self, sent: Sent) {
        self.sends.follow(sent);
    }

    /// The line refused a message that was put in the book before it was asked (`ChatView::keep_request` writes the record first): nothing is followed.
    pub(crate) fn unfollow_send(&mut self, attempt: Attempt) -> bool {
        self.sends.withdraw(attempt)
    }

    /// The Thread shows the messages that stand at `places` (`Sends::spoken_shown`), and they were said into a call: the Thread keeps that by the names of their rows.
    pub(crate) fn keep_spoken_rows(&mut self, places: &[usize]) {
        if let Some(log) = self.chat.as_mut() {
            log.keep_spoken(places);
        }
    }

    /// The same for the messages whose call is known (`Sends::spoken_calls_shown`): the Thread keeps the number of the call that said each one, by the name of its row.
    pub(crate) fn keep_spoken_calls(&mut self, said: &[(usize, u64)]) {
        if let Some(log) = self.chat.as_mut() {
            log.keep_spoken_in(said);
        }
    }

    /// Whether the turn that goes on in the Thread began from words that were said into a call (`ChatLog::spoken_turn`). It does not ask whether a call is on: one that ended before the agent's
    /// tool came has left the Thread as it was.
    pub(crate) fn spoken_turn(&self) -> bool {
        self.chat.as_ref().is_some_and(|log| log.spoken_turn())
    }

    /// What the line says became of a message that was followed: the first time that it went wrong it is said in the Thread, as a plain note that stays where it was said (a red note
    /// is wiped by the Thread that is told again after the line is mended, and this is just the time that a person needs it).
    pub(super) fn hear_attempt(&mut self, attempt: Attempt, outcome: Outcome, cx: &mut Context<Self>) {
        self.tap.settled(attempt, outcome);
        let before = self.sends.rev();
        let doubt = self.sends.settle(attempt, outcome);
        // What the line said changed what is open, and the view keeps what is open in a file: it looks when the pane says it changed.
        if self.sends.rev() != before {
            cx.notify();
        }
        let Some(doubt) = doubt else { return };
        let words = match doubt {
            Doubt::NotSent => tr!(NOT_SENT),
            Doubt::Unsure => tr!(MAY_NOT_HAVE_ARRIVED),
        };
        self.note_plainly(&words, cx);
    }

    /// Whether a message that the person wrote in the field was told as lost and can be brought back.
    pub(crate) fn has_lost_send(&self) -> bool {
        self.sends.has_lost()
    }

    /// The message that was told as lost first, taken out of the book to be put on the field again.
    pub(crate) fn take_lost_send(&mut self) -> Option<Sent> {
        self.sends.take_lost()
    }

    /// The book of this Thread's messages, for the view that keeps it in a file and offers what is open.
    pub(crate) fn sends(&self) -> &Sends {
        &self.sends
    }

    pub(crate) fn sends_mut(&mut self) -> &mut Sends {
        &mut self.sends
    }

    /// What the line would say of a message, handed to the pane by a test: the pane of a test window has no server that says anything.
    #[cfg(test)]
    pub(crate) fn hears_the_line_say(&mut self, attempt: Attempt, outcome: Outcome, cx: &mut Context<Self>) {
        self.handle_events(vec![Incoming::Attempt(attempt, outcome)], cx);
    }

    /// The messages that the book holds, for the tests.
    #[cfg(test)]
    pub(crate) fn sends_for_test(&self) -> &Sends {
        &self.sends
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(attempt: Attempt, words: &str, files: &[&str]) -> Sent {
        Sent::new(attempt, words.to_string(), Vec::new(), files.iter().map(|file| file.to_string()).collect())
    }

    // Mended to the new fact: the line lets go of a message that the server read and says nothing, as it always did, but the book keeps it as `Accepted` until the rows show it (it was let go
    // of altogether), so that a window that ends between the server and the agent still has the words.
    #[test]
    fn a_message_that_the_server_read_is_let_go_of_by_the_line_and_nothing_is_said() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(sent(attempt, "hello", &[]));
        assert_eq!(book.settle(attempt, Outcome::Heard), None);
        assert_eq!(book.len(), 0, "the line follows it no more");
        assert!(!book.has_lost());
        // The server's word is not the agent's: the message stays in the book as one that was read, until the rows show it.
        assert_eq!(book.accepted_len(), 1);
        assert!(book.offered(&Who::default()).is_empty(), "and nothing is offered for a message that is on its way");
    }

    #[test]
    fn a_message_that_went_wrong_is_told_once_and_kept_until_it_is_taken() {
        let mut book = Sends::default();
        let (one, two) = (Attempt::next(), Attempt::next());
        book.follow(sent(one, "one", &["/work/one.png"]));
        book.follow(sent(two, "two", &[]));
        assert!(!book.has_lost(), "nothing is lost until the line says so");
        assert!(book.take_lost().is_none(), "and a message that is still on its way is not offered");
        assert_eq!(book.settle(one, Outcome::NotSent), Some(Doubt::NotSent));
        assert_eq!(book.settle(one, Outcome::Unsure), None, "what was told is not told again");
        assert_eq!(book.settle(two, Outcome::Unsure), Some(Doubt::Unsure));
        let first = book.take_lost().expect("the one that was lost first");
        assert_eq!((first.attempt, first.words.as_str(), first.files.as_slice()), (one, "one", &["/work/one.png".to_string()][..]));
        assert_eq!(book.take_lost().map(|sent| sent.attempt), Some(two));
        assert!(book.take_lost().is_none());
        assert_eq!(book.len(), 0);
    }

    #[test]
    fn a_word_from_the_server_that_comes_late_takes_the_card_of_the_message_away_and_changes_nothing_of_one_that_was_taken() {
        let mut book = Sends::default();
        let (one, two) = (Attempt::next(), Attempt::next());
        book.follow(sent(one, "one", &[]));
        book.follow(sent(two, "two", &[]));
        assert_eq!(book.settle(one, Outcome::Unsure), Some(Doubt::Unsure));
        assert_eq!(book.settle(two, Outcome::Unsure), Some(Doubt::Unsure));
        assert_eq!(book.offered(&Who::default()).len(), 2, "the line ended before either was known to be read, and both are on the card");
        // The server's word on the first comes after the line told that it may not have arrived: the card for it goes, and it stays as one that was read until the rows show it.
        assert_eq!(book.settle(one, Outcome::Heard), None);
        let on_the_card: Vec<Attempt> = book.offered(&Who::default()).iter().map(|sent| sent.attempt).collect();
        assert_eq!(on_the_card, [two]);
        assert_eq!(book.accepted_len(), 1);
        // The person pressed the card of the second before its word came: it is theirs again, and the word that comes after finds nothing of it to settle. Nothing is said again by itself.
        let id = book.offered(&Who::default())[0].trace.id.clone();
        assert!(book.take_by_id(&id).is_some());
        assert_eq!(book.settle(two, Outcome::Heard), None);
        assert_eq!((book.len(), book.accepted_len()), (0, 1), "the message that was taken is not brought back by a word that comes after it");
    }

    #[test]
    fn the_message_that_comes_back_first_can_be_looked_at_and_stays_in_the_book_until_it_is_taken() {
        let mut book = Sends::default();
        let (one, two) = (Attempt::next(), Attempt::next());
        book.follow(sent(one, "one", &["/work/one.png"]));
        book.follow(sent(two, "two", &[]));
        assert!(book.first_lost().is_none(), "nothing is lost until the line says so");
        assert_eq!(book.settle(two, Outcome::Unsure), Some(Doubt::Unsure));
        assert_eq!(book.first_lost().map(|sent| sent.attempt), Some(two));
        assert_eq!(book.first_lost().map(|sent| sent.attempt), Some(two), "looking at it takes nothing");
        assert_eq!(book.settle(one, Outcome::NotSent), Some(Doubt::NotSent));
        let looked = book.first_lost().map(|sent| (sent.attempt, sent.files.clone()));
        assert_eq!(looked, Some((one, vec!["/work/one.png".to_string()])), "the one that was written first comes back first");
        assert_eq!(book.take_lost().map(|sent| sent.attempt), Some(one), "and it is the one that is taken");
        assert_eq!(book.first_lost().map(|sent| sent.attempt), Some(two));
    }

    #[test]
    fn messages_of_the_same_words_are_two_and_come_back_each_with_its_own_files() {
        let mut book = Sends::default();
        let (one, two) = (Attempt::next(), Attempt::next());
        book.follow(sent(one, "same words", &["/work/a.png"]));
        book.follow(sent(two, "same words", &["/work/b.png"]));
        assert_eq!(book.settle(two, Outcome::NotSent), Some(Doubt::NotSent), "the second was lost, and it is the second that is told");
        assert_eq!(book.len(), 2);
        assert_eq!(book.take_lost().map(|sent| sent.files), Some(vec!["/work/b.png".to_string()]));
        assert_eq!(book.attempts(), vec![one], "the first is still followed, with its own file");
        assert_eq!(book.settle(one, Outcome::Unsure), Some(Doubt::Unsure));
        assert_eq!(book.take_lost().map(|sent| sent.files), Some(vec!["/work/a.png".to_string()]));
    }

    #[test]
    fn where_a_message_stands_is_read_from_the_book_by_its_attempt_and_a_message_it_does_not_hold_has_no_place() {
        let mut book = Sends::default();
        let (one, two, three) = (Attempt::next(), Attempt::next(), Attempt::next());
        for attempt in [one, two, three] {
            book.follow(sent(attempt, "same words", &[]));
        }
        assert_eq!(book.standing_of(one).map(|(standing, _)| standing), Some(Standing::Sending));
        assert_eq!(book.settle(one, Outcome::Heard), None);
        assert_eq!(book.settle(two, Outcome::NotSent), Some(Doubt::NotSent));
        assert_eq!(book.settle(three, Outcome::Unsure), Some(Doubt::Unsure));
        assert_eq!(book.standing_of(one).map(|(standing, _)| standing), Some(Standing::Accepted), "read by the server, not yet shown by the Thread");
        assert_eq!(book.standing_of(two).map(|(standing, _)| standing), Some(Standing::NotSent));
        assert_eq!(book.standing_of(three).map(|(standing, _)| standing), Some(Standing::Unknown));
        let ids: Vec<String> = [one, two, three].iter().filter_map(|attempt| book.standing_of(*attempt)).map(|(_, id)| id).collect();
        assert_eq!(ids.len(), 3);
        assert!(ids[0] != ids[1] && ids[1] != ids[2], "each message has an id of its own, whatever its words");
        assert_eq!(book.standing_of(Attempt::next()), None, "a message of another Thread is not here");
        assert!(book.withdraw(two));
        assert_eq!(book.standing_of(two), None, "a message that the line refused leaves nothing");
    }

    #[test]
    fn what_another_thread_sent_is_not_in_the_book() {
        let mut book = Sends::default();
        book.follow(sent(Attempt::next(), "mine", &[]));
        assert_eq!(book.settle(Attempt::next(), Outcome::NotSent), None);
        assert!(!book.has_lost());
    }

    #[test]
    fn the_book_is_bounded_and_lets_go_of_what_was_told_first() {
        let mut book = Sends::default();
        let lost = Attempt::next();
        book.follow(sent(lost, "lost", &[]));
        assert_eq!(book.settle(lost, Outcome::NotSent), Some(Doubt::NotSent));
        let afloat: Vec<Attempt> = (0..MOST_KEPT + 3).map(|_| Attempt::next()).collect();
        for attempt in &afloat {
            book.follow(sent(*attempt, "on its way", &[]));
        }
        assert_eq!(book.len(), MOST_KEPT);
        assert!(!book.has_lost(), "the one that was told went first");
        assert_eq!(book.attempts(), afloat[3..].to_vec(), "then the oldest that is still on its way");
    }

    fn at_rows(attempt: Attempt, words: &str, rows_before: usize) -> Sent {
        let mut message = sent(attempt, words, &[]);
        message.trace.rows_before = rows_before;
        message
    }

    // Mended to the new fact: a message that the rows show still leaves what the book follows and what it offers, as it did, but its record is no longer let go of with the row: it is held
    // (`Taken`) until the Thread shows the turn after it as over, because the row is all that a window that ends before the agent has written the message down would have.
    #[test]
    fn a_message_that_the_server_read_leaves_the_book_when_the_rows_show_it_and_not_before() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(at_rows(attempt, "hello", 3));
        assert_eq!(book.settle(attempt, Outcome::Heard), None);
        assert!(!book.reconcile(Shown { users: 3, ended: 3 }, &Who::default()), "no new row: nothing changed");
        assert_eq!(book.accepted_len(), 1);
        assert!(book.reconcile(Shown { users: 4, ended: 3 }, &Who::default()));
        assert_eq!(book.accepted_len(), 0, "the agent took it up");
        assert_eq!(book.records().iter().map(|record| (record.words.as_str(), record.standing)).collect::<Vec<_>>(), [("hello", Standing::Taken)], "and its words stay until its turn is over");
        assert!(book.reconcile(Shown { users: 4, ended: 4 }, &Who::default()));
        assert!(book.records().is_empty(), "the Thread shows the turn over: the agent has it");
    }

    // Mended to the new fact: the same as above for a message that the rows showed before the line said anything; the record stays until the turn is over.
    #[test]
    fn the_rows_showing_a_message_before_the_line_says_so_leave_the_line_with_nothing_to_report() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(at_rows(attempt, "quick", 0));
        assert!(book.reconcile(Shown { users: 1, ended: 0 }, &Who::default()));
        assert_eq!(book.settle(attempt, Outcome::Unsure), None, "the message is in the Thread: no note says that it may not have arrived");
        assert_eq!(book.records().iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken], "it is held, not offered");
        assert!(book.offered(&Who::default()).is_empty() && !book.has_lost());
        assert!(book.reconcile(Shown { users: 1, ended: 1 }, &Who::default()));
        assert!(book.records().is_empty());
    }

    // The rows show a message and the agent's program ends before its turn does, as a power cut ends it: the window that comes up finds the words, and finds no row.
    #[test]
    fn a_message_that_the_rows_showed_and_the_turn_did_not_end_is_offered_when_the_next_window_finds_no_row_for_it() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(at_rows(attempt, "fix the build", 2));
        book.settle(attempt, Outcome::Heard);
        assert!(book.reconcile(Shown { users: 3, ended: 2 }, &Who::default()));
        assert_eq!(book.held_len(), 1);
        assert!(book.offered(&Who::default()).is_empty(), "while the Thread shows it, nothing is offered");
        // The window ends. The next one reads what the file kept, and the agent's own session shows two messages and not this one.
        let mut next = Sends::default();
        assert!(next.adopt(book.records()));
        assert!(next.offered(&Who::default()).is_empty() && next.needs_a_look(), "nothing is offered before the Thread was looked at");
        assert!(next.reconcile(Shown { users: 2, ended: 2 }, &Who::default()));
        let offered = next.offered(&Who::default());
        assert_eq!(offered.len(), 1, "the words of a message that is in no row are not lost");
        assert_eq!((offered[0].words.as_str(), offered[0].trace.standing, offered[0].trace.earlier), ("fix the build", Standing::Unknown, true));
        assert!(next.has_lost(), "and the Up arrow has them");
        // And again after a second window: the person did not decide, so the record is still there, still offered and never said by itself.
        let mut last = Sends::default();
        assert!(last.adopt(next.records()));
        assert!(last.reconcile(Shown { users: 2, ended: 2 }, &Who::default()));
        assert_eq!(last.offered(&Who::default()).iter().map(|sent| (sent.words.as_str(), sent.trace.standing)).collect::<Vec<_>>(), [("fix the build", Standing::Unknown)]);
    }

    // The control of the case above: the agent wrote the message down and its turn is not over when the window ends. The window that comes up finds the row, offers nothing and says nothing, and
    // so does the one after it; the record is let go of when the turn is over.
    #[test]
    fn a_message_that_the_agent_wrote_down_is_not_offered_after_a_window_and_is_let_go_of_when_its_turn_is_over() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(at_rows(attempt, "fix the build", 2));
        book.settle(attempt, Outcome::Heard);
        book.reconcile(Shown { users: 3, ended: 2 }, &Who::default());
        let mut next = Sends::default();
        next.adopt(book.records());
        assert!(next.reconcile(Shown { users: 3, ended: 2 }, &Who::default()), "the row is there: the message is the Thread's");
        assert!(next.offered(&Who::default()).is_empty() && !next.has_lost(), "no card, nothing to bring back");
        assert_eq!(next.records().iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken], "and it is held again until the turn is over");
        let mut last = Sends::default();
        last.adopt(next.records());
        assert!(last.reconcile(Shown { users: 3, ended: 2 }, &Who::default()));
        assert!(last.offered(&Who::default()).is_empty() && !last.has_lost(), "the second window finds the same");
        assert!(last.reconcile(Shown { users: 3, ended: 3 }, &Who::default()));
        assert!(last.records().is_empty() && !last.needs_a_look(), "the turn is over: nothing is kept and nothing is asked of the rows any more");
    }

    #[test]
    fn a_message_is_let_go_of_by_the_turn_that_follows_its_own_row_and_not_by_an_earlier_one() {
        let mut book = Sends::default();
        let (first, second) = (Attempt::next(), Attempt::next());
        book.follow(at_rows(first, "first", 0));
        book.follow(at_rows(second, "second", 0));
        book.settle(first, Outcome::Heard);
        book.settle(second, Outcome::Heard);
        assert!(book.reconcile(Shown { users: 2, ended: 0 }, &Who::default()));
        assert_eq!(book.held_len(), 2);
        assert!(book.reconcile(Shown { users: 2, ended: 1 }, &Who::default()));
        assert_eq!(book.records().iter().map(|record| record.words.as_str()).collect::<Vec<_>>(), ["second"], "the turn after the first row is over, and the second row's is not");
        assert!(book.reconcile(Shown { users: 2, ended: 2 }, &Who::default()));
        assert!(book.records().is_empty());
    }

    // Two messages that were handed over before the rows showed either: the first is shown, the second is not, and what is left of the second still has its row after the first's.
    #[test]
    fn a_message_that_waits_behind_one_that_the_rows_show_keeps_its_place_and_is_offered_when_a_window_finds_no_row_for_it() {
        let mut book = Sends::default();
        let (first, second) = (Attempt::next(), Attempt::next());
        book.follow(at_rows(first, "first", 4));
        book.follow(at_rows(second, "second", 4));
        book.settle(first, Outcome::Heard);
        book.settle(second, Outcome::Heard);
        let now = Who::default();
        assert!(book.reconcile(Shown { users: 5, ended: 5 }, &now));
        assert!(!book.reconcile(Shown { users: 5, ended: 5 }, &now), "the second has its row after the first's: the same rows say nothing more");
        assert_eq!(book.accepted_len(), 1, "it is not shown by the row that was the first message's");
        assert_eq!(book.place_of(second, &now), Some(6));
        let mut next = Sends::default();
        next.adopt(book.records());
        assert!(next.reconcile(Shown { users: 5, ended: 5 }, &now));
        assert_eq!(next.offered(&now).iter().map(|sent| sent.words.as_str()).collect::<Vec<_>>(), ["second"], "the first was written down, and the second was not");
    }

    #[test]
    fn what_a_thread_holds_is_let_go_of_by_the_rows_of_that_thread_alone() {
        let mut book = Sends::default();
        let (mine, theirs) = (Attempt::next(), Attempt::next());
        let there = Who { agent: "codex".into(), ..Who::default() };
        book.follow(at_rows(mine, "mine", 0));
        let mut message = at_rows(theirs, "theirs", 0);
        message.trace.who = there.clone();
        book.follow(message);
        book.settle(mine, Outcome::Heard);
        book.settle(theirs, Outcome::Heard);
        assert!(book.reconcile(Shown { users: 1, ended: 0 }, &Who::default()));
        assert!(book.reconcile(Shown { users: 1, ended: 0 }, &there));
        assert_eq!(book.held_len(), 2);
        assert!(book.reconcile(Shown { users: 1, ended: 1 }, &Who::default()));
        assert_eq!(book.records().iter().map(|record| record.words.as_str()).collect::<Vec<_>>(), ["theirs"], "the end of a turn of this Thread is not the end of the other Thread's");
    }

    #[test]
    fn the_messages_that_the_rows_show_are_held_in_the_order_that_they_were_handed_over_and_no_more_than_the_book_holds() {
        let mut book = Sends::default();
        let attempts: Vec<Attempt> = (0..MOST_KEPT + 2).map(|_| Attempt::next()).collect();
        for (at, attempt) in attempts.iter().enumerate() {
            book.follow(at_rows(*attempt, &format!("words {at}"), at));
            book.settle(*attempt, Outcome::Heard);
            assert!(book.reconcile(Shown { users: at + 1, ended: 0 }, &Who::default()));
        }
        let words: Vec<String> = book.records().into_iter().map(|record| record.words).collect();
        assert_eq!(words.len(), MOST_KEPT);
        assert_eq!(words.last().map(String::as_str), Some(format!("words {}", MOST_KEPT + 1).as_str()), "the newest is the last, and the oldest went first");
    }

    #[test]
    fn two_identical_messages_are_settled_one_row_each_and_never_both_by_the_first() {
        let mut book = Sends::default();
        let (first, second) = (Attempt::next(), Attempt::next());
        book.follow(at_rows(first, "same words", 2));
        book.follow(at_rows(second, "same words", 2));
        book.settle(first, Outcome::Heard);
        book.settle(second, Outcome::Heard);
        assert!(book.reconcile(Shown { users: 3, ended: 0 }, &Who::default()));
        assert_eq!(book.accepted_len(), 1, "one row is one message's");
        assert!(book.reconcile(Shown { users: 4, ended: 0 }, &Who::default()));
        assert_eq!(book.accepted_len(), 0);
    }

    #[test]
    fn a_message_is_placed_after_what_the_thread_showed_and_after_the_open_messages_before_it() {
        let mut book = Sends::default();
        let (first, second, never_left, third) = (Attempt::next(), Attempt::next(), Attempt::next(), Attempt::next());
        for attempt in [first, second, never_left] {
            book.follow(at_rows(attempt, "words", 5));
        }
        // The server read the first two, and the third never left, so it has no row to come.
        book.settle(first, Outcome::Heard);
        book.settle(second, Outcome::Heard);
        book.settle(never_left, Outcome::NotSent);
        book.follow(at_rows(third, "words", 5));
        let now = Who::default();
        assert_eq!(book.place_of(first, &now), Some(6));
        assert_eq!(book.place_of(second, &now), Some(7), "behind the message before it, whatever the Thread showed when it was handed over");
        assert_eq!(book.place_of(never_left, &now), None);
        assert_eq!(book.place_of(third, &now), Some(8), "a message that never left takes no row");
        assert_eq!(book.place_of(Attempt::next(), &now), None, "a message that is not in the book has none");
        // The Thread shows the first row: that message leaves the book and has no row to come.
        assert!(book.reconcile(Shown { users: 6, ended: 5 }, &now));
        assert_eq!(book.place_of(first, &now), None);
        // A message that was said in another Thread is not counted against this one.
        let other = Who { project: "/other".into(), ..Who::default() };
        assert_eq!(book.place_of(second, &other), None);
    }

    fn earlier(id: &str, standing: Standing, rows_before: usize) -> Kept {
        Kept {
            id: id.into(),
            origin: Origin::Typed,
            standing,
            words: format!("words of {id}"),
            chips: Vec::new(),
            files: Vec::new(),
            rows_before,
            at: 1,
            who: Who::default(),
            again: 0,
        }
    }

    #[test]
    fn what_a_file_brings_is_not_offered_before_the_thread_was_looked_at_and_never_twice() {
        let mut book = Sends::default();
        assert!(book.adopt(vec![earlier("a", Standing::Accepted, 5)]));
        assert!(!book.adopt(vec![earlier("a", Standing::Accepted, 5)]), "the same record under the Thread's other key is not taken twice");
        assert!(book.offered(&Who::default()).is_empty() && !book.has_lost(), "nothing is told before the rows are looked at");
        assert!(book.needs_a_look());
        // The Thread does not show it: it may not have arrived, and now it is offered, and the Up arrow has it too.
        assert!(book.reconcile(Shown { users: 5, ended: 5 }, &Who::default()));
        let offered = book.offered(&Who::default());
        assert_eq!(offered.len(), 1);
        assert_eq!((offered[0].trace.id.as_str(), offered[0].trace.standing, offered[0].trace.earlier), ("a", Standing::Unknown, true));
        assert!(book.has_lost());
        assert!(!book.reconcile(Shown { users: 5, ended: 5 }, &Who::default()), "and looking again changes nothing");
    }

    #[test]
    fn what_a_file_brought_and_the_thread_shows_is_let_go_without_a_word() {
        let mut book = Sends::default();
        book.adopt(vec![earlier("seen", Standing::Accepted, 5), earlier("not-seen", Standing::Accepted, 6)]);
        assert!(book.reconcile(Shown { users: 6, ended: 6 }, &Who::default()));
        let ids: Vec<String> = book.records().into_iter().map(|record| record.id).collect();
        assert_eq!(ids, ["not-seen"], "the first was shown, the second was not");
        assert_eq!(book.offered(&Who::default()).len(), 1);
    }

    #[test]
    fn a_message_that_never_left_is_offered_as_what_it_was_when_the_file_comes_back() {
        let mut book = Sends::default();
        book.adopt(vec![earlier("never", Standing::NotSent, 0)]);
        book.reconcile(Shown { users: 40, ended: 40 }, &Who::default());
        let offered = book.offered(&Who::default());
        assert_eq!(offered.len(), 1, "the rows of a Thread are no witness for a message that never left");
        assert_eq!(offered[0].trace.standing, Standing::NotSent);
    }

    #[test]
    fn a_command_that_the_server_read_is_not_kept_to_be_looked_for_in_the_rows_and_words_are() {
        let mut book = Sends::default();
        let (command, words) = (Attempt::next(), Attempt::next());
        book.follow(sent(command, "/compact", &[]));
        book.follow(sent(words, "fix the build", &[]));
        assert_eq!(book.records().len(), 2, "both are open until the server has read them");
        book.settle(command, Outcome::Heard);
        book.settle(words, Outcome::Heard);
        let kept: Vec<String> = book.records().into_iter().map(|record| record.words).collect();
        assert_eq!(kept, ["fix the build"], "the agent may show no row for a command, and a row that never comes would be taken for a message that never arrived");
    }

    // Mended to the new fact: the rows show the turn of the message over (`ended: 1`), which is what lets its record go; with the turn open it is held in the file, as every shown message is.
    #[test]
    fn what_a_file_holds_of_another_thread_is_not_asked_of_these_rows_not_offered_here_and_stays_in_the_file() {
        let mut book = Sends::default();
        let elsewhere = Who { project: "/other".into(), ..Who::default() };
        let mut theirs = earlier("theirs", Standing::Accepted, 0);
        theirs.who = elsewhere.clone();
        book.adopt(vec![theirs, earlier("mine", Standing::Accepted, 0)]);
        // These rows show one message: it is this Thread's, and it must not be taken for the other Thread's.
        assert!(book.reconcile(Shown { users: 1, ended: 1 }, &Who::default()));
        let ids: Vec<String> = book.records().into_iter().map(|record| record.id).collect();
        assert_eq!(ids, ["theirs"], "mine was shown; theirs was not asked, and is kept as it was");
        assert!(book.offered(&Who::default()).is_empty(), "and it is not offered in this Thread");
        assert!(!book.has_lost());
        // In its own Thread it is asked and offered.
        assert!(book.reconcile(Shown { users: 0, ended: 0 }, &elsewhere));
        assert_eq!(book.offered(&elsewhere).len(), 1);
    }

    #[test]
    fn a_message_that_this_window_handed_over_stands_after_what_the_file_held() {
        let mut book = Sends::default();
        let live = Attempt::next();
        book.follow(at_rows(live, "live", 9));
        book.adopt(vec![earlier("old", Standing::Unknown, 1)]);
        let ids: Vec<String> = book.records().into_iter().map(|record| record.words).collect();
        assert_eq!(ids[0], "words of old", "{ids:?}");
        assert_eq!(ids[1], "live");
    }

    #[test]
    fn a_message_is_taken_out_of_the_book_by_its_id_and_only_once() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        let message = sent(attempt, "mine", &[]);
        let id = message.trace.id.clone();
        book.follow(message);
        book.settle(attempt, Outcome::Unsure);
        let rev = book.rev();
        assert_eq!(book.take_by_id(&id).map(|sent| sent.words), Some("mine".to_string()));
        assert!(book.rev() > rev);
        assert!(book.take_by_id(&id).is_none(), "a press that comes twice finds nothing the second time");
    }

    #[test]
    fn a_message_that_the_line_refused_is_no_message_of_the_book() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        book.follow(sent(attempt, "refused", &[]));
        assert!(book.withdraw(attempt));
        assert!(!book.withdraw(attempt));
        assert!(book.records().is_empty() && book.attempts().is_empty());
    }

    #[test]
    fn what_a_spoken_message_loses_is_offered_but_is_not_in_the_arrow_of_the_field() {
        let mut book = Sends::default();
        let attempt = Attempt::next();
        let mut message = sent(attempt, "said aloud", &[]);
        message.trace.origin = Origin::Spoken;
        book.follow(message);
        book.settle(attempt, Outcome::NotSent);
        assert_eq!(book.offered(&Who::default()).len(), 1, "the strip offers it, as it offers a typed one");
        assert!(!book.has_lost() && book.take_lost().is_none(), "and the Up arrow, which is for what was written in the field, does not");
    }

    fn said_aloud(attempt: Attempt, words: &str, rows_before: usize) -> Sent {
        let mut message = at_rows(attempt, words, rows_before);
        message.trace.origin = Origin::Spoken;
        message
    }

    #[test]
    fn the_places_of_the_messages_said_into_a_call_are_told_as_the_rows_show_them_and_asking_lets_go_of_nothing() {
        let mut book = Sends::default();
        let (typed, spoken, later) = (Attempt::next(), Attempt::next(), Attempt::next());
        book.follow(at_rows(typed, "typed", 4));
        book.follow(said_aloud(spoken, "said", 4));
        book.follow(said_aloud(later, "said later", 4));
        for attempt in [typed, spoken, later] {
            book.settle(attempt, Outcome::Heard);
        }
        let now = Who::default();
        assert!(book.spoken_shown(Shown { users: 4, ended: 4 }, &now).is_empty(), "no new row is shown");
        assert!(book.spoken_shown(Shown { users: 5, ended: 4 }, &now).is_empty(), "the row that is shown is the typed message's");
        assert_eq!(book.spoken_shown(Shown { users: 6, ended: 4 }, &now), [6]);
        assert_eq!(book.spoken_shown(Shown { users: 7, ended: 7 }, &now), [6, 7], "a turn that is over after them does not change where they stand");
        assert_eq!(book.accepted_len(), 3, "the book lets go of them when the rows are reconciled, and not when this is asked");
    }

    #[test]
    fn the_call_that_said_a_message_is_told_with_its_place_and_a_message_of_no_known_call_is_left_out() {
        let mut book = Sends::default();
        let (before, this, unknown, typed) = (Attempt::next(), Attempt::next(), Attempt::next(), Attempt::next());
        book.follow(said_aloud(before, "said in the call before", 0));
        book.follow(said_aloud(this, "said in this call", 0));
        book.follow(said_aloud(unknown, "said by a call that is not known", 0));
        book.follow(at_rows(typed, "typed", 0));
        assert!(book.said_in_call(before, 41), "the line follows it still");
        for attempt in [before, this, unknown, typed] {
            book.settle(attempt, Outcome::Heard);
        }
        assert!(book.said_in_call(this, 42), "and the server has read it, and the rows do not show it yet");
        let now = Who::default();
        assert_eq!(book.spoken_calls_shown(Shown { users: 1, ended: 0 }, &now), [(1, 41)], "one row is shown, and it is the call before's");
        assert_eq!(book.spoken_calls_shown(Shown { users: 4, ended: 0 }, &now), [(1, 41), (2, 42)], "all are shown: the typed message is no speech, and a call that is not known is left out");
        assert_eq!(book.spoken_shown(Shown { users: 4, ended: 0 }, &now), [1, 2, 3], "the places of what was spoken are told as before, the unknown one's too");
        assert_eq!(book.accepted_len(), 4, "asking lets go of nothing");
    }

    #[test]
    fn a_message_that_the_book_does_not_hold_has_no_call_and_one_that_a_file_brings_has_none() {
        let mut book = Sends::default();
        assert!(!book.said_in_call(Attempt::next(), 7), "the book holds nothing of it");
        // The number is the process's own and is never written: what a window before this one kept is read back without it.
        let mut message = said_aloud(Attempt::next(), "said before the window began", 0);
        message.trace.call = Some(7);
        let back = Sent::from_kept(message.kept());
        assert_eq!(back.trace.call, None);
        assert_eq!(back.trace.origin, Origin::Spoken, "it is still the words of a call, of no call that is known");
    }

    #[test]
    fn a_message_that_never_left_a_doubt_before_it_a_typed_message_and_another_thread_are_not_named() {
        let now = Who::default();
        // A message that never left has no row to come: the one after it is the first row.
        let mut book = Sends::default();
        let (lost, said) = (Attempt::next(), Attempt::next());
        book.follow(said_aloud(lost, "lost", 0));
        book.follow(said_aloud(said, "said", 0));
        book.settle(lost, Outcome::NotSent);
        book.settle(said, Outcome::Heard);
        assert_eq!(book.spoken_shown(Shown { users: 1, ended: 0 }, &now), [1]);
        // The line broke between two messages: either may be the one that arrived, so nothing is named until both rows are shown.
        let mut doubtful = Sends::default();
        let (first, second) = (Attempt::next(), Attempt::next());
        doubtful.follow(at_rows(first, "typed", 2));
        doubtful.follow(said_aloud(second, "said", 2));
        doubtful.settle(first, Outcome::Unsure);
        doubtful.settle(second, Outcome::Heard);
        assert!(doubtful.spoken_shown(Shown { users: 3, ended: 0 }, &now).is_empty(), "one row is shown, and no count says whose it is");
        assert_eq!(doubtful.spoken_shown(Shown { users: 4, ended: 0 }, &now), [4], "both are shown: both arrived");
        // A typed message and a reply are no speech.
        let mut written = Sends::default();
        let (typed, reply) = (Attempt::next(), Attempt::next());
        written.follow(at_rows(typed, "typed", 0));
        let mut message = at_rows(reply, "reply", 0);
        message.trace.origin = Origin::Reply;
        written.follow(message);
        written.settle(typed, Outcome::Heard);
        written.settle(reply, Outcome::Heard);
        assert!(written.spoken_shown(Shown { users: 2, ended: 0 }, &now).is_empty());
        // A message said in another Thread is not counted against this one's rows, and its own Thread counts its own.
        let mut twins = Sends::default();
        let (mine, theirs) = (Attempt::next(), Attempt::next());
        let there = Who { agent: "codex".into(), ..Who::default() };
        twins.follow(said_aloud(mine, "said here", 0));
        let mut message = said_aloud(theirs, "said there", 0);
        message.trace.who = there.clone();
        twins.follow(message);
        twins.settle(mine, Outcome::Heard);
        twins.settle(theirs, Outcome::Heard);
        assert_eq!(twins.spoken_shown(Shown { users: 2, ended: 0 }, &now), [1], "the other Thread's message takes no place here");
        assert_eq!(twins.spoken_shown(Shown { users: 1, ended: 0 }, &there), [1], "and in its own Thread the first place is its own");
    }
}
