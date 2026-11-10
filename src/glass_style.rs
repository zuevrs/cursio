//! The numbers of the Glass interface style, in one place (`interface_style = "glass"`, build119). Classic is today's look and has no
//! numbers here: it is every other file of the window with `Theme::glass` off, and a picture of it does not move when a number below does.
//! Glass is `Theme::glassy`, which reads this file and nothing else for how see-through a surface is, so a person who wants the glass
//! calmer or clearer turns one number here and every surface follows (the study `build119_rex_p3b_two_interface_styles` lists
//! the surfaces and the number each reads).
//!
//! Every number is the share of a surface's OWN colour that is kept: 0.84 is 84 per cent of the pane's colour over 16 per cent of what lies
//! behind the window. The words, the rings and the lines on each surface are held to the worst desktop there could be behind it (white behind
//! a dark look, black behind a light one), as far as is needed and no further, by `Theme::glassy`.
//!
//! The numbers up to `CLEAR_STEP` and the tint are a Mac's. A Windows window has its own table below them (`WIN_*`, `Platform::Windows`), because what lies behind it is not the same: the
//! blur of the system's acrylic, tinted by the system under the window's cards (`backdrop`), and a stack of see-through layers that GPUI adds up rather than lays over each other. The one
//! look is made from either table (`Strength::alphas_on`), and in both the words are held to the worst desktop.

/// How much of a pane's card is its own colour, and how much of the window behind shows through it, on a DARK look: 84 per cent.
/// These two numbers are what the first Glass (`translucent window`) always had, and they are held unchanged: the panes are the part of the
/// window that was already glass, and the words on them were measured against the worst desktop at these alphas. The strip at the top and
/// the window's own ground take the same number, as they always did.
pub const GLASS_DARK: f32 = 0.84;
/// The same on a LIGHT look: 72 per cent. A light card is more see-through than a dark one because the desktop can only be darker than
/// white paper by so much, while behind a dark card it can be white.
pub const GLASS_LIGHT: f32 = 0.72;

/// The sidebar (the vertical list of tabs) is a panel of its own on the Glass: the quietest surface of the window, so it keeps the least of
/// its colour, on a dark look 74 per cent.
pub const SIDE_DARK: f32 = 0.74;
/// The sidebar on a light look: 62 per cent.
pub const SIDE_LIGHT: f32 = 0.62;

/// The panels beside the panes (Sessions at the left, Files and Changes at the right) and everything that is a raised tone on the Glass: a
/// step more of itself than the sidebar and a step less than a pane, on a dark look 80 per cent.
pub const PANEL_DARK: f32 = 0.80;
/// The panels on a light look: 68 per cent.
pub const PANEL_LIGHT: f32 = 0.68;

/// A well (the field a text is typed in, the track of a row of choices) on a dark look: 60 per cent of the sunken tone laid over the pane
/// or the panel it is sunk into, so that it is darker than what is round it by one step and the desktop shows in it a little.
pub const WELL_DARK: f32 = 0.60;
/// A well on a light look: 50 per cent.
pub const WELL_LIGHT: f32 = 0.50;

/// The lighter line along the top edge of a raised control on a DARK look: the text's own colour at this alpha, one point high.
pub const TOP_DARK: f32 = 0.16;
/// The same on a LIGHT look: white at this alpha (there is nothing lighter than the paper to lay on a light control but white).
pub const TOP_LIGHT: f32 = 0.90;

/// How much more of the desktop the clear glass lets through than the calm one, on every surface: one step of 8 per cent.
pub const CLEAR_STEP: f32 = 0.08;

/// How much of the look's own colour the system's glass behind the whole window is tinted with, on a DARK look: 34 per cent. This is the ONE
/// place that says it (build119, t4): `Theme::tint` (the window's own glass, and the miniature in the settings, which lays the same tint over a
/// backdrop of its own), `macos::family_tint` (the glass of the rail's panels) and the pictures of the offscreen build (`harness::over_glass` lays it
/// over the backdrop before it lays the window) all read these two numbers, so the strength of the tint is changed in one line and every one of them
/// follows. The words of the window do not depend on it: they are held to a desktop with NO tint (white behind a dark look, black behind a light
/// one), which is the one `NSVisualEffectView` has (`CURSIO_GLASS=vibrancy`, and every Mac before macOS 26), so the tint can only make them read better.
pub const TINT_DARK: f32 = 0.34;
/// The same on a LIGHT look: 26 per cent.
pub const TINT_LIGHT: f32 = 0.26;

