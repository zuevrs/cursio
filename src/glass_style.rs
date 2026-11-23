//! The numbers of the Glass interface style, in one place (`interface_style = "glass"`, build119). Classic is today's look and has no
//! numbers here: it is every other file of the window with `Theme::glass` off, and a picture of it does not move when a number below does.
//! Glass is `Theme::glassy`, which reads this file and nothing else for how see-through a surface is, so a person who wants the glass
//! calmer or clearer turns one number here and every surface follows (the study `build119_rex_p3b_two_interface_styles` lists
//! the surfaces and the number each reads).
//!
//! Every number is the share of a surface's OWN colour that is kept: 0.82 is 82 per cent of the pane's colour over 18 per cent of what lies
//! behind the window. The words, the rings and the lines on each surface are held to the worst desktop there could be behind it (white behind
//! a dark look, black behind a light one), as far as is needed and no further, by `Theme::glassy`.
//!
//! The numbers up to `CLEAR_STEP` and the tint are a Mac's. A Windows window has its own table below them (`WIN_*`, `Platform::Windows`), because what lies behind it is not the same: the
//! blur of the system's acrylic, tinted by the system under the window's cards (`backdrop`), and a stack of see-through layers that GPUI adds up rather than lays over each other. The one
//! look is made from either table (`Strength::alphas_on`), and in both the words are held to the worst desktop.

/// How much of a pane's card is its own colour, and how much of the window behind shows through it, on a DARK look, on the glass that has no tint of the system's over its blur (a Mac before macOS 26, `CURSIO_GLASS=vibrancy`, and
/// every test and picture; `GLASS_DARK_TINTED` is macOS 26's): 82 per cent. The first Glass
/// (`translucent window`) had 84 here and 74 for the sidebar. fix414 (his point, the glass of Zeron and of Rex: more of the desktop in a dark window)
/// asked for 74 and for 62, and the pins of the words stopped each number where it is: the sidebar at 68 (`SIDE_DARK`) and the pane at 82. A pane
/// of 74 reads the words of the picked tab's pill (`theme::tests::picked_pairs`, the pill over the card on a white desktop) at 3.8 to 1 in Nord and in Everforest
/// Dark, and under 4.5 in eleven more looks, and the words are white already, so no colour of them can mend it; 82 is the least that every look of the catalogue reads
/// that pill on. The words are held to the worst desktop at whatever number is here (`Theme::glassy`: white behind a dark look, with no tint). A light look kept every
/// number. The strip at the top and the window's own ground take the sidebar's number and the pane's card is laid over it (`Theme::card_on_ground`), so that the two
/// together keep this one.
pub const GLASS_DARK: f32 = 0.82;
/// The same on a LIGHT look: 72 per cent. A light card is more see-through than a dark one because the desktop can only be darker than
/// white paper by so much, while behind a dark card it can be white.
pub const GLASS_LIGHT: f32 = 0.72;

/// The sidebar (the vertical list of tabs) is a panel of its own on the Glass: the quietest surface of the window, so it keeps the least of
/// its colour, on a dark look 68 per cent (47 on the glass that the system tints itself, `SIDE_DARK_TINTED`; the rest of this is the glass that has no such tint). It was 74 before fix414, which asked for 62. Over a white desktop a sidebar that keeps 62 is so light in Nord and in
/// Everforest Dark that even PURE WHITE words read 4.0 to 1 on it (4.8 at 68), under the 4.5 that words are asked and the 4.6 of the quiet words; and where white never
/// reads, `Theme::glassy` takes the words the other way, to the dark end, which is read 1.3 to 1 over a black desktop. No colour of words mends that, only this number can,
/// and 68 is the least on a step of two points that every look of the catalogue reads on. The window's ground is this number too: the cards lie on it.
pub const SIDE_DARK: f32 = 0.68;
/// The sidebar on a light look: 62 per cent.
pub const SIDE_LIGHT: f32 = 0.62;

