//! Text that is not ASCII, put through what shortens what an agent said it has (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is. (The test of the start of an id went with `short_id`, which
//! `design26_sessions_door` s3 removed: a session is never called by a piece of its id.)

use super::*;
use crate::testkit::hostile;

#[test]
fn the_reason_an_agent_printed_is_its_last_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for printed in [text.to_string(), hostile::long_of(text, 200), format!("{text}\n\n  ")] {
            let Some(out) = reason_of(&printed) else { continue };
            let line = printed.lines().map(str::trim).rfind(|line| !line.is_empty()).expect("a reason has a line");
            hostile::assert_cut_whole(line.strip_prefix("cursio: acp --list: ").unwrap_or(line), 200, &out);
        }
    });
}

#[test]
fn the_title_another_computer_told_of_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, 160)] {
            let listed = Listed {
                session_id: "s1".to_string(),
                cwd: "/work/app".to_string(),
                title: Some(said.clone()),
                updated_at: None,
                resume: "session/load".to_string(),
            };
            let Some(Listed { title: Some(title), .. }) = believed(listed) else { continue };
            let line = crate::wire::without_turning(&said).split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
            hostile::assert_cut_whole(&line, 160, &title);
        }
    });
}
