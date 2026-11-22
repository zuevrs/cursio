//! b2734: the cuts of a sentence in this part that counted letters, with the clusters of a stranger's text at the place of the cut. What a program said when it was asked its language
//! (`says::not_a_number`), what `tar` wrote when it could not read the zip (`unzip::could_not_read`) and the name of an entry of a zip that is refused (`unzip::check_names`) are shown to a
//! person in a sentence, cut to 40, to 160 and to 60 letters: a flag, a family of emoji, a letter with its accent or a key cap that is on the cut is kept whole or left out, never half of it
//! (`graphemes::head`).

use super::says::not_a_number;
use super::unzip::{check_names, could_not_read};
use crate::testkit::hostile::each_cluster_at_the_cut;

#[test]
fn what_a_program_said_for_its_language_is_cut_between_whole_clusters_in_the_sentence_that_says_it_is_no_number() {
    each_cluster_at_the_cut(40, " and the rest of a long line", |what, line, kept| {
        assert_eq!(not_a_number(line), format!("the new build said {kept:?} for its language, which is no number"), "{what} on the cut of 40 letters: {line:?}");
    });
    assert_eq!(not_a_number("seven"), "the new build said \"seven\" for its language, which is no number", "a short word is said whole");
    assert_eq!(not_a_number(""), "the new build said \"\" for its language, which is no number");
}

#[test]
fn what_tar_wrote_of_a_zip_it_could_not_read_is_cut_between_whole_clusters_in_the_sentence() {
    each_cluster_at_the_cut(160, " and the rest of a long line", |what, line, kept| {
        assert_eq!(could_not_read(line.as_bytes()), format!("tar could not read the zip: {kept}"), "{what} on the cut of 160 letters: {line:?}");
    });
    // The first line that says something is the one that is read, as it was.
    assert_eq!(could_not_read(b"\r\n  \n  tar: Unrecognized archive format \r\nsecond line\n"), "tar could not read the zip: tar: Unrecognized archive format");
    assert_eq!(could_not_read(b""), "tar could not read the zip: it ended with an error");
    assert_eq!(could_not_read(b" \n\t\n"), "tar could not read the zip: it ended with an error");
}

#[test]
fn the_name_of_a_path_that_is_not_plain_is_cut_between_whole_clusters_before_it_is_escaped_in_the_sentence_that_refuses_the_zip() {
    // The path of a hostile zip is the stranger's own text, and it is not plain because it holds letters that are not ASCII: the cut of 60 letters is of the name, and what is
    // left of it is escaped for the line. A cut of the escaped text ends inside `\u{200d}` and leaves half a flag or an accent that is off its letter.
    each_cluster_at_the_cut(60, "tail", |what, line, kept| {
        let refused = check_names("9.9.9", &[line.to_string()]).unwrap_err();
        assert_eq!(refused, format!("the zip has a path that is not plain: {}", kept.escape_debug()), "{what} on the cut of 60 letters: {line:?}");
    });
    // A name that is short is said whole, and a long plain one is cut at 60 letters.
    assert_eq!(check_names("9.9.9", &["caf\u{e9}.txt".to_string()]).unwrap_err(), "the zip has a path that is not plain: caf\u{e9}.txt");
    let long = format!("{}\u{e9}", "a".repeat(100));
    assert_eq!(check_names("9.9.9", &[long]).unwrap_err(), format!("the zip has a path that is not plain: {}", "a".repeat(60)));
}
