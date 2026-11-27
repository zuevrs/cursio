//! A made-up name for a new look: what the dice at the end of the scheme editor's name field puts in the field.
//!
//! A name is two words, an adjective and a noun, from two lists of the window's own (`ADJECTIVES`, `NOUNS`): `Misty Harbor`, `Golden Ridge`. Every word is asked for through the
//! language layer, and every noun is masculine in Russian and every adjective is its masculine form, so the pair agrees whichever one comes out in either language.
//!
//! `made_up` is a function of a counter and of what is taken, and of nothing else: the same counter and the same taken names give the same name, so a test can walk it, and the dice
//! asks for the next counter at each press. The counter moves along a walk that reaches every pair of the two lists before it comes round to the first again (`STRIDE` shares no factor with
//! the number of pairs), and it takes long steps in both lists, so two names in a row share neither word.

/// The first words of a name. Each is one word of the table of Russian, said as an adjective of the masculine, and none is a text that the window says anywhere else.
pub(crate) const ADJECTIVES: [&str; 32] = [
    tr_const!("Hushed"),
    tr_const!("Silver"),
    tr_const!("Golden"),
    tr_const!("Misty"),
    tr_const!("Velvet"),
    tr_const!("Crimson"),
    tr_const!("Amber"),
    tr_const!("Violet"),
    tr_const!("Hazy"),
    tr_const!("Frosted"),
    tr_const!("Gentle"),
    tr_const!("Polar"),
    tr_const!("Northern"),
    tr_const!("Coastal"),
    tr_const!("Wandering"),
    tr_const!("Distant"),
    tr_const!("Lunar"),
    tr_const!("Solar"),
    tr_const!("Rustic"),
    tr_const!("Bright"),
    tr_const!("Pale"),
    tr_const!("Wild"),
    tr_const!("Autumn"),
    tr_const!("Winter"),
    tr_const!("Summer"),
    tr_const!("Dusty"),
    tr_const!("Smoky"),
    tr_const!("Emerald"),
    tr_const!("Sleepy"),
    tr_const!("Copper"),
    tr_const!("Windy"),
    tr_const!("Tidal"),
];

/// The second words of a name: places, weather and stones that read well as the name of a look. Each is masculine in Russian.
pub(crate) const NOUNS: [&str; 33] = [
    tr_const!("Harbor"),
    tr_const!("Meadow"),
    tr_const!("Canyon"),
    tr_const!("Glacier"),
    tr_const!("Lantern"),
    tr_const!("Compass"),
    tr_const!("Horizon"),
    tr_const!("Cedar"),
    tr_const!("Forest"),
    tr_const!("Summit"),
    tr_const!("Fjord"),
    tr_const!("Reef"),
    tr_const!("Dune"),
    tr_const!("Ridge"),
    tr_const!("Cliff"),
    tr_const!("Beacon"),
    tr_const!("Vineyard"),
    tr_const!("Brook"),
    tr_const!("Pond"),
    tr_const!("Island"),
    tr_const!("Ravine"),
    tr_const!("Bay"),
    tr_const!("Quay"),
    tr_const!("Monsoon"),
    tr_const!("Twilight"),
    tr_const!("Sunrise"),
    tr_const!("Sunset"),
    tr_const!("Breeze"),
    tr_const!("Thunder"),
    tr_const!("Zenith"),
    tr_const!("Quartz"),
    tr_const!("Granite"),
    tr_const!("Cobalt"),
];

/// How many pairs the two lists make: the length of the walk before it comes round.
pub(crate) const PAIRS: usize = ADJECTIVES.len() * NOUNS.len();

/// How far the walk goes at each step. It shares no factor with `PAIRS` (1056 is 2 to the 5th, 3 and 11; this is a prime of none of them), which is what makes the walk reach every pair once.
const STRIDE: usize = 311;

/// The pair at this place of the walk, as the two words that it is made of, in the language of the window.
pub(crate) fn words_at(step: usize) -> (&'static str, &'static str) {
    let pair = step % PAIRS * STRIDE % PAIRS;
    (tr!(ADJECTIVES[pair % ADJECTIVES.len()]), tr!(NOUNS[pair / ADJECTIVES.len()]))
}

/// The name at this place of the walk: the adjective, a blank and the noun.
fn at(step: usize) -> String {
    let (adjective, noun) = words_at(step);
    format!("{adjective} {noun}")
}

