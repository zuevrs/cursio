//! The folds of the Terminal page (`terminal_folds`): the page and the table that a search reads must put every row in the same fold. A search that is pressed opens the fold that its table names, so a
//! table that named another would take a person to a line with no row under it.

use super::*;
use std::collections::BTreeSet;

/// The rows of a list that stand in a fold, each with the name of the fold: what the page draws (`searchable` over its items) or what the table says.
fn in_folds(rows: Vec<(&'static str, String, &'static str, Option<&'static str>)>) -> BTreeSet<(&'static str, &'static str)> {
    rows.into_iter().filter_map(|(title, _, _, fold)| fold.map(|fold| (title, fold))).collect()
}

#[gpui_kit::test]
fn the_page_and_the_table_of_the_search_put_every_row_of_a_fold_in_the_same_fold(cx: &mut TestAppContext) {
    for config in [Config::default(), super::setting_doors::everything_on()] {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (drawn, listed) = cx
            .update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    let mut drawn = Vec::new();
                    searchable(&view.items(Page::Terminal, window, cx), None, &mut drawn);
                    // MENDED to the new fact: a row that waits on a switch that is off is neither drawn nor found (`hung.rs`), so the table is read as a search reads it (`searchable_of`), which
                    // leaves such a row out as the page does; at the start five rows of the page are left out, and the two must still agree on which.
                    (in_folds(drawn), in_folds(view.searchable_of(Page::Terminal)))
                })
            })
            .expect("the window is open");
        // Mended to the NEW fact (the pack of fewer rows): the line round the pane, the fade, the padding, the lines of a sheet and the secure keyboard are one row each now, so the page has 56 rows in
        // its folds at the start and was over 60.
        assert!(drawn.len() > 50, "the page was built with its folds: {drawn:?}");
        let (only_drawn, only_listed): (Vec<_>, Vec<_>) = (drawn.difference(&listed).collect(), listed.difference(&drawn).collect());
        assert!(only_drawn.is_empty() && only_listed.is_empty(), "drawn in a fold and not listed in it: {only_drawn:?}; listed in a fold and not drawn in it: {only_listed:?}");
        let folds: BTreeSet<&str> = drawn.iter().map(|(_, fold)| *fold).collect();
        assert_eq!(folds, terminal_folds::ids().into_iter().collect::<BTreeSet<_>>(), "every fold of the page has rows, and no row is in a fold that is not on the page");
    }
}
