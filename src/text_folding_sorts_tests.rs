//! The lists that put a person's names in an order: what each does with names in Russian and Latin together, with `ё`, with capitals, and with one
//! word in its two forms (`й` as one character and as `и` and a breve, what a Mac gives a file name). Every list is held to the same two things: the
//! order is the same whatever order the names came in (not an accident of the disk or of a hash), and it is the order that is written here, which is
//! what a person sees TODAY. No order is changed by this audit; where a Russian reader would expect another, the test says so and the report asks.
//!
//! What the lists do: the folders of a project sort by the name made small as a whole (`str::to_lowercase`) and compare it by
//! code points, so `ё` (U+0451) comes after `я` (U+044F), a letter with an accent after `z`, and NFC `й` before `к` and NFD `й` before `ик` (it is `и`
//! and a mark); the finder of files counts the length of a path in BYTES, so a Russian name is longer than a Latin one of as many letters.
//! The Files tree is no longer one of those (his A1152g, «Да, как в словаре»): it stands in the order of `fold::order_key`, as the tab list under
//! Title does, so `ё` is read as `е` for the first look and stands right after it, and `й` in either form is one letter.
use crate::testkit::scratch::Scratch;

/// Names that tell the orders apart: Latin and Cyrillic, small and capital, `ё` and `е`, an accent, and `й` in its two forms.
const NAMES: &[&str] = &["Яблоко", "apple", "Ёлка", "елка", "Éclair", "eclair", "Zebra", "ёж", "еж", "Бета", "альфа", "Йод", "\u{418}\u{306}од", "йога", "иду"];

/// The names in every rotation of their order, so that a list that follows the order it was given in is found out.
fn rotations() -> Vec<Vec<&'static str>> {
    (0..NAMES.len()).map(|by| NAMES.iter().cycle().skip(by).take(NAMES.len()).copied().collect()).collect()
}

#[test]
fn the_folders_of_a_project_list_names_by_the_small_name_whatever_order_the_files_came_in() {
    let mut first: Option<Vec<String>> = None;
    for files in rotations() {
        let files: Vec<String> = files.iter().map(|name| name.to_string()).collect();
        let listed: Vec<String> = crate::project::entries_in(&files, "").into_iter().map(|entry| entry.name).collect();
        assert_eq!(listed.len(), NAMES.len(), "every name is a row: the two forms of `й` are two");
        match &first {
            None => first = Some(listed),
            Some(want) => assert_eq!(&listed, want, "the order does not follow the order of the files"),
        }
    }
    let listed = first.expect("a first order");
    println!("FOLDING sort | project folder | {listed:?}");
    let small: Vec<String> = listed.iter().map(|name| name.to_lowercase()).collect();
    let mut sorted = small.clone();
    sorted.sort();
    assert_eq!(small, sorted, "the rows are in the order of the small names, by code points");
    let at = |name: &str| listed.iter().position(|one| one == name).expect("a row");
    assert!(at("Ёлка") > at("Яблоко"), "ё is after я: a Russian reader expects it after е");
    assert!(at("\u{418}\u{306}од") < at("иду"), "й in two characters is read as и and a mark, which is before the next letter");
    assert!(at("Éclair") > at("Zebra"), "a letter with an accent is after z");
}

#[test]
fn the_files_tree_lists_names_by_the_small_name_and_gives_one_order_on_every_call() {
    let scratch = Scratch::new("text-folding-tree");
    let dir = scratch.create().to_path_buf();
    let mut made = 0;
    for name in NAMES {
        // A disk that folds the case or the form of a name (a Mac's) keeps one file for names that are one; the names here are not.
        if std::fs::write(dir.join(name), b"x").is_ok() {
            made += 1;
        }
    }
    let first: Vec<String> = crate::disk::list(&dir).entries.into_iter().map(|entry| entry.name).collect();
    println!("FOLDING sort | files tree | {first:?} ({made} made of {})", NAMES.len());
    for _ in 0..3 {
        let again: Vec<String> = crate::disk::list(&dir).entries.into_iter().map(|entry| entry.name).collect();
        assert_eq!(again, first, "one order on every call");
    }
    // MENDED to his decision (A1152g, «Да, как в словаре»): this pinned the rows in the order of the small names by code points, which put `ёж` and `Ёлка`
    // after `Яблоко`. The Files tree has the order of `fold::order_key` now, as the tab list has it; what has no `ё` stands as it did.
    let keys: Vec<crate::fold::OrderKey> = first.iter().map(|name| crate::fold::order_key(name)).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "the rows are in the order of the dictionary key");
    let at = |name: &str| first.iter().position(|one| one == name).expect("a row");
    assert_eq!(at("ёж"), at("еж") + 1, "ёж stands right after еж, as a Russian dictionary has it");
    assert!(at("елка") < at("Ёлка") && at("Ёлка") < at("иду"), "Ёлка stands after елка and before the next letter");
    assert!(at("Ёлка") < at("Яблоко"), "ё is no longer after я");
    assert!(first.len() >= NAMES.len() - 2, "the disk kept the names that are different: {} of {}", first.len(), NAMES.len());
}

