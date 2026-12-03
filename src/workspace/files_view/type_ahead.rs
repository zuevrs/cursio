//! What is typed on the Files tree is a word and not one letter (b5201, Cursor's type-ahead, `m3460 file-tree.tsx` :681-690 with the matcher at :71-84): the letters that come within half a second of each other
//! make a prefix, and the pick goes to the first row, from the one that is picked, whose name begins with it (the row that is picked counts). One letter, said once or again and again (`b`, `bb`), is the other way
//! to walk, and it is Cursor's too: it goes to the next row after the pick that begins with that letter, round to the first.

use super::jump_to_letter;
use std::time::{Duration, Instant};

/// How long a pause ends the word: a letter that comes later than this after the one before begins a new one.
pub(in crate::workspace) const TYPE_AHEAD: Duration = Duration::from_millis(500);

/// What was typed on the tree in the last half second, and when the last letter of it came.
#[derive(Default)]
pub(in crate::workspace) struct TypedAhead {
    text: String,
    at: Option<Instant>,
}

impl TypedAhead {
    /// A letter that is typed at `now`: it joins what was typed less than half a second before it, and begins a new word after a longer pause. The word as it is now.
    pub(in crate::workspace) fn hear(&mut self, letter: char, now: Instant) -> &str {
        if self.at.is_none_or(|at| now.saturating_duration_since(at) > TYPE_AHEAD) {
            self.text.clear();
        }
        self.text.push(letter);
        self.at = Some(now);
        &self.text
    }
}

/// The row that a word picks: the first row from `at` (the row that is picked counts first, and the rows come round to it) whose name begins with `typed`, as the searches fold a text (`fold::lower`: a capital
/// and a small letter are one, and so are a letter and its mark written as one character or as two). One letter, said once or again and again (`b`, `bb`, `bbb`), is not a prefix: it is the next row after `at` that
/// begins with that letter (`jump_to_letter`), round to the first, and ending at `at` itself, as Cursor's matcher takes a word that is made of one letter. `name_of` is the name of a row as it is shown, none for a
/// row that has no name (a stop of the list that is not a file or a folder). None when no row begins with it: the pick stays, and the key is left to whoever else may use it.
pub(in crate::workspace) fn type_ahead_pick(typed: &str, at: usize, count: usize, name_of: impl Fn(usize) -> Option<String>) -> Option<usize> {
    let at = at.min(count.checked_sub(1)?);
    let wanted = crate::fold::lower(typed);
    let first = wanted.chars().next()?;
    if wanted.chars().all(|letter| letter == first) {
        return jump_to_letter(first, at, count, name_of);
    }
    (0..count).map(|step| (at + step) % count).find(|&row| name_of(row).is_some_and(|name| crate::fold::lower(&name).starts_with(&wanted)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 8] = ["apple.txt", "Banana.txt", "blueberry.txt", "cherry.txt", "cherrytree.rs", ".gitignore", "подарок.txt", "Ёлка.txt"];

    fn of(typed: &str, at: usize) -> Option<usize> {
        type_ahead_pick(typed, at, NAMES.len(), |row| NAMES.get(row).map(|name| name.to_string()))
    }

    #[test]
    fn a_word_of_different_letters_picks_the_first_row_from_the_pick_that_begins_with_it_and_the_row_that_is_picked_counts() {
        assert_eq!(of("ch", 0), Some(3));
        assert_eq!(of("ch", 3), Some(3), "the row that is picked begins with it: it keeps the pick");
        assert_eq!(of("ch", 4), Some(4), "and so does the one below it");
        assert_eq!(of("cherryt", 0), Some(4), "more letters, a longer prefix: from the pick on, the first row that has all of it");
        assert_eq!(of("cherryt", 3), Some(4));
        assert_eq!(of("cherryt", 5), Some(4), "a pick below the rows comes round to it");
        assert_eq!(of("bl", 1), Some(2));
        assert_eq!(of("BL", 0), Some(2), "a capital and a small letter are one");
        assert_eq!(of("ёл", 0), Some(7), "a word of a layout of another alphabet");
    }

    #[test]
    fn one_letter_goes_to_the_next_row_that_begins_with_it_and_comes_round_whether_it_is_said_once_or_again_and_again() {
        assert_eq!(of("c", 0), Some(3));
        assert_eq!(of("c", 3), Some(4), "the row that is picked begins with it, and one letter goes on to the next");
        assert_eq!(of("c", 4), Some(3), "from the last of them, round to the first");
        assert_eq!(of("cc", 3), Some(4), "said again, the same");
        assert_eq!(of("b", 0), Some(1));
        assert_eq!(of("b", 1), Some(2));
        assert_eq!(of("bbb", 2), Some(1), "from the last of them, round to the first");
        assert_eq!(of("aa", 0), Some(0), "the only row that begins with it keeps the pick");
        assert_eq!(of("a", 99), Some(0), "a pick past the end is the last row");
        assert_eq!(of(".", 0), Some(5), "a sign is a letter too: the files that begin with a dot");
        assert_eq!(of("П", 0), Some(6), "in any alphabet");
    }

    #[test]
    fn a_word_that_no_row_begins_with_picks_nothing_and_so_does_a_list_with_no_rows() {
        assert_eq!(of("z", 0), None);
        assert_eq!(of("cz", 0), None);
        assert_eq!(of("", 0), None);
        assert_eq!(type_ahead_pick("a", 0, 0, |_| Some("a".to_string())), None);
        let named = |row: usize| (row == 2).then(|| "alpha".to_string());
        assert_eq!(type_ahead_pick("a", 0, 3, named), Some(2), "a row with no name begins with nothing");
        assert_eq!(type_ahead_pick("a", 0, 3, |_| Some(String::new())), None, "nor does a name that is empty");
    }

    #[test]
    fn the_letters_that_come_within_half_a_second_of_each_other_are_one_word() {
        let t0 = Instant::now();
        let after = |ms: u64| t0 + Duration::from_millis(ms);
        let mut typed = TypedAhead::default();
        assert_eq!(typed.hear('c', t0), "c");
        assert_eq!(typed.hear('h', after(300)), "ch");
        assert_eq!(typed.hear('e', after(700)), "che", "half a second is from the letter before, and not from the first");
        assert_eq!(typed.hear('x', after(1300)), "x", "after a longer pause a letter begins a word of its own");
        assert_eq!(typed.hear('y', after(1800)), "xy", "exactly half a second joins");
    }
}