/// The pane of a DARK look on the glass that the system tints itself (`Platform::MacTinted`: the `NSGlassEffectView` of macOS 26 and later, which lays the window's tint over the blur), 62 per cent where
/// `GLASS_DARK` keeps 82. With `SIDE_DARK_TINTED` it is the one pair of the table that a Mac chooses by whether that tint is there (build298, his words of 2026-11-14 that Rex's glass shows more of the desktop: 35 per cent in
/// the chrome and 25 in a pane, which is Rex's 35 and 24.5). The hold used to read the words on a bare white desktop under every dark look, a desktop that this glass never shows (the tint lies over it), and
/// so held the pane at 82 and the sidebar at 68; where the tint is laid it reads the desktop under it (`Theme::held_desktop`) and these two numbers are what that leaves room for. A Mac before macOS 26 has no tint over its
/// blur, the same pane would read under 7 to 1 there, and it keeps the first pair. The wells and a light look are the same on both, and the panels have a number of their own here (`PANEL_DARK_TINTED`, b1598). Since build323 (his A937a: Rex's list is 48 50 52 and its pane 49 51 54, ours was
/// 40 and 35) this is no longer what a pane is PAINTED at: `Theme::card_on_ground` paints nothing for a dark look here, so the pane is one tone with the list. It is still the number `Theme::card` holds, and the pill of
/// the picked tab (the bar's card over the desktop) is read at it with the same hold as before.
pub const GLASS_DARK_TINTED: f32 = 0.62;
/// The sidebar of a DARK look on the glass that the system tints itself: 47 per cent where `SIDE_DARK` keeps 68. The window's ground is this number too, the cards lie on it (see `GLASS_DARK_TINTED`). It was asked for at 45
/// (build298: 36 per cent of the desktop in the chrome) and the words stop it at 47, as they stopped fix414's at 68: on the calm glass over a white desktop, under the tint, white words read 4.46 to 1 on a sidebar of 45 in Nord and in
/// Everforest Dark (no colour of words is lighter than white) and the quiet words of Slate 4.59, under the 4.5 and the 4.6 that are asked, and 47 is the least on a step of one point that every look of the catalogue reads on.
/// At 47 the chrome shows 35.0 per cent of the desktop, which is Rex's own 35.
pub const SIDE_DARK_TINTED: f32 = 0.47;

/// The panels beside the panes (Sessions at the left, Files and Changes at the right) and everything that is a raised tone on the Glass: a
/// step more of itself than the sidebar and a step less than a pane, on a dark look 80 per cent (60 on the glass that the system tints itself, `PANEL_DARK_TINTED`).
pub const PANEL_DARK: f32 = 0.80;
/// The panels of a DARK look on the glass that the system tints itself: 60 per cent, two points under that glass's pane (`GLASS_DARK_TINTED`, 62), as the Mac's own panel (80) stands two under its pane (82). Build298 moved the pane
/// and the sidebar of that glass down (82 to 62, 68 to 47) and left the panel at 80, so there it was the one surface of the window that did not follow: over the window's ground (the sidebar's 47) it hid 89 per cent of the
/// desktop, a slab beside a pane that is painted with nothing (`Theme::card_on_ground`) and hides 47; at 60 it hides 79 (b1598). It is read with the same hold as before, at a number that is the pane's own less two.
pub const PANEL_DARK_TINTED: f32 = 0.60;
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

/// How much more of the desktop the clear glass lets through than the calm one, on every surface: one step of 8 per cent. The one surface that takes less is the sidebar of a dark look on a Mac
/// (`CLEAR_SIDE_DARK`).
pub const CLEAR_STEP: f32 = 0.08;

/// The sidebar of a DARK look at the clear glass on a Mac: 67 per cent, one point under the calm one (`SIDE_DARK`, 68) and not a whole step (`CLEAR_STEP`), which would take it to 60. Over a white desktop the lightest of
/// the dark looks (Nord, Everforest Dark) read white words on a sidebar that keeps 67 of its colour and do not on one that keeps 66, so this is the clearest sidebar that no look of the catalogue reads under its number
/// (`theme::glass_contrast_tests`: at 60 twelve dark looks read under it, 102 pairs; at 66, two looks, 10 pairs; at 67, none; the 4.5 to 1 asked of words is the rule and it is not loosened). The pane, the panel and
/// the well of the clear glass keep the plain step, and they read at it.
pub const CLEAR_SIDE_DARK: f32 = 0.67;

