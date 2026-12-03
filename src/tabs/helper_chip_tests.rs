//! The chip of a Manager's helpers among the items of the strip (`tabs::with_helper_chips`, b1693): where it stands, what leaves the row for it, and where a tab behind it is found.

use super::*;

/// The nest of a Manager at `head` whose helpers are `kids`, of which `behind` are behind its chip.
fn nest(head: usize, behind: &[usize], kids: &[usize]) -> HelperChip {
    HelperChip { head, behind: behind.to_vec(), kids: kids.to_vec() }
}

#[test]
fn the_chip_stands_after_the_tab_of_its_manager_and_the_tabs_behind_it_leave_the_row() {
    let items = strip_items(&[None, None, None, None], 0, |_| false);
    let with = with_helper_chips(items, &[nest(0, &[1, 2], &[1, 2])]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1, 2], stand: vec![] }, Item::Tab(3)]);
}

#[test]
fn a_chip_with_nothing_behind_it_still_stands_and_every_helper_stays_where_its_tab_is() {
    let items = strip_items(&[None, None, None], 0, |_| false);
    let with = with_helper_chips(items, &[nest(0, &[], &[1, 2])]);
    assert_eq!(with, vec![Item::Tab(0), Item::Helpers { head: 0, tabs: Vec::new(), stand: vec![1, 2] }, Item::Tab(1), Item::Tab(2)], "open: the chip and all the tabs");
}

#[test]
fn a_manager_that_is_no_tab_of_the_strip_has_no_chip_and_its_helpers_stay() {
    let a = Path::new("/a");
    let b = Path::new("/b");
    let items = strip_items(&[Some(a), Some(b), Some(b)], 2, |root| root == a);
    assert_eq!(items[0], Item::Folded { root: "/a".into(), tabs: vec![0] }, "the Manager's project is folded into a chip");
    let with = with_helper_chips(items.clone(), &[nest(0, &[1], &[1])]);
    assert_eq!(with, items, "so it has no tab to put the chip after, and the tab of the helper is not put away for it");
}

#[test]
fn a_tab_behind_the_chip_is_found_at_the_place_of_the_chip() {
    let with = with_helper_chips(strip_items(&[None, None, None, None], 0, |_| false), &[nest(0, &[1, 2], &[1, 2])]);
    assert_eq!(slot_of(&with, 0), Some(0));
    assert_eq!(slot_of(&with, 1), Some(1), "the chip that stands for it is brought into view");
    assert_eq!(slot_of(&with, 2), Some(1));
    assert_eq!(slot_of(&with, 3), Some(2));
}

#[test]
fn two_managers_have_a_chip_each() {
    let with = with_helper_chips(strip_items(&[None; 5], 0, |_| false), &[nest(0, &[1], &[1]), nest(2, &[3], &[3])]);
    assert_eq!(
        with,
        vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1], stand: vec![] }, Item::Tab(2), Item::Helpers { head: 2, tabs: vec![3], stand: vec![] }, Item::Tab(4)]
    );
}

#[test]
fn no_nests_leave_the_items_as_they_were() {
    let items = strip_items(&[None, None], 0, |_| false);
    assert_eq!(with_helper_chips(items.clone(), &[]), items);
}

#[test]
fn the_helpers_that_stay_in_the_strip_stand_right_after_the_chip_of_their_manager() {
    // Tab 0 is the Manager, 1 a tab of its project that nobody began, 2 and 3 helpers started after it (so they stand after tab 1 in the order of the tabs), 4 another tab.
    let items = strip_items(&[None; 5], 0, |_| false);
    let with = with_helper_chips(items, &[nest(0, &[2], &[2, 3])]);
    assert_eq!(
        with,
        vec![Item::Tab(0), Item::Helpers { head: 0, tabs: vec![2], stand: vec![3] }, Item::Tab(3), Item::Tab(1), Item::Tab(4)],
        "the helper that asks (3) is brought to the chip; the quiet one (2) is behind it; the tab nobody began stays where it was"
    );
}

#[test]
fn a_family_is_one_run_of_the_manager_its_chip_and_the_helpers_that_stay() {
    let with = with_helper_chips(strip_items(&[None; 6], 0, |_| false), &[nest(1, &[3], &[2, 3, 4])]);
    assert_eq!(with.len(), 6, "{with:?}");
    assert_eq!(family_runs(&with), vec![(1, 4)], "the tab of the Manager (1), its chip, and the two helpers that stand: the run is the items 1 to 4");
    let alone = with_helper_chips(strip_items(&[None; 3], 0, |_| false), &[nest(0, &[1, 2], &[1, 2])]);
    assert_eq!(family_runs(&alone), vec![(0, 1)], "a Manager with its helpers all behind the chip is a run of two");
    assert!(family_runs(&strip_items(&[None; 3], 0, |_| false)).is_empty(), "no chip, no run");
}

#[test]
fn two_families_are_two_runs_and_a_tab_between_them_is_in_neither() {
    let with = with_helper_chips(strip_items(&[None; 6], 0, |_| false), &[nest(0, &[], &[1]), nest(3, &[], &[4])]);
    // Tab 0, its chip and tab 1; tab 2 stands alone; tab 3, its chip and tab 4; tab 5 stands alone.
    assert_eq!(family_runs(&with), vec![(0, 2), (4, 6)], "{with:?}");
}

