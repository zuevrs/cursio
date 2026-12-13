//! The order that the files of a project are listed in for a name.

use super::*;

/// The paths that `query` finds, in the order the one search lists them.
fn listed(query: &str, paths: &[&str]) -> Vec<String> {
    let paths: Vec<String> = paths.iter().map(|path| path.to_string()).collect();
    rank_paths(query, &paths, usize::MAX).best.iter().map(|one| paths[one.at].clone()).collect()
}

#[test]
fn a_file_in_the_root_is_listed_before_the_files_of_the_same_name_in_folders() {
    // The root file is last in the list it is looked in, so that only its score can put it first.
    let paths = ["a/package.json", "crates/a/Cargo.toml", "crates/b/Cargo.toml", "packages/web/package.json", "Cargo.toml", "package.json"];
    let cargo = listed("cargo.toml", &paths);
    assert_eq!((cargo[0].as_str(), cargo.len()), ("Cargo.toml", 3), "{cargo:?}");
    assert_eq!(listed("package.json", &paths)[0], "package.json");
    // The same for the name without its extension and for the letters that begin the words of the name.
    assert_eq!(listed("cargo", &paths)[0], "Cargo.toml");
    assert_eq!(listed("pj", &["a/b/c/package.json", "package.json"])[0], "package.json");
}

#[test]
fn a_file_in_the_root_is_scored_as_a_name_as_one_in_a_folder_is() {
    let score = |query: &str, path: &str| rank_paths_step(query, &[path.to_string()], 1, &mut None).best[0].score;
    // A folder on the way costs a point and nothing else is told apart (the root file was a hundred points under the same name one folder down).
    assert_eq!(score("readme", "README.md"), score("readme", "docs/README.md") + 1);
    assert_eq!(score("readme", "docs/README.md"), score("readme", "docs/a/README.md") + 1);
    // And it is the name that matched, so that its letters are lit in the name.
    assert!(rank_paths("readme", &["README.md".to_string()], 1).best[0].in_title);
}

#[test]
fn of_two_names_that_are_alike_the_file_in_the_shallower_folder_is_first_whatever_the_order_of_the_list() {
    let deep = "plugins/open-prs/src/main.rs";
    let shallow = "src/main.rs";
    assert_eq!(listed("main.rs", &[deep, shallow])[..2], [shallow, deep]);
    assert_eq!(listed("main.rs", &[shallow, deep])[..2], [shallow, deep]);
    // A better name is not put under one that is only shallower: a folder is a point, and a name that is all the query is worth more.
    assert_eq!(listed("card", &["src/workspace/files/card.rs", "src/cards.rs"])[0], "src/workspace/files/card.rs");
}

#[test]
fn a_name_that_is_all_the_query_but_its_extension_stands_above_names_that_only_begin_with_it() {
    let found = listed("card", &["src/cards.rs", "src/card_view.rs", "src/ui/card.rs", "tests/cardinal.rs"]);
    assert_eq!(found[0], "src/ui/card.rs", "{found:?}");
    assert_eq!(found.len(), 4);
}