/// How much of the look's own colour the system's glass behind the whole window is tinted with, on a DARK look: 34 per cent. This is the ONE
/// place that says it (build119, t4): `Theme::tint` (the window's own glass, and the miniature in the settings, which lays the same tint over a
/// backdrop of its own), `macos::family_tint` (the glass of the rail's panels) and the pictures of the offscreen build (`harness::over_glass` lays it
/// over the backdrop before it lays the window) all read these two numbers, so the strength of the tint is changed in one line and every one of them
/// follows. The words of the window are held to the worst desktop there could be (white behind a dark look, black behind a light one), and on a Mac whose glass the system tints itself (macOS 26,
/// `Platform::MacTinted`) a DARK look's is read under this tint, because that is what the screen shows there (`Theme::held_desktop`); a light look's is read bare, where the tint can only make
/// the words read better, and so is every dark look on the blur that has no tint of the system's (`NSVisualEffectView`: `CURSIO_GLASS=vibrancy`, and every Mac before macOS 26).
pub const TINT_DARK: f32 = 0.34;
/// The same on a LIGHT look: 26 per cent.
pub const TINT_LIGHT: f32 = 0.26;

/// The alpha of the white at the very top edge of a window of the Glass, on a DARK look: 10 per cent (fix414, his point, the glass of Zeron and of Rex: a pane of glass catches light
/// on its edge, and without it the ground, the list and the cards are one flat tone up to the window's top). It falls in a straight line to nothing at `RIM_DARK_REACH`.
pub const RIM_DARK_EDGE: f32 = 0.10;
/// How far under the window's top edge the light of a DARK look reaches: a band of 3 points.
pub const RIM_DARK_REACH: f32 = 3.0;
/// The alpha of the white of a LIGHT look's rim: 15 per cent, the same all down it. A light window has nothing lighter than white to make a band of, and a band of white laid on paper
/// reads as a haze and not as an edge that is lit, so a light look has one line only.
pub const RIM_LIGHT_EDGE: f32 = 0.15;
/// How high the line of a LIGHT look's rim is: 1 point.
pub const RIM_LIGHT_REACH: f32 = 1.0;

/// The light over the very top edge of a window of the Glass: white, `edge` strong at the top, and `reach` points deep. A dark look's rim is a band that fades to nothing at `reach`
/// (`fades`), a light look's is one line that is the same all down its height. It is only the numbers; `Theme::window_rim` says where there is one (the Glass of a Mac and nowhere
/// else) and the window paints it (`Workspace::window_rim`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    /// The alpha of the white at the very edge.
    pub edge: f32,
    /// How many points under the window's top edge the light reaches.
    pub reach: f32,
    /// Whether the alpha falls from `edge` to nothing at `reach`, or stays `edge` all the way down.
    pub fades: bool,
}

impl Rim {
    /// The rim of a dark look or of a light one.
    pub const fn of(dark: bool) -> Rim {
        if dark {
            Rim { edge: RIM_DARK_EDGE, reach: RIM_DARK_REACH, fades: true }
        } else {
            Rim { edge: RIM_LIGHT_EDGE, reach: RIM_LIGHT_REACH, fades: false }
        }
    }

    /// The alpha of the white `depth` points under the top edge: `edge` at the edge itself, and none from `reach` on (and none above the edge). The window paints a gradient
    /// between the two `ends`, and this is what the gradient comes to at a depth: the tests read the rim here, at the edge and at the foot of the band.
    #[cfg(test)]
    pub fn alpha_at(self, depth: f32) -> f32 {
        if !(0.0..self.reach).contains(&depth) {
            return 0.0;
        }
        if self.fades { self.edge * (1.0 - depth / self.reach) } else { self.edge }
    }

