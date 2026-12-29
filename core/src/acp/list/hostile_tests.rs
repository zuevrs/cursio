//! Text that is not ASCII, put through what makes the title of a session that an agent lists (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line, cut between clusters, and none where there are no words.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_title_an_agent_gives_a_session_is_its_first_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, TITLE), format!("\n\n{text}\n{text}"), format!("{text} {text} {text} {text} {text} {text} {text} {text}")] {
            match title_of(&said) {
                None => assert!(said.lines().all(|line| one_line(line).is_empty()), "{said:?} has words and no title"),
                Some(title) => {
                    assert!(!title.contains(['\n', '\t']), "{title:?} is not a line");
                    let line = said.lines().map(one_line).find(|line| !line.is_empty()).expect("a title has a line");
                    hostile::assert_cut_whole(&line, TITLE, &title);
                }
            }
        }
    });
}

#[test]
fn the_last_line_an_agent_printed_before_it_ended_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(200, "tail", |what, line, kept| {
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        lister.gone(Some(1), &[line.to_string()]);
        let want = format!("the agent ended (exit code 1) before it said which sessions it has: {kept}");
        assert_eq!(lister.finish().1.as_deref(), Some(want.as_str()), "{what} at the cut");
    });
}
