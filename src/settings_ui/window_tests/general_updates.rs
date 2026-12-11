//! Settings, General, the row `App icon artwork` (his A1119): six tiles, the names a script clicks and what a press picks. The card of the updates that opened this page is the Updates page now
//! (`updates_rows.rs`).

use super::keyboard_page::touch;
use super::*;
use crate::config::AppIconArt;

#[gpui_kit::test]
fn the_icon_artwork_is_six_tiles_with_the_names_a_script_clicks_and_a_press_picks_what_it_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // Mended to the new fact (the page in the calm shape): the row is one that a person sets once, so it stands behind `More`.
    open_more(cx, handle, &view, "general-more");
    let boxes = drawn(cx, handle);
    let tiles = ["app-icon-art-automatic", "app-icon-art-light", "app-icon-art-dark", "app-icon-art-ember", "app-icon-art-moss", "app-icon-art-slate"];
    for name in tiles {
        assert!(boxes.has(name), "{name} is a tile of the row: {:?}", boxes.0.keys().filter(|name| name.starts_with("app-icon")).collect::<Vec<_>>());
    }
    // One row of tiles, in the order of the words they had.
    assert!(boxes.at(tiles[0]).x < boxes.at(tiles[1]).x && boxes.at(tiles[1]).x < boxes.at(tiles[2]).x);
    assert_eq!(boxes.at(tiles[0]).y, boxes.at(tiles[2]).y);
    // The tile is a picture and a name, taller than a line of words.
    assert!(boxes.at(tiles[1]).h > crate::settings_ui::presets::PICTURE.1, "{:?}", boxes.at(tiles[1]));
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, tiles[2]);
    touch(cx, handle, &view, tiles[1]);
    assert_eq!(*picked.borrow(), [Pick::AppIconArt(AppIconArt::Dark), Pick::AppIconArt(AppIconArt::Light)]);
}
