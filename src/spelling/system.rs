//! What the two systems' glue has in common, and no system is needed to say: the places of a text in the UTF-16 units that both systems count in, the script of a word and of a
//! language (a Mac that cannot tell the language of a short text is asked one by the script of the word), and the words that two checkers both call wrong.

use std::ops::Range;

/// The text as the systems count it. Both give a place as a start and a length in UTF-16 units, and the text of the field is UTF-8: this has the place of every character in both,
/// so that a place that falls inside a character (a letter of a pair) is none, and never a cut letter.
pub(super) struct Units(Vec<(usize, usize)>);

impl Units {
    pub(super) fn of(text: &str) -> Units {
        let mut places = Vec::with_capacity(text.len() + 1);
        let mut units = 0;
        for (byte, ch) in text.char_indices() {
            places.push((units, byte));
            units += ch.len_utf16();
        }
        places.push((units, text.len()));
        Units(places)
    }

    /// How many UTF-16 units the text has: the Mac's checker is asked for the range of the whole of it (and the tests count with it).
    #[cfg(any(target_os = "macos", test))]
    pub(super) fn len(&self) -> usize {
        self.0.last().map_or(0, |(units, _)| *units)
    }

    /// The bytes of the text that `start` and `len`, in UTF-16 units, are; none where either end is not the edge of a character or the place is past the end.
    pub(super) fn bytes(&self, start: usize, len: usize) -> Option<Range<usize>> {
        let end = start.checked_add(len)?;
        let find = |units: usize| self.0.binary_search_by_key(&units, |(units, _)| *units).ok().map(|at| self.0[at].1);
        Some(find(start)?..find(end)?)
    }
}

/// The writing of a word or a language, as far as the choice of a dictionary goes.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Script {
    Latin,
    Cyrillic,
    Greek,
    /// Every other writing: no dictionary is chosen for it here, and the system's own is left to judge by itself.
    Other,
}

/// The script of the first letter of the word.
#[cfg(any(target_os = "macos", test))]
pub(super) fn script_of(word: &str) -> Script {
    match word.chars().find(|ch| ch.is_alphabetic()) {
        Some('\u{400}'..='\u{52f}') => Script::Cyrillic,
        Some('\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}') => Script::Greek,
        Some(ch) if ch.is_ascii_alphabetic() || matches!(ch, '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}') => Script::Latin,
        _ => Script::Other,
    }
}

/// The script that a language, named as the system names it (`ru`, `en_US`, `sr-Latn`), is written in: by its first part, Latin unless it is one of the others.
#[cfg(any(target_os = "macos", test))]
pub(super) fn script_of_language(tag: &str) -> Script {
    let first = tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    match first.as_str() {
        "ru" | "uk" | "bg" | "be" | "sr" | "mk" | "kk" | "ky" | "mn" | "tg" => Script::Cyrillic,
        "el" => Script::Greek,
        "ar" | "ars" | "fa" | "ur" | "he" | "yi" | "hi" | "mr" | "ne" | "bn" | "pa" | "gu" | "ta" | "te" | "kn" | "ml" | "si" | "th" | "lo" | "km" | "my" | "ka" | "hy" | "am" | "ko" | "ja" | "zh"
        | "yue" => Script::Other,
        _ => Script::Latin,
    }
}

/// The first `most` of the person's languages, in their order, that are written in the script of the word: where a dictionary is to be chosen for a word by hand, these are the ones. A word of
/// another writing has none.
#[cfg(any(target_os = "macos", test))]
pub(super) fn languages_for<'a>(word: &str, preferred: &'a [String], most: usize) -> Vec<&'a str> {
    let script = script_of(word);
    if script == Script::Other {
        return Vec::new();
    }
    preferred.iter().map(String::as_str).filter(|tag| script_of_language(tag) == script).take(most).collect()
}

/// The name of a writing as the systems write it, of four letters with the first a capital: `latn` is `Latn`.
pub(super) fn titled(name: &str) -> String {
    let mut letters = name.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters.flat_map(char::to_lowercase)).collect(),
        None => String::new(),
    }
}

/// A language tag as the systems write it, made of one in small letters: the language in small letters, a writing of four letters with a capital and a region in capitals, so that `en-us` is
/// `en-US` and `sr-latn-rs` is `sr-Latn-RS`.
#[cfg(any(windows, test))]
pub(super) fn tag_of(name: &str) -> String {
    let mut parts = name.split(['-', '_']);
    let mut tag = parts.next().unwrap_or("").to_ascii_lowercase();
    for part in parts {
        tag.push('-');
        match part.len() {
            4 if part.chars().all(|ch| ch.is_ascii_alphabetic()) => tag.push_str(&titled(part)),
            2 | 3 => tag.push_str(&part.to_ascii_uppercase()),
            _ => tag.push_str(&part.to_ascii_lowercase()),
        }
    }
    tag
}

