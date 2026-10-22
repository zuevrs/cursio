//! The row of three theme pictures in the windows the app can have (`fix23_ask_card_short`). The audit of narrow windows left it: the cards are
//! 112 points each and the track round them does not shrink (`controls::picture_track`: 352 points for three), so that in a page narrower than
//! that the last card would be cut. Settings is not a window of its own in the app: it is the sheet over the window of the shell
//! (`Shell::open_settings`, drawn over everything else by `Render for Shell`, and shaped by that window's own viewport), so the narrowest page
//! there is is the one of the least window of the app, 560 x 360 (`window_min_size` in `app.rs`): 526 points at 560, and 518 at 760 where the
//! list of pages stands beside the page. A window of 400 or less, where the audit saw the cut, is one nobody can open, so nothing is mended
//! and this keeps it so: it fails when the cards grow, or the page loses room, till the row is cut in a window the app opens.

use super::welcome_settings::narrow;
use super::*;

/// The least window the app opens (`window_min_size` in `app.rs`).
const LEAST_WIDTH: f32 = 560.0;
const LEAST_HEIGHT: f32 = 360.0;

#[gpui_kit::test]
fn the_three_theme_pictures_are_whole_in_the_page_in_every_window_the_app_can_have(cx: &mut TestAppContext) {
    // One window, made wider step by step: a second `settings_window` while the first one's guard is held would wait on the lock for ever.
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    // The least window, one on each side of the width where the list of pages goes from over the page to beside it (760), and wide ones.
    for width in [LEAST_WIDTH, 640.0, 759.0, 760.0, 900.0, 1400.0] {
        for height in [LEAST_HEIGHT, 900.0] {
            let boxes = narrow(cx, handle, width, height);
            let body = boxes.at("settings-body");
            let names = ["theme-dark", "theme-light", "theme-auto"];
            let cards: Vec<Spot> = names.iter().map(|name| boxes.at(name)).collect();
            for (name, card) in names.iter().zip(&cards) {
                assert!(
                    card.x >= body.x - 0.5 && card.right() <= body.right() + 0.5,
                    "at {width} x {height} the picture {name} is whole inside the page: {card:?} in {body:?}"
                );
            }
            assert!(cards.windows(2).all(|pair| pair[0].right() <= pair[1].x + 0.5), "at {width} x {height} the three stand side by side: {cards:?}");
        }
    }
}
