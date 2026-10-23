//! Text that is not ASCII, put through what ranks what the one search looks through (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_query_in_any_script_is_held_up_against_a_text_in_any_script_and_nothing_panics() {
    let texts = hostile::texts();
    let paths: Vec<String> = texts.iter().map(|(_, text)| format!("src/{text}/{text}.rs")).collect();
    let lines: Vec<String> = texts.iter().map(|(_, text)| text.clone()).collect();
    for (name, query) in &texts {
        let wanted = Wanted::new(query);
        for (_, text) in &texts {
            let _ = wanted.score(text);
            let _ = title_score(&wanted, text);
        }
        for most in [0, 5] {
            let ranked = rank_paths(query, &paths, most);
            assert!(ranked.best.len() <= most.min(ranked.total), "`{name}` in paths");
            let ranked = rank_lines(query, &lines, most);
            assert!(ranked.best.len() <= most.min(ranked.total), "`{name}` in lines");
            let cands = lines.iter().map(|line| Cand { title: line, detail: line, keywords: line });
            assert!(rank(query, cands, most).best.len() <= most, "`{name}` in candidates");
        }
        let (_, rest) = split(query);
        assert!(query.ends_with(rest), "`{name}`: what is left of the query is the end of it");
    }
}

#[test]
fn what_is_typed_one_letter_at_a_time_ranks_as_it_does_all_at_once() {
    let texts = hostile::texts();
    // More paths than the window keeps the step of the last query for.
    let paths: Vec<String> =
        (0..3).flat_map(|round| texts.iter().map(move |(_, text)| format!("src/{round}/{text}/{text}.rs"))).collect();
    for (name, query) in &texts {
        let mut prev = None;
        let mut typed = String::new();
        for ch in query.chars().take(24) {
            typed.push(ch);
            let stepped = rank_paths_step(&typed, &paths, 8, &mut prev);
            let fresh = rank_paths_step(&typed, &paths, 8, &mut None);
            assert_eq!((stepped.total, &stepped.best), (fresh.total, &fresh.best), "`{name}` typed up to {typed:?}");
        }
    }
}