    /// The colour of the light `depth` points under the top edge: white, with `alpha_at` for its alpha (red, green, blue, alpha, as `Theme::tint` has them).
    #[cfg(test)]
    pub fn colour_at(self, depth: f32) -> [f32; 4] {
        [1.0, 1.0, 1.0, self.alpha_at(depth)]
    }

    /// The alpha at the two ends of the band, the top of it and its foot, which are the two stops of the gradient the window paints: a band that fades ends in nothing, a line does not.
    pub fn ends(self) -> [f32; 2] {
        [self.edge, if self.fades { 0.0 } else { self.edge }]
    }
}

/// Where the glass is worn. The Glass is one look on three different things: the blur behind a Mac's window that has no tint of the system's over it, the glass of macOS 26 that the system tints itself, and the blur
/// of the system's acrylic behind a Windows one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// A Mac whose window glass is a blur and nothing laid over it by the system: a Mac before macOS 26 (`NSVisualEffectView`), `CURSIO_GLASS=vibrancy`, and every test and picture. The window lays its own tint under
    /// its cards, and the words are held to a desktop with none of it.
    Mac,
    /// A Mac whose window glass the system tints itself: the `NSGlassEffectView` of macOS 26 and later lays the window's tint over the blur. The hold counts that tint (`counts_the_tint`), and a dark look takes
    /// the pair of the table that it leaves room for (`GLASS_DARK_TINTED`, `SIDE_DARK_TINTED`).
    MacTinted,
    Windows,
}

impl Platform {
    /// The platform of this run: Windows in the program on Windows, a Mac with the glass of macOS 26 in the program on one (`macos::liquid_glass`, asked once), the other Mac's everywhere else. A test, and
    /// the offscreen build, which draws no blur, are the older Mac's on every system (a Windows machine that runs the tests of the look reads the numbers that the Mac's own read, and a Mac of macOS 26 reads the
    /// same pictures as one of macOS 15), and what is Windows' or the tinted glass's is read through the `_on` forms below, which take the platform as an argument.
    pub fn here() -> Platform {
        if cfg!(all(windows, not(test))) {
            Platform::Windows
        } else if system_tints_the_glass() {
            Platform::MacTinted
        } else {
            Platform::Mac
        }
    }

    /// Whether the system lays the window's tint over the blur itself, so that the hold reads the words on the desktop under that tint (`Theme::held_desktop`). Only the glass of macOS 26 does: a Mac before it
    /// and Windows draw the blur and nothing over it, and there the tint is under the cards and the words are held to the bare desktop.
    pub const fn counts_the_tint(self) -> bool {
        matches!(self, Platform::MacTinted)
    }
}

/// Whether the window of this run is on glass that the system tints itself: the real app on a Mac that has `NSGlassEffectView` (macOS 26 and later) and has not been asked for the older blur. Asked once.
#[cfg(all(target_os = "macos", not(test), not(feature = "offscreen")))]
fn system_tints_the_glass() -> bool {
    static TINTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TINTED.get_or_init(crate::macos::liquid_glass)
}

/// No system but the real app on a Mac of macOS 26 tints its glass itself: a picture of the offscreen build and a test never ask the system, so that they read the same on every machine.
#[cfg(not(all(target_os = "macos", not(test), not(feature = "offscreen"))))]
fn system_tints_the_glass() -> bool {
    false
}

/// How much of the look's own colour the blur of Windows is tinted with, on a DARK look: 34 per cent, the Mac's. The system's acrylic lays it (a bright one lays more than a dark one: over a
/// mid grey desktop 34 per cent of a near black reads 85 of 255 where the Mac's glass reads 88).
pub const WIN_TINT_DARK: f32 = 0.34;
/// The same on a LIGHT look: 20 per cent where the Mac's is 26. The acrylic of Windows is darker than the desktop it blurs and white laid on it lifts more than white on a Mac's glass, so
/// 20 per cent reads 161 of 255 over a mid grey desktop, which is what the Mac's 26 per cent reads (161).
pub const WIN_TINT_LIGHT: f32 = 0.20;

