//! Text that is not ASCII, put through what makes the title of the window (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_part_of_the_window_title_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| match truncate_title_part(text, most) {
        None => assert!(text.trim().is_empty()),
        Some(out) => hostile::assert_cut_whole(text.trim(), most, &out),
    });
}

#[test]
fn the_window_title_of_a_project_and_a_tab_named_in_any_script_begins_with_the_name_of_the_app() {
    hostile::each_cut(0, |text, _| {
        for title in [window_title(Some(text), Some(text)), window_title(Some(text), None), window_title(None, Some(text)), window_title(Some("project"), Some(text))] {
            assert!(title.starts_with("Cursio"), "{title:?}");
            assert!(title.chars().count() <= "Cursio".len() + 2 * (3 + TITLE_PART_MAX), "{title:?}");
        }
    });
}
