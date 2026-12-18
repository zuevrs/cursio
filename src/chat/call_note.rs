//! The line that a spoken call leaves in its Thread when it ends: how long it went, and how many messages the person said by voice in it, as ONE plain note of the window's own
//! (`ChatLog::put`, which keeps it with the Thread's other notes of the window's own, `kept_notes`), so that what was said can be come back to once the strip is gone. The words of the
//! call are the Thread's own rows, and this is the line that says where they end and takes the person to where they begin (`chat_ui::notes::call_end`). No recording is made, no second
//! Thread is begun and nothing is filed beside what the Thread keeps of its own notes already.
//!
//! The note is kept in English (`The call ended · 3:12 · 2 messages`) and drawn in the language of the window, as the note of a switch of agent is: its words are read here, once, for the
//! row and for the log. A call that said nothing leaves the first two parts alone, and the row has no way to go anywhere.
//!
//! Where the words begin is the first message that the call handed to the Thread, never a count back from the note: the person writes by hand while a call goes, and a message that is not
//! the call's stands among its own. So the message is named twice. In the Thread that the call ended in it is named by the row itself (`ChatLog::remember_call_start`, `Rows::id_of`: a name
//! that stays with its row while rows come in and go out, and finds none where the row is gone). A window that is opened again tells the Thread from the session and has none of those
//! names, so the note also holds what it takes to find the row again, a last part of its words: which of the person's messages it was, what its words were and what the words of the
//! message before it were (`Opening`, as digests, never the words, and no recording of any sound). That is believed only where exactly one row of the Thread fits all three
//! (`first_row`); a Thread whose rows are other than they were (the words are not there, a message is missing before it, the same words stand twice, the history was not loaded) has no
//! place to go, and the note is the words alone. A place is never guessed.

use super::{ChatLog, Item};

/// The words that the note begins with.
pub const ENDED: &str = "The call ended";

/// What stands between the parts of the note.
const DOT: &str = " \u{b7} ";

/// What the last part of the note begins with, where it says where the words of the call begin.
const FROM: &str = "from ";

/// How many calls of a Thread keep the name of their first message in memory: the oldest are let go of (their notes still have what they hold).
const MOST_CALLS: usize = 64;

/// What the note says of a call that ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ended {
    /// How long the call went, in whole seconds.
    pub secs: u64,
    /// How many messages of the person's voice the Thread took in it.
    pub messages: usize,
}

/// Where the words of a call begin, as its note holds it for a Thread that is told again (`first_row` finds the row by it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    /// Which of the person's messages it is, counting every message of the person in the Thread from the first (the first is 1), as the Thread counts them.
    pub place: usize,
    /// What the words of that message are (`digest`).
    pub said: u32,
    /// What the words of the message of the person's before it are (`digest`), or 0 where it is the first message of the Thread.
    pub before: u32,
}

