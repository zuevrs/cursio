use crate::chat::{How, Item};

/// Only a successful final speech can be selected. Tool output and thoughts
/// cannot stand in for speech, even when they contain the same words.
pub(super) fn completed(rows: &[Item]) -> Option<&str> {
    let mut answer = None;
    for row in rows {
        match row {
            Item::Thought(_) | Item::Note { bad: false, .. } => {}
            Item::Said(text) if answer.is_none() => answer = Some(text.as_str()),
            Item::Footer { how: How::Fine, .. } => return answer,
            _ => return None,
        }
    }
    None
}


#[cfg(test)]
mod tests {
    use super::*;

    fn end(how: How) -> Item {
        Item::Footer { how, words: String::new(), secs: 1 }
    }

    #[test]
    fn only_a_successful_reply_is_available() {
        let reply = || Item::Said("Use short labels.".into());
        let note = || Item::Note { text: "Use short labels.".into(), bad: false };
        assert_eq!(completed(&[note(), Item::Thought(String::new()), reply(), end(How::Fine)]), Some("Use short labels."));
        for rows in [
            vec![reply()],
            vec![note(), end(How::Fine)],
            vec![reply(), end(How::Stopped), reply(), end(How::Fine)],
            vec![reply(), end(How::Failed)],
            vec![reply(), reply(), end(How::Fine)],
            vec![Item::Note { text: String::new(), bad: true }, reply(), end(How::Fine)],
        ] {
            assert!(completed(&rows).is_none());
        }
    }
}
