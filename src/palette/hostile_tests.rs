//! Text that is not ASCII, put through what marks the letters of a query in a row of the palette (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_letters_that_a_query_marks_in_a_title_are_places_of_it_in_order_and_its_own_letters() {
    hostile::each_cut(0, |text, _| {
        let letters: Vec<char> = text.chars().collect();
        for query in [letters.iter().take(3).collect::<String>(), letters.iter().skip(2).take(4).collect::<String>(), text.to_string(), format!("{text}{text}")] {
            let wanted: Vec<char> = query.chars().filter(|ch| !ch.is_whitespace()).map(lower).collect();
            let Some((_, marks)) = fuzzy(&query, text) else { continue };
            assert_eq!(marks.len(), wanted.len(), "{query:?} in {text:?}");
            assert!(marks.windows(2).all(|pair| pair[0] < pair[1]) && marks.iter().all(|at| *at < letters.len()), "{marks:?}");
            for (mark, want) in marks.iter().zip(&wanted) {
                assert_eq!(lower(letters[*mark]), *want);
            }
            assert_eq!(title_marks(&query, text).len(), if query.trim().is_empty() { 0 } else { marks.len() });
        }
    });
}
