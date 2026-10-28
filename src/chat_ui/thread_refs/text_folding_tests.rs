//! What `@thread:` does with the words of other alphabets: a Thread is offered when its name, made small as a whole (`str::to_lowercase`), begins
//! with what was typed, has a word that begins with it, or has it anywhere, or when the name of its agent has it. There are no marks.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};
use std::path::PathBuf;
use std::time::SystemTime;

fn thread(name: &str, id: usize) -> Thread {
    Thread {
        product: Product::Omp,
        id: format!("id-{id}"),
        name: name.into(),
        at: SystemTime::UNIX_EPOCH,
        cwd: PathBuf::from("/p"),
        file: Some(PathBuf::from("/f")),
    }
}

fn in_a_thread_name(pair: &Pair) -> Outcome {
    if offers(&[thread(pair.text, 0)], pair.query, 10).len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn a_thread_is_offered_by_its_name_folded_as_a_whole() {
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("at thread", &golden, &deviations, in_a_thread_name);
}

#[test]
fn ten_thousand_threads_are_looked_through_in_a_bounded_time() {
    let all: Vec<Thread> = pairs::entries(10_000).iter().enumerate().map(|(n, name)| thread(name, n)).collect();
    pairs::within("at thread", 8, || {
        for query in pairs::QUERIES {
            assert!(offers(&all, query, 24).len() <= 24, "{query:?}");
        }
    });
}