/// A pane's card on Windows, on a DARK look: 84 per cent. It was the Mac's too until fix414 took two points off the Mac's dark pane and six off its sidebar:
/// the acrylic of Windows is the system's own blur and its numbers were not asked to follow. Since build324 (his A937a, «и на виндоус наверное тоже») it is, as `GLASS_DARK_TINTED` is on
/// macOS 26 since build323, no longer what a dark pane is PAINTED at: the card lies on the window's ground and paints nothing there (`Theme::card_on_ground`), so the pane is one tone with
/// the list, and 84 stays the number `Theme::card` holds, which the words and the pill of the picked tab (`theme::tests::picked_pairs`) are read at.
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
        (Platform::Mac | Platform::MacTinted, true) => TINT_DARK,
        (Platform::Mac | Platform::MacTinted, false) => TINT_LIGHT,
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

/// How see-through the glass is. Calm is the one that ships. Clear is every alpha one step lower (`CLEAR_STEP`, but the sidebar of a dark look on a Mac, `CLEAR_SIDE_DARK`): it is drawn into pictures
/// for the owner to look at beside the calm one (`CURSIO_GLASS_STRENGTH=clear` in the offscreen build, nothing else reads it) and is not a
/// setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Strength {
    #[default]
    Calm,
    Clear,
    /// The glass at the amount a person set (`glass_amount`, `Strength::moved`): this many fourths of the way to the clear glass (`AMOUNT_STEPS` of them), and the same number of fourths the
    /// other way for a number under nothing, where the glass is the more solid. Never `0`: that is the strength it was moved from.
    Steps(i8),
}

