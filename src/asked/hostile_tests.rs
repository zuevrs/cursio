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
            let line = said.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
            hostile::assert_cut_whole(&line, 160, &title);
        }
    });
}