/// Where the glass is worn. The Glass is one look on two different things: the system's glass behind a Mac's window, and the blur of the system's acrylic behind a Windows one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
}

impl Platform {
    /// The platform of this run: Windows in the program on Windows, the Mac's everywhere else. A test is the Mac's on every system (a Windows machine that runs the tests of the look reads the
    /// numbers that the Mac's own read), and what is Windows' is read through the `_on` forms below, which take the platform as an argument.
    pub const fn here() -> Platform {
        if cfg!(all(windows, not(test))) { Platform::Windows } else { Platform::Mac }
    }
}

/// How much of the look's own colour the blur of Windows is tinted with, on a DARK look: 34 per cent, the Mac's. The system's acrylic lays it (a bright one lays more than a dark one: over a
/// mid grey desktop 34 per cent of a near black reads 85 of 255 where the Mac's glass reads 88).
pub const WIN_TINT_DARK: f32 = 0.34;
/// The same on a LIGHT look: 20 per cent where the Mac's is 26. The acrylic of Windows is darker than the desktop it blurs and white laid on it lifts more than white on a Mac's glass, so
/// 20 per cent reads 161 of 255 over a mid grey desktop, which is what the Mac's 26 per cent reads (161).
pub const WIN_TINT_LIGHT: f32 = 0.20;

/// A pane's card on Windows, on a DARK look: 84 per cent, as on the Mac.
pub const WIN_PANE_DARK: f32 = 0.84;
/// A pane's card on a LIGHT look: 72 per cent, as on the Mac.
pub const WIN_PANE_LIGHT: f32 = 0.72;
/// The sidebar on Windows, on a dark look.
pub const WIN_SIDE_DARK: f32 = 0.74;
/// The sidebar on a light look.
pub const WIN_SIDE_LIGHT: f32 = 0.62;
/// The panels beside the panes on Windows, on a dark look.
pub const WIN_PANEL_DARK: f32 = 0.80;
/// The panels on a light look.
pub const WIN_PANEL_LIGHT: f32 = 0.68;
/// A well on Windows, on a dark look.
pub const WIN_WELL_DARK: f32 = 0.60;
/// A well on a light look.
pub const WIN_WELL_LIGHT: f32 = 0.50;

/// The lightest that Mica is behind a DARK look, as a grey level of 255. The system lays the wallpaper's hue on a base of its own and holds the brightness (a mid grey wallpaper
/// and a blue one gave the same grey, give or take the blue): measured behind the blue one it is 31 to 37, behind the grey one 32. The look is held to a little more than that
/// (40), so that a wallpaper that colours Mica more still reads, and no more: a lighter Mica would lighten every red and green of a dark look for nothing.
pub const MICA_DARK_LIGHTEST: u8 = 0x28;
/// The darkest that Mica is behind a LIGHT look, as a grey level of 255: measured 242 to 249 behind the same two wallpapers, held to 230.
pub const MICA_LIGHT_DARKEST: u8 = 0xe6;

/// The two ends of the grey that Mica can be behind a look that is dark or light, as grey levels: the window's ground is nobody's colour but the system's, so the words of a Classic
/// look are read on both ends of it (and on the cards laid over them), and not on a ground of the look's own.
pub fn mica_bounds(dark: bool) -> [u8; 2] {
    if dark { [0, MICA_DARK_LIGHTEST] } else { [MICA_LIGHT_DARKEST, 255] }
}

/// What Mica is, as a grey level of 255, behind a dark look or a light one when nothing colours it: the system's own bases, #202020 and #f3f3f3. A picture of the window draws this
/// (the real window shows what the system makes).
pub fn mica_typical(dark: bool) -> u8 {
    if dark { 0x20 } else { 0xf3 }
}

/// The alpha of the tint for a look, on this platform.
pub fn tint_alpha(dark: bool) -> f32 {
    tint_alpha_on(Platform::here(), dark)
}

