//! `app_icon_art`: which artwork the app's icon shows in the Dock (a Mac). The word is the one the file has. Light and Dark are `icon/AppIcon.icns` and `icon/AppIconDark.icns`
//! (`dock_icon.rs`); Ember, Moss and Slate are the same creature on a plate of another colour, three pictures that the program carries (`assets/app-icons/`, drawn by
//! `tools/make_app_icons.py`), and each of them looks the same on a light Mac and on a dark one.

use serde::Deserialize;

/// Which artwork of the app's icon the Dock shows. `auto` is the light one on a light Mac and the dark one on a dark Mac, as it always was; `light` and `dark` are that artwork
/// whatever the Mac's look is; `ember`, `moss` and `slate` are a colourway of the creature that stays whatever the look is. The colourways come after the first three, so a file
/// that has one of those reads as it did.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppIconArt {
    #[default]
    Auto,
    Light,
    Dark,
    Ember,
    Moss,
    Slate,
}

impl AppIconArt {
    /// Every artwork, in the order Settings lists them: what the tests walk.
    #[cfg(any(test, test_support))]
    pub const ALL: [AppIconArt; 6] = [AppIconArt::Auto, AppIconArt::Light, AppIconArt::Dark, AppIconArt::Ember, AppIconArt::Moss, AppIconArt::Slate];

    /// The word the file has for it, which the row `App icon artwork` of Settings writes.
    pub fn word(self) -> &'static str {
        match self {
            AppIconArt::Auto => "auto",
            AppIconArt::Light => "light",
            AppIconArt::Dark => "dark",
            AppIconArt::Ember => "ember",
            AppIconArt::Moss => "moss",
            AppIconArt::Slate => "slate",
        }
    }

    /// The colours of a colourway's plate, its top and its foot as red, green and blue; none for the three artworks that are the Mac's own look. They are the table of
    /// `tools/make_app_icons.py` (a test reads both). The cards of Settings no longer draw a colourway from them: a card shows the colourway's own picture (`dock_icon::tile_pictures`).
    #[cfg(any(test, test_support))]
    pub fn plate(self) -> Option<([u8; 3], [u8; 3])> {
        match self {
            AppIconArt::Auto | AppIconArt::Light | AppIconArt::Dark => None,
            AppIconArt::Ember => Some(([255, 146, 84], [226, 74, 46])),
            AppIconArt::Moss => Some(([112, 168, 112], [46, 104, 72])),
            AppIconArt::Slate => Some(([128, 144, 168], [52, 66, 90])),
        }
    }
}
