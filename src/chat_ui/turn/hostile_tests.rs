//! Text that is not ASCII, put through what takes a title for a thought from the words of an agent (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line, cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_title_of_a_thought_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, TITLE_MOST)] {
            let phrase = said.replace(['*', '\n', '\r'], " ");
            let Some(title) = thought_title(&format!("**{phrase}**")) else { continue };
            let line = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
            let line = line.trim_end_matches(['.', ':', ';', ',']).trim();
            assert!(!title.contains('\n'), "{title:?}");
            hostile::assert_cut_whole(line, TITLE_MOST + 1, &title);
        }
    });
}
