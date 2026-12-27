//! Queue labels are local to each message. Resolve them before combining
//! paragraphs, while their original attachment order is still known.
use crate::inline_media::{self, Place};
use std::ops::Range;

pub(super) fn append<'a>(
    mut text: String,
    selected: Range<usize>,
    messages: impl Iterator<Item = (&'a str, &'a [String])>,
) -> (String, Vec<Place>, Range<usize>) {
    let follow = selected == (text.len()..text.len());
    let mut places = Vec::new();
    for (words, files) in messages {
        if words.is_empty() {
            continue;
        }
        let back = inline_media::back_to_draft(words, files);
        let tail = super::added(&text, &back.text);
        let offset = text.len() + (tail.len() - back.text.len());
        text.push_str(&tail);
        for place in back.places {
            places.push(Place { range: offset + place.range.start..offset + place.range.end, path: place.path });
        }
    }
    let selection = if follow { text.len()..text.len() } else { selected };
    (text, places, selection)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reordered_rows_restore_local_chips_without_changing_the_waiting_tail() {
        use super::super::held::Held;
        let mut rows: Vec<_> = ["ζ", "fern", "雪"].into_iter().map(|name| Held {
            words: format!("{name} {}", inline_media::label(1)),
            files: vec![name.to_string()],
            owner: Default::default(),
        }).collect();
        rows.swap(0, 1);
        let waiting = rows.pop().unwrap();
        let reply = "π🥝";
        let selected = "π".len()..reply.len();
        let (draft, places, selection) = append(reply.into(), selected, rows.iter().map(|row| (row.words.as_str(), row.files.as_slice())));
        assert_eq!(&draft[selection], "🥝");
        let said = inline_media::said(&draft, &places, &[rows[1].files[0].clone(), rows[0].files[0].clone()]);
        assert_eq!(said.files, [rows[0].files[0].clone(), rows[1].files[0].clone()]);
        assert_eq!(said.placed, rows.len());
        assert!(!said.files.contains(&waiting.files[0]));
    }

    #[test]
    fn separate_numbering_survives_a_selected_reply_and_a_second_drop() {
        let reply = "β🌱\r\n";
        let selected = "β".len().."β🌱".len();
        let label = inline_media::label(1);
        let first = format!("  α {label}");
        let next = format!("{label} 終");
        let a = vec![String::from("first.png")];
        let b = vec![String::from("second.png")];
        let (text, mut places, range) = append(reply.into(), selected.clone(), [(first.as_str(), a.as_slice())].into_iter());
        let (text, more, range) = append(text, range, [(next.as_str(), b.as_slice())].into_iter());
        places.extend(more);
        assert_eq!(range, selected);
        assert_eq!(&text[range], "🌱");
        assert!(places.iter().all(|place| &text[place.range.clone()] == inline_media::CHIP_WORDS));
        let sent = inline_media::said(&text, &places, &[b[0].clone(), a[0].clone()]);
        assert_eq!(sent.files, [a[0].clone(), b[0].clone()]);
        assert_eq!(sent.text, format!("{reply}\n{first}\n\n{} 終", inline_media::label(2)));
    }

    #[test]
    fn invalid_references_stay_literal_and_a_file_only_return_keeps_the_caret() {
        let words = inline_media::label(usize::MAX);
        let files = vec![String::from("image")];
        let (text, places, range) = append(String::new(), 0..0, [(words.as_str(), files.as_slice())].into_iter());
        assert_eq!(text, words);
        assert!(places.is_empty());
        assert_eq!(range, words.len()..words.len());
        let (text, _, range) = append(text, 0..0, [("", files.as_slice())].into_iter());
        assert_eq!(text, words);
        assert_eq!(range, 0..0);
    }
}
