//! The name of the kind of an event, for the log (`Said`, `Done`), read from the start of the event as it is written, and not from all of it.

use crate::chat;
use std::fmt::{self, Write as _};

/// Takes the letters and digits that the writing of an event begins with, and stops the writing at the first character that is none of them.
struct Name(String);

impl fmt::Write for Name {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        for ch in part.chars() {
            if !ch.is_alphanumeric() {
                return Err(fmt::Error);
            }
            self.0.push(ch);
        }
        Ok(())
    }
}

/// The kind of `event` as the log names it: the letters and digits that its debug form begins with. The whole of it was written out to be cut at its first mark, and an event that carries a message
/// of megabytes was copied, escaped, for the name of a kind.
pub(super) fn of(event: &chat::Event) -> String {
    let mut name = Name(String::new());
    let _ = write!(name, "{event:?}");
    name.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Event, How};
    use crate::testkit::alloc::asked_by;

    fn named_before(event: &Event) -> String {
        format!("{event:?}").chars().take_while(|ch| ch.is_alphanumeric()).collect()
    }

    #[test]
    fn the_kind_of_an_event_is_the_name_that_its_writing_begins_with() {
        let events = [
            Event::Said { text: "words, with a \"quote\" and a line\nbreak".into(), fresh: true },
            Event::Said { text: String::new(), fresh: false },
            Event::Started,
            Event::Beat,
            Event::Over,
            Event::Done { how: How::Fine, words: "done".into(), secs: 7 },
            Event::Done { how: How::Stopped, words: String::new(), secs: 0 },
        ];
        for event in &events {
            let kind = of(event);
            assert_eq!(kind, named_before(event), "{event:?}");
            assert!(!kind.is_empty());
        }
        assert_eq!(of(&events[0]), "Said");
        assert_eq!(of(&events[2]), "Started");
    }

    #[test]
    fn a_message_of_megabytes_is_not_written_out_to_name_its_kind() {
        let event = Event::Said { text: "a line of words and \"quotes\"\n".repeat(150_000), fresh: true };
        assert!(matches!(&event, Event::Said { text, .. } if text.len() > 4_000_000));
        let (kind, asked) = asked_by(|| of(&event));
        assert_eq!(kind, "Said");
        assert!(asked < 1024, "the name asked the allocator for {asked} bytes");
    }

    /// A tool, not a check: what naming the kind of an event costs now and as it was, for a piece of a message and for a message of five megabytes (it does nothing unless `CURSIO_BIG_TSV`
    /// names the file that the rows are added to).
    #[test]
    fn what_naming_the_kind_of_a_big_message_costs() {
        use crate::testkit::alloc::asked_in;
        use crate::testkit::holds::{Table, asked, ms};
        if !asked() {
            return;
        }
        let table = Table::new("kind_of_event");
        for (label, bytes) in [("piece_of_16_kb", 16 * 1024), ("message_of_5_mb", 5 * 1024 * 1024)] {
            let event = Event::Said { text: "a line of words and \"quotes\"\n".repeat(bytes / 30), fresh: true };
            for (way, name) in [("now", of as fn(&Event) -> String), ("before", named_before as fn(&Event) -> String)] {
                let began = std::time::Instant::now();
                let (kind, cost) = asked_in(|| name(&event));
                table.note(&format!("{label}_{way}"), format!("{} in {:.3} ms; {} requests, {:.2} MB", kind, ms(began), cost.requests, cost.bytes as f64 / 1_048_576.0));
            }
        }
    }
}
