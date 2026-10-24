//! Text that is not ASCII, put through what keeps the name that a person gave a session (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line of at most `NAME` letters, cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_name_a_person_gives_a_session_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, NAME), format!("  {text}\n{text}\t"), format!("{text} {text} {text} {text} {text} {text} {text} {text} {text} {text}")] {
            let Some(name) = clean_name(&said) else {
                assert!(said.chars().all(|ch| ch.is_whitespace() || ch.is_control()), "{said:?} has words and no name");
                continue;
            };
            assert!(!name.contains(['\n', '\t']) && name.chars().count() <= NAME, "{name:?} is not a line of at most {NAME} letters");
            // The line the name is cut from: the controls are blanks and the blanks are one.
            let line: String = said.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            hostile::assert_cut_whole(&line, NAME, &name);
        }
    });
}
