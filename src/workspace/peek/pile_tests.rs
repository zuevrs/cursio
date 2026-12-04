//! The list of cards as a model: which card is at the top at a place, where a click on a file of the Changes list takes the list, how a list follows a Changes list that changed, what is
//! kept when a list is put away, and which cards are let go of. No window is opened: the list element is told where it is scrolled to, which is all that these ask of it.

use super::pile::{Entry, Key, Kept, MOST_PLACES, MOST_WARM, Of, Pile, Place, Places, Src, asked_stays, carry_over, let_go, splice_plan};
use super::*;
use gpui_kit::ListOffset;

fn key(path: &str, part: u8) -> Key {
    Key { path: path.to_string(), part }
}

fn entry(path: &str, scope: Option<gitops::Scope>) -> Entry {
    let change = crate::disk::Change { path: path.to_string(), mark: files::Mark::Modified, from: None };
    Entry::new(Src::Change(change, scope), None)
}

fn pile_of(paths: &[&str]) -> Pile {
    Pile::new(PathBuf::from("/work/proj"), Of::Changes, paths.iter().map(|path| entry(path, None)).collect(), 0)
}

#[test]
fn the_card_at_the_top_is_the_one_that_the_top_of_the_list_is_in() {
    let pile = pile_of(&["a.rs", "b.rs", "c.rs", "d.rs"]);
    assert_eq!(pile.top(), 0);
    pile.list.scroll_to(ListOffset { item_ix: 2, offset_in_item: px(37.0) });
    assert_eq!(pile.top(), 2);
    assert_eq!(pile.place(), Some(Place { key: key("c.rs", 0), offset: 37.0 }), "the place is the file and how far under its head the top of the list is");
    pile.list.scroll_to(ListOffset { item_ix: 99, offset_in_item: px(5.0) });
    assert_eq!(pile.top(), 3, "never a card that is not there");
}

#[test]
fn a_click_on_a_file_of_the_changes_brings_that_card_to_the_top() {
    let pile = pile_of(&["a.rs", "b.rs", "c.rs", "d.rs"]);
    pile.list.scroll_to(ListOffset { item_ix: 3, offset_in_item: px(200.0) });
    pile.go_to(1);
    assert_eq!((pile.top(), pile.place().map(|place| place.offset)), (1, Some(0.0)), "its head is at the top, whatever the list was scrolled to");
    pile.go_to(40);
    assert_eq!(pile.top(), 1, "a file that the list does not have takes it nowhere");
}

#[test]
fn a_place_brings_the_list_back_to_the_same_file_and_the_same_offset() {
    let pile = pile_of(&["a.rs", "b.rs", "c.rs", "d.rs"]);
    pile.list.scroll_to(ListOffset { item_ix: 2, offset_in_item: px(410.0) });
    let kept = pile.kept();
    assert_eq!(kept.place, Some(Place { key: key("c.rs", 0), offset: 410.0 }));
    // Another list of the same review, as it is opened again: the same files, and one more before the place.
    let again = pile_of(&["new.rs", "a.rs", "b.rs", "c.rs", "d.rs"]);
    assert!(again.go_to_place(kept.place.as_ref().expect("a place")), "the file is found by its name and not by its number");
    assert_eq!(again.list.logical_scroll_top().item_ix, 3);
    assert_eq!(f32::from(again.list.logical_scroll_top().offset_in_item), 410.0);
    // The file is gone from the list: the list opens at the top of the card that stands where it stood, and says it was not found.
    let gone = pile_of(&["a.rs", "b.rs"]);
    assert!(!gone.go_to_place(&Place { key: key("c.rs", 0), offset: 410.0 }));
    assert_eq!(f32::from(gone.list.logical_scroll_top().offset_in_item), 0.0, "the offset of a file that is not there is of no use");
}

