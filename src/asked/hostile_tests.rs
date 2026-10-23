//! Text that is not ASCII, put through what shortens what an agent said it has (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_start_of_an_id_is_eight_letters_of_it_and_whatever_they_are_written_in() {
    hostile::each_cut(0, |text, _| {
        for id in [text.to_string(), format!("session-{text}")] {
            let out = short_id(&id);
            let whole = id.strip_prefix("session-").unwrap_or(&id);
            assert!(out.chars().count() <= 9, "{out:?}");
            assert!(whole.starts_with(out.strip_suffix('\u{2026}').unwrap_or(&out)), "{out:?} of {whole:?}");
            if whole.chars().count() <= 8 {
                assert_eq!(out, whole);
            }
        }
    });
}