#[test]
fn the_names_that_a_tab_completes_in_a_transfer_are_in_the_order_of_the_small_name() {
    let mut first: Option<Vec<String>> = None;
    for names in rotations() {
        let items: Vec<(String, bool)> = names.iter().map(|name| (name.to_string(), false)).collect();
        let offered = crate::transfer::offered("", &items, 100);
        match &first {
            None => first = Some(offered),
            Some(want) => assert_eq!(&offered, want, "the order does not follow the order of the listing"),
        }
    }
    let offered = first.expect("a first order");
    println!("FOLDING sort | transfer completion | {offered:?}");
    let small: Vec<String> = offered.iter().map(|name| name.to_lowercase()).collect();
    let mut sorted = small.clone();
    sorted.sort();
    assert_eq!(small, sorted);
}

#[cfg(feature = "gui")]
#[test]
fn the_finder_of_files_puts_the_shorter_path_first_by_bytes_and_ties_in_the_order_of_the_bytes() {
    // Four letters each: the Latin name is 4 bytes long and the Russian 8, so the Russian one is "longer" and ranks after.
    let paths: Vec<String> = ["src/\u{43f}\u{440}\u{438}\u{432}.rs", "src/abcd.rs", "src/\u{43f}\u{440}\u{438}\u{432}.md", "src/abcd.md"].iter().map(|path| path.to_string()).collect();
    let mut first: Option<Vec<String>> = None;
    for turn in 0..paths.len() {
        let mut turned = paths.clone();
        turned.rotate_left(turn);
        let found: Vec<String> = crate::files::find(&turned, "src", 10).into_iter().map(|at| turned[at].clone()).collect();
        match &first {
            None => first = Some(found),
            Some(want) => assert_eq!(&found, want, "one order whatever the order of the index"),
        }
    }
    println!("FOLDING sort | files finder | {:?}", first);
}

#[cfg(feature = "gui")]
#[test]
fn the_mention_of_a_file_with_nothing_typed_offers_the_nearest_by_the_bytes_of_the_path() {
    let index: Vec<String> = ["a/b/c.rs", "\u{44f}/\u{44f}.rs", "z.rs", "\u{44f}.rs", "A.rs"].iter().map(|path| path.to_string()).collect();
    let mut first: Option<Vec<String>> = None;
    for turn in 0..index.len() {
        let mut turned = index.clone();
        turned.rotate_left(turn);
        let offered: Vec<String> = crate::chat_offer::files_kept(&turned, "", 10, None)
            .into_iter()
            .filter_map(|offer| match offer {
                crate::chat_offer::Offer::File(path) => Some(path),
                _ => None,
            })
            .collect();
        match &first {
            None => first = Some(offered),
            Some(want) => assert_eq!(&offered, want, "one order whatever the order of the index"),
        }
    }
    println!("FOLDING sort | mention of a file | {:?}", first);
}

#[test]
fn two_names_that_differ_only_in_case_are_listed_capital_first_in_the_folders_of_a_project_whatever_the_order_they_came_in() {
    // The key is the small name, so `Йод` and `йод` are equal to it. `entries_in` gathers the names in a map first, which is in the order of
    // the raw names (U+0419 before U+0439), and the sort after it is stable: the pair comes out the same from either order of the files. The
    // Files tree (`disk::list`) sorts what `read_dir` gave it with the same stable sort and no map, so there a tie keeps the disk's order; a
    // volume that holds both names is needed to show that, and this one (APFS) holds one, so it is said in the report and not tested.
    for pair in [["\u{419}\u{43e}\u{434}", "\u{439}\u{43e}\u{434}"], ["\u{439}\u{43e}\u{434}", "\u{419}\u{43e}\u{434}"]] {
        let files: Vec<String> = pair.iter().map(|name| name.to_string()).collect();
        let listed: Vec<String> = crate::project::entries_in(&files, "").into_iter().map(|entry| entry.name).collect();
        assert_eq!(listed, ["\u{419}\u{43e}\u{434}", "\u{439}\u{43e}\u{434}"], "the capital first, from {pair:?}");
    }
}
