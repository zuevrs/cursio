//! The list of pages at the side of the Settings window: a page is a row of one line, and the label of a page stands inside its row whatever language the window speaks and however
//! many words that language needs for it. A label that is wider than the room that its row leaves it is cut where a person's text is cut (`graphemes`), at a whole word, and the rail is
//! as wide as it was (the cut itself is `tests/rail_labels.rs`).

use super::welcome_settings::narrow;
use super::*;
use crate::i18n::Lang;

/// The pages whose label is not inside its row when the window is wide enough for the pages to stand in a list at its side (the narrow shape lays them out as chips that size themselves):
/// each with its label's box and its row's.
fn spilling(cx: &mut TestAppContext) -> Vec<String> {
    // Mended to the new fact (one card for each agent): the window opens on a page that stands behind the fold `Advanced` (the page of the plans did, and it has no row now), so that every page is in the list.
    let (_guard, handle, _view) = settings_window(cx, Page::About, &Config::default());
    let boxes = narrow(cx, handle, 1100.0, 800.0);
    let mut spilling = Vec::new();
    for page in Page::listed_pages() {
        let (row, label) = (boxes.at(&format!("page-{}", page.name())), boxes.at(&format!("page-{}-label", page.name())));
        let inside = label.x >= row.x - 0.5 && label.right() <= row.right() + 0.5 && label.y >= row.y - 0.5 && label.bottom() <= row.bottom() + 0.5;
        if !inside {
            spilling.push(format!("{} ({}): the label {label:?} is not inside its row {row:?}", page.name(), page.title()));
        }
    }
    spilling
}

#[gpui_kit::test]
fn the_label_of_each_page_is_one_line_inside_its_row_at_the_width_the_rail_has_in_the_words_of_each_language(cx: &mut TestAppContext) {
    let mut faults = Vec::new();
    for language in [None, Some(Lang::Ru)] {
        let _speaking = language.map(crate::testkit::i18n::forced::speak);
        faults.extend(spilling(cx).into_iter().map(|fault| format!("{language:?}: {fault}")));
    }
    assert!(faults.is_empty(), "a label that is too long for its row wraps over the rows around it, or is cut in the middle of a word, instead of ending at a whole word: {faults:#?}");
}
