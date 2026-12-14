//! The same keys on the other layout: what a query says when it was typed with the standard Russian layout (ЙЦУКЕН) on and the English one was meant (`ыкс` is `src`), and the other way about
//! (`ghbdtn` is `привет`). The ranker holds up both forms and the form that was typed ranks first (`rank_with`, `rank_paths_step`, `rank_lines`); the field is never rewritten, for this only
//! makes the second form to look for. The table of the layout is the one the key code reads too (`english_key`), and the other searches ask it by `fuzzy::other_layout`.

/// Every key that carries a letter on the Russian layout, as (the English key, the Russian letter), in lower case: the letter keys, and the keys of `х ъ ж э б ю ё`, which are
/// `[ ] ; ' , .` and the one at the top left of the letters (a backquote) on the English layout.
const KEYS: [(char, char); 33] = [
    ('q', 'й'),
    ('w', 'ц'),
    ('e', 'у'),
    ('r', 'к'),
    ('t', 'е'),
    ('y', 'н'),
    ('u', 'г'),
    ('i', 'ш'),
    ('o', 'щ'),
    ('p', 'з'),
    ('[', 'х'),
    (']', 'ъ'),
    ('a', 'ф'),
    ('s', 'ы'),
    ('d', 'в'),
    ('f', 'а'),
    ('g', 'п'),
    ('h', 'р'),
    ('j', 'о'),
    ('k', 'л'),
    ('l', 'д'),
    (';', 'ж'),
    ('\'', 'э'),
    ('z', 'я'),
    ('x', 'ч'),
    ('c', 'с'),
    ('v', 'м'),
    ('b', 'и'),
    ('n', 'т'),
    ('m', 'ь'),
    (',', 'б'),
    ('.', 'ю'),
    ('`', 'ё'),
];

/// The same keys with Shift held, where the English key is no capital letter: the capital of a letter that sits on a punctuation key.
const SHIFTED: [(char, char); 7] = [('{', 'Х'), ('}', 'Ъ'), (':', 'Ж'), ('"', 'Э'), ('<', 'Б'), ('>', 'Ю'), ('~', 'Ё')];

/// The key that makes a dot on the Russian layout is the slash of the English one, and its Shift is a comma over a question mark.
const SLASH_KEYS: [(char, char); 2] = [('/', '.'), ('?', ',')];

/// The second form of a query: the same keys on the other layout, and whether it is the Russian one that was typed (then the English form is looked for always, as the typed one is, and
/// otherwise only where the typed form finds nothing at all, so that what an English query finds is what it always found).
pub(super) struct Other {
    pub(super) text: String,
    pub(super) typed_russian: bool,
}

/// The query as it reads on the other layout, where it can be read so: a query of Russian letters is the English keys that carry them (`ыкс` is `src`, `ьфшт.ку` is `main.rs`), and a query
/// of English letters is the Russian ones (`ghbdtn` is `привет`). Nothing where the query has the letters of both layouts, a letter of any other alphabet or a Russian letter that is no
/// key of the standard layout (`і`), or has no letter at all: such a query was typed as it was meant.
pub(super) fn other(query: &str) -> Option<Other> {
    let mut russian = false;
    let mut english = false;
    for ch in query.chars() {
        if !ch.is_alphabetic() {
            continue;
        }
        if to_english(ch).is_some() {
            russian = true;
        } else if ch.is_ascii_alphabetic() {
            english = true;
        } else {
            return None;
        }
    }
    if russian == english {
        return None;
    }
    let text: String = if russian {
        query.chars().map(|ch| to_english(ch).or_else(|| slash_to_english(ch)).unwrap_or(ch)).collect()
    } else {
        query.chars().map(|ch| to_russian(ch).or_else(|| slash_to_russian(ch)).unwrap_or(ch)).collect()
    };
    (text != query).then_some(Other { text, typed_russian: russian })
}

/// The English key that carries a letter of the Russian layout (`й` is `q`), small or capital, or nothing for a letter that is on no key of that layout (`і`). This is THE table of where the
/// letters stand: the key code reads it for a shortcut and for Control with a Russian letter (`hotkey::key_name`, `keys::latin_for_cyrillic`), so that no second copy of it can drift.
pub(crate) fn english_key(letter: char) -> Option<char> {
    let lower = letter.to_lowercase().next()?;
    KEYS.iter().find(|(_, russian)| *russian == lower).map(|(english, _)| *english)
}

/// The English key that a Russian letter is on, in the case it was typed (`Ё` is the backquote's Shift: a tilde).
fn to_english(ch: char) -> Option<char> {
    let english = english_key(ch)?;
    if !ch.is_uppercase() {
        return Some(english);
    }
    match SHIFTED.iter().find(|(_, russian)| *russian == ch) {
        Some((shifted, _)) => Some(*shifted),
        None => Some(english.to_ascii_uppercase()),
    }
}

