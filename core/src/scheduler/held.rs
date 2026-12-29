//! Which server gave the pane of each seat that the host started, and the rule that follows from it.
//!
//! The number of a pane is its own only on the server that gave it. A server that is started again counts its panes from the same place, so the number of an older run's seat can be the number of a pane
//! that a person opened or a later run started, and that pane is not the seat: it is neither read as the seat nor closed at the time limit. What says that a pane is the seat is the server that gave it
//! (`Line::server_id`), noted when the seat is started; a seat is acted on only while its note is here and names the server that answers now.
//!
//! The note is made for the seat (the Computer, the number, and the name that the run gave the pane, which has the run's own number in it) and not for the number alone: a later seat that is given the
//! number of an older one must not take the older seat's note over, which would make the older seat look like its own pane again. A seat with no note is never taken for what its number says: what cannot
//! be shown to be the seat is neither read nor closed. Nothing here knows a socket or a pane, so the rule is told by its own tests.

use std::collections::HashMap;

/// How many notes are kept at once, at most. A note is let go of when its pane is over and when its seat is closed at the time limit; this bounds what reaches neither (a run that fell out of the history
/// before its time came), so the table cannot grow for ever. The oldest goes first, and a seat with no note is not acted on, so what is lost with it is only a seat that was forgotten long ago.
const MOST_NOTES: usize = 1024;

/// A seat as the host knows it: the Computer (empty for this one), the number of the pane there, and the name that the run gave the pane.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    machine: String,
    pane: u32,
    name: String,
}

impl Key {
    fn of(machine: &str, pane: u32, name: &str) -> Key {
        Key { machine: machine.to_string(), pane, name: name.to_string() }
    }
}

#[derive(Clone, Copy, Debug)]
struct Note {
    /// The server that gave the pane its number.
    server: u64,
    /// Counted by the table when the note is made, so that the oldest is found when there are too many.
    order: u64,
}

/// The server that gave the pane of each seat, by seat.
#[derive(Debug, Default)]
pub(super) struct Held {
    notes: HashMap<Key, Note>,
    made: u64,
}

impl Held {
    /// Notes that `server` gave the pane `pane` of the seat `name` on `machine`. A seat noted again (its start was told twice) has the newer server; a note for the number of another seat is another note.
    pub(super) fn bind(&mut self, machine: &str, pane: u32, name: &str, server: u64) {
        self.made += 1;
        self.notes.insert(Key::of(machine, pane, name), Note { server, order: self.made });
        if self.notes.len() > MOST_NOTES
            && let Some(oldest) = self.notes.iter().min_by_key(|(_, note)| note.order).map(|(key, _)| key.clone())
        {
            self.notes.remove(&oldest);
        }
    }

    /// Whether the pane of this seat is the one that the server `now` gave it. Only a note that names that very server says so. No note (a seat that this host did not start, one that was let go of, one that
    /// was dropped for the bound), or no word of which server answers (`now` is `None`), is a seat that cannot be shown to be its pane, and it is not acted on.
    pub(super) fn is_kept(&self, machine: &str, pane: u32, name: &str, now: Option<u64>) -> bool {
        match (self.notes.get(&Key::of(machine, pane, name)), now) {
            (Some(note), Some(now)) => note.server == now,
            _ => false,
        }
    }

    /// Lets go of the note of a seat that is closed: nothing is asked of its pane again.
    pub(super) fn release(&mut self, machine: &str, pane: u32, name: &str) {
        self.notes.remove(&Key::of(machine, pane, name));
    }