#[test]
fn a_file_that_is_staged_and_changed_again_is_two_cards_with_two_places() {
    let staged = entry("a.rs", Some(gitops::Scope::Staged));
    let rest = entry("a.rs", Some(gitops::Scope::Unstaged));
    let pile = Pile::new(PathBuf::from("/work/proj"), Of::Changes, vec![staged, rest], 0);
    assert_eq!(pile.keys(), vec![key("a.rs", 2), key("a.rs", 1)]);
    assert_eq!(pile.position(&key("a.rs", 1)), Some(1));
}

#[test]
fn what_is_put_away_is_the_place_and_the_cards_that_were_folded() {
    let mut pile = pile_of(&["a.rs", "b.rs", "c.rs"]);
    pile.entries[1].folded = true;
    pile.list.scroll_to(ListOffset { item_ix: 1, offset_in_item: px(12.0) });
    assert_eq!(pile.kept(), Kept { place: Some(Place { key: key("b.rs", 0), offset: 12.0 }), folded: vec![key("b.rs", 0)] });
    assert_eq!(pile_of(&[]).kept(), Kept::default(), "a list of no card keeps nothing");
}

#[test]
fn a_list_that_changed_is_told_of_the_one_stretch_that_is_not_the_same() {
    let k = |names: &[&str]| names.iter().map(|name| key(name, 0)).collect::<Vec<_>>();
    assert_eq!(splice_plan(&k(&["a", "b", "c"]), &k(&["a", "b", "c"])), None);
    assert_eq!(splice_plan(&k(&["a", "b", "c"]), &k(&["a", "x", "b", "c"])), Some((1..1, 1)), "one that came in");
    assert_eq!(splice_plan(&k(&["a", "b", "c"]), &k(&["a", "c"])), Some((1..2, 0)), "one that went");
    assert_eq!(splice_plan(&k(&["a", "b", "c"]), &k(&["b", "c"])), Some((0..1, 0)), "the first went");
    assert_eq!(splice_plan(&k(&["a", "b", "c"]), &k(&["a", "b"])), Some((2..3, 0)), "the last went");
    assert_eq!(splice_plan(&k(&["a", "b"]), &k(&["a", "b", "c", "d"])), Some((2..2, 2)), "two came at the end");
    assert_eq!(splice_plan(&k(&["a", "b", "c"]), &k(&["c", "b", "a"])), Some((0..3, 3)), "an order that changed wholly is replaced wholly, never wrong");
    assert_eq!(splice_plan(&k(&[]), &k(&["a"])), Some((0..0, 1)));
    assert_eq!(splice_plan(&k(&["a"]), &k(&[])), Some((0..1, 0)));
    assert_eq!(splice_plan(&k(&[]), &k(&[])), None);
    // The same name twice (a file that is in the list twice, staged and not) is told apart by its part.
    assert_eq!(splice_plan(&[key("a", 2), key("a", 1)], &[key("a", 1)]), Some((0..1, 0)));
    // Not one of them reaches past the other when the lists share a start and an end that meet: the stretch is never negative.
    assert_eq!(splice_plan(&k(&["a", "a", "a"]), &k(&["a", "a"])), Some((2..3, 0)));
}

#[test]
fn the_cards_that_stay_keep_their_fold_and_the_ones_that_came_are_new() {
    let mut old = vec![entry("a.rs", None), entry("b.rs", None), entry("c.rs", None)];
    old[1].folded = true;
    let new = vec![entry("b.rs", None), entry("x.rs", None), entry("c.rs", None)];
    let got = carry_over(old, new);
    assert_eq!(got.iter().map(|entry| (entry.path.as_str(), entry.folded)).collect::<Vec<_>>(), vec![("b.rs", true), ("x.rs", false), ("c.rs", false)]);
}

#[test]
fn what_git_says_now_of_a_card_replaces_what_it_said_and_the_card_is_the_same() {
    let old = vec![entry("a.rs", None)];
    let mut fresh = entry("a.rs", None);
    fresh.mark = files::Mark::Renamed;
    fresh.from = Some("old.rs".into());
    let got = carry_over(old, vec![fresh]);
    assert_eq!((got[0].mark, got[0].from.as_deref()), (files::Mark::Renamed, Some("old.rs")));
}

