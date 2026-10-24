//! Text that is not ASCII, put through what says why a child of an agent failed (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn why_a_child_failed_is_the_first_line_of_what_it_printed_cut_between_clusters() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, 100), format!("\n  {text}\n{text}")] {
            let Some(why) = why_of(&[Detail::Output(said.clone())]) else { continue };
            assert!(!why.contains('\n') && why.chars().count() <= 100, "{} letters", why.chars().count());
            let line = said.lines().map(|line| tools::strip_ansi(line).trim().to_string()).find(|line| !line.is_empty()).expect("a why has a line");
            hostile::assert_cut_whole(&line, 100, &why);
        }
    });
}
