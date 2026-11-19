//! The fence ` ```visual `: one page of HTML that an agent drew, a visual only where the person turned `draw_visuals` on (`Visual::of_fence_in`). ` ```html ` is code with the switch either way, the
//! word is never a plugin's, and what the card says of it that needs no window: its title, what its copy button says and what it is saved as.

use super::*;
use crate::chat_ui::visual::{Preview, Visual, copy_source_words, preview};

#[test]
fn the_fence_visual_is_a_page_only_where_the_switch_is_on_and_html_is_code_either_way() {
    for lang in ["visual", "Visual", " visual ", "VISUAL"] {
        assert_eq!(Visual::of_fence_in(lang, true), Some(Visual::Html), "{lang:?}");
        assert_eq!(Visual::of_fence_in(lang, false), None, "{lang:?}: off, the block is the code it was written as");
        assert_eq!(Visual::of_fence(lang), None, "{lang:?}: the question that knows nothing of the switch does not name it");
    }
    for lang in ["html", "HTML", "htm", "xml", "visuals", "visual-html", "", "visual page"] {
        assert_eq!(Visual::of_fence_in(lang, true), None, "{lang:?}");
        assert_eq!(Visual::of_fence_in(lang, false), None, "{lang:?}");
    }
    // What was drawn before is asked the same through the new question, with the switch either way.
    for draws in [true, false] {
        assert_eq!(Visual::of_fence_in("mermaid", draws), Some(Visual::Mermaid));
        assert_eq!(Visual::of_fence_in("svg", draws), Some(Visual::Svg));
        assert_eq!(Visual::of_fence_in("csv", draws), Some(Visual::Table));
        assert_eq!(Visual::of_fence_in("rust", draws), None);
    }
}

#[test]
fn the_copy_button_of_a_visual_says_it_copies_the_source_as_the_other_cards_do() {
    assert_eq!(copy_source_words(Visual::Html), "Copy the source");
}

#[test]
fn a_visual_that_this_window_cannot_show_stays_its_source_with_the_reason_in_the_head() {
    // Nobody gave this window a web view (a test has none, and nor has a build that was not made for one): the card is its source and says why, and nothing is made.
    let theme = Theme::new(Appearance::Dark);
    match preview(Visual::Html, "<b>hi</b>", theme) {
        Preview::Off(why) => assert_eq!(why, "This window cannot show a web view"),
        _ => panic!("a page cannot be drawn where there is no web view"),
    }
}
