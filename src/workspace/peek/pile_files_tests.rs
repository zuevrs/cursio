//! What the bar of the review counts, and where the person goes on when the card that they are in is staged away: the bar counts files and not cards, so a file that has two cards (the part that
//! is staged and the part that is not) is one in it, and a card of which nothing is left to stage does not stay beside the card that the file has now. The model only: no window is opened.

use super::pile::{Entry, Key, Of, Pile, Src, carry_over, heir_of};
use super::*;

fn key(path: &str, part: u8) -> Key {
    Key { path: path.to_string(), part }
}

fn entry(path: &str, scope: Option<gitops::Scope>) -> Entry {
    let change = crate::disk::Change { path: path.to_string(), mark: files::Mark::Modified, from: None };
    Entry::new(Src::Change(change, scope), None)
}

fn pile_of(entries: Vec<Entry>) -> Pile {
    Pile::new(PathBuf::from("/work/proj"), Of::Changes, entries, 0)
}

#[test]
fn the_bar_counts_files_and_a_file_with_two_cards_is_one() {
    let staged = gitops::Scope::Staged;
    let unstaged = gitops::Scope::Unstaged;
    let pile = pile_of(vec![entry("README.md", Some(staged)), entry("README.md", Some(unstaged)), entry("src/lib.rs", Some(unstaged)), entry("docs/todo.md", None)]);
    assert_eq!(pile.entries.len(), 4, "four cards");
    assert_eq!(pile.files(), 3, "three files: the file that is staged in part and changed again in part is counted once");
    assert_eq!(pile_of(Vec::new()).files(), 0);
    assert_eq!(pile_of(vec![entry("a.rs", None), entry("b.rs", None)]).files(), 2, "files that have a card each are as many as the cards");
}

#[test]
fn a_card_of_which_nothing_is_left_to_stage_gives_way_to_the_card_that_the_file_has_now() {
    // README.md was changed and not staged; the person was in its card. It is staged: the list has its Staged card now, and no card of what was left to stage.
    let now = [key("README.md", 2), key("src/lib.rs", 1), key("docs/todo.md", 0)];
    assert_eq!(heir_of(&key("README.md", 1), &now), Some(0), "the file goes on in its Staged card");
    // The other way round: it was staged and the person takes it out of the next commit.
    let back = [key("src/lib.rs", 1), key("README.md", 1)];
    assert_eq!(heir_of(&key("README.md", 2), &back), Some(1));
    // A file that was committed or discarded has no card at all: nothing takes the place of its card, which stays where it was until the person goes on.
    assert_eq!(heir_of(&key("gone.rs", 1), &now), None);
    assert_eq!(heir_of(&key("README.md", 1), &[]), None);
    // A file that has both its cards names the first: the staged one, the list's own order.
    assert_eq!(heir_of(&key("a.rs", 0), &[key("a.rs", 2), key("a.rs", 1)]), Some(0));
}

#[test]
fn the_list_after_the_heir_took_its_place_has_the_file_once_and_keeps_what_was_read_of_the_others() {
    let staged = gitops::Scope::Staged;
    let unstaged = gitops::Scope::Unstaged;
    let mut old = vec![entry("README.md", Some(unstaged)), entry("src/lib.rs", Some(unstaged))];
    old[1].folded = true;
    let fresh = vec![entry("README.md", Some(staged)), entry("src/lib.rs", Some(unstaged))];
    // What `pile_follow` makes of them when the card that the person was in has an heir: the card that left is not put back.
    let got = carry_over(old, fresh);
    assert_eq!(got.iter().map(|card| card.key()).collect::<Vec<_>>(), [key("README.md", 2), key("src/lib.rs", 1)]);
    assert!(got[1].folded, "the card of the other file is the same card, with its fold");
    let pile = pile_of(got);
    assert_eq!((pile.entries.len(), pile.files()), (2, 2), "the bar says two files for the list of two files");
}