/// How long a call went, as a clock: minutes and seconds, with the hours where there are any (the strip says it the same way).
pub fn clock(secs: u64) -> String {
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

/// The note of a call that ended, without where its words begin.
pub fn words(ended: Ended) -> String {
    let mut text = format!("{ENDED}{DOT}{}", clock(ended.secs));
    match ended.messages {
        0 => {}
        1 => text.push_str(&format!("{DOT}1 message")),
        many => text.push_str(&format!("{DOT}{many} messages")),
    }
    text
}

/// The note of a call that ended, with where its words begin where that is known (a call that said nothing has none).
pub fn note(ended: Ended, opening: Option<Opening>) -> String {
    let mut text = words(ended);
    if ended.messages > 0
        && let Some(Opening { place, said, before }) = opening
    {
        text.push_str(&format!("{DOT}{FROM}{place}:{said:08x}:{before:08x}"));
    }
    text
}

/// What the words of a note say of a call that ended, or none for words that only look like it: the note is read as `note` writes it and as nothing else.
pub fn read(text: &str) -> Option<Ended> {
    split(text).map(|(ended, _)| ended)
}

/// Where the words of the call begin, as the note holds it: none for a note that holds nothing of it, or holds it in a form that `note` would not write.
pub fn opening(text: &str) -> Option<Opening> {
    split(text)?.1
}

/// The words of the note without the part that says where the call's words begin: what is read aloud, searched and copied of it, for that part is no words of any person.
pub fn shown(text: &str) -> &str {
    if opening(text).is_some() { text.rsplit_once(DOT).map_or(text, |(head, _)| head) } else { text }
}

/// The note taken apart: what it says of the call, and where the words begin where it says so.
fn split(text: &str) -> Option<(Ended, Option<Opening>)> {
    let rest = text.trim().strip_prefix(ENDED)?.strip_prefix(DOT)?;
    let mut parts = rest.split(DOT);
    let secs = secs_of(parts.next()?)?;
    let messages = match parts.next() {
        None => 0,
        Some("1 message") => 1,
        Some(many) => {
            let count = many.strip_suffix(" messages")?;
            if count.starts_with('0') || !count.bytes().all(|byte| byte.is_ascii_digit()) || count.len() > 9 {
                return None;
            }
            count.parse::<usize>().ok().filter(|count| *count >= 2)?
        }
    };
    let opening = match parts.next() {
        None => None,
        // Where the words begin is said of a call that said something, and of no other.
        Some(part) if messages > 0 => Some(opening_in(part)?),
        Some(_) => return None,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((Ended { secs, messages }, opening))
}

/// The last part of a note (`from 4:9f3a12bc:1c2d3e4f`), as `note` writes it and as nothing else.
fn opening_in(part: &str) -> Option<Opening> {
    let mut fields = part.strip_prefix(FROM)?.split(':');
    let (place, said, before) = (fields.next()?, fields.next()?, fields.next()?);
    if fields.next().is_some() || place.starts_with('0') || place.len() > 9 || !place.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let place = place.parse::<usize>().ok()?;
    let (said, before) = (hex_of(said)?, hex_of(before)?);
    // A digest is never 0 (`digest`), and a message that is not the first has one before it.
    (said != 0 && (place > 1) == (before != 0)).then_some(Opening { place, said, before })
}

/// The number that eight figures of hexadecimal (small letters) say, or none for anything else.
fn hex_of(text: &str) -> Option<u32> {
    if text.len() != 8 || !text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

/// The seconds that a clock says (`clock`'s own forms: `3:12`, `1:02:03`), or none for anything else.
fn secs_of(time: &str) -> Option<u64> {
    let mut parts = time.split(':');
    let mut numbers = Vec::with_capacity(3);
    for (place, part) in parts.by_ref().take(3).enumerate() {
        // The first number has no zero before it (`clock` writes `3:12` and `0:05`), and each of the others has two figures.
        let padded = part.len() > 1 && part.starts_with('0');
        if part.is_empty() || part.len() > 9 || !part.bytes().all(|byte| byte.is_ascii_digit()) || (place == 0 && padded) {
            return None;
        }
        numbers.push(part.parse::<u64>().ok()?);
    }
    if parts.next().is_some() {
        return None;
    }
    let widths: Vec<usize> = time.split(':').map(str::len).collect();
    match (numbers.as_slice(), widths.as_slice()) {
        ([minutes, seconds], [_, 2]) if *seconds < 60 => Some(minutes * 60 + seconds),
        ([hours, minutes, seconds], [_, 2, 2]) if *minutes < 60 && *seconds < 60 => Some(hours * 3600 + minutes * 60 + seconds),
        _ => None,
    }
}

/// What the words of a message are known by: a 32-bit hash of them (FNV-1a) with every run of white space taken for one blank, so that a row that the agent tells with other room round the words
/// is the same message, and never 0 (0 stands for no message at all). The words themselves are never kept in a note.
pub fn digest(words: &str) -> u32 {
    const BASIS: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    let mut hash = BASIS;
    for (nth, word) in words.split_whitespace().enumerate() {
        if nth > 0 {
            hash = (hash ^ u32::from(b' ')).wrapping_mul(PRIME);
        }
        for byte in word.bytes() {
            hash = (hash ^ u32::from(byte)).wrapping_mul(PRIME);
        }
    }
    hash.max(1)
}

/// The row that a call's first message has, and how its note is to say where to find it again: where the message that was handed over as the `place`th of the person's (the Thread's own count,
/// `Sends::place_of`) says `words`, and stands before the row `at` that the note is to have. None where no such message is there: the rows are not the ones that the count was made for
/// (a cut, a Thread that was told again, a message that has not come back from the agent yet), and nothing is guessed in their place.
pub fn opening_of(items: &[Item], at: usize, place: usize, words: &str) -> Option<(usize, Opening)> {
    let users: Vec<(usize, &str)> = items
        .iter()
        .enumerate()
        .filter_map(|(row, item)| match item {
            Item::User { text, .. } => Some((row, text.as_str())),
            _ => None,
        })
        .collect();
    let nth = place.checked_sub(1)?;
    let &(row, text) = users.get(nth)?;
    if row >= at || digest(text) != digest(words) {
        return None;
    }
    let before = nth.checked_sub(1).and_then(|prior| users.get(prior)).map_or(0, |(_, text)| digest(text));
    Some((row, Opening { place, said: digest(text), before }))
}

/// Where the words of the call that the note at `at` ended begin, by what the note holds (`Opening`): the row of the message that is the `place`th of the person's, when its words and the
/// words of the message before it are the ones that were written, it stands before the note, and NO other message of the Thread has the same words after the same words. The words of a
/// message that stands twice after the same words are no name for either of them, and a Thread that was told other than it was has no row that fits all three: in both the answer is none, and
/// a note whose answer is none has no way to go anywhere.
pub fn first_row(items: &[Item], at: usize, opening: Opening) -> Option<usize> {
    let Opening { place, said, before } = opening;
    let (mut seen, mut previous) = (0usize, 0u32);
    let (mut found, mut fits) = (None, 0usize);
    for (row, item) in items.iter().enumerate() {
        let Item::User { text, .. } = item else { continue };
        seen += 1;
        let now = digest(text);
        if now == said && previous == before {
            fits += 1;
            if seen == place {
                found = Some(row);
            }
        }
        previous = now;
    }
    found.filter(|row| fits == 1 && *row < at)
}

impl ChatLog {
    /// The note at `note` is the end of a call whose words begin at the row `first`: the two rows are kept by their names, for as long as the Thread is told as it is now (`Rows::id_of`). A
    /// Thread that is told again from its session has other names, and its notes find their place by what they hold (`first_row`).
    pub(crate) fn remember_call_start(&mut self, note: usize, first: usize) {
        let (Some(note), Some(first)) = (self.items.id_of(note), self.items.id_of(first)) else { return };
        if self.call_starts.len() >= MOST_CALLS {
            self.call_starts.remove(0);
        }
        self.call_starts.push((note, first));
    }

    /// Where the words of the call that the note at `note` ended begin, by the name of the row that was kept when the call ended: none where the Thread has not been told as it is since, where
    /// the row is gone (taken out, cut away) or is no message of the person's any more.
    pub(crate) fn call_start_of(&self, note: usize) -> Option<usize> {
        let id = self.items.id_of(note)?;
        let &(_, first) = self.call_starts.iter().find(|(held, _)| *held == id)?;
        let at = self.items.place_of(first)?;
        (at < note && matches!(self.items.get(at), Some(Item::User { .. }))).then_some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(text: &str) -> Item {
        Item::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn said(text: &str) -> Item {
        Item::Said(text.into())
    }

    /// The Thread's rows for the messages that `words` are, each followed by an answer, and the opening of the message number `place` (the first is 1) the way the end of a call writes it.
    fn thread_of(words: &[&str]) -> Vec<Item> {
        words.iter().flat_map(|text| [user(text), said("an answer")]).collect()
    }

    fn opening_at(items: &[Item], place: usize) -> Opening {
        let texts: Vec<&str> = items
            .iter()
            .filter_map(|item| match item {
                Item::User { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        opening_of(items, items.len(), place, texts[place - 1]).expect("the message is there").1
    }

    /// What `words` writes is what `read` gives back, for every length and every count, and the forms that the clock has are the forms that the strip's head has.
    #[test]
    fn what_is_written_is_read_back() {
        for secs in [0, 1, 59, 60, 61, 192, 3599, 3600, 3661, 86_399, 360_000] {
            for messages in [0, 1, 2, 3, 12, 1000] {
                let ended = Ended { secs, messages };
                assert_eq!(read(&words(ended)), Some(ended), "{secs}s, {messages} messages: {}", words(ended));
                assert_eq!(opening(&words(ended)), None, "the words alone say nothing of where they begin");
            }
        }
        assert_eq!(words(Ended { secs: 192, messages: 0 }), "The call ended \u{b7} 3:12");
        assert_eq!(words(Ended { secs: 192, messages: 1 }), "The call ended \u{b7} 3:12 \u{b7} 1 message");
        assert_eq!(words(Ended { secs: 3723, messages: 4 }), "The call ended \u{b7} 1:02:03 \u{b7} 4 messages");
        assert_eq!(clock(5), "0:05");
        assert_eq!(read("  The call ended \u{b7} 0:07 \n"), Some(Ended { secs: 7, messages: 0 }), "the room round a note is not part of it");
    }

    /// Words that only look like the note are no call's: another sentence, a clock that is not one, a count that `words` would not write.
    #[test]
    fn words_that_only_look_like_it_are_not_read() {
        for text in [
            "",
            "The call ended",
            "The call ended \u{b7} ",
            "The call ended \u{b7} soon",
            "The call ended \u{b7} 3",
            "The call ended \u{b7} 3:2",
            "The call ended \u{b7} 3:60",
            "The call ended \u{b7} 1:2:03",
            "The call ended \u{b7} 1:60:03",
            "The call ended \u{b7} 1:02:03:04",
            "The call ended \u{b7} 3:12 \u{b7} ",
            "The call ended \u{b7} 3:12 \u{b7} 0 messages",
            "The call ended \u{b7} 3:12 \u{b7} 2 message",
            "The call ended \u{b7} 3:12 \u{b7} 02 messages",
            "The call ended \u{b7} 3:12 \u{b7} -2 messages",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} more",
            "The call ended \u{b7} 3:12 \u{b7} 99999999999 messages",
            "the call ended \u{b7} 3:12",
            "The call ended. 3:12",
            "Call ended \u{b7} 3:12",
            "A note of the window that says the call ended \u{b7} 3:12",
        ] {
            assert_eq!(read(text), None, "{text:?}");
            assert_eq!(opening(text), None, "{text:?}");
        }
    }

    /// Where the words begin is written and read back as it is, in the one form that `note` has, and a note is read as the call's only where it is in that form whole.
    #[test]
    fn where_the_words_begin_is_written_and_read_back_in_one_form_only() {
        let ended = Ended { secs: 192, messages: 2 };
        let at_four = Opening { place: 4, said: 0x9f3a_12bc, before: 0x1c2d_3e4f };
        let text = note(ended, Some(at_four));
        assert_eq!(text, "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9f3a12bc:1c2d3e4f");
        assert_eq!((read(&text), opening(&text)), (Some(ended), Some(at_four)));
        let first = Opening { place: 1, said: 7, before: 0 };
        assert_eq!(opening(&note(Ended { secs: 5, messages: 1 }, Some(first))), Some(first), "the first message of a Thread has no message before it");
        assert_eq!(note(ended, None), words(ended), "no opening, no part");
        assert_eq!(note(Ended { secs: 9, messages: 0 }, Some(at_four)), words(Ended { secs: 9, messages: 0 }), "a call that said nothing has no words to begin at");
        for bad in [
            "The call ended \u{b7} 3:12 \u{b7} from 4:9f3a12bc:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 0:9f3a12bc:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 04:9f3a12bc:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9F3A12BC:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9f3a12b:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9f3a12bc",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9f3a12bc:1c2d3e4f:00000001",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:00000000:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9f3a12bc:00000000",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 1:9f3a12bc:1c2d3e4f",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} from 4:9f3a12bc:1c2d3e4f \u{b7} more",
            "The call ended \u{b7} 3:12 \u{b7} 2 messages \u{b7} since 4:9f3a12bc:1c2d3e4f",
        ] {
            assert_eq!((read(bad), opening(bad)), (None, None), "{bad:?}");
        }
    }

    /// What is read aloud, searched and copied of the note is its words, never the part that says where they begin.
    #[test]
    fn the_part_that_says_where_the_words_begin_is_not_among_the_words() {
        let ended = Ended { secs: 192, messages: 2 };
        let text = note(ended, Some(Opening { place: 4, said: 1, before: 2 }));
        assert_eq!(shown(&text), words(ended));
        assert_eq!(shown(&words(ended)), words(ended), "a note without it is as it is");
        assert_eq!(shown("a note of another kind \u{b7} from 4:00000001:00000002"), "a note of another kind \u{b7} from 4:00000001:00000002");
    }

    /// A message is known by its words with the room round them taken away, and two messages that say different things are known by different numbers.
    #[test]
    fn a_digest_is_of_the_words_and_not_of_the_room_round_them() {
        assert_eq!(digest("run the tests"), digest("  run   the\ttests \n"));
        assert_ne!(digest("run the tests"), digest("run the test"));
        assert_ne!(digest("run the tests"), digest("run the  tests please"));
        assert_ne!(digest(""), 0);
        assert_ne!(digest("a b"), digest("ab"), "a blank between words is part of what they say");
    }

    /// The call began at the first of its two spoken messages though the person wrote one by hand between them: counting two back from the note found the one that was written, which is the
    /// fault that the opening was made for (voice A, typed B, voice C, End).
    #[test]
    fn a_message_that_was_written_by_hand_between_two_spoken_ones_is_not_taken_for_the_first() {
        let mut items = thread_of(&["before the call", "spoken first", "typed in between", "spoken last"]);
        let first = opening_at(&items, 2);
        items.push(Item::Note { text: note(Ended { secs: 90, messages: 2 }, Some(first)), bad: false });
        let at = items.len() - 1;
        assert_eq!(first_row(&items, at, first), Some(2), "the first spoken message is the second of the person's, at row 2");
        assert!(matches!(&items[2], Item::User { text, .. } if text == "spoken first"));
        let (row, written) = opening_of(&items, at, 2, "spoken first").expect("it is there");
        assert_eq!((row, written), (2, first));
        assert_eq!(opening_of(&items, at, 2, "typed in between"), None, "the words that were handed over are the words that stand at that place, or the place is not believed");
    }

    /// Nothing is believed that cannot be told from another: a message after the note, one that waits for its turn, a place that is not there, a note at the top.
    #[test]
    fn a_place_is_believed_only_where_it_is_before_the_note_and_the_words_are_there() {
        let mut items = thread_of(&["a", "b", "c"]);
        let opening = opening_at(&items, 2);
        assert_eq!(first_row(&items, items.len(), opening), Some(2));
        assert_eq!(first_row(&items, 2, opening), None, "a message that stands at or after the note is not before it");
        assert_eq!(first_row(&items, 0, opening), None, "nothing stands before a note at the top");
        assert_eq!(first_row(&items, items.len() + 5, opening), Some(2), "a bound beyond the rows is no more than the rows");
        assert_eq!(first_row(&items, items.len(), Opening { place: 0, ..opening }), None);
        assert_eq!(first_row(&items, items.len(), Opening { place: 9, ..opening }), None, "a place that the Thread does not have");
        items.push(Item::User { text: "d".into(), queued: true, files: Vec::new() });
        assert_eq!(opening_of(&items, 6, 4, "d"), None, "a message that waits for its turn stands after the note's place");
        assert_eq!(opening_of(&items, items.len(), 0, "a"), None);
    }

    /// The same words after the same words are no name: where two messages of the Thread are alike in both, the note says none, and where only one of the two is, it is found.
    #[test]
    fn words_that_stand_twice_after_the_same_words_are_not_believed_and_words_that_stand_twice_apart_are() {
        let alike = thread_of(&["fix it", "run the tests", "ok", "fix it", "run the tests"]);
        let at_two = opening_at(&alike, 2);
        assert_eq!(first_row(&alike, alike.len(), at_two), None, "'run the tests' after 'fix it' is the message 2 and the message 5: neither is it");
        let apart = thread_of(&["fix it", "run the tests", "ok", "run the tests"]);
        let at_two = opening_at(&apart, 2);
        assert_eq!(first_row(&apart, apart.len(), at_two), Some(2), "the same words after other words are another message");
        let run = thread_of(&["go on", "go on", "go on"]);
        assert_eq!(first_row(&run, run.len(), opening_at(&run, 2)), None, "three of a kind in a row cannot be told apart by what is before them");
    }

    /// A Thread that is told other than it was is not believed: the history was cut at the top, a message is gone before it, another stands in its place, the words changed.
    #[test]
    fn a_thread_that_is_told_other_than_it_was_has_no_place_for_the_note() {
        let was = thread_of(&["one", "two", "three", "four"]);
        let opening = opening_at(&was, 3);
        assert_eq!(first_row(&was, was.len(), opening), Some(4));
        let cut_at_the_top = thread_of(&["two", "three", "four"]);
        assert_eq!(first_row(&cut_at_the_top, cut_at_the_top.len(), opening), None, "'three' is the second now, and the third is 'four'");
        let one_is_gone = thread_of(&["one", "three", "four"]);
        assert_eq!(first_row(&one_is_gone, one_is_gone.len(), opening), None, "'three' stands where it did not and after what it did not");
        let another_stands_there = thread_of(&["one", "two", "THREE", "four"]);
        assert_eq!(first_row(&another_stands_there, another_stands_there.len(), opening), None);
        let another_before_it = thread_of(&["one", "zwei", "three", "four"]);
        assert_eq!(first_row(&another_before_it, another_before_it.len(), opening), None, "the same words after other words are not the message that was");
        let too_short = thread_of(&["one", "two"]);
        assert_eq!(first_row(&too_short, too_short.len(), opening), None);
        assert_eq!(first_row(&[], 0, opening), None);
    }

    /// A message of the Thread's first row has nothing before it, and is found as any other is.
    #[test]
    fn the_first_message_of_a_thread_has_nothing_before_it_and_is_found_all_the_same() {
        let items = thread_of(&["hello there", "and then"]);
        let opening = opening_at(&items, 1);
        assert_eq!(opening.before, 0);
        assert_eq!(first_row(&items, items.len(), opening), Some(0));
    }

    /// The rows are named once and the names stay with them: a note finds its call's first message by the name, where rows are put in before it and taken out before it, and finds none where
    /// the message is gone or the rows were replaced.
    #[test]
    fn a_call_is_known_by_the_name_of_its_first_message_for_as_long_as_the_thread_is_told_as_it_is() {
        let mut log = ChatLog::default();
        for item in thread_of(&["before", "first spoken", "typed", "last spoken"]) {
            log.items.push(item);
        }
        let at = log.items.len();
        log.put(Item::Note { text: words(Ended { secs: 90, messages: 2 }), bad: false });
        log.remember_call_start(at, 2);
        assert_eq!(log.call_start_of(at), Some(2));
        log.items.insert(0, user("put in at the top"));
        assert_eq!(log.call_start_of(at + 1), Some(3), "the number of the row moves, the name stays with it");
        log.items.remove(0);
        assert_eq!(log.call_start_of(at), Some(2));
        log.items.remove(2);
        assert_eq!(log.call_start_of(at - 1), None, "the message is gone, and it is not another one that is gone to");
        let mut other = ChatLog::default();
        for item in thread_of(&["before", "first spoken", "typed", "last spoken"]) {
            other.items.push(item);
        }
        other.put(Item::Note { text: words(Ended { secs: 90, messages: 2 }), bad: false });
        assert_eq!(other.call_start_of(at), None, "no other Thread holds what this one does");
    }
}