/// The Russian letter on an English key, in the case it was typed.
fn to_russian(ch: char) -> Option<char> {
    if let Some((_, russian)) = SHIFTED.iter().find(|(shifted, _)| *shifted == ch) {
        return Some(*russian);
    }
    let lower = ch.to_ascii_lowercase();
    let (_, russian) = KEYS.iter().find(|(english, _)| *english == lower)?;
    if ch.is_ascii_uppercase() { russian.to_uppercase().next() } else { Some(*russian) }
}

/// A dot or a comma typed on the Russian layout is the slash key of the English one.
fn slash_to_english(ch: char) -> Option<char> {
    SLASH_KEYS.iter().find(|(_, russian)| *russian == ch).map(|(english, _)| *english)
}

/// A slash or a question mark typed on the English layout is the dot or the comma key of the Russian one.
fn slash_to_russian(ch: char) -> Option<char> {
    SLASH_KEYS.iter().find(|(english, _)| *english == ch).map(|(_, russian)| *russian)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The standard layout, key by key, as the rows of a keyboard: every letter of the Russian alphabet is on a letter key or on one of the keys `[ ] ; ' , . ` and a backquote.
    #[test]
    fn the_keys_of_the_russian_layout_are_read_both_ways() {
        let english = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
        let russian = "йцукенгшщзхъфывапролджэячсмитьбюё";
        assert_eq!(english.chars().count(), russian.chars().count());
        for (en, ru) in english.chars().zip(russian.chars()) {
            assert_eq!(to_english(ru), Some(en), "{ru} is {en}");
            assert_eq!(to_russian(en), Some(ru), "{en} is {ru}");
            if en.is_ascii_alphabetic() {
                // A letter alone is a query of its own, and a capital is a capital.
                assert_eq!(other(&en.to_string()).map(|found| found.text), Some(ru.to_string()), "{en} is {ru}");
                let (en_up, ru_up) = (en.to_ascii_uppercase(), ru.to_uppercase().next().unwrap());
                assert_eq!(to_english(ru_up), Some(en_up), "{ru_up} is {en_up}");
                assert_eq!(to_russian(en_up), Some(ru_up), "{en_up} is {ru_up}");
            }
            assert_eq!(other(&ru.to_string()).map(|found| found.text), Some(en.to_string()), "{ru} is {en}");
        }
        // The seven keys that carry a letter of the Russian alphabet and a mark of the English one, without Shift and with it.
        for (plain, shifted, small, capital) in [('[', '{', 'х', 'Х'), (']', '}', 'ъ', 'Ъ'), (';', ':', 'ж', 'Ж'), ('\'', '"', 'э', 'Э'), (',', '<', 'б', 'Б'), ('.', '>', 'ю', 'Ю'), ('`', '~', 'ё', 'Ё')] {
            assert_eq!(to_russian(plain), Some(small));
            assert_eq!(to_russian(shifted), Some(capital));
            assert_eq!(to_english(small), Some(plain));
            assert_eq!(to_english(capital), Some(shifted));
        }
        // The key that is a slash on the English layout makes a dot on the Russian one, and its Shift a question mark over a comma.
        assert_eq!((slash_to_english('.'), slash_to_english(',')), (Some('/'), Some('?')));
        assert_eq!((slash_to_russian('/'), slash_to_russian('?')), (Some('.'), Some(',')));
    }

    #[test]
    fn a_word_is_the_same_keys_on_the_other_layout() {
        let both = |typed: &str, meant: &str| {
            assert_eq!(other(typed).map(|found| found.text).as_deref(), Some(meant), "{typed:?} is {meant:?}");
            assert_eq!(other(meant).map(|found| found.text).as_deref(), Some(typed), "{meant:?} is {typed:?}");
        };
        both("ыкс", "src");
        both("ghbdtn", "привет");
        both("Ыкс Ьфшт", "Src Main");
        // The dot of a file name is the key of `ю`, and the slash of a path is the key that makes a dot.
        both("ыкс.ьфштюкы", "src/main.rs");
        // The mark keys: `х ъ ж э б ю` are the keys `[ ] ; ' , .`. A query of marks alone has no letter that says it was typed on the English layout, and is left as it is.
        assert_eq!(other("хъжэбю").unwrap().text, "[];',.");
        assert!(other("[];',.").is_none());
        both("фхиъ", "a[b]");
    }

    #[test]
    fn a_query_that_was_typed_as_it_was_meant_has_no_other_form() {
        for query in ["", "   ", "123", "1.5", "./", "日本", "ünicode", "src привет", "Клод code", "і", "їжак", "ґанок", "--", "ß"] {
            assert!(other(query).is_none(), "{query:?} has no second form");
        }
        // Which of the two was typed.
        assert!(other("ыкс").unwrap().typed_russian);
        assert!(!other("src").unwrap().typed_russian);
        // What is no letter stays: the digits and the spaces of the query are the same on both layouts.
        assert_eq!(other("ыкс 2").unwrap().text, "src 2");
        assert_eq!(other("src 2").unwrap().text, "ыкс 2");
    }
}