/// The alpha of the tint for a look, on a platform.
pub fn tint_alpha_on(platform: Platform, dark: bool) -> f32 {
    match (platform, dark) {
        (Platform::Mac, true) => TINT_DARK,
        (Platform::Mac, false) => TINT_LIGHT,
        (Platform::Windows, true) => WIN_TINT_DARK,
        (Platform::Windows, false) => WIN_TINT_LIGHT,
    }
}

/// A desktop colour with the glass's tint laid over it (`tint` is red, green, blue and alpha, as `Theme::tint` is): what the window's glass is, as a
/// flat colour. The real glass blurs the desktop first; over a flat colour there is nothing to blur.
#[cfg(any(test, feature = "offscreen"))]
pub fn tinted(desktop: [u8; 3], tint: [f32; 4]) -> [u8; 3] {
    let alpha = tint[3].clamp(0.0, 1.0);
    let lay = |back: u8, own: f32| (f32::from(back) * (1.0 - alpha) + own.clamp(0.0, 1.0) * 255.0 * alpha).round().clamp(0.0, 255.0) as u8;
    [lay(desktop[0], tint[0]), lay(desktop[1], tint[1]), lay(desktop[2], tint[2])]
}

/// The tint that a picture of a window lays over its backdrop: the window's own while it is Glass, none while it is not.
#[cfg(any(test, feature = "offscreen"))]
pub fn picture_tint_of(theme: &crate::theme::Theme) -> Option<[f32; 4]> {
    theme.glass.then_some(theme.tint)
}

/// The tint of the window that the script is drawing pictures of (the offscreen build keeps the last one a window wore: a script drives one).
#[cfg(feature = "offscreen")]
static PICTURE_TINT: std::sync::Mutex<Option<[f32; 4]>> = std::sync::Mutex::new(None);

/// A window put this theme on: pictures of it are laid over a backdrop that has its tint (`picture_tint`).
#[cfg(feature = "offscreen")]
pub fn note_window(theme: &crate::theme::Theme) {
    *PICTURE_TINT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = picture_tint_of(theme);
}

/// The tint that the picture of the window now drawn is laid over, when it is Glass.
#[cfg(feature = "offscreen")]
pub fn picture_tint() -> Option<[f32; 4]> {
    *PICTURE_TINT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// How see-through the glass is. Calm is the one that ships. Clear is every alpha one step lower (`CLEAR_STEP`): it is drawn into pictures
/// for the owner to look at beside the calm one (`CURSIO_GLASS_STRENGTH=clear` in the offscreen build, nothing else reads it) and is not a
/// setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Strength {
    #[default]
    Calm,
    Clear,
}

/// The alpha of every surface of the Glass, for one look and one strength.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alphas {
    /// A pane's card, the strip at the top and the window's ground.
    pub pane: f32,
    /// The sidebar.
    pub side: f32,
    /// A panel beside the panes, and every raised tone.
    pub panel: f32,
    /// A well: the sunken tone.
    pub well: f32,
}

impl Strength {
    /// The alphas of this strength on a dark look or a light one, on this platform: what the tests of the look read, which is the Mac's on every system.
    #[cfg(test)]
    pub fn alphas(self, dark: bool) -> Alphas {
        self.alphas_on(Platform::here(), dark)
    }

    /// The alphas of this strength on a dark look or a light one, on a platform.
    pub fn alphas_on(self, platform: Platform, dark: bool) -> Alphas {
        let (pane, side, panel, well) = match (platform, dark) {
            (Platform::Mac, true) => (GLASS_DARK, SIDE_DARK, PANEL_DARK, WELL_DARK),
            (Platform::Mac, false) => (GLASS_LIGHT, SIDE_LIGHT, PANEL_LIGHT, WELL_LIGHT),
            (Platform::Windows, true) => (WIN_PANE_DARK, WIN_SIDE_DARK, WIN_PANEL_DARK, WIN_WELL_DARK),
            (Platform::Windows, false) => (WIN_PANE_LIGHT, WIN_SIDE_LIGHT, WIN_PANEL_LIGHT, WIN_WELL_LIGHT),
        };
        let less = match self {
            Strength::Calm => 0.0,
            Strength::Clear => CLEAR_STEP,
        };
        Alphas { pane: pane - less, side: side - less, panel: panel - less, well: well - less }
    }
}

