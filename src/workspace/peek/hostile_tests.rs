//! Text that is not ASCII, put through what cuts the name and the path of a file in the head of a peek (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_file_name_cut_from_its_middle_is_in_so_many_letters_and_keeps_its_start() {
    hostile::each_cut(20, |text, most| {
        for name in [text.to_string(), format!("{text}.rs"), format!("{text}.tar.gz"), format!("a.{text}")] {
            let out = cut_name(&name, most);
            assert!(out.chars().count() <= most.max(2), "{} letters in {out:?} for {most}", out.chars().count());
            if name.chars().count() > most.max(2) {
                // The start stands in the first place, or is left out whole (the mark first) where its first cluster is longer than the room
                // it has: this pin said the first letter of the name, and a family of emoji was kept as its first member (`graphemes`).
                let first = out.chars().next();
                assert!(first == name.chars().next() || first == Some('\u{2026}'), "{out:?}");
            }
            hostile::assert_cut_ends(&name, most.max(2), &out);
        }
    });
}

#[test]
fn a_path_in_a_head_is_its_folders_and_its_name_in_so_many_letters() {
    hostile::each_cut(30, |text, most| {
        for path in [text.to_string(), format!("{text}/{text}/{text}.rs"), format!("src/{text}/"), format!("/{text}")] {
            let (folders, name) = fit_path(&path, most);
            assert!(folders.chars().count() + name.chars().count() <= most.max(2), "{folders:?} {name:?} for {most}");
        }
    });
}