/// `with_helper_chips` as it was written before the helpers that stand were worked out once for each nest and the places were looked up in sets: each tab asked every nest what stands after
/// its chip, and each of those asked the whole row for each helper. The way that is the book's, to hold the quick one to.
fn by_the_book(items: Vec<Item>, nests: &[HelperChip]) -> Vec<Item> {
    let shown = |ix: usize| items.iter().any(|item| matches!(item, Item::Tab(at) if *at == ix));
    let live: Vec<&HelperChip> = nests.iter().filter(|nest| shown(nest.head)).collect();
    if live.is_empty() {
        return items;
    }
    let stands = |nest: &HelperChip| -> Vec<usize> { nest.kids.iter().copied().filter(|at| *at != nest.head && !nest.behind.contains(at) && shown(*at)).collect() };
    let mut out = Vec::with_capacity(items.len() + live.len());
    for item in &items {
        let Item::Tab(ix) = item else {
            out.push(item.clone());
            continue;
        };
        if live.iter().any(|nest| nest.behind.contains(ix)) {
            continue;
        }
        if live.iter().any(|nest| stands(nest).contains(ix)) {
            continue;
        }
        out.push(item.clone());
        if let Some(nest) = live.iter().find(|nest| nest.head == *ix) {
            let behind: Vec<usize> = nest.behind.iter().copied().filter(|at| *at != nest.head && shown(*at)).collect();
            let stand = stands(nest);
            out.push(Item::Helpers { head: nest.head, tabs: behind, stand: stand.clone() });
            out.extend(stand.into_iter().map(Item::Tab));
        }
    }
    out
}

/// A small generator of numbers that is the same on every run: the cases below are made of it.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }

    /// Some places below `most`, in no order, a place that is picked twice twice (a nest may list a tab more than once, and the head, and a place that is no tab).
    fn places(&mut self, how_many: usize, most: usize) -> Vec<usize> {
        (0..self.next(how_many + 1)).map(|_| self.next(most)).collect()
    }
}

#[test]
fn the_quick_chips_are_the_books_chips_on_rows_with_folds_pins_and_nests_that_are_no_tab_of_the_row() {
    let (a, b) = (Path::new("/a"), Path::new("/b"));
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut with_a_chip = 0;
    for case in 0..600 {
        let tabs = 1 + dice.next(14);
        let projects: Vec<Option<&Path>> = (0..tabs).map(|_| [None, Some(a), Some(b)][dice.next(3)]).collect();
        let front = dice.next(tabs);
        let items = strip_items(&projects, front, |root| root == a);
        // Heads and helpers may be places past the last tab: a nest that names a tab that is not there is no reason for the row to change.
        let nests: Vec<HelperChip> =
            (0..dice.next(6)).map(|_| HelperChip { head: dice.next(tabs + 2), behind: dice.places(5, tabs + 2), kids: dice.places(6, tabs + 2) }).collect();
        let made = with_helper_chips(items.clone(), &nests);
        assert_eq!(made, by_the_book(items, &nests), "case {case}: {projects:?} front {front}, nests {nests:?}");
        with_a_chip += made.iter().filter(|item| matches!(item, Item::Helpers { .. })).count();
    }
    assert!(with_a_chip > 200, "the cases have chips in them, or they prove nothing: {with_a_chip}");
}

/// A row of `tabs` tabs in which every fourth is a Manager with three helpers after it, the first of them behind its chip.
fn a_row_of_families(tabs: usize) -> (Vec<Item>, Vec<HelperChip>) {
    let nests = (0..tabs / 4).map(|family| nest(family * 4, &[family * 4 + 1], &[family * 4 + 1, family * 4 + 2, family * 4 + 3])).collect();
    (strip_items(&vec![None; tabs], 0, |_| false), nests)
}

#[test]
fn the_chips_of_a_row_of_hundreds_of_tabs_are_made_far_quicker_than_the_book_makes_them() {
    // The book asks every nest what stands after its chip for each tab, and each answer scans the row for each helper, so the time it takes grows with the cube of the row: 600 tabs and 150 nests
    // took it a tenth of a second in a test build (105 ms, measured). The way that works it out once for each nest and looks the places up in sets goes through the row once. Both are timed on
    // the same row at the same time, so that a loaded machine slows both and the test says how many times quicker and not how many milliseconds.
    let (items, nests) = a_row_of_families(900);
    let time = |run: &dyn Fn() -> Vec<Item>| {
        let began = std::time::Instant::now();
        let made = run();
        (began.elapsed(), made)
    };
    let (book_took, book_made) = time(&|| by_the_book(items.clone(), &nests));
    // The best of three: a slice of time that the machine took away from one run is not the way's own.
    let (quick_took, made) = (0..3).map(|_| time(&|| with_helper_chips(items.clone(), &nests))).min_by_key(|(took, _)| *took).expect("three runs");
    assert!(quick_took * 10 < book_took, "the chips of 900 tabs and 225 nests took {quick_took:?} and the book's took {book_took:?}: not ten times quicker");
    // And it is the row it has always been: 225 families of a Manager, its chip and two helpers that stay, and the one behind the chip is gone from the row.
    assert_eq!(made, book_made);
    assert_eq!(made.len(), 225 * 4);
    assert_eq!(&made[..4], [Item::Tab(0), Item::Helpers { head: 0, tabs: vec![1], stand: vec![2, 3] }, Item::Tab(2), Item::Tab(3)]);
}