/// The name that the press of the dice with this number makes: the first of the walk, from `counter` on, that `taken` does not say is taken. `taken` is asked of the name as it reads, and
/// the caller decides what a taken name is (the scheme editor says: a look that there is already, or what the field holds now). When every pair of the walk is taken, which takes more
/// looks than a person has, the name of `counter` gets a number, `Misty Harbor 2`, and the first number that is free.
pub(crate) fn made_up(counter: usize, taken: &dyn Fn(&str) -> bool) -> String {
    if let Some(name) = (0..PAIRS).map(|more| at(counter.wrapping_add(more))).find(|name| !taken(name)) {
        return name;
    }
    let base = at(counter);
    (2..).map(|number| format!("{base} {number}")).find(|name| !taken(name)).expect("a number that is free is found")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn nobody(_: &str) -> bool {
        false
    }

    #[test]
    fn a_name_is_two_words_from_the_two_lists_and_the_same_counter_makes_the_same_name() {
        for counter in [0, 1, 2, 31, 32, 1055, 1056, 5_000, usize::MAX] {
            let name = made_up(counter, &nobody);
            assert_eq!(name, made_up(counter, &nobody), "counter {counter} is deterministic");
            let (adjective, noun) = name.split_once(' ').unwrap_or_else(|| panic!("two words: {name}"));
            assert!(ADJECTIVES.contains(&adjective), "{adjective} is of the first list");
            assert!(NOUNS.contains(&noun), "{noun} is of the second list");
        }
    }

    #[test]
    fn the_lists_are_long_enough_and_have_no_repeat_and_share_no_word() {
        assert!(ADJECTIVES.len() >= 24 && NOUNS.len() >= 24, "at least 24 of each");
        let all: BTreeSet<&str> = ADJECTIVES.iter().chain(NOUNS.iter()).copied().collect();
        assert_eq!(all.len(), ADJECTIVES.len() + NOUNS.len(), "no word is in a list twice or in both");
        for word in ADJECTIVES.iter().chain(NOUNS.iter()) {
            assert!(!word.is_empty() && word.chars().all(|letter| letter.is_ascii_alphabetic()), "{word} is one plain word");
        }
    }

    #[test]
    fn the_walk_reaches_every_pair_once_before_it_comes_round_and_two_names_in_a_row_share_no_word() {
        let names: BTreeSet<String> = (0..PAIRS).map(|step| made_up(step, &nobody)).collect();
        assert_eq!(names.len(), PAIRS, "every pair of the two lists is a name of the walk, once");
        assert_eq!(made_up(PAIRS, &nobody), made_up(0, &nobody), "and then it comes round");
        for step in 0..PAIRS {
            let (a, b) = (words_at(step), words_at(step + 1));
            assert!(a.0 != b.0 && a.1 != b.1, "step {step}: {a:?} then {b:?}");
        }
    }

    #[test]
    fn a_name_that_is_taken_is_never_made_and_the_next_of_the_walk_stands_in() {
        let first = made_up(7, &nobody);
        let second = made_up(8, &nobody);
        let skip_first = |name: &str| name == first;
        assert_eq!(made_up(7, &skip_first), second, "the first one is taken: the next of the walk");
        let taken: BTreeSet<String> = (7..40).map(|step| made_up(step, &nobody)).collect();
        let many = |name: &str| taken.contains(name);
        let name = made_up(7, &many);
        assert!(!taken.contains(&name), "{name} is not one of the thirty-three taken");
        assert_eq!(name, made_up(40, &nobody), "the first of the walk that is not taken");
    }

    #[test]
    fn with_every_pair_taken_the_name_gets_the_first_number_that_is_free() {
        let everything = |name: &str| ADJECTIVES.iter().any(|adjective| NOUNS.iter().any(|noun| name == format!("{adjective} {noun}")));
        let base = made_up(3, &nobody);
        assert_eq!(made_up(3, &everything), format!("{base} 2"));
        let and_two = |name: &str| everything(name) || name == format!("{base} 2");
        assert_eq!(made_up(3, &and_two), format!("{base} 3"));
    }

    #[test]
    fn every_word_of_the_two_lists_has_one_row_of_russian() {
        let table = include_str!("../../i18n/ru.tsv");
        for word in ADJECTIVES.iter().chain(NOUNS.iter()) {
            let rows = table.lines().filter(|line| line.split_once('\t').is_some_and(|(key, said)| key == *word && !said.trim().is_empty())).count();
            assert_eq!(rows, 1, "{word} has {rows} rows in i18n/ru.tsv");
        }
    }

    #[test]
    fn the_stride_shares_no_factor_with_the_number_of_pairs() {
        fn gcd(a: usize, b: usize) -> usize {
            if b == 0 { a } else { gcd(b, a % b) }
        }
        assert_eq!(gcd(STRIDE, PAIRS), 1, "the walk is a permutation of the pairs");
    }
}