    /// Keeps the notes that `keep` says yes to, given the Computer, the number of the pane and the server that gave it.
    pub(super) fn retain(&mut self, mut keep: impl FnMut(&str, u32, u64) -> bool) {
        self.notes.retain(|key, note| keep(&key.machine, key.pane, note.server));
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.notes.len()
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: u32 = 1 << 20;

    #[test]
    fn a_seat_is_kept_while_the_server_that_gave_its_pane_is_the_one_that_answers_and_not_when_another_does() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        assert!(held.is_kept("box", FIRST, "nightly-3/run", Some(11)));
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(12)), "a server that was started again gives the number to another pane");
    }

    #[test]
    fn a_seat_that_was_never_noted_is_not_kept_whichever_server_answers() {
        let held = Held::default();
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(11)));
        assert!(!held.is_kept("", FIRST, "nightly-3/run", Some(1)), "this Computer is no exception");
    }

    #[test]
    fn a_seat_is_not_kept_when_there_is_no_word_of_which_server_answers() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", None), "a Computer that could not be asked is not one that answered");
    }

    #[test]
    fn a_later_seat_that_is_given_the_number_of_an_older_one_does_not_take_the_older_seat_over() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        // The server is started again, and the next run is given the same number.
        held.bind("box", FIRST, "nightly-4/run", 12);
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(12)), "the older seat is not the pane that has its number now");
        assert!(held.is_kept("box", FIRST, "nightly-4/run", Some(12)));
        assert!(held.is_kept("box", FIRST, "nightly-3/run", Some(11)), "and it is still its own pane on the server that gave it");
        assert_eq!(held.len(), 2);
    }

    #[test]
    fn the_same_number_on_two_computers_is_two_seats_and_each_goes_with_its_own_server() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        held.bind("lab", FIRST, "nightly-3/run", 21);
        assert!(held.is_kept("box", FIRST, "nightly-3/run", Some(11)));
        assert!(held.is_kept("lab", FIRST, "nightly-3/run", Some(21)));
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(21)), "the server of the other Computer does not make this seat its pane");
        assert!(!held.is_kept("lab", FIRST, "nightly-3/run", Some(11)));
    }

    #[test]
    fn a_pane_that_another_seat_renamed_or_a_person_opened_with_the_same_number_is_not_the_seat() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        assert!(!held.is_kept("box", FIRST, "my-terminal", Some(11)), "the name that the run gave is part of what the seat is");
        assert!(!held.is_kept("box", FIRST + 1, "nightly-3/run", Some(11)));
    }

    #[test]
    fn a_seat_that_is_let_go_of_is_no_longer_kept_and_the_others_stay() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        held.bind("box", FIRST + 1, "nightly-4/run", 11);
        held.release("box", FIRST, "nightly-3/run");
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(11)));
        assert!(held.is_kept("box", FIRST + 1, "nightly-4/run", Some(11)));
        held.release("box", FIRST, "nightly-3/run");
        assert_eq!(held.len(), 1, "letting go of what is not there is nothing");
    }

    #[test]
    fn a_seat_that_is_noted_again_has_the_newer_server_and_is_one_note() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        held.bind("box", FIRST, "nightly-3/run", 12);
        assert_eq!(held.len(), 1);
        assert!(held.is_kept("box", FIRST, "nightly-3/run", Some(12)));
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(11)));
    }

    #[test]
    fn only_the_notes_that_the_rule_keeps_stay() {
        let mut held = Held::default();
        held.bind("box", FIRST, "nightly-3/run", 11);
        held.bind("box", FIRST + 1, "nightly-4/run", 11);
        held.bind("lab", FIRST, "nightly-5/run", 21);
        held.retain(|machine, pane, server| !(machine == "box" && pane == FIRST && server == 11));
        assert!(held.is_kept("box", FIRST + 1, "nightly-4/run", Some(11)));
        assert!(held.is_kept("lab", FIRST, "nightly-5/run", Some(21)));
        assert!(!held.is_kept("box", FIRST, "nightly-3/run", Some(11)));
        assert_eq!(held.len(), 2);
    }

    #[test]
    fn the_oldest_note_goes_first_when_there_are_too_many_and_the_newest_is_kept() {
        let mut held = Held::default();
        for number in 0..=MOST_NOTES as u32 {
            held.bind("box", FIRST + number, &format!("nightly-{number}/run"), 11);
        }
        assert_eq!(held.len(), MOST_NOTES);
        assert!(!held.is_kept("box", FIRST, "nightly-0/run", Some(11)), "the seat that was noted first is the one that is lost");
        let last = MOST_NOTES as u32;
        assert!(held.is_kept("box", FIRST + last, &format!("nightly-{last}/run"), Some(11)));
        assert!(held.is_kept("box", FIRST + 1, "nightly-1/run", Some(11)));
    }
}
