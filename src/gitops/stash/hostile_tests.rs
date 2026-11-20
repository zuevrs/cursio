//! The list of stashes when the words of one hold a mark that the list is written with: that stash is in the list, and every stash is at the place
//! that git has it, because a stash is thrown away by the place it is at (`stash@{N}`).

use super::*;
use crate::gitops::tests::Place;

const US: char = '\u{1f}';

#[test]
fn a_stash_whose_words_hold_a_unit_separator_is_listed_and_the_others_keep_their_places() {
    let said = format!(
        "aaaaaaaaaaaa1111{US}1700000300{US}On main: third\x1e\nbbbbbbbbbbbb2222{US}1700000200{US}On main: se{US}cond\x1e\ncccccccccccc3333{US}1700000100{US}On main: first\x1e\n"
    );
    let found = stashes_in(&said);
    assert_eq!(
        found.iter().map(|stash| (stash.index, stash.oid.as_str(), stash.title())).collect::<Vec<_>>(),
        [(0, "aaaaaaaaaaaa1111", "third".to_string()), (1, "bbbbbbbbbbbb2222", format!("se{US}cond")), (2, "cccccccccccc3333", "first".to_string())]
    );
    assert_eq!(found[1].time, 1_700_000_200);
}

#[test]
fn a_stash_that_is_thrown_away_by_its_hash_is_that_one_when_an_older_one_has_a_unit_separator_in_its_words() {
    let Some(place) = Place::new("stash_separator") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    for words in ["first".to_string(), format!("se{US}cond"), "third".to_string()] {
        place.write(&repo, "a.txt", &format!("{words}\n"));
        save(&repo, Some(&words), true).unwrap();
    }
    let all = stashes(&repo).unwrap();
    assert_eq!(all.iter().map(|stash| (stash.index, stash.title())).collect::<Vec<_>>(), [(0, "third".to_string()), (1, format!("se{US}cond")), (2, "first".to_string())]);

    // The first one is thrown away by its hash: it is the first that goes, and the one before it in the list stays.
    let first = all[2].clone();
    assert_eq!(super::drop(&repo, &first.oid, true).unwrap().oid, first.oid);
    assert_eq!(stashes(&repo).unwrap().iter().map(Stash::title).collect::<Vec<_>>(), ["third".to_string(), format!("se{US}cond")]);
}