/// How many steps the amount of the glass has in each direction (`glass_amount`): the last one up is the clear glass (`Strength::Clear`), and the last one down is as far under the calm one
/// as that is over it.
pub const AMOUNT_STEPS: i32 = crate::config::GlassAmount::MOST;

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
    /// This strength at the amount a person set (`glass_amount`, from `-AMOUNT_STEPS` to `AMOUNT_STEPS`): nothing moves it, and `0` is this strength as it is, so that a file that says
    /// nothing keeps the glass bit for bit. A step up lets more of the desktop through, as far as the clear glass at the last one, and a step down lets less.
    pub fn moved(self, steps: i32) -> Strength {
        match steps.clamp(-AMOUNT_STEPS, AMOUNT_STEPS) {
            0 => self,
            AMOUNT_STEPS => Strength::Clear,
            steps => Strength::Steps(steps as i8),
        }
    }

    /// The alphas of this strength on a dark look or a light one, on this platform: what the tests of the look read, which is the Mac's on every system.
    #[cfg(test)]
    pub fn alphas(self, dark: bool) -> Alphas {
        self.alphas_on(Platform::here(), dark)
    }

    /// The alphas of this strength on a dark look or a light one, on a platform.
    pub fn alphas_on(self, platform: Platform, dark: bool) -> Alphas {
        let (pane, side, panel, well) = match (platform, dark) {
            (Platform::Mac, true) => (GLASS_DARK, SIDE_DARK, PANEL_DARK, WELL_DARK),
            // The tinted glass is the Mac's table with ONE pair replaced, the dark pane and sidebar that the tint leaves room for (the panel, the well and a light look are not asked to move).
            (Platform::MacTinted, true) => (GLASS_DARK_TINTED, SIDE_DARK_TINTED, PANEL_DARK_TINTED, WELL_DARK),
            (Platform::Mac | Platform::MacTinted, false) => (GLASS_LIGHT, SIDE_LIGHT, PANEL_LIGHT, WELL_LIGHT),
            (Platform::Windows, true) => (WIN_PANE_DARK, WIN_SIDE_DARK, WIN_PANEL_DARK, WIN_WELL_DARK),
            (Platform::Windows, false) => (WIN_PANE_LIGHT, WIN_SIDE_LIGHT, WIN_PANEL_LIGHT, WIN_WELL_LIGHT),
        };
        let less = match self {
            Strength::Calm => 0.0,
            Strength::Clear => CLEAR_STEP,
            Strength::Steps(steps) => CLEAR_STEP * f32::from(steps) / AMOUNT_STEPS as f32,
        };
        let side = match (self, platform, dark) {
            // The sidebar of a dark look is the surface the lightest looks stop reading on, so its clear glass is the number that still reads, not a whole step (`CLEAR_SIDE_DARK`).
            (Strength::Clear, Platform::Mac, true) => CLEAR_SIDE_DARK,
            // A step up goes the same fraction of that shorter way; a step down is the plain step, for it only makes the sidebar the more solid.
            (Strength::Steps(steps), Platform::Mac, true) if steps > 0 => side - (SIDE_DARK - CLEAR_SIDE_DARK) * f32::from(steps) / AMOUNT_STEPS as f32,
            _ => side - less,
        };
        Alphas { pane: pane - less, side, panel: panel - less, well: well - less }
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
    fn the_alphas_of_the_pane_are_the_ones_that_were_chosen() {
        // A dark look since fix414, on the glass with no tint of the system's over its blur (a Mac before macOS 26, and every test): the pane 82 and the sidebar 68, where they were 84 and 74, and the panel
        // and the well kept their 80 and 60. 74 and 62 were asked for, and the pins of the words stop them where they are (the sidebar: `glass_contrast_tests`; the pane: the pill of the picked tab,
        // `theme::tests`). A light look is what it always was. These four are the older Mac's and did not move with build298, which gave the glass of macOS 26 a pair of its own (the next block).
        assert_eq!((GLASS_DARK, SIDE_DARK, PANEL_DARK, WELL_DARK), (0.82, 0.68, 0.80, 0.60));
        assert_eq!((GLASS_LIGHT, SIDE_LIGHT, PANEL_LIGHT, WELL_LIGHT), (0.72, 0.62, 0.68, 0.50));
        // build298 (his A865, the glass of Rex): where the system lays the window's tint over the blur (macOS 26) the hold counts it, and a dark look's pane is 62 and its sidebar 47 (asked for at 45; the words stop it, `SIDE_DARK_TINTED`). Of the desktop that
        // shows through the whole window that is 25 per cent in a pane and 35 in the chrome, Rex's 24.5 and 35 within a point. The well and a light look are the same on both sides of the line; the panel is not (`PANEL_DARK_TINTED`, b1598).
        assert_eq!((GLASS_DARK_TINTED, SIDE_DARK_TINTED), (0.62, 0.47));
        let tinted = Strength::Calm.alphas_on(Platform::MacTinted, true);
        assert_eq!(Strength::Calm.alphas_on(Platform::MacTinted, false), Strength::Calm.alphas_on(Platform::Mac, false), "a light look is the same on both sides of the line");
        let shows = |kept: f32| (1.0 - kept) * (1.0 - TINT_DARK);
        assert!((shows(tinted.pane) - 0.245).abs() < 0.01 && (shows(tinted.side) - 0.35).abs() < 0.01, "what shows through the pane and the chrome: {} and {}", shows(tinted.pane), shows(tinted.side));
        // The clear glass of a dark look on a Mac is the calm one a step under on the pane, the panel and the well, and the sidebar one point under (`CLEAR_SIDE_DARK`): a whole step would
        // take twelve dark looks under the 4.5 to 1 of their words over a white desktop. A light look's, and Windows', are the plain step.
        assert_eq!(CLEAR_SIDE_DARK, 0.67);
        let clear = Strength::Clear.alphas_on(Platform::Mac, true);
        assert!((clear.pane - 0.74).abs() < 1e-6 && (clear.side - 0.67).abs() < 1e-6 && (clear.panel - 0.72).abs() < 1e-6 && (clear.well - 0.52).abs() < 1e-6, "{clear:?}");
        let windows = Strength::Clear.alphas_on(Platform::Windows, true);
        assert!((windows.side - (WIN_SIDE_DARK - CLEAR_STEP)).abs() < 1e-6, "Windows keeps the plain step on its sidebar: {windows:?}");
    }

    #[test]
    fn the_calm_glass_keeps_the_pane_the_most_of_itself_and_the_clear_one_is_one_step_under_it_but_on_the_sidebar_of_a_dark_look() {
        for dark in [true, false] {
            let calm = Strength::Calm.alphas(dark);
            let clear = Strength::Clear.alphas(dark);
            // The panes hold the most of their colour (the words are on them), then the panels, then the sidebar, and a well is the least.
            assert!(calm.pane > calm.panel && calm.panel > calm.side && calm.side > calm.well, "{calm:?}");
            for (name, calm, clear) in
                [("pane", calm.pane, clear.pane), ("side", calm.side, clear.side), ("panel", calm.panel, clear.panel), ("well", calm.well, clear.well)]
            {
                // One step under the calm glass on every surface but one: the sidebar of a dark look, where the clear glass is the point that the lightest looks still read on (`CLEAR_SIDE_DARK`).
                let step = if dark && name == "side" { SIDE_DARK - CLEAR_SIDE_DARK } else { CLEAR_STEP };
                assert!((calm - clear - step).abs() < 1e-6, "{name}: clear is {step} under calm ({calm} and {clear})");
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

    /// The light over the window's top edge (fix414): a dark look has a band of white that is 10 per cent at the very edge and nothing at 3 points, a light look has one line of white
    /// at 15 per cent that is 1 point high. The colour at 0 and at 3 points is what the window's gradient comes to at its first row and below the band.
    #[test]
    fn the_rim_of_a_dark_look_is_a_band_of_three_points_from_ten_per_cent_to_nothing_and_a_light_look_has_one_line_of_fifteen() {
        let dark = Rim::of(true);
        assert_eq!((dark.edge, dark.reach, dark.fades), (0.10, 3.0, true));
        assert_eq!(dark.colour_at(0.0), [1.0, 1.0, 1.0, 0.10], "white at 10 per cent at the very edge");
        assert!((dark.colour_at(1.5)[3] - 0.05).abs() < 1e-6, "half as much half way down the band");
        assert_eq!(dark.colour_at(3.0), [1.0, 1.0, 1.0, 0.0], "and nothing at 3 points");
        assert_eq!(dark.colour_at(-1.0)[3], 0.0, "and nothing over the edge");
        assert_eq!(dark.ends(), [0.10, 0.0], "the band's gradient goes from 10 per cent to nothing");

        let light = Rim::of(false);
        assert_eq!((light.edge, light.reach, light.fades), (0.15, 1.0, false));
        assert_eq!(light.colour_at(0.0), [1.0, 1.0, 1.0, 0.15], "white at 15 per cent at the very edge");
        assert_eq!(light.colour_at(0.9)[3], 0.15, "the line is the same all down its one point");
        assert_eq!(light.colour_at(3.0), [1.0, 1.0, 1.0, 0.0], "and there is nothing at 3 points");
        assert_eq!(light.ends(), [0.15, 0.15], "the line does not fade");
    }

    /// Only the glass of macOS 26 has its tint counted by the hold, and only the real app on such a Mac is that platform: a test and the offscreen build never ask the system, so a picture and a pin read the
    /// same on every machine. The tint is the same number on both Macs (the system lays it on one, the window's own lies under its cards on the other).
    #[test]
    fn the_hold_counts_the_tint_only_where_the_system_lays_it_and_a_test_is_never_there() {
        assert_eq!([Platform::Mac, Platform::MacTinted, Platform::Windows].map(Platform::counts_the_tint), [false, true, false]);
        assert_eq!(Platform::here(), Platform::Mac);
        assert!(!Platform::here().counts_the_tint());
        for dark in [true, false] {
            assert_eq!(tint_alpha_on(Platform::MacTinted, dark), tint_alpha_on(Platform::Mac, dark), "dark {dark}");
        }
    }

    #[test]
    fn nothing_but_calm_ships() {
        // The release build, and a test that sets no variable, wear the calm glass.
        assert_eq!(Strength::default(), Strength::Calm);
        assert_eq!(strength(), Strength::Calm);
    }
}
