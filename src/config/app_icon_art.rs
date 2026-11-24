//! `app_icon_art`: which artwork the app's icon shows in the Dock (a Mac). The word is the one the file has; the files it names are `icon/AppIcon.icns` and `icon/AppIconDark.icns`
//! (`dock_icon.rs`).

use serde::Deserialize;

/// Which artwork of the app's icon the Dock shows. `auto` is the light one on a light Mac and the dark one on a dark Mac, as it always was; `light` and `dark` are that artwork
/// whatever the Mac's look is.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppIconArt {
    #[default]
    Auto,
    Light,
    Dark,
}

impl AppIconArt {
    /// Every artwork, in the order Settings lists them: what the tests walk.
    #[cfg(test)]
    pub const ALL: [AppIconArt; 3] = [AppIconArt::Auto, AppIconArt::Light, AppIconArt::Dark];

    /// The word the file has for it, which the row `App icon artwork` of Settings writes.
    pub fn word(self) -> &'static str {
        match self {
            AppIconArt::Auto => "auto",
            AppIconArt::Light => "light",
            AppIconArt::Dark => "dark",
        }
    }
}
