//! Text that is not ASCII, put through what says why the server refused to start an agent (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_refusal_that_is_not_one_of_the_caps_is_said_as_it_was_cut_between_clusters_to_a_line() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, 91), format!("refused: {text}\nmore")] {
            let out = refusal_note(&said);
            let Some(words) = out.strip_prefix("refused: ") else { panic!("{out:?} is not a refusal") };
            assert!(!words.contains('\n'), "{words:?} is not a line");
            let line = said.trim().lines().next().unwrap_or_default();
            let line = line.strip_prefix("refused:").map_or(line, str::trim);
            hostile::assert_cut_whole(line, 91, words);
        }
    });
}