/// The strength this run wears: Calm, everywhere but in the offscreen build, where `CURSIO_GLASS_STRENGTH=clear` draws the clear glass for the
/// owner's pictures. It is read once.
pub fn strength() -> Strength {
    if cfg!(feature = "offscreen") {
        static STRENGTH: std::sync::OnceLock<Strength> = std::sync::OnceLock::new();
        return *STRENGTH.get_or_init(|| match std::env::var("CURSIO_GLASS_STRENGTH").as_deref() {
            Ok("clear") => Strength::Clear,
            _ => Strength::Calm,
        });
    }
    Strength::Calm
}

#[cfg(test)]
mod windows_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alphas_of_the_pane_are_the_ones_the_glass_has_always_had() {
        assert_eq!(GLASS_DARK, 0.84);
        assert_eq!(GLASS_LIGHT, 0.72);
    }

    #[test]
    fn the_calm_glass_keeps_the_pane_the_most_of_itself_and_the_clear_one_is_one_step_under_it_everywhere() {
        for dark in [true, false] {
            let calm = Strength::Calm.alphas(dark);
            let clear = Strength::Clear.alphas(dark);
            // The panes hold the most of their colour (the words are on them), then the panels, then the sidebar, and a well is the least.
            assert!(calm.pane > calm.panel && calm.panel > calm.side && calm.side > calm.well, "{calm:?}");
            for (name, calm, clear) in
                [("pane", calm.pane, clear.pane), ("side", calm.side, clear.side), ("panel", calm.panel, clear.panel), ("well", calm.well, clear.well)]
            {
                assert!((calm - clear - CLEAR_STEP).abs() < 1e-6, "{name}: clear is one step under calm ({calm} and {clear})");
                assert!(clear > 0.3, "{name}: no surface is all but gone ({clear})");
            }
        }
    }

    #[test]
    fn the_tint_is_one_number_for_each_look_and_is_laid_over_a_desktop_as_a_part_of_itself() {
        assert_eq!((TINT_DARK, TINT_LIGHT), (0.34, 0.26), "what the first Glass had");
        assert_eq!((tint_alpha(true), tint_alpha(false)), (TINT_DARK, TINT_LIGHT));
        // No tint is the desktop, all of it is the tint, and a third of it is a third of the way.
        assert_eq!(tinted([10, 200, 90], [0.0, 0.0, 0.0, 0.0]), [10, 200, 90]);
        assert_eq!(tinted([10, 200, 90], [1.0, 0.0, 0.5, 1.0]), [255, 0, 128]);
        assert_eq!(tinted([255, 255, 255], [0.0, 0.0, 0.0, 0.34]), [168, 168, 168], "a dark tint over a white desktop");
        assert_eq!(tinted([0, 0, 0], [1.0, 1.0, 1.0, 0.26]), [66, 66, 66], "a light tint over a black desktop");
        // A tint that is out of range is held to it.
        assert_eq!(tinted([100, 100, 100], [2.0, -1.0, 0.5, 7.0]), [255, 0, 128]);
        assert_eq!(tinted([100, 100, 100], [1.0, 1.0, 1.0, -3.0]), [100, 100, 100]);
    }

    #[test]
    fn a_picture_is_laid_over_a_tint_only_for_a_window_that_is_glass() {
        for scheme in crate::theme::schemes::all() {
            let plain = crate::theme::Theme::from_scheme(scheme);
            assert_eq!(picture_tint_of(&plain), None, "{}: Classic lays nothing", scheme.name);
            let glass = plain.glassy();
            assert_eq!(picture_tint_of(&glass), Some(glass.tint), "{}: Glass lays its own tint", scheme.name);
            let dark = scheme.family == crate::theme::Appearance::Dark;
            assert_eq!(glass.tint[3], tint_alpha(dark), "{}: and its strength is the table's", scheme.name);
        }
    }

    #[test]
    fn nothing_but_calm_ships() {
        // The release build, and a test that sets no variable, wear the calm glass.
        assert_eq!(Strength::default(), Strength::Calm);
        assert_eq!(strength(), Strength::Calm);
    }
}
