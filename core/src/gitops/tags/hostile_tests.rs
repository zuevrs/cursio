//! The list of tags when the words of one hold a mark that the list is written with: that tag is in the list, with its words, and is found by its name
//! (a tag that is not found cannot be shown, made again with the same name told as one that is there, or taken away).

use super::*;
use crate::gitops::tests::Place;

const US: char = '\u{1f}';

#[test]
fn a_tag_whose_words_hold_a_unit_separator_is_listed_with_its_words() {
    let said = format!(
        "refs/tags/v2{US}tag{US}aaaa0000aaaa0000{US}cccc1111cccc1111{US}1700000200{US}Release{US}two\x1e\nrefs/tags/v1{US}commit{US}bbbb2222bbbb2222{US}{US}1700000100{US}First\x1e\n"
    );
    let found = tags_in(&said, None);
    assert_eq!(found.iter().map(|tag| tag.name.as_str()).collect::<Vec<_>>(), ["v2", "v1"], "in the order git said them");
    assert_eq!(found[0].subject, format!("Release{US}two"));
    assert_eq!((found[0].oid.as_str(), found[0].time), ("cccc1111cccc1111", 1_700_000_200));
}

#[test]
fn a_tag_that_is_made_with_a_unit_separator_in_its_words_is_the_tag_that_comes_back() {
    let Some(place) = Place::new("tags_separator") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    let made = tag_new(&repo, "v1", Some(&format!("Release{US}one"))).unwrap();
    assert_eq!((made.name.as_str(), made.annotated), ("v1", true));
    assert_eq!(made.subject, format!("Release{US}one"));
    assert_eq!(tags(&repo).unwrap(), std::slice::from_ref(&made));
    assert_eq!(tag_delete(&repo, "v1", true).unwrap(), made);
    assert_eq!(tags(&repo).unwrap(), []);
}
const RS: char = '\u{1e}';

#[test]
fn a_tag_whose_words_hold_a_record_separator_is_listed_with_its_words() {
    let said = format!(
        "refs/tags/v2{US}tag{US}aaaa0000aaaa0000{US}cccc1111cccc1111{US}1700000200{US}Release{RS}two{RS}\nrefs/tags/v1{US}commit{US}bbbb2222bbbb2222{US}{US}1700000100{US}First{RS}\n"
    );
    let found = tags_in(&said, None);
    assert_eq!(found.iter().map(|tag| tag.name.as_str()).collect::<Vec<_>>(), ["v2", "v1"], "in the order git said them");
    assert_eq!(found[0].subject, format!("Release{RS}two"));
    assert_eq!((found[0].oid.as_str(), found[0].time), ("cccc1111cccc1111", 1_700_000_200));
}

#[test]
fn a_tag_that_is_made_with_a_record_separator_in_its_words_is_the_tag_that_comes_back() {
    let Some(place) = Place::new("tags_record_mark") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    let made = tag_new(&repo, "v1", Some(&format!("Release{RS}one"))).unwrap();
    assert_eq!((made.name.as_str(), made.annotated), ("v1", true));
    assert_eq!(made.subject, format!("Release{RS}one"));
    assert_eq!(tags(&repo).unwrap(), std::slice::from_ref(&made));
}
#[test]
fn a_tag_whose_words_end_with_a_record_separator_keeps_it_and_the_end_of_the_record_is_not_taken_for_it() {
    let said = format!("refs/tags/v2{US}commit{US}aaaa0000aaaa0000{US}{US}1700000200{US}Last{RS}{RS}\nrefs/tags/v1{US}commit{US}bbbb2222bbbb2222{US}{US}1700000100{US}{RS}{RS}\n");
    let found = tags_in(&said, None);
    assert_eq!(found.iter().map(|tag| (tag.name.as_str(), tag.subject.as_str())).collect::<Vec<_>>(), [("v2", "Last\u{1e}"), ("v1", "\u{1e}")]);
}
