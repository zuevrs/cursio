//! Text that is not ASCII, put through what cuts the text of a row of the rail (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

/// A path cut in the middle is in no more letters than asked for, whatever the folders and the name are written in.
#[test]
fn a_path_cut_in_the_middle_is_in_so_many_letters_and_never_cuts_a_letter() {
    hostile::each_cut(30, |text, most| {
        for path in [text.to_string(), format!("{text}/{text}/file.rs"), format!("src/{text}"), format!("{text}/"), format!("/{text}")] {
            let out = cut_path(&path, most);
            if path.chars().count() <= most {
                assert_eq!(out, path);
            } else {
                assert!(out.chars().count() <= most, "{} letters in {out:?} for {most}", out.chars().count());
            }
        }
    });
}

#[test]
fn the_first_line_of_a_text_is_one_line_in_so_many_letters_cut_between_clusters_and_the_start_of_the_text() {
    hostile::each_cut(12, |text, most| {
        let out = one_line(text, most);
        assert!(!out.contains('\n'), "{out:?}");
        // The characters that turn a text round are left out of a line (`wire::is_turning`, fix102 s3), so the start of the text that
        // is owed is the start of the text without them.
        let text: String = text.chars().filter(|ch| !crate::wire::is_turning(*ch)).collect();
        hostile::assert_cut_whole(text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or(""), most, &out);
    });
}
