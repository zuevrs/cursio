//! Where the update mark is (b926). The pages say that a newer Cursio or agent is shown by a mark in the top bar, and a window whose tab list is put away has no
//! top bar at all (`workspace/one_row.rs`: the heads of the panes are the row, and `render_update_mark` is only the bar's), so a line that puts the mark in the bar
//! says in the same line that it is not there then. A page that is mended, or a window that gets the mark another place, goes through here.

use super::documents;

/// The words that put the mark in the bar, and the words that say what a window with its tab list put away has instead.
const IN_THE_BAR: &str = "mark in the top bar";
const NOT_THEN: &str = "tab list is put away";

#[test]
fn a_line_that_puts_the_update_mark_in_the_top_bar_says_it_is_not_there_when_the_tab_list_is_put_away() {
    let mut said = Vec::new();
    for (path, text) in documents() {
        for (number, line) in text.lines().enumerate().filter(|(_, line)| line.contains(IN_THE_BAR)) {
            let place = format!("{}:{}", path.strip_prefix(super::root()).unwrap_or(&path).display(), number + 1);
            assert!(line.contains(NOT_THEN), "{place} puts the update mark in the top bar and does not say that a window whose tab list is put away has none");
            said.push(place);
        }
    }
    // The three lines of INSTALL.md (sections 6 and 7) and GUIDE.md that said it: a rewording that drops the phrase must not let this pass with nothing to hold.
    assert!(said.len() >= 3, "the pages that name the place of the update mark are fewer than they were: {said:?}");
}
