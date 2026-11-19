//! b2734: the two cuts of a sentence in this part that counted letters, with the clusters of a stranger's text at the place of the cut. What a program said when it was asked its language
//! (`says::not_a_number`) and what `tar` wrote when it could not read the zip (`unzip::could_not_read`) are shown to a person in a sentence, cut to 40 and to 160 letters: a flag, a family
//! of emoji, a letter with its accent or a key cap that is on the cut is kept whole or left out, never half of it (`graphemes::head`).

use super::says::not_a_number;
use super::unzip::could_not_read;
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