/// The places that every list has: a word is wrong only where each of the person's languages says so, since a word of one of them is a word.
#[cfg(any(windows, test))]
pub(super) fn both(lists: Vec<Vec<Range<usize>>>) -> Vec<Range<usize>> {
    let mut lists = lists.into_iter();
    let Some(first) = lists.next() else { return Vec::new() };
    lists.fold(first, |kept, next| kept.into_iter().filter(|place| next.contains(place)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list of one place. `[a..b]` written out is what clippy takes for a mistake (a list of every number from `a` to `b`).
    fn one(place: Range<usize>) -> Vec<Range<usize>> {
        vec![place]
    }

    #[test]
    fn a_place_in_utf16_units_is_the_same_text_in_bytes_and_a_place_inside_a_letter_is_none() {
        // A letter with an accent is two bytes and one unit; an emoji is four bytes and two units; a Cyrillic letter is two bytes and one unit.
        let text = "caf\u{e9} \u{1f600} teh \u{43f}\u{440}";
        let units = Units::of(text);
        assert_eq!(units.len(), text.encode_utf16().count());
        assert_eq!(units.bytes(0, 4), Some(0..5), "café");
        assert_eq!(units.bytes(5, 2), Some(6..10), "the emoji, two units");
        assert_eq!(units.bytes(6, 1), None, "the middle of the emoji");
        assert_eq!(units.bytes(8, 3), Some(11..14), "teh");
        assert_eq!(units.bytes(12, 2), Some(15..19), "two Cyrillic letters at the end");
        assert_eq!(units.bytes(12, 3), None, "past the end");
        assert_eq!(units.bytes(units.len(), 0), Some(text.len()..text.len()));
        assert_eq!(Units::of("").len(), 0);
    }

    #[test]
    fn the_script_of_a_word_is_the_one_of_its_first_letter_and_the_one_of_a_language_is_by_its_first_part() {
        assert_eq!(script_of("teh"), Script::Latin);
        assert_eq!(script_of("na\u{ef}ve"), Script::Latin);
        assert_eq!(script_of("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"), Script::Cyrillic);
        assert_eq!(script_of("\u{3b1}\u{3b2}"), Script::Greek);
        assert_eq!(script_of("\u{4e2d}\u{6587}"), Script::Other);
        assert_eq!(script_of("123"), Script::Other);
        assert_eq!(script_of("'teh"), Script::Latin, "a mark before the first letter is not a letter");
        for tag in ["en", "en_US", "en-GB", "de", "pt_BR", "ga", "vi"] {
            assert_eq!(script_of_language(tag), Script::Latin, "{tag}");
        }
        for tag in ["ru", "ru_RU", "uk", "bg", "sr-Cyrl"] {
            assert_eq!(script_of_language(tag), Script::Cyrillic, "{tag}");
        }
        assert_eq!(script_of_language("el"), Script::Greek);
        for tag in ["he", "ar", "hi", "ko", "ja", "zh-Hans"] {
            assert_eq!(script_of_language(tag), Script::Other, "{tag}");
        }
    }

    #[test]
    fn the_languages_for_a_word_are_the_first_ones_of_the_persons_list_that_are_written_as_the_word_is() {
        let preferred: Vec<String> = ["ru", "en", "cs", "de", "uk", "he"].iter().map(|tag| tag.to_string()).collect();
        assert_eq!(languages_for("teh", &preferred, 1), ["en"]);
        assert_eq!(languages_for("teh", &preferred, 2), ["en", "cs"]);
        assert_eq!(languages_for("превет", &preferred, 2), ["ru", "uk"]);
        assert!(languages_for("中文", &preferred, 2).is_empty(), "a word of another writing is left to the system");
        assert!(languages_for("teh", &[], 2).is_empty());
    }

    #[test]
    fn the_name_of_a_writing_and_a_language_tag_are_made_the_way_the_systems_write_them() {
        assert_eq!(titled("latn"), "Latn");
        assert_eq!(titled("CYRL"), "Cyrl");
        assert_eq!(titled(""), "");
        assert_eq!(tag_of("en-us"), "en-US");
        assert_eq!(tag_of("EN_us"), "en-US");
        assert_eq!(tag_of("sr-latn-rs"), "sr-Latn-RS");
        assert_eq!(tag_of("es-419"), "es-419");
        assert_eq!(tag_of("de"), "de");
        assert_eq!(tag_of(""), "");
    }

    #[test]
    fn a_word_is_wrong_only_where_every_language_says_so() {
        assert_eq!(both(vec![vec![0..3, 4..7, 9..12], vec![4..7, 9..12, 20..22], vec![9..12, 4..7]]), [4..7, 9..12]);
        assert_eq!(both(vec![one(0..3)]), one(0..3), "one language is its own say");
        assert!(both(vec![vec![0..3], vec![]]).is_empty());
        assert!(both(Vec::new()).is_empty());
    }
}
