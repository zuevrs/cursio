//! Text that is not ASCII, put through what says a tab's name in the menu of a pane (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_name_of_a_tab_in_the_menu_of_a_pane_is_cut_between_clusters_to_a_line() {
    hostile::each_cut(0, |text, _| {
        for name in [text.to_string(), hostile::long_of(text, MENU_NAME), format!("{text} {text} {text} {text}")] {
            hostile::assert_cut_whole(&name, MENU_NAME, &menu_name(&name));
        }
    });
}
