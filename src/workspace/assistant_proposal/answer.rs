use crate::chat::{How, Item};

/// Only a successful final speech can be selected. Tool output and thoughts
/// cannot stand in for speech, even when they contain the same words.
pub(super) fn completed(rows: &[Item]) -> Option<&str> {
    speech(rows, false).map(|(_, words)| words)
}

/// The provider replays finished turns without their local completion rows.
/// A live turn must still end successfully before it can be selected.
pub(super) fn speech(rows: &[Item], replay: bool) -> Option<(usize, &str)> {
    let mut answer = None;
    for (index, row) in rows.iter().enumerate() {
        match row {
            Item::Thought(_) | Item::Note { bad: false, .. } => {}
            Item::Said(text) if answer.is_none() => answer = Some((index, text.as_str())),
            Item::Footer { how: How::Fine, .. } => {
                // A late completion may already be followed by another turn.
                return answer.filter(|_| !rows[index + 1..].iter().any(|r| {
                    matches!(r, Item::User { .. } | Item::Said(_) | Item::Footer { .. })
                }));
            }
            _ => return None,
        }
    }
    replay.then_some(answer).flatten()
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
            vec![reply(), end(How::Fine), reply()],
            vec![Item::Note { text: String::new(), bad: true }, reply(), end(How::Fine)],
        ] {
            assert!(completed(&rows).is_none());
        }
    }
}