#[test]
fn too_many_read_cards_let_go_of_the_farthest_and_never_the_current_one_or_one_in_use() {
    let warm: Vec<usize> = (0..40).collect();
    assert_eq!(let_go(&warm[..MOST_WARM], 5, |_| false), Vec::<usize>::new(), "no more than the most are kept");
    let gone = let_go(&warm, 5, |_| false);
    assert_eq!(gone.len(), 40 - MOST_WARM);
    assert!(gone.iter().all(|ix| *ix > 5 + (MOST_WARM / 2)), "{gone:?}: the farthest from the card at the eye go");
    assert!(!gone.contains(&5));
    // A card that has a note being written, or the find open, is not let go of, however far.
    let kept = let_go(&warm, 5, |ix| ix == 39);
    assert!(!kept.contains(&39) && kept.len() == 40 - MOST_WARM);
}

#[test]
fn a_window_keeps_one_place_for_each_project_and_kind_of_list_and_forgets_the_oldest_of_many() {
    let mut places = Places::default();
    let kept = |name: &str| Kept { place: Some(Place { key: key(name, 0), offset: 1.0 }), folded: Vec::new() };
    let root = PathBuf::from("/work/proj");
    places.put(root.clone(), Of::Changes, kept("a.rs"));
    places.put(root.clone(), Of::Turn(3), kept("b.rs"));
    assert_eq!(places.get(&root, &Of::Changes), Some(&kept("a.rs")));
    assert_eq!(places.get(&root, &Of::Turn(3)), Some(&kept("b.rs")), "a turn's list is another list");
    assert_eq!(places.get(&root, &Of::Turn(4)), None);
    assert_eq!(places.get(Path::new("/work/other"), &Of::Changes), None, "another project has its own");
    places.put(root.clone(), Of::Changes, kept("c.rs"));
    assert_eq!(places.get(&root, &Of::Changes), Some(&kept("c.rs")), "the place that was put last is the place");
    for n in 0..MOST_PLACES + 5 {
        places.put(PathBuf::from(format!("/work/p{n}")), Of::Changes, kept("x.rs"));
    }
    assert_eq!(places.get(&root, &Of::Changes), None, "the oldest went when there were too many");
    assert!(places.get(Path::new(&format!("/work/p{}", MOST_PLACES + 4)), &Of::Changes).is_some(), "the newest stays");
}

#[test]
fn the_head_of_a_card_that_the_list_scrolls_under_is_the_one_whose_lines_are_at_the_top() {
    let pile = pile_of(&["a.rs", "b.rs", "c.rs"]);
    // Nothing was laid out yet: the list is at its start, and the card there is the first.
    assert_eq!(pile.top(), 0);
    pile.list.scroll_to(ListOffset { item_ix: 1, offset_in_item: px(1.0) });
    assert_eq!(pile.top(), 1, "a line of the second card is at the top: its head is the one that stays");
    pile.list.scroll_to(ListOffset { item_ix: 1, offset_in_item: px(0.0) });
    assert_eq!(pile.place().map(|place| place.offset), Some(0.0), "the head itself is at the top: nothing stays over it");
}

#[test]
fn a_card_that_was_chosen_stays_the_current_one_only_where_the_list_ends_with_it_in_sight() {
    assert!(asked_stays(Some(4), 4, &(2..5), true));
    assert!(!asked_stays(Some(4), 4, &(2..5), false), "a list that can still move brings the card to the top, or the person moved it");
    assert!(!asked_stays(Some(4), 4, &(0..2), true), "a card that is out of sight is not kept");
    assert!(!asked_stays(Some(3), 4, &(2..5), true), "another card was chosen");
    assert!(!asked_stays(None, 4, &(2..5), true), "no card was chosen");
}
