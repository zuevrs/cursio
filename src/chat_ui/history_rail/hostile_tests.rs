//! Text that is not ASCII, put through what makes a row of the strip of messages and thins its dashes (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_words_of_a_row_of_the_strip_are_two_lines_on_one_line_in_so_many_letters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), format!("{text}\n\n{text}\n{text}"), text.repeat(100)] {
            let out = two_lines(&said);
            assert!(out.chars().count() <= WORDS && !out.contains('\n'), "{} letters", out.chars().count());
        }
    });
}

#[test]
fn the_dashes_of_the_strip_are_thinned_to_the_room_whatever_the_numbers_are() {
    for n in 0..40 {
        for most in 0..14 {
            for active in 0..n + 3 {
                let kept = thinned(n, active, most);
                if n <= most || most < THINNEST {
                    assert_eq!(kept, (0..n).collect::<Vec<_>>());
                    continue;
                }
                assert!(kept.len() <= most, "{kept:?} of {n} in {most}");
                if active < n {
                    assert!(kept.windows(2).all(|pair| pair[0] < pair[1]) && kept.iter().all(|&k| k < n), "{kept:?}");
                    assert!(kept.contains(&0) && kept.contains(&(n - 1)) && kept.contains(&active), "{kept:?} of {n}, {active} active");
                }
            }
        }
    }
    for height in [f32::NAN, f32::NEG_INFINITY, -50.0, 0.0, 0.5, 1e9, f32::INFINITY] {
        let _ = fit_most(height);
    }
}
