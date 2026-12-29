//! Colours: one set for the window chrome and one for the terminal text. There are named looks of them (`schemes`),
//! each of a light or a dark family: `Appearance` says which family the window is in, and a `Scheme` which look.

// The built-in looks are in `theme/schemes.rs`. What the rest of the program calls `theme::schemes` is `theme/catalog.rs`:
// those, and after them the ones that were made of another terminal's colours (`custom`).
#[path = "theme/schemes.rs"]
mod builtin;
pub use builtin::{Appearance, Chrome, Scheme, TermPalette, contrast, luminance, mix, over, to_hsla};
#[cfg_attr(not(test), expect(unused_imports, reason = "keep theme::extended available to callers of the palette cache"))]
pub use builtin::extended;
use builtin::rgb_from_hex as c;
#[path = "theme/catalog.rs"]
pub mod schemes;
pub mod custom;
#[cfg(test)]
mod off_switch_tests;
#[cfg(test)]
mod extended_palette_tests;
// The new Glass: its fills, and what each is held to (`build119`, t2 and t5).
#[cfg(test)]
mod glass_surfaces_tests;
#[cfg(test)]
mod glass_contrast_tests;
// The one ground of the window, in Classic and in the Glass (`fix314`).
#[cfg(test)]
mod window_ground_tests;
// The look on Windows: the Glass on acrylic and the Classic look on Mica (`build213`).
#[cfg(test)]
mod windows_glass_tests;
// The `higher` step of the setting `text_contrast`: the words of a finished theme taken further from what is behind them (b2025).
mod text_contrast;
// The surfaces of the window in Cursio's own colours under the panes of a look, when the setting `tint_with_theme` is off (b3480).
mod neutral_chrome;
// The colours of a change for the setting `diff_colours`: a blue and an orange, or marks that read 7 to 1, in place of the green and the red of a look that is made.
mod diff_colours;
// What a light look makes of the inks that a dark look gets for free: a state that is a colour, the glyphs at rest, the fade of a pane that is not in front.
mod light_inks;
// A made-up name for a new look: the dice of the scheme editor's name field.
pub mod names;
// The weight that a label meant to be Medium is asked for: a Mac draws 500 in Regular, and the number that reaches the Medium face is the family's to tell.
mod weight;
pub use weight::{medium, medium_in, terminal as terminal_weight};

use alacritty_terminal::vte::ansi::Rgb;
// How much of a card is its own colour, and how much of the window behind shows through it, when the window is glass, is
// `GLASS_DARK` and `GLASS_LIGHT` of the Glass style's own table (`glass_style::Alphas` hands them to `glassy_with`): the desktop is meant to
// be seen faintly, and words are held to the worst desktop there could be. The tests of the glass read the two numbers themselves.
#[cfg(test)]
use crate::glass_style::{GLASS_DARK, GLASS_DARK_TINTED, GLASS_LIGHT};
use crate::backdrop::Backdrop;
use gpui_kit::{Hsla, black, hsla, rgb, rgba, transparent_black, white};

/// What a choice of the config file gives, in looks. The choice is a word and the engine's (`config::ThemeChoice`, `ThemePair`); the looks it
/// picks among are the window's, so the window says what a choice comes to and the file's own types do not know it.
pub trait SchemeOf {
    /// The look this asks for, when the system is in `system`.
    fn scheme(self, system: Appearance) -> &'static Scheme;
}

impl SchemeOf for crate::config::ThemeChoice {
    fn scheme(self, system: Appearance) -> &'static Scheme {
        use crate::config::ThemeChoice;
        match self {
            ThemeChoice::Auto => schemes::default_for(system),
            ThemeChoice::Light => schemes::default_for(Appearance::Light),
            ThemeChoice::Dark => schemes::default_for(Appearance::Dark),
            ThemeChoice::Scheme(id) => schemes::find(id).unwrap_or_else(|| schemes::default_for(system)),
        }
    }
}

impl SchemeOf for crate::config::ThemePair {
    /// What is worn while the system is in `system`: the side for it, which is Cursio's own look when it is not said or when the
    /// scheme it names is gone (an imported look whose file was taken away).
    fn scheme(self, system: Appearance) -> &'static Scheme {
        match system {
            Appearance::Light => self.light.scheme(system),
            Appearance::Dark => self.dark.scheme(system),
        }
    }
}

/// `SchemeOf::scheme`, with `auto` moving between the two looks of the pair (`theme_light`, `theme_dark`; Cursio's own for a side that is not said).
/// Any other choice is as it was: a named look is fixed, and the pair is not read.
pub trait SchemeIn {
    fn scheme_in(self, system: Appearance, pair: crate::config::ThemePair) -> &'static Scheme;
}

impl SchemeIn for crate::config::ThemeChoice {
    fn scheme_in(self, system: Appearance, pair: crate::config::ThemePair) -> &'static Scheme {
        match self {
            crate::config::ThemeChoice::Auto => pair.scheme(system),
            other => other.scheme(system),
        }
    }
}

/// Whether this build can wear the Glass look at all: on macOS, in the app, and in the pictures that the offscreen build draws of it (a picture
/// lays the window over a plain colour that stands for the desktop, `harness::over_backdrop`, so the see-through is seen there too); and on a Windows that blurs
/// what is behind a window (Windows 10 1809 on, `backdrop::glass_here`). Nothing else has a desktop to let through.
pub fn glass_supported() -> bool {
    cfg!(target_os = "macos") || crate::backdrop::glass_here()
}

/// Whether the window can lay the system's blur behind itself: the app, on macOS. A picture has no desktop to blur, so the offscreen build
/// wears the look (`glass_supported`) and asks the system for nothing.
pub const fn glass_blurs() -> bool {
    cfg!(all(target_os = "macos", not(feature = "offscreen")))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub appearance: Appearance,
    /// Which look of the family this is: the id of its `Scheme`.
    pub scheme: &'static str,
    /// Whether the desktop is meant to show through (`glassy`).
    pub glass: bool,
    /// What the system draws behind the window on Windows (`backdrop.rs`): the ground of the window is laid to show it (`caption::wrap`). Solid anywhere else, and wherever the
    /// system lets nothing be see-through.
    pub backdrop: Backdrop,
    /// What the strip at the top of the window (the title bar, with the tabs) is filled with: nothing, unless the window
    /// is glass, where it is as much a surface as a card.
    pub bar: Hsla,
    /// What the system's glass behind the whole window is tinted with, as red, green, blue and alpha.
    pub tint: [f32; 4],
    /// Whether the system lays that tint over the blur itself, as the glass of macOS 26 does (`glass_style::Platform::counts_the_tint`), so that the hold reads a dark look's words on the desktop under it
    /// (`held_desktop`). Set by `glassy_held`; false for a look that is not Glass and for the glass of every other system, where the words are held to the bare desktop.
    pub tint_counted: bool,

    // The tones of the Calm design (`design.rs` says how they are used): solid, one step apart. Raised is a pane, Ground the
    // window it lies on (the one that takes an alpha when the desktop shows through: `glassy`), Sunken a well in either.
    // What floats is `overlay`. Hover, selected and pressed are not fields: they are a tone taken towards `text`.
    pub ground: Hsla,
    pub raised: Hsla,
    pub sunken: Hsla,

    // Window chrome.
    pub card: Hsla,
    pub card_border: Hsla,
    /// Where the keyboard is: the text's own colour at the alpha that reads 3 : 1 on every surface a field lies on (`focus_of`);
    /// the accent is for what you can press (the calm rules of the design, rule 5). It is the ring of a field (`design::focus_ring`),
    /// the edge of the composer and what the library draws as the edge of an input that has the keyboard (`colors.ring`). It carries
    /// its alpha: it is drawn as it is, over what the field is on, never made more of itself.
    pub focus: Hsla,
    pub card_shadow: Hsla,
    pub text: Hsla,
    pub text_dim: Hsla,
    pub text_faint: Hsla,
    /// What the picture of an icon button of the window's own frame (the bar, the list of tabs, the head of a pane) is drawn in while nobody
    /// points at it (`controls::IconButton::chrome`; build128, b674, his A548: the frame carries a heap of icons, and Rex's looks calmer
    /// because its icons rest at 70 per cent of their ink and a hover brings the whole ink back). It is `text_dim` at `CHROME_REST_SHARE` of its
    /// alpha, and no fainter than `CHROME_REST_LEAST` to 1 on every ground a button of the frame stands on (`chrome_grounds`): a picture is a
    /// part of a control that carries meaning, which WCAG 1.4.11 asks 3 to 1 of (the faintest WORDS stay at 4.5, `FAINT_LEAST`), and a person who
    /// does not see well must still find the button. Pointed at, pressed or picked, the picture has the ink it has always had (`controls::ink`).
    /// Worked out in `inked` (and again by `glassy_with`) from the quiet words: it is not chosen.
    pub chrome_rest: Hsla,
    pub pill_active: Hsla,
    pub pill_active_border: Hsla,
    /// What is pointed at: the text's own ink at `HOVER_STEP` of an alpha, laid over whatever the thing stands on. It is `design::wash`
    /// said once for the places that read the theme's fields (a test holds the two to be one colour on every scheme).
    pub pill_hover: Hsla,
    pub chip: Hsla,
    pub accent: Hsla,
    /// What is written or drawn on something that is filled with the accent
    /// (or green, or red): white on the light theme's, dark on the dark
    /// theme's, whose colours are pale.
    pub on_fill: Hsla,
    pub danger: Hsla,
    /// How an agent stands, as a dot or a ring: bright, as the rail's are.
    pub waiting: Hsla,
    pub done: Hsla,
    /// The same two as words on a card: dark enough to be read.
    pub warn: Hsla,
    pub ok: Hsla,

    // Things that float above the panes: the palette, the search box, the
    // settings. They are not see-through: what is behind them is not read.
    pub overlay: Hsla,
    pub overlay_border: Hsla,
    /// The side of a card that lists its pages, a little apart from the rest.
    pub sidebar: Hsla,
    /// Dims the window behind the palette.
    pub scrim: Hsla,
    /// Every match of a search, and the one the search is on.
    pub find_match: Hsla,
    pub find_current: Hsla,

    pub term: TermPalette,

    /// The line round the pane that has the keyboard, when there are several: as clear on the terminal as the ring of a Thread that finished out of sight
    /// (`done`), so that the pane that gets the typing is not marked less than a pane that has finished (`pane_line`).
    pub pane_focus: Hsla,
    /// What the picked row of a list (the palette's) is filled with, and what is written on it: a deep colour and light
    /// words, where the accent itself is pale in a dark scheme.
    pub pick: Hsla,
    pub on_pick: Hsla,
    /// The colours a person can give a Project, in the order of `PROJECT_NAMES`: the small mark on its chip, the mark before its group in the list
    /// of tabs and the thin edge at the left of each of its tabs (`workspace/project_colour.rs`). Each is a hue of its own at one chroma and is
    /// worked out once for every theme (`inked`, as the quiet words are, and from the same surfaces): moved towards white or black only as far
    /// as it takes to read `PROJECT_LEAST` to 1 on every one of them, so a mark is seen on the chip, on the list, on a picked or pointed tab and on
    /// the menu that picks it, in a light look and in a dark one. They tell WHICH project, never how anything stands: a state has its own colours
    /// (`waiting`, `done`, `danger`) and is never drawn with one of these.
    pub project: [Hsla; PROJECT_COLOURS],
    /// The fills that only the Glass style has (`glassy`, `glass_style.rs`): see-through panels and wells, and the lines of the controls on them.
    /// All clear in every other look, which is why Classic does not move.
    pub glass_fills: GlassFills,
    /// The colours of a change when the setting `diff_colours` has chosen others than the green and the red of the look (`diff_colours.rs`): none in every look as it is made, so that
    /// `standard` is the theme as it always was. Read through `diff_add`, `diff_del` and `diff_wash`, never directly. They are held by a reference (`diff_colours::kept`): a theme is copied
    /// into every row that a list draws, and the colours themselves are five times what a reference is.
    pub diff: Option<&'static diff_colours::DiffInks>,
    /// That the setting `text_contrast` is `higher` and moved the words of this look (`text_contrast.rs`): false in every look as it is made. The greys of the Thread's lines of work are
    /// Cursor's (62 and 36 per cent of the text over the pane) and read less than 4.5 to 1; where this is true they keep the floors that the quiet words of the look have instead.
    pub strict_words: bool,
}

/// The fills of the Glass style that are not a pane's: each is the scheme's own tone with an alpha (`glass_style::Alphas`), and the lines are the
/// text's colour at the least alpha that reads where it is drawn, over the worst desktop there could be behind the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassFills {
    /// The sidebar, the list of tabs at the left: the `sidebar` tone.
    pub side: Hsla,
    /// A panel beside the panes, the chosen choice of a row and a button at rest (`design::fill` of `Tone::Panel`): the `raised` tone.
    pub panel: Hsla,
    /// A well, the field a text is typed in and the track of a row of choices (`Tone::Well`): the `sunken` tone. Its line is the edge of the design on this fill (`design::edge`), and
    /// there is no line of its own for the glass any more: it was the text's colour at the alpha that reads 3 : 1 over the worst desktop, 146 of 255 round every field, pill and dropdown (his A1085c).
    pub well: Hsla,
    /// The one-point lighter line along the top edge of a raised control.
    pub top: Hsla,
}

impl GlassFills {
    /// No glass: every fill clear. A `Theme` that is not glass has this, and nothing reads it there.
    pub fn none() -> GlassFills {
        GlassFills { side: transparent_black(), panel: transparent_black(), well: transparent_black(), top: transparent_black() }
    }
}

/// How many colours a Project can be given.
pub const PROJECT_COLOURS: usize = 8;

/// The words that a Project's colour is kept by and found by, in the order of the swatches: a word and not a place in a list, so that a layout
/// keeps its meaning if a swatch is added later. They are the probe names of the swatches as well (`project-colour-red`).
pub const PROJECT_NAMES: [&str; PROJECT_COLOURS] = ["red", "orange", "yellow", "green", "teal", "blue", "purple", "pink"];

/// The hue of each, in degrees, spread so that no two of them are taken for one another once they are moved to read.
const PROJECT_HUES: [f32; PROJECT_COLOURS] = [4.0, 26.0, 48.0, 138.0, 176.0, 212.0, 266.0, 328.0];

/// The least that a Project's colour reads on any surface it is drawn on: 4.5 to 1, what is asked of words, though it is only ever a mark
/// (his rule for the colour of a Project, `build100_g3`, t3: a mark that is worth drawing is worth seeing).
pub const PROJECT_LEAST: f32 = 4.5;

impl Theme {
    /// A family in the scheme of Cursio's own, as the tests want one.
    #[cfg(test)]
    pub fn new(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => Self::light(),
            Appearance::Dark => Self::dark(),
        }
    }

    fn light() -> Self {
        let (ground, raised, sunken) = tones(white(), false);
        let (text, chip, overlay): (Hsla, Hsla, Hsla) = (rgb(0x1d1d1f).into(), black().opacity(0.05), white());
        let focus = focus_of(text, &[sunken, overlay, raised, ground, form_fill_of(ground, raised, text, false)], false);
        // Deep enough for white to be read on it (5.7 to 1) and for its own words to be read on their tint (the Board's chip of an agent at work,
        // 4.5 to 1): the system blue, 0a84ff, is 3.7. The fill of a picked row is this blue itself, as `pick_of` has it where white is read on the accent.
        let accent: Hsla = rgb(0x0963cb).into();
        let done: Hsla = hsla(145.0 / 360.0, 0.62, 0.36, 1.0);
        Theme {
            appearance: Appearance::Light,
            scheme: schemes::CURSIO_LIGHT,
            glass: false,
            backdrop: Backdrop::Solid,
            bar: transparent_black(),
            tint: [1.0, 1.0, 1.0, crate::glass_style::tint_alpha(false)],
            tint_counted: false,
            ground,
            raised,
            sunken,
            card: white().opacity(0.74),
            card_border: black().opacity(0.06),
            focus,
            card_shadow: black().opacity(0.06),
            text,
            // The quiet words are worked out from the surfaces (`inked`, below), in black: they are not chosen.
            text_dim: text,
            text_faint: text,
            chrome_rest: text,
            pill_active: white().opacity(0.92),
            pill_active_border: black().opacity(0.06),
            // What is pointed at is the text's own ink at `HOVER_STEP`, as everywhere (`design::wash`).
            pill_hover: wash_of(text, HOVER_STEP),
            chip,
            accent,
            on_fill: white(),
            // The three that are also words (danger, warn, ok) were one step less deep (lightness only) and read 4.0 to 4.4 to 1 on a well, on the
            // Board's chips and on the tint of a blocked task; they are read 4.5 to 1 there now (`scheme_contrast`). They are one step deeper again
            // (`build19_light_contrast`, lightness only: c1251b, 925500 and 197640 before) so that they are read 4.5 to 1 on the fills that a row, a chip
            // or a button is LIT with as well, where they read 3.4 to just under 4.5: the chip of a run, the second line of the picked tab and a row held
            // down. It is the least step that holds every one of those fills; the tightest is `ok` on a well that is held down, 4.51.
            danger: rgb(0xa52017).into(),
            // How an agent stands, as a dot: the same orange and the same green, one step deeper (lightness only; 0.54 and 0.42 before), the least that
            // is seen 3 to 1 on the rail's pill, on the quiet tile of a mark, on the pane and on the sidebar (2.1 to 2.9 before).
            waiting: hsla(28.0 / 360.0, 0.95, 0.42, 1.0),
            done,
            warn: rgb(0x7c4800).into(),
            ok: rgb(0x156235).into(),
            // What floats is as white as the pane it floats over, and the shadow says it is above: it was a hair under (fdfdfe).
            overlay,
            overlay_border: black().opacity(0.10),
            sidebar: rgb(0xf2f3f6).into(),
            scrim: black().opacity(0.10),
            find_match: rgba(0xffd60a73).into(),
            find_current: rgba(0xff9f0acc).into(),
            term: TermPalette::light_default(),
            pane_focus: pane_line(black(), white(), done, 0.22),
            pick: accent,
            on_pick: white(),
            // Worked out in `inked`, from the surfaces, with the quiet words.
            project: [transparent_black(); PROJECT_COLOURS],
            glass_fills: GlassFills::none(),
            diff: None,
            strict_words: false,
        }
        .inked(black())
    }

    fn dark() -> Self {
        // The pane's own background and text, said once: the tones are worked out from the one and the find bar's current match from both.
        let term = TermPalette::dark_default();
        let (bg, fg) = (term.bg, term.fg);
        // Cursor Dark's grey: the window behind the panes and the list at the side are one grey, darker than a pane. `tones` works the ground from the pane and goes darker still, so it is said here.
        let (_, raised, sunken) = tones(to_hsla(bg), true);
        let ground = to_hsla(c(0x141414));
        let (text, chip, overlay): (Hsla, Hsla, Hsla) = (rgb(0xf5f5f5).into(), white().opacity(0.08), hsla(0.0, 0.0, 0.13, 1.0));
        let focus = focus_of(text, &[sunken, overlay, raised, ground, over(chip, raised), form_fill_of(ground, raised, text, true)], true);
        let done: Hsla = hsla(145.0 / 360.0, 0.62, 0.50, 1.0);
        Theme {
            appearance: Appearance::Dark,
            scheme: schemes::CURSIO_DARK,
            glass: false,
            backdrop: Backdrop::Solid,
            bar: transparent_black(),
            tint: [0.04, 0.04, 0.04, crate::glass_style::tint_alpha(true)],
            tint_counted: false,
            ground,
            raised,
            sunken,
            // One neutral grey for the window, the cards and the terminal, told apart by their outlines and not by
            // their fills (r = g = b: no hue). Mostly solid, so that the desktop is a hint and not a tint.
            card: hsla(0.0, 0.0, 0.098, 0.78),
            card_border: white().opacity(0.055),
            focus,
            card_shadow: transparent_black(),
            text,
            // The quiet words are worked out from the surfaces (`inked`, below), in white: they are not chosen.
            text_dim: text,
            text_faint: text,
            chrome_rest: text,
            pill_active: white().opacity(0.15),
            pill_active_border: white().opacity(0.10),
            // What is pointed at is the text's own ink at `HOVER_STEP`, as everywhere (`design::wash`).
            pill_hover: wash_of(text, HOVER_STEP),
            chip,
            accent: rgb(0x8fbfff).into(),
            on_fill: rgb(0x0f0f0f).into(),
            danger: rgb(0xff6b63).into(),
            waiting: hsla(28.0 / 360.0, 0.95, 0.58, 1.0),
            done,
            warn: rgb(0xf0b45a).into(),
            ok: rgb(0x62d08c).into(),
            overlay,
            overlay_border: white().opacity(0.09),
            sidebar: ground,
            scrim: black().opacity(0.30),
            find_match: rgba(0xe0af6860).into(),
            // The orange of the match that the search is on, as the derived dark schemes have it: laid on only as far as the pane's text is read on it
            // (3 to 1, `found`). At the 75 per cent it was written with, the text read 2.6 to 1 on it.
            find_current: found(to_hsla(bg), to_hsla(fg), rgba(0xff9e64c0).into()),
            term,
            pane_focus: pane_line(white(), to_hsla(bg), done, 0.16),
            pick: rgb(0x1d49a3).into(),
            on_pick: white(),
            project: [transparent_black(); PROJECT_COLOURS],
            glass_fills: GlassFills::none(),
            diff: None,
            strict_words: false,
        }
        .inked(white())
    }
}

impl Theme {
    /// The window's colours for a scheme: written out for the two that Cursio began with, and worked out from the
    /// scheme's background, text and accent for every other one, so that a new scheme is twenty numbers and no more.
    pub fn from_scheme(scheme: &Scheme) -> Theme {
        match scheme.chrome {
            Chrome::Hand => match scheme.family {
                Appearance::Dark => Theme::dark(),
                Appearance::Light => Theme::light(),
            },
            Chrome::Derived { accent } => Theme::derive(scheme, accent),
        }
    }

    /// What the card is laid on, as far as words go: the scheme's background, and the two surfaces that float or
    /// stand apart from it. How the quieter words are made is the one thing here that is worked out, not chosen: each is
    /// moved only as far as keeps it readable on the worst of the three.
    fn derive(scheme: &Scheme, accent: Rgb) -> Theme {
        let dark = scheme.family == Appearance::Dark;
        let (bg, fg, accent) = (to_hsla(scheme.term.bg), to_hsla(scheme.term.fg), to_hsla(accent));
        let overlay = if dark { mix(bg, fg, 0.05) } else { mix(bg, white(), 0.5) };
        let sidebar = mix(bg, black(), if dark { 0.06 } else { 0.04 });
        let pill_active = if dark { fg.opacity(0.15) } else { white().opacity(0.92) };
        // The text is worked out from the surfaces below, and one of them is what is pointed at, which is made of the text: the scheme's own
        // ink stands in for it here (a hair darker than the text on a paper scheme, a hair lighter on a dark one), and the wash itself is the text's.
        let hover_stand_in = wash_of(fg, HOVER_STEP);
        let (ground, raised, sunken) = tones(bg, dark);
        let chip = fg.opacity(if dark { 0.08 } else { 0.05 });
        // The pressed fill of a tone is the tone taken towards the text; the words are held to it as if the text were pure.
        let extreme = if dark { white() } else { black() };
        // Words lie on what is pointed at as well: the quieter ones are held to that too. And on the tones of the Calm design, at
        // their dimmest and brightest: the well, the window, and what floats once it is pressed (a row that is picked is that
        // tone a step short of it, `SELECTED_STEP`, and is covered).
        let surfaces = [
            bg,
            overlay,
            sidebar,
            over(pill_active, bg),
            over(hover_stand_in, bg),
            ground,
            sunken,
            mix(sunken, extreme, PRESSED_STEP),
            mix(overlay, extreme, PRESSED_STEP),
        ];
        let text = readable_on(if dark { mix(fg, white(), 0.30) } else { mix(fg, black(), 0.25) }, &surfaces, 7.0);
        let mut ring_on = vec![sunken, overlay, raised, ground, form_fill_of(ground, raised, text, dark)];
        if dark {
            ring_on.push(over(chip, raised));
        }
        let focus = focus_of(text, &ring_on, dark);
        // What is written on the accent: white when the accent is deep, a dark of the background's own tone when not.
        let ink = mix(bg, black(), 0.85);
        let on_fill = if contrast(white(), accent) >= contrast(ink, accent) { white() } else { ink };
        // How an agent stands is told by the same colours in every scheme (an orange that waits, a green that is
        // done), moved only as far as a background needs: dots to 3:1, words to 4.5:1.
        let (danger, waiting, done, warn, ok): (Hsla, Hsla, Hsla, Hsla, Hsla) = if dark {
            (
                rgb(0xff6b63).into(),
                hsla(28.0 / 360.0, 0.95, 0.58, 1.0),
                hsla(145.0 / 360.0, 0.62, 0.50, 1.0),
                rgb(0xf0b45a).into(),
                rgb(0x62d08c).into(),
            )
        } else {
            (
                rgb(0xe5352b).into(),
                hsla(28.0 / 360.0, 0.95, 0.54, 1.0),
                hsla(145.0 / 360.0, 0.62, 0.42, 1.0),
                rgb(0xa86200).into(),
                rgb(0x1a7a42).into(),
            )
        };
        let tint = mix(bg, if dark { black() } else { white() }, 0.5).to_rgb();
        let ring = readable_on(done, &surfaces, 3.0);
        Theme {
            appearance: scheme.family,
            scheme: scheme.id,
            glass: false,
            backdrop: Backdrop::Solid,
            bar: transparent_black(),
            tint: [tint.r, tint.g, tint.b, crate::glass_style::tint_alpha(dark)],
            tint_counted: false,
            ground,
            raised,
            sunken,
            card: bg.opacity(if dark { 0.78 } else { 0.74 }),
            card_border: fg.opacity(if dark { 0.055 } else { 0.06 }),
            focus,
            card_shadow: black().opacity(if dark { 0.0 } else { 0.06 }),
            text,
            // The quiet words are worked out from the surfaces (`inked`, below), in the text's own colour: they are not chosen.
            text_dim: text,
            text_faint: text,
            chrome_rest: text,
            pill_active,
            pill_active_border: fg.opacity(if dark { 0.10 } else { 0.06 }),
            pill_hover: wash_of(text, HOVER_STEP),
            chip,
            accent,
            on_fill,
            danger: readable_on(danger, &surfaces, 4.5),
            waiting: readable_on(waiting, &surfaces, 3.0),
            done: ring,
            warn: readable_on(warn, &surfaces, 4.5),
            ok: readable_on(ok, &surfaces, 4.5),
            overlay,
            overlay_border: fg.opacity(if dark { 0.12 } else { 0.10 }),
            sidebar,
            scrim: black().opacity(if dark { 0.30 } else { 0.10 }),
            find_match: found(bg, fg, if dark { rgba(0xe0af6860).into() } else { rgba(0xffd60a73).into() }),
            find_current: found(bg, fg, if dark { rgba(0xff9e64c0).into() } else { rgba(0xff9f0acc).into() }),
            term: legible(scheme.term),
            // As clear on the terminal as the ring of a finished Thread is (`pane_line`): the pane that has the keyboard is marked no less than a
            // pane that has finished.
            pane_focus: pane_line(fg, bg, ring, if dark { 0.14 } else { 0.24 }),
            pick: pick_of(accent, dark),
            on_pick: white(),
            project: [transparent_black(); PROJECT_COLOURS],
            glass_fills: GlassFills::none(),
            diff: None,
            strict_words: false,
        }
        .inked(text)
    }

    /// The same look for the material that the system draws behind the window (Windows, `backdrop.rs`). Mica is a ground that the look does not choose, so a Classic look
    /// is read on both ends of the grey it can be (`mica_surfaces`) and is moved there only where its words, marks and ring do not already read: a look that reads on
    /// Mica as it is, is not changed. The Glass is read on a white and a black desktop already (its quiet words on a typical one, `TYPICAL_DESKTOP`), which are further apart than any Mica.
    pub fn on(self, backdrop: Backdrop) -> Theme {
        if backdrop == Backdrop::Mica && !self.glass && self.backdrop != Backdrop::Mica {
            return self.held_on_mica();
        }
        Theme { backdrop, ..self }
    }

    /// What words stand on where Mica is the window's ground, each as one solid colour, over both ends of the grey that Mica can be (`glass_style::mica_bounds`): the
    /// bare Mica of the strip, the sidebar and the gaps, a pane's card laid on it, and a chip or a pill over either.
    pub fn mica_surfaces(&self) -> Vec<Hsla> {
        let dark = self.appearance == Appearance::Dark;
        crate::glass_style::mica_bounds(dark)
            .into_iter()
            .flat_map(|level| {
                let mica = to_hsla(Rgb { r: level, g: level, b: level });
                let card = over(self.card, mica);
                [mica, card, over(self.chip, mica), over(self.chip, card), over(self.pill_active, mica), over(self.pill_hover, mica)]
            })
            .collect()
    }

    /// This Classic look worn on Mica: the words are moved towards the end of the family only as far as they need to read on every surface of `mica_surfaces` (7 : 1 on a card as
    /// they always did, 4.5 : 1 elsewhere), the marks of a state and the ring of the keyboard only as far as they need to read where the design reads them (the window's own ground
    /// and a card, the same places as on a solid ground), and the quiet words are worked out again from the surfaces that Mica adds (`inked`).
    fn held_on_mica(self) -> Theme {
        let ink = Hsla { a: 1.0, ..self.text_faint };
        let mut theme = Theme { backdrop: Backdrop::Mica, ..self };
        let mica = theme.mica_surfaces();
        let bare: Vec<Hsla> = crate::glass_style::mica_bounds(self.appearance == Appearance::Dark).into_iter().map(|level| to_hsla(Rgb { r: level, g: level, b: level })).collect();
        let cards: Vec<Hsla> = bare.iter().map(|mica| over(self.card, *mica)).collect();
        let places: Vec<Hsla> = bare.iter().copied().chain(cards.iter().copied()).collect();
        // A colour that reads already is kept as it is (moving it by no step at all still rounds it a little).
        let held = |colour: Hsla, on: &[Hsla], least: f32| {
            if on.iter().all(|surface| contrast(over(colour, *surface), *surface) >= least) { colour } else { readable_on(colour, on, least) }
        };
        theme.text = held(held(self.text, &cards, 7.0), &mica, DIM_LEAST);
        theme.danger = held(self.danger, &places, 4.5);
        theme.warn = held(self.warn, &places, 4.5);
        theme.ok = held(self.ok, &places, 4.5);
        theme.waiting = held(self.waiting, &places, 3.0);
        theme.done = held(self.done, &places, 3.0);
        theme.focus = firm(Hsla { a: 1.0, ..self.focus }, &places, self.focus.a, FOCUS_LEAST);
        theme.inked(ink)
    }

    /// The same look with the desktop meant to show through, at the strength this run wears (`glass_style::strength`: calm, always, but in a
    /// picture that asks for the clear glass). The window itself asks `glassy_with` for the strength that the setting `glass_amount` moves it to; the tests ask for the glass at no step.
    #[cfg(test)]
    pub fn glassy(self) -> Theme {
        self.glassy_with(crate::glass_style::strength())
    }

    /// The same look with the desktop meant to show through: the fills of the pane cards and of the strip at the top take an alpha (a dark
    /// card keeps 0.82 of itself, or 0.62 on the glass of macOS 26 that the system tints itself; a light one 0.72), and so do the sidebar, the panels beside the panes and the wells and raised tones of the
    /// controls (`glass_style::Alphas`, `GlassFills`). The main words, the marks of a state, the ring of the keyboard and the line round a
    /// control are held to the worst desktop there could be behind (white behind a dark look, black behind a light one) on EVERY one of those
    /// surfaces (`glass_surfaces`), as far as is needed: a look that was readable already is not changed. The QUIET words (`text_dim`,
    /// `text_faint`) are held to a typical desktop instead (`TYPICAL_DESKTOP`, the owner's A1024) and keep only a mark's 3 : 1 over the worst
    /// one (`QUIET_WORST_LEAST`), so that the three greys of the words are three on the glass as they are on a solid look.
    pub fn glassy_with(self, strength: crate::glass_style::Strength) -> Theme {
        self.glassy_on(crate::glass_style::Platform::here(), strength)
    }

    /// glassy_with for the table of a platform (glass_style): the Mac's, the Mac with the glass of macOS 26, or Windows'. The words are held to the worst desktop in all of them, and under the system's tint
    /// where it lays one over the blur (`Platform::counts_the_tint`).
    pub fn glassy_on(self, platform: crate::glass_style::Platform, strength: crate::glass_style::Strength) -> Theme {
        let alphas = strength.alphas_on(platform, self.appearance == Appearance::Dark);
        self.glassy_held(alphas, platform.counts_the_tint())
    }

    /// The hold itself, at the alphas of a table: the Glass of this look with those fills, and every word, mark and line moved only as far as it takes to read on the worst desktop, the quiet words on a typical one (`glassy_with` says how).
    /// `counts_the_tint` says whether the system lays the window's tint over the blur (macOS 26's glass), so that a dark look's worst desktop is read under it (`held_desktop`). It is also the way for a test to
    /// ask what a pair of numbers costs, with the tint counted and without it.
    pub fn glassy_held(self, alphas: crate::glass_style::Alphas, counts_the_tint: bool) -> Theme {
        let dark = self.appearance == Appearance::Dark;
        let mut theme = self;
        theme.tint_counted = counts_the_tint;
        theme.card = Hsla { a: alphas.pane, ..self.card };
        theme.bar = theme.card;
        // The window of the Calm design is the one tone that lets the desktop through, as much as a card does.
        theme.ground = Hsla { a: theme.card.a, ..self.ground };
        theme.glass = true;
        // The panels and the wells: the scheme's own tones with an alpha each. The lighter top edge comes once the text is known.
        theme.glass_fills = GlassFills {
            side: Hsla { a: alphas.side, ..self.sidebar },
            panel: Hsla { a: alphas.panel, ..self.raised },
            well: Hsla { a: alphas.well, ..self.sunken },
            top: transparent_black(),
        };
        // The worst desktop there could be behind the window, and the direction that words and marks are moved in to be read on it: towards the end of
        // the family (white for a dark look, black for a light one) as the glass always moved a colour. A colour is moved in small steps and no more than
        // it takes. Where that end never reads on every surface (a look whose ground is neither dark nor light, as a mid grey is, can have the other end
        // read better) it goes to the other end, and where neither does on every surface, to the first end that reads on the pane alone, and at the
        // last to the end that reads more there.
        let desktop = theme.held_desktop(if dark { white() } else { black() });
        let toward = if dark { white() } else { black() };
        let away = if dark { black() } else { white() };
        let readable = |colour: Hsla, surfaces: &[Hsla], least: f32| {
            let walk = |end: Hsla, on: &[Hsla]| {
                (0..=25).map(|step| mix(colour, end, step as f32 * 0.04)).find(|moved| on.iter().all(|surface| contrast(*moved, *surface) >= least))
            };
            let pane = &surfaces[..surfaces.len().min(1)];
            walk(toward, surfaces).or_else(|| walk(away, surfaces)).or_else(|| walk(toward, pane)).or_else(|| walk(away, pane)).unwrap_or_else(|| {
                let reads = |end: Hsla| pane.iter().map(|surface| contrast(end, *surface)).fold(f32::MAX, f32::min);
                if reads(away) > reads(toward) { away } else { toward }
            })
        };
        // The words of a pane read 7 : 1 as they always did; on every other surface of the Glass they read the 4.5 : 1 that words are asked, and
        // the text is moved only where it does not (the sidebar is the one that asks: a light look's, 62 per cent of its paper over black, and since fix414 a dark look's,
        // 68 per cent of its ink over white, in the lightest of the looks). The
        // pane is read as the screen has it, its card on the window's ground on the desktop (`pane_over`), never on the bare desktop.
        theme.text = readable(self.text, &[theme.pane_over(desktop)], 7.0);
        // (DIM_LEAST, 4.6: the quiet words are made of the text's colour and are asked that, so the words themselves read at least as much; where the
        // glass is as see-through as the clear one is, 4.5 would leave the quiet words nothing to be made of.)
        theme.text = readable(theme.text, &theme.glass_surfaces(desktop), DIM_LEAST);
        // (The fills that are pointed at and pressed are mixed with the text, so the text that was just moved is read once more against them.)
        theme.text = readable(theme.text, &theme.glass_surfaces(desktop), DIM_LEAST);
        let surfaces = theme.glass_surfaces(desktop);
        let text = theme.text;
        // A quieter colour is made more of itself; when all of itself is not enough, it becomes the text's colour.
        let fit = |old: Hsla, on: &[Hsla], least: f32| {
            let held = firm(Hsla { a: 1.0, ..old }, on, old.a, least);
            if on.iter().all(|surface| contrast(over(held, *surface), *surface) >= least) { held } else { firm(text, on, old.a, least) }
        };
        // The quiet words of a sidebar's row also stand on the middle of the picked tab's pill, which is thin on the glass: over each of the two
        // worst desktops (`picked_pill_over`).
        let pill = [white(), black()].map(|desktop| theme.picked_pill_over(desktop));
        let held: Vec<Hsla> = surfaces.iter().copied().chain(pill).collect();
        // THE QUIET WORDS (the owner's A1024, W1) are read on a TYPICAL desktop (`TYPICAL_DESKTOP`) and not on the worst one as the main words are: held to a white desktop they stood a hair under the text itself and the
        // window had one ink of words where Cursor has three. On a desktop lighter than the typical one they read less, and never under `QUIET_WORST_LEAST` on any surface over either worst desktop nor on the grounds of
        // the frame's buttons (the ring that turns is drawn in them and the picture of a button at rest is made of them).
        let typical = typical_desktop();
        let calm: Vec<Hsla> = theme.glass_surfaces(theme.held_desktop(typical)).into_iter().chain([theme.picked_pill_over(typical)]).collect();
        let grounds = theme.chrome_grounds();
        let worst: Vec<Hsla> = held.iter().chain(&grounds).copied().collect();
        let both: Vec<Hsla> = calm.iter().chain(&worst).copied().collect();
        let faint = fit(fit(self.text_faint, &calm, FAINT_LEAST), &worst, QUIET_WORST_LEAST);
        let mut dim = fit(apart(fit(self.text_dim, &calm, DIM_LEAST), faint, &calm), &worst, QUIET_WORST_LEAST);
        // The picture of a button of the frame at rest is the quiet ink at 70 per cent, held to 3 : 1 on the glass's own grounds over both desktops: where the quiet ink reads only that much there, 70 per cent of it cannot,
        // and the picture would be the quiet ink whole (the one a hover brings back), so the quiet ink is made a step more of itself until the picture can be fainter.
        while dim.a < 1.0 && chrome_rest_of(dim, &grounds).a >= dim.a - 1e-6 {
            dim.a = (dim.a + 0.02).min(1.0);
        }
        theme.text_faint = faint;
        theme.text_dim = apart(dim, faint, &both);
        theme.chrome_rest = theme.rest_of(theme.text_dim);
        // The ring of the keyboard is held to its 3 : 1 on the worst desktop as well: it is the one cue of which field has the keyboard.
        theme.focus = fit(self.focus, &surfaces, FOCUS_LEAST);
        // How an agent stands is told by the same colours as on a solid look, moved only as far as the glass needs: words to 4.5 : 1, dots to 3 : 1, over the worst desktop. A LIGHT look reads them on a typical
        // desktop at those numbers instead and keeps only `MARK_WORST_LEAST` and `DOT_WORST_LEAST` over the worst one, which for a light pane is a black desktop: held to it the green of `+9` was
        // #0c371e and the needs-you dot #753803, two near-blacks that read as body text (the Light look pack, `light_inks`). The owner's A1024 hold of the marks stays for a dark look, which moves not at all.
        let mark = |colour: Hsla, least: f32, worst_least: f32| {
            if dark {
                return readable(colour, &held, least);
            }
            light_inks::keep_chroma(colour, readable(readable(colour, &calm, least), &held, worst_least))
        };
        theme.danger = mark(self.danger, 4.5, light_inks::MARK_WORST_LEAST);
        theme.warn = mark(self.warn, 4.5, light_inks::MARK_WORST_LEAST);
        theme.ok = mark(self.ok, 4.5, light_inks::MARK_WORST_LEAST);
        theme.waiting = mark(self.waiting, 3.0, light_inks::DOT_WORST_LEAST);
        theme.done = mark(self.done, 3.0, light_inks::DOT_WORST_LEAST);
        // The lighter line along the top of a raised control is a light that is not asked to read (the line round a well is the edge of the design, `design::edge`).
        theme.glass_fills.top = if dark { Hsla { a: crate::glass_style::TOP_DARK, ..text } } else { Hsla { a: crate::glass_style::TOP_LIGHT, ..white() } };
        theme
    }

    /// Whether every word of this look reads on `surface` where it lies over a desktop: the main words, the quiet ones and the faintest, and the three that say a state (`danger`,
    /// `warn`, `ok`, which are made to be read at 4.5 to 1 wherever they stand), with `surface` laid over a typical desktop (`TYPICAL_DESKTOP`) and over the worst one (black behind a
    /// light look, white behind a dark one), at the floors the Glass holds them to (`glassy_held`): the main and the quiet words `DIM_LEAST` on the typical desktop, the faintest and the
    /// words of a state `FAINT_LEAST`, the main words `DIM_LEAST` on the worst and the others `QUIET_WORST_LEAST`. It is what a surface that takes a grey of its own has to ask before it
    /// does, since the words were made for the greys that the look has: the plate of the rail is such a surface (`design::soft_glass::soft_glass_for_words`).
    pub fn words_read_on(&self, surface: Hsla) -> bool {
        let worst = if self.appearance == Appearance::Dark { white() } else { black() };
        let reads = |word: Hsla, desktop: Hsla, least: f32| {
            let ground = over(surface, desktop);
            contrast(over(word, ground), ground) >= least
        };
        let typical = typical_desktop();
        reads(self.text, typical, DIM_LEAST)
            && reads(self.text, worst, DIM_LEAST)
            && reads(self.text_dim, typical, DIM_LEAST)
            && reads(self.text_dim, worst, QUIET_WORST_LEAST)
            && reads(self.text_faint, typical, FAINT_LEAST)
            && reads(self.text_faint, worst, QUIET_WORST_LEAST)
            && [self.danger, self.warn, self.ok].into_iter().all(|word| reads(word, typical, FAINT_LEAST) && reads(word, worst, QUIET_WORST_LEAST))
    }

    /// The middle of the picked tab's pill as the screen has it over `desktop` (a bare one: `held_desktop` is asked here): the pill's fill half way down, over the bar as the pill's own shadow has darkened it.
    /// It is thin on the glass, and the quiet words of a sidebar's row stand on it, so it is one of the surfaces they are held to.
    pub fn picked_pill_over(&self, desktop: Hsla) -> Hsla {
        let look = crate::design::picked_look(self);
        let bar = over(self.bar, self.held_desktop(desktop));
        let shaded = over(Hsla { a: look.shadow.color.a, ..black() }, bar);
        over(mix(look.top, look.bottom, 0.5), shaded)
    }

    /// A desktop as the hold reads it, behind the window: itself, or, for a dark look on the glass that the system tints itself (`tint_counted`, macOS 26), the desktop UNDER the window's tint, which is what that
    /// glass shows (a white desktop under 34 per cent of the look's own near-black tone is a mid grey, never white). This is the one place that says it: the words, the pill of the picked tab, the ground of the
    /// frame's buttons are all read through it. A light look is read on the bare desktop here too: its tint is white, which only lifts the black desktop that its words are held to,
    /// its numbers did not move, and counting the tint would move its words.
    pub fn held_desktop(&self, desktop: Hsla) -> Hsla {
        if !self.tint_counted || self.appearance != Appearance::Dark {
            return desktop;
        }
        let [r, g, b, a] = self.tint;
        over(gpui_kit::Rgba { r, g, b, a }.into(), desktop)
    }

    /// What the window is laid on, under everything it draws: the sidebar's own tone. The list, the bar and the gaps between the cards paint nothing of their own, so this IS
    /// the one ground the cards lie on, and the rim round a card is the colour of the list, not what the system's glass would show there. On the Glass it is the sidebar's fill, at
    /// the alpha of the glass (the desktop shows through it); in Classic it is the same tone, solid, because Classic is solid: the system puts a tinted glass behind the window
    /// in both looks, and what nothing covered showed it, a grey as light as the desktop round a card that is darker.
    pub fn window_ground(&self) -> Hsla {
        if self.glass { self.glass_fills.side } else { Hsla { a: 1.0, ..self.sidebar } }
    }

    /// Whether a card lies on the window's ground (`window_ground`) and not on the desktop itself: the Glass, on a Mac and on Windows (build324, his A937a, «и на виндоус наверное тоже»), where the
    /// ground is laid once under every card (the window asks the same in `Workspace::glass_cards`; the root of the window lays it, and on Windows the acrylic is under it). Classic's ground is
    /// solid, so nothing shows through it.
    fn cards_lie_on_the_ground(&self) -> bool {
        self.glass
    }

    /// The light over the window's very top edge (`glass_style::Rim`, fix414: the glass of Rex catches light on its edge), or none. The Glass of a Mac has it and nothing else does: Classic is
    /// solid and has no glass edge to catch light, a window of Windows has the system's own edge (its Glass lays the ground under its cards as a Mac's does, and still has no rim of ours), and Reduce
    /// transparency turns the look into Classic before the window asks (`look.rs`). So the rule is the one that lays the ground under the cards (`cards_lie_on_the_ground`) less Windows, and the
    /// window paints what this says and reads nothing else of the style.
    pub fn window_rim(&self) -> Option<crate::glass_style::Rim> {
        (self.cards_lie_on_the_ground() && !crate::caption::windows_window()).then_some(crate::glass_style::Rim::of(self.appearance == Appearance::Dark))
    }

    /// The colour a pane's card is PAINTED with. The table of the Glass says what a pane lets through (`Alphas::pane`: a dark pane keeps 0.82 of itself, so 18 per cent of the desktop shows) and
    /// `card` holds that number, which is what the words are read against. But the card lies on the window's ground, which hides 0.68 of the desktop already in a dark look (0.47 on the glass of macOS 26; 0.62 in a light one), and a card
    /// painted at its own alpha on that hid the two multiplied: 94.2 per cent in a dark look and 89.4 in a light one, where the table says 82 and 72 (`fix412`, which found it with the numbers of its day, 84
    /// and 74 for a dark look: 95.8 per cent; his words of 2026-11-14: «у нас вроде хуже просвечивает чет у него и рекса»). So where a card lies on the ground it keeps only the alpha that makes the
    /// ground and the card together hide what the table says: `1 - (1 - card.a) / (1 - ground.a)` (0.438 and 0.263 on the Calm glass). Everywhere else (Classic) it is the card itself.
    ///
    /// The exception is a DARK look on the glass that the system tints itself (`tint_counted`, macOS 26; build323, his A937a: «у нас стекло хуже чем у рекс», the fifth time) and, since build324 (the same
    /// ask, «и на виндоус наверное тоже»), on the glass of Windows, whose cards lie on the ground as a Mac's do. There the card paints NOTHING: the
    /// pane is the ground, one tone with the list. Every dark card is darker than the list's composed tone over any desktop but a nearly black one (a card of 19 of 255 under a list that composes to 40 and over, because the
    /// list holds the lighter desktop under its fill), so each alpha above nothing sinks the pane below the list (his picture: list 40, pane 35 and 32) and none can lift it: Rex's pane is its list within three levels
    /// (48 50 52 and 49 51 54). The number the words are read at (`Alphas::pane`, which `card` holds: 84 per cent on Windows, `WIN_PANE_DARK`) is untouched and is still held to the same contrast; the words are asked on a pane that is no darker than the
    /// sidebar they already read on. The light round each pane (the rim) and the gaps between the panes are the ground's own, so the pane is still seen as a plate.
    pub fn card_on_ground(&self) -> Hsla {
        let ground = self.window_ground().a;
        if !self.cards_lie_on_the_ground() || ground >= 1.0 {
            return self.card;
        }
        if self.appearance == Appearance::Dark && (self.tint_counted || crate::caption::windows_window()) {
            return Hsla { a: 0.0, ..self.card };
        }
        Hsla { a: (1.0 - (1.0 - self.card.a) / (1.0 - ground)).clamp(0.0, 1.0), ..self.card }
    }

    /// The pane as ONE solid colour over `desktop`, as the screen has it: the card (`card_on_ground`) on the window's ground on the desktop, or on the desktop itself where the card lies on no ground.
    /// The words of a pane are read on this and never on the card over the bare desktop, which is darker or lighter than the pane the screen draws.
    pub fn pane_over(&self, desktop: Hsla) -> Hsla {
        let under = if self.cards_lie_on_the_ground() { over(self.window_ground(), desktop) } else { desktop };
        over(self.card_on_ground(), under)
    }

    /// Every surface that words, marks and lines are drawn on in the Glass, each as the solid colour it comes to over `desktop`: the pane, the
    /// sidebar, a panel, a well sunk into the pane and into a panel, the chosen choice raised in a track on either, and each fill that is
    /// pointed at, picked and pressed on a pane and on a panel (`design::lit` keeps the alpha of a panel or a well on the Glass, so
    /// the desktop shows through those too). The first is the pane (`pane_over`: its card on the ground), which the words of the Thread are read on.
    pub fn glass_surfaces(&self, desktop: Hsla) -> Vec<Hsla> {
        let fills = &self.glass_fills;
        let pane = self.pane_over(desktop);
        let side = over(fills.side, desktop);
        let panel = over(fills.panel, desktop);
        let well_on_pane = over(fills.well, pane);
        let well_on_panel = over(fills.well, panel);
        // The chosen choice is what `design::chosen` fills it with (a step lighter than the panel on a dark look).
        let chosen = crate::design::chosen(self);
        let mut all = vec![pane, side, panel, well_on_pane, well_on_panel, over(chosen, well_on_pane), over(chosen, well_on_panel)];
        // The steps of a fill that is pointed at, picked and pressed, and the quiet button's own press (`design::quiet`: 20 per cent).
        for under in [pane, panel] {
            for fill in [fills.panel, fills.well] {
                for step in [HOVER_STEP, SELECTED_STEP, PRESSED_STEP, 0.20] {
                    all.push(over(Hsla { a: fill.a, ..mix(Hsla { a: 1.0, ..fill }, self.text, step) }, under));
                }
            }
        }
        all
    }

    /// Whether the pane of a conversation lets what is behind it show through: on the glass, and in any look whose card is only a part of itself
    /// (every plain scheme: 0.74 of itself in a light look, 0.78 in a dark one), where the pane is not the terminal's own colour either. A ground
    /// of the terminal's colour laid on such a pane shows as a square round whatever stands on it, so what has to stand on the pane's own ground
    /// (the stand under the sticky card of a Thread) has no fill there and the rows that pass under it are cut instead.
    pub fn pane_is_see_through(&self) -> bool {
        self.glass || self.card.a < 1.0
    }

    /// What every field of the app is filled with on this theme (`form_fill_of`): the composer's, the settings', the search's and the dialogs'. The pair of this and
    /// `form_border` is the whole look of a form: a dark pocket just above the window, with a crisp edge well above the fill, in every look.
    pub fn form_fill(&self) -> Hsla {
        form_fill_of(self.ground, to_hsla(self.term.bg), self.text, self.appearance == Appearance::Dark)
    }

    /// What the writing field of a conversation is on this theme, as one colour: `form_fill`, under the name that the cards of the Thread that share its ground use.
    pub fn field_ground(&self) -> Hsla {
        self.form_fill()
    }

    /// The edge of a field at rest: in a Dark look `FORM_EDGE` of the text mixed into the fill, solid; in a Light one the outline that every box of the Thread has (`outline_of`:
    /// the least step of the text that reads `OUTLINE_LEAST` from the pane, since 12 per cent is hardly a step from white paper).
    pub fn form_border(&self) -> Hsla {
        let fill = self.form_fill();
        // A person whose system asks for Increase contrast keeps the firm edge that every box has then (`design::edge_step`).
        if self.appearance == Appearance::Dark && !crate::access::increase_contrast() {
            mix(fill, Hsla { a: 1.0, ..self.text }, FORM_EDGE)
        } else {
            self.outline_of(fill)
        }
    }

    /// What a field is filled with while what is typed in it is refused: its own pocket (`form_fill`) with `FORM_REFUSED_TINT` of the red of danger taken in, one solid colour. It is
    /// still the pocket of the form, only a little red; the well of the old design (`design::refused`, the sunken tone with the red) was darker than the pocket in a Light look and a different box.
    pub fn form_fill_refused(&self) -> Hsla {
        mix(self.form_fill(), Hsla { a: 1.0, ..self.danger }, FORM_REFUSED_TINT)
    }

    /// The edge of a refused field: the border of the pocket (`form_border`) with the same share of the red, so that fill and edge take the red together and the edge stays the crisp line
    /// of a form.
    pub fn form_border_refused(&self) -> Hsla {
        mix(self.form_border(), Hsla { a: 1.0, ..self.danger }, FORM_REFUSED_TINT)
    }

    /// The edge of a field while it is pointed at or has the keyboard: the edge at rest one step firmer. It is the only thing that changes (`FORM_EDGE_LIT` of the text in a
    /// Dark look, `design::keyed_edge` in a Light one): never a ring, never a new fill.
    pub fn form_border_lit(&self) -> Hsla {
        let fill = self.form_fill();
        if self.appearance == Appearance::Dark && !crate::access::increase_contrast() {
            mix(fill, Hsla { a: 1.0, ..self.text }, FORM_EDGE_LIT)
        } else {
            crate::design::keyed_edge(self, fill)
        }
    }

    /// The outline of a box filled with `fill` that stands on the pane: the field of a Thread and its cards. In a Dark look it is the edge of the
    /// design, 7 per cent of the text mixed into the fill (`design::edge_on`), as it always was. In a Light look that line is hardly a step from
    /// the paper (the 7 per cent of the text reads 1.15 : 1 of the pane on Cursio Light and 1.13 to 1.14 on the others), so the box has only its
    /// tone to tell it from the pane. There it is the text's colour mixed into the pane itself, in the least step (never under the 7 per cent)
    /// that reads `OUTLINE_LEAST` to 1 against it, solid, with no shadow to help it: one line for the field and every card, worked out for
    /// each scheme from its own paper (`#dfdfe0` on Cursio Light's `#ffffff`, 14 per cent of the text; 15 on the other Light schemes).
    pub fn outline_of(&self, fill: Hsla) -> Hsla {
        let edge = crate::design::edge_on(self, fill);
        if self.appearance == Appearance::Dark {
            return edge;
        }
        let pane = Hsla { a: 1.0, ..to_hsla(self.term.bg) };
        let text = Hsla { a: 1.0, ..self.text };
        (7..=60).map(|percent| mix(pane, text, percent as f32 / 100.0)).find(|line| contrast(*line, pane) >= OUTLINE_LEAST).unwrap_or(edge)
    }

    /// How work is told, once for the whole window (`rail_ui::tone` and `mark::Status::colour` are this): the sign of three dots that moves is
    /// in the quiet words' colour, and the one that stands still where there is no motion (reduced motion, a scripted run) is in the text's own
    /// colour, so that it is not taken for the faint dot of an idle agent. The accent is for what you can press; work is told by motion.
    pub fn working(&self) -> Hsla {
        if crate::widgets::moves() { self.text_dim } else { self.text }
    }

    /// The red of a failure as a MARK: a dot, a ring, the glyph of a failed turn. A mark is seen at 3 to 1 on what it lies on (WCAG 1.4.11), where `danger`, the red of WORDS, is read at 4.5 to 1 on every
    /// surface there is, and so is a pale pink in a dark look (#ffd0cd on Cursio Dark: the ring of a failed pane and its dot stood beside the green of what went well like a trace of a red). This is
    /// the family's own red (Cursor's #FF6161 in a dark look), taken towards `danger` only as far as it takes to read 3 to 1 on the pane, the sidebar, a card and the quiet tile that a mark stands on
    /// (the dot at the corner of an agent's mark), so it is vivid wherever those let it be.
    pub fn failed_mark(&self) -> Hsla {
        let pane = to_hsla(self.term.bg);
        let own: Hsla = if self.appearance == Appearance::Dark { rgb(0xff6161).into() } else { rgb(0xe5352b).into() };
        let on = [pane, self.sidebar, over(self.card, pane), crate::widgets::quiet_tile(*self)];
        (0..=25).map(|step| mix(own, self.danger, step as f32 * 0.04)).find(|mark| on.iter().all(|ground| contrast(over(*mark, *ground), *ground) >= 3.0)).unwrap_or(self.danger)
    }

    /// The colour of the line round the pane that has the keyboard, as the person chose it (`focus_border_color`): the theme's own line (`pane_focus`), its
    /// accent or its text colour, or one of the six hues of the scheme's own palette (its red to its cyan, which a scheme makes readable on its own
    /// background).
    pub fn focus_line(&self, choice: crate::config::FocusBorderColor) -> Hsla {
        use crate::config::FocusBorderColor as Choice;
        match choice {
            Choice::Default => self.pane_focus,
            Choice::Accent => self.accent,
            Choice::Text => self.text,
            hue => hue.palette_slot().map_or(self.pane_focus, |slot| to_hsla(self.term.ansi[slot])),
        }
    }
}

/// How far a tone is taken towards the text's colour to be pointed at, to be picked, and to be pressed: 4.5, 8 and 15 per
/// cent of it. Each step is one the eye can tell from the last on every scheme (`design::tests`), and none is so far that
/// the words on it lose their contrast. The pointer is 4.5, what Rex Beta's own rows read in a picture of its window (4.4) and under what it
/// calls for in its code (6 for a card button, 7.5 to 8 for an icon button), and the pick is Cursor's (7.8): the pointer was 6 and a picked row 10,
/// twice the fill of Rex's picked pill and the loudest fill of the window after the accent. A light look has its pick at 7, so the pointer's step is also what leaves a picked row
/// there five levels of 255 over a row that is only pointed at.
pub const HOVER_STEP: f32 = 0.045;
pub const SELECTED_STEP: f32 = 0.08;
pub const PRESSED_STEP: f32 = 0.15;

/// How far a card is lit above what it stands on (`design::Tone::Card`, and the box of a user's message): 6 per cent of the text. It was the pointer's step when the two were one number, and
/// it stays what it was when the pointer's became quieter, so that no card changes its tone.
pub const CARD_STEP: f32 = 0.06;

/// How far a tone is taken towards the text to be picked on a LIGHT look: 7 per cent, one point over the step of a card (`CARD_STEP`, which `Tone::Card` is made with) and no more, so that a picked row
/// and a picked tile are as quiet as the cards beside them and still a step over the row that is only pointed at (`sidebar::steps_tests`). A picked row was 10 per cent of ink, #dddddd on #f1f2f5, 1.21 : 1 over
/// its list and a picked tile 1.20 over a resting one, where the card of a user is 1.09 and Rex Beta's own picked row a hair over 1 in a picture of it (his word of 2026-12-09: one softer pick for Light). A dark look keeps
/// `SELECTED_STEP` (8: the tone that tells a choice from its track is `design::chosen`, which has a step of its own). Read through `selected_step`, never by the look's name.
pub const SELECTED_STEP_LIGHT: f32 = 0.07;

/// The step a picked thing is lit by on a look of this kind (`design::selected`).
pub fn selected_step(appearance: Appearance) -> f32 {
    match appearance {
        Appearance::Light => SELECTED_STEP_LIGHT,
        Appearance::Dark => SELECTED_STEP,
    }
}

/// A wash: `ink` at `step` of an alpha, to be laid over whatever a thing stands on (`design::wash`, `design::press`). It is the
/// recipe of what is pointed at and what is pressed, made once: a tone worked out for the surface a thing was thought to stand on is the
/// wrong grey where it stands on another (the icons of a pane head on a paper scheme were washed with white over a grey: no wash at
/// all), and a wash that is a share of the ink is the same step over every surface there is.
pub fn wash_of(ink: Hsla, step: f32) -> Hsla {
    Hsla { a: step, ..ink }
}

/// The three solid tones of a scheme, from the colour of its panes (`bg`, the terminal's): the ground the panes lie on, the
/// pane itself, and a well sunk into either. A dark pane is lit, so the ground it lies on and the wells in it are darker
/// than it (and what floats is lighter again: `overlay`). A light pane is paper: the ground is a grey of it and a well is a
/// deeper one, and what floats is as light as the pane and is told apart by its shadow.
fn tones(bg: Hsla, dark: bool) -> (Hsla, Hsla, Hsla) {
    let solid = Hsla { a: 1.0, ..bg };
    if dark {
        (mix(solid, black(), 0.38), solid, mix(solid, black(), 0.66))
    } else {
        (mix(solid, black(), 0.05), solid, mix(solid, black(), 0.09))
    }
}

/// The least that the outline of the field and of a card reads from the pane it stands on in a Light look, as the web counts contrast: the pill
/// of the open tab is asked the same of its bar (`design::OPEN_TAB_LEAST`), and it is what a line of a hairline can be and not be a frame. A
/// Dark look keeps the design's edge as it was (`Theme::outline_of`).
pub const OUTLINE_LEAST: f32 = 1.3;

/// The least that the ring of the keyboard may read on any surface it lies on, as the web counts contrast: WCAG 1.4.11 asks 3 : 1 of
/// "visual information required to identify user interface components and states".
pub const FOCUS_LEAST: f32 = 3.0;

/// How much of the scheme's text a switch that is off is veiled with: its track is the card with this much of the ink laid over it, so the state that
/// is off recedes into the card and the one that is on (`Theme::switch_track`) is the louder. 14 per cent is Cursor's own veil of its off track.
pub const OFF_VEIL: f32 = 0.14;

/// Where the keyboard is, as one colour: the scheme's own text at the alpha that reads `FOCUS_LEAST` to 1 on every one of the
/// `surfaces` a field lies on (the four tones of the Calm design, the fill of a field, `form_fill_of`, and in a Dark look a chip over the card, which is the lightest thing a ring is drawn on:
/// the fill of a field was that before it became the dark pocket, and the ring is no fainter for the pocket being darker). It starts at
/// 0.38 on a dark scheme and 0.50 on a light one, where the first fit of every look is, and goes up in small steps only as far as
/// it takes (`firm`), so it is a grey that is the scheme's own, with no part of the accent in it. A fainter line fails the floor:
/// a hairline of 1.5 : 1 reads below 3 : 1 in every scheme, and the accent at 45 % reads 1.8 to 3.1.
fn focus_of(text: Hsla, surfaces: &[Hsla], dark: bool) -> Hsla {
    firm(text, surfaces, if dark { 0.38 } else { 0.50 }, FOCUS_LEAST)
}

/// How far the fill of a field is lifted from the window it stands on, towards the text, in a Dark look: a little under 5 per cent of it, which is what Cursor's own box
/// has (its fill #1f1f1f on the window #141414, the text #f5f5f5): a pocket just above the window and a long way under its edge.
pub const FORM_LIFT: f32 = 0.049;

/// How much of the text the edge of a field is, mixed into the field's own fill, in a Dark look: 12 per cent while the field is at rest, which is the edge of Cursor's own box (its
/// `stroke-secondary`: #393939 on its fill #1f1f1f, as it stands there at rest), and 20 while it is pointed at or has the keyboard (`stroke-primary`), so that the fill is well under both.
pub const FORM_EDGE: f32 = 0.12;
pub const FORM_EDGE_LIT: f32 = 0.20;

/// How much of the red of danger a field takes into its fill and its edge while what is typed in it is refused: 16 per cent, the share that the well of a refusal has always had
/// (`design::refused`), now taken from the pocket and not from the sunken tone (`Theme::form_fill_refused`, `form_border_refused`).
pub const FORM_REFUSED_TINT: f32 = 0.16;

/// What every field of the app is filled with, as one colour (`Theme::form_fill`): in a Dark look the window (`ground`) with `FORM_LIFT` of the text mixed in, a dark pocket;
/// in a Light one white at 62 % over the pane, since a field that is lighter than the grey window stands off it as a card does, and one that is darker sinks into it.
/// What is written in the field and on its pills is read on it, and the ring of the keyboard is held to 3 : 1 on it: `Theme::focus` and every field read this one definition.
pub fn form_fill_of(ground: Hsla, pane: Hsla, text: Hsla, dark: bool) -> Hsla {
    if dark {
        mix(Hsla { a: 1.0, ..ground }, Hsla { a: 1.0, ..text }, FORM_LIFT)
    } else {
        over(white().opacity(0.62), pane)
    }
}

/// The gentle contrast floor for terminal cells when `terminal_min_contrast` is on: lifts unreadable dark-on-dark
/// and light-on-light text while leaving normal dim text (`~3 : 1`..`5 : 1`) and concealed text (`fg == bg`) untouched.
pub const TERMINAL_MIN_CONTRAST: f32 = 2.5;

/// The floor for terminal cells where the programs chose their colours for the other ground than the window's (`TerminalView::raised_contrast`, b4939): the 4.5 to 1 that words are read at (WCAG 1.4.3). A grey that a program
/// picked for a ground that is not this window's is lifted to it, whatever `terminal_min_contrast` says, until the person uses a terminal in that window.
pub const RAISED_MIN_CONTRAST: f32 = 4.5;

/// Moves a terminal cell's foreground lightness toward the end of the lightness scale that is farther from `bg`
/// when `fg != bg` and `contrast(fg, bg) < floor`, keeping hue, saturation and alpha.
#[inline]
pub fn readable(fg: Hsla, bg: Hsla, floor: f32) -> Hsla {
    if fg == bg || to_rgb(fg) == to_rgb(bg) || contrast(fg, bg) >= floor {
        return fg;
    }
    let bg_lum = luminance(bg);
    let lighten = (1.05 / (bg_lum + 0.05)) >= ((bg_lum + 0.05) / 0.05);
    let (mut lo, mut hi) = if lighten { (fg.l, 1.0) } else { (0.0, fg.l) };
    let mut best = Hsla { l: if lighten { 1.0 } else { 0.0 }, ..fg };
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        let candidate = Hsla { l: mid, ..fg };
        if contrast(candidate, bg) >= floor {
            best = candidate;
            if lighten {
                hi = mid;
            } else {
                lo = mid;
            }
        } else if lighten {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    best
}

/// The end of the scale that words are moved towards to read on these surfaces: white for surfaces that are mostly dark, black for the rest.
fn pole_of(surfaces: &[Hsla]) -> Hsla {
    let lit = surfaces.iter().map(|surface| luminance(*surface)).sum::<f32>() / surfaces.len().max(1) as f32;
    if lit < 0.4 { white() } else { black() }
}

/// A solid colour moved towards white or black (whichever the surfaces are far from), in small steps and no further
/// than it takes, until it is at least `least` to 1 against every one of the surfaces.
fn readable_on(color: Hsla, surfaces: &[Hsla], least: f32) -> Hsla {
    let towards = pole_of(surfaces);
    (0..=25)
        .map(|step| mix(color, towards, step as f32 * 0.04))
        .find(|moved| surfaces.iter().all(|surface| contrast(*moved, *surface) >= least))
        .unwrap_or(towards)
}

/// A colour that is laid over the surfaces with `alpha` of itself, made more of itself, in small steps and no more
/// than it takes, until it is at least `least` to 1 against every one of them.
fn firm(color: Hsla, surfaces: &[Hsla], alpha: f32, least: f32) -> Hsla {
    let mut alpha = alpha;
    while alpha < 1.0 && !surfaces.iter().all(|surface| contrast(over(Hsla { a: alpha, ..color }, *surface), *surface) >= least) {
        alpha = (alpha + 0.02).min(1.0);
    }
    Hsla { a: alpha, ..color }
}

/// The line round the pane that has the keyboard, when there are several: `ink` laid on the `pane` with as much of itself as makes it as clear on it as the
/// ring of a finished Thread is (`done`, `workspace::pane_ring`), and no fainter than `alpha`. The pane that has the typing is marked as strongly as a pane that
/// finished out of sight: with the faint line it had, the finished pane looked the more chosen of the two. Where the ink itself cannot be as clear as the ring,
/// the line is all of the ink.
fn pane_line(ink: Hsla, pane: Hsla, done: Hsla, alpha: f32) -> Hsla {
    firm(ink, &[pane], alpha, contrast(done, pane).max(1.5))
}

/// The least that the faintest words (captions, hints, placeholders, the keys at the end of a row) read on any surface they are
/// drawn on, as the web counts contrast: 4.5, what is asked of words of any size. The owner decided it on 2026-10-18 (`look_small`):
/// a grey that is only 3 : 1 is a grey that is not read, and a thing that is worth drawing is worth reading. There is no fourth step
/// beneath it: what is fainter than this is a decoration and keeps its 3 : 1 only where the code has a role for it.
pub const FAINT_LEAST: f32 = 4.5;

/// The least that the quiet words read on any surface, a press of the pointer included.
const DIM_LEAST: f32 = 4.6;

/// The grey of the desktop that the quiet words of the Glass are read on (`glassy_held`), as a level of 255 (30 per cent): the owner's decision of 2026-11-19 (A1024, W1). The main words, the marks of a state, the ring of the
/// keyboard and the line round a control are held to the WORST desktop that could be behind the window (white behind a dark look, black behind a light one) and keep that. The quiet words are not: held to a white
/// desktop they stood a hair under the text itself (Cursio Dark on the glass of macOS 26 read 0.99 and 0.89 of the answer's ink, where Cursor's second and third inks stand at 0.73 to 0.76 and 0.58 to 0.67), so the window had
/// one ink of words where Cursor has three (b2898). 77 is where the desktops that a Mac ships stand: of the 30 wallpapers that macOS ships, nine in ten of the dark variants are no lighter than 75 on average and nine in ten of the
/// light variants no darker than 79 (the luma of the encoded bytes, which is what the blur of the glass averages: the dark ones have a mean of 47, the light ones of 137; `wallpaper_levels.py` of b2898 on the system's own thumbnails).
/// So the quiet words read their floors (`DIM_LEAST`, `FAINT_LEAST`) on the end of the range that nine in ten of the pictures made for the look reach (the lightest for a dark look, the darkest for a light one: 77
/// stands between the two numbers), and on a desktop worse than that (a white one behind a dark look is the cost that was accepted) they read less, never under `QUIET_WORST_LEAST`.
pub const TYPICAL_DESKTOP: u8 = 77;

/// The typical desktop (`TYPICAL_DESKTOP`) as a colour.
pub fn typical_desktop() -> Hsla {
    to_hsla(Rgb { r: TYPICAL_DESKTOP, g: TYPICAL_DESKTOP, b: TYPICAL_DESKTOP })
}

/// The least that the quiet words (`text_dim`, `text_faint`) of the Glass read on any surface over the WORST desktop and on the grounds of the frame's buttons: 3 to 1, what WCAG 1.4.11 asks of a mark. The ring that turns
/// (`Theme::working`) is drawn in the quiet ink and the picture of a button of the frame at rest is made of it (`chrome_rest_of`), so the quiet words do not go under what a mark is asked even where the desktop is worse
/// than the one they are read on.
pub const QUIET_WORST_LEAST: f32 = 3.0;

/// The faintest words while a surface is being pressed: the press is a moment and no one reads a caption through it, so these
/// are held to the 3 : 1 that a mark is, and every other state to `FAINT_LEAST`.
pub const FAINT_PRESSED_LEAST: f32 = 3.0;

/// How far above 1 the quiet words read, as many times as the faintest do, on every surface: three steps that are three, `text`
/// over `text_dim` over `text_faint`. Raising the faintest to 4.5 would close the step in a light look (Cursio Light's faintest had
/// 3 : 1 under quiet words of 5.4 and has 4.5 now), so the quiet words are raised with them, until they are this much further out.
pub const DIM_OVER_FAINT: f32 = 1.3;

/// How far a colour is from the surface it is laid on, above 1: what makes a step of ink a step.
fn above_one(ink: Hsla, on: Hsla) -> f32 {
    contrast(over(ink, on), on) - 1.0
}

/// The quiet words, made more of themselves in small steps, no more than it takes, until on every surface they read at least
/// `DIM_OVER_FAINT` times as far above 1 as the faint ones do, or are the colour whole.
fn apart(dim: Hsla, faint: Hsla, surfaces: &[Hsla]) -> Hsla {
    let mut dim = dim;
    while dim.a < 1.0 && !surfaces.iter().all(|surface| above_one(dim, *surface) >= DIM_OVER_FAINT * above_one(faint, *surface)) {
        dim.a = (dim.a + 0.02).min(1.0);
    }
    dim
}

/// How much of the quiet ink the picture of an icon button of the frame keeps while nobody points at it: 70 per cent of its alpha, the
/// number of Rex's `restingForegroundOpacity` (build128, `research27_rex_chrome_model`; Rex draws the bar's icons at 3.7 to 1 and ours were 6.7
/// and 11.8, two to three times as far from the ground).
pub const CHROME_REST_SHARE: f32 = 0.7;

/// The least that such a picture reads on any ground it stands on: 3 to 1, what WCAG 1.4.11 asks of a part of a control that carries meaning.
/// Rex's head reads 1.6 to 1 and is not taken: a button that is found only by the pointer is not found, and a person who does not see
/// well has to find it. It is the one place under `FAINT_LEAST` that the ink goes, and it is a picture and no words.
pub const CHROME_REST_LEAST: f32 = 3.0;

/// The ink of an icon button of the frame at rest: the quiet ink at `CHROME_REST_SHARE` of its alpha, made more of itself in small steps
/// and no more than it takes until it reads `CHROME_REST_LEAST` on every one of the `grounds`, and never more than the quiet ink whole
/// (so it is fainter than what a hover brings back, or equal to it where the floor needs all of it).
fn chrome_rest_of(dim: Hsla, grounds: &[Hsla]) -> Hsla {
    let rest = firm(dim, grounds, dim.a * CHROME_REST_SHARE, CHROME_REST_LEAST);
    Hsla { a: rest.a.min(dim.a), ..rest }
}

impl Theme {
    /// The track of a switch in the state it is in: ON is the accent at full strength, the louder of the two states, and OFF is the card veiled with `OFF_VEIL` of the
    /// scheme's text, so it is a tone of the card (lighter on a dark scheme, darker on a light one: a white veil on a light card could not be seen) and over the Glass it
    /// stays see-through as the card is. ONE function for both looks of every scheme: the library's off track (`apply_component_theme`) and its on colour take it both,
    /// so the two cannot drift apart again (an off track that was the brightest thing on its card and an on track that was a deep blue were the fault).
    pub fn switch_track(&self, on: bool) -> Hsla {
        if on {
            self.accent
        } else {
            Hsla { a: OFF_VEIL, ..self.text }
        }
    }

    /// Every surface the quiet words are drawn on, as `(held, pressed)`: the five tones of the design (the ground, a pane, a well, what
    /// floats and the card) each at rest, pointed at and picked, the sidebar, the terminal's own ground, a pane's card, a chip, the two pills
    /// and the field of a conversation. `pressed` is what a press makes of each tone, where the faintest words are held to less
    /// (`FAINT_PRESSED_LEAST`).
    fn ink_surfaces(&self) -> (Vec<Hsla>, Vec<Hsla>) {
        use crate::design::{self, Tone};
        let ground = to_hsla(self.term.bg);
        let mut held = vec![
            ground,
            self.sidebar,
            over(self.card, ground),
            over(self.chip, ground),
            over(self.pill_active, ground),
            over(self.pill_hover, ground),
            self.field_ground(),
        ];
        let mut pressed = Vec::new();
        for tone in [Tone::Ground, Tone::Raised, Tone::Sunken, Tone::Floating, Tone::Card] {
            held.push(Hsla { a: 1.0, ..design::fill(self, tone) });
            held.push(design::hover(self, tone));
            held.push(design::selected(self, tone));
            pressed.push(design::pressed(self, tone));
        }
        if self.backdrop == Backdrop::Mica {
            held.extend(self.mica_surfaces());
        }
        (held, pressed)
    }

    /// Every ground that an icon button of the window's frame stands on, each as one solid colour: the window that the bar lies on
    /// (`Tone::Ground`), a pane (`Tone::Raised`), the pane's card as it is laid on the window (the head's own ground) and on the terminal's
    /// colour (what the other tables of the ink call a pane's card), and the list of tabs at the side. On the Glass each is taken over the two
    /// worst desktops there could be, white and black, as every other ink of the glass is: the strip at the top, the window, the pane, the
    /// sidebar and the panel beside the panes. `chrome_rest` is held to 3 to 1 on all of them.
    fn chrome_grounds(&self) -> Vec<Hsla> {
        use crate::design::{self, Tone};
        if self.glass {
            return self.glass_grounds_over(&[white(), black()]);
        }
        let ground = Hsla { a: 1.0, ..design::fill(self, Tone::Ground) };
        let mut grounds = vec![ground, Hsla { a: 1.0, ..design::fill(self, Tone::Raised) }, over(self.card, ground), over(self.card, to_hsla(self.term.bg)), self.sidebar];
        if self.backdrop == Backdrop::Mica {
            grounds.extend(self.mica_surfaces());
        }
        grounds
    }

    /// The grounds of `chrome_grounds` on the Glass, over these desktops (bare ones, each read through `held_desktop`): the strip at the top, the window, the card, the sidebar and a panel.
    fn glass_grounds_over(&self, desktops: &[Hsla]) -> Vec<Hsla> {
        desktops
            .iter()
            .flat_map(|desktop| {
                let desktop = self.held_desktop(*desktop);
                [over(self.bar, desktop), over(self.ground, desktop), over(self.card, desktop), over(self.glass_fills.side, desktop), over(self.glass_fills.panel, desktop)]
            })
            .collect()
    }

    /// The quiet words and the faintest, which are not chosen but worked out, once for every theme, from what they lie on: the faintest
    /// are `ink` at the alpha that reads `FAINT_LEAST` on every surface (`ink_surfaces`, and in a light look the middle of the picked
    /// tab's pill as well, `faint_on_the_pill`; starting from 44 per cent, so that a theme with room gets no more than before), the
    /// quiet ones at 4.6 on every surface, a press included, and then further out until they
    /// are `DIM_OVER_FAINT` times as far from the surface as the faintest are. `ink` is black or white for Cursio's two looks and the
    /// text's own colour for the others. Call it once the surfaces are set.
    fn inked(mut self, ink: Hsla) -> Theme {
        let dark = self.appearance == Appearance::Dark;
        let (held, pressed) = self.ink_surfaces();
        let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
        let faint = firm(ink, &held, 0.44, FAINT_LEAST);
        let faint = firm(faint, &pressed, faint.a, FAINT_PRESSED_LEAST);
        let faint = self.faint_on_the_pill(faint);
        let dim = firm(ink, &every, if dark { 0.62 } else { 0.60 }, DIM_LEAST);
        self.text_dim = apart(dim, faint, &every);
        self.text_faint = faint;
        self.chrome_rest = self.rest_of(self.text_dim);
        // A Project's colour is a mark on the chip, in the list and in the menu that picks it: it is held to the same surfaces as the words, and to the
        // pill of the picked tab, the row of the sidebar that is pointed at and the quiet button's three states: the fills of `contrast_tests::lit_fills` that
        // a mark stands on (not the Board's chips, where it is never drawn).
        let ground = Hsla { a: 1.0, ..crate::design::fill(&self, crate::design::Tone::Ground) };
        let (pill, quiet) = (crate::design::picked_look(&self), crate::design::quiet(&self));
        let mut marks_on = every;
        marks_on.extend([over(pill.top, ground), over(pill.bottom, ground), crate::design::hover_over(&self, self.sidebar), quiet.fill, quiet.hover, quiet.pressed]);
        self.project = project_inks(dark, &marks_on);
        self
    }
}

/// The colours of the Projects for a look: a hue of its own each, at one chroma, taken towards white (a dark look) or black (a light one) only as
/// far as `readable_on` needs for `PROJECT_LEAST` on every one of `surfaces`.
fn project_inks(dark: bool, surfaces: &[Hsla]) -> [Hsla; PROJECT_COLOURS] {
    let (saturation, lightness) = if dark { (0.72, 0.66) } else { (0.74, 0.38) };
    PROJECT_HUES.map(|hue| readable_on(hsla(hue / 360.0, saturation, lightness, 1.0), surfaces, PROJECT_LEAST))
}

/// Opens a window the way the library has it opened (its `Root` is what the
/// dialogs, the tooltips and the focus keys hang from), with the root see-through:
/// `Root` paints `theme.background` over the whole window, which would hide the glass.
pub fn open_window<V: gpui_kit::Render>(
    options: gpui_kit::WindowOptions,
    cx: &mut gpui_kit::App,
    build: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::Entity<V>,
) -> gpui_kit::Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<V>)> {
    use gpui_kit::{AppContext as _, Styled as _};
    crate::widgets::watch_presses(cx);
    let mut built = None;
    let window = cx.open_window(options, |window, cx| {
        let view = build(window, cx);
        built = Some(view.clone());
        cx.new(|cx| gpui_kit::base::Root::new(view, window, cx).bg(gpui_kit::transparent_black()))
    })?;
    Ok((window.into(), built.expect("open_window ran its build closure")))
}

/// Points the component library at the matching theme, painted in the colours
/// of Cursio's own, so that a switch, a button or a menu of the library is not
/// of another make than the card it is on.
///
/// The library's own theme is loaded afresh when the window goes from one family to the other; between two looks of
/// one family (the picker previews one at every step) only the colours are painted over again, which is all that
/// changes and costs a good deal less.
pub fn apply_component_theme(ours: &Theme, cx: &mut gpui_kit::App) {
    use gpui_kit::component::{Theme as ComponentTheme, ThemeMode};
    let mode = match ours.appearance {
        Appearance::Light => ThemeMode::Light,
        Appearance::Dark => ThemeMode::Dark,
    };
    if !cx.has_global::<ComponentTheme>() || ComponentTheme::global(cx).mode != mode {
        ComponentTheme::change(mode, None, cx);
    }
    let named = window_font_named(cx);
    ComponentTheme::update(cx, |theme| {
        paint_component_theme(theme, ours);
        // The loading of the library's theme puts its own family back, so a family that a person named is painted over it each time (`set_window_font`).
        if let Some(named) = named {
            theme.font_family = named;
        }
    });
    sync_scrollbar_motion(cx);
}

/// The windows that the library's one theme is kept for while they only try colours on (`hold_library`), in the order they took it up: the one that took it up last is the one whose colours
/// it is in, and the others wait under it.
#[derive(Default)]
struct LibraryHeld {
    holds: Vec<Held>,
}

/// The hold of one window: the hold that says whether it still tries colours on, and the colours it wears now (`library_wears`), for the day the windows above it let go of the library.
struct Held {
    window: gpui_kit::EntityId,
    kept: std::rc::Weak<()>,
    colours: Option<Theme>,
}

impl Held {
    fn stands(&self) -> bool {
        self.kept.strong_count() > 0
    }
}

impl gpui_kit::Global for LibraryHeld {}

/// What a window keeps for as long as it tries colours on: a look that the picker or the settings point at, or the colours of the sheet that edits a scheme. The library's theme, which every
/// window of the process shares, is in the colours of that window meanwhile (of the one that took it up last, where several try colours on), and no other window paints it (`library_is_open_to`).
/// Where a window of an agent that is out is open as well, the colours that are only tried are not painted on the library at all (`Workspace::set_scheme`, so that the window beside it wears none of
/// them), and the hold only keeps that window from painting its own over what the library stands in.
/// It is let go of by being dropped, which a window does when it stops trying and when it is gone; the window that stops then gives the library back to the one under it (`library_released`).
pub struct LibraryHold {
    _kept: std::rc::Rc<()>,
}

/// `window` is trying colours on: the library's theme is kept for it until the hold that is returned is dropped. Without this a window that is dressed again meanwhile (the system turns and it
/// follows, a look is applied) paints its own colours over the preview, and the menus, the selection of a field and the colours of a warning in the window that is looked at are of another
/// make than the cards they stand on.
pub fn hold_library(window: gpui_kit::EntityId, cx: &mut gpui_kit::App) -> LibraryHold {
    let kept = std::rc::Rc::new(());
    let held = cx.default_global::<LibraryHeld>();
    // A window that holds it again (the picker moved on to the next look) is the newest again and keeps the colours it wore.
    let colours = held.holds.iter().find(|hold| hold.window == window).and_then(|hold| hold.colours);
    held.holds.retain(|hold| hold.window != window && hold.stands());
    held.holds.push(Held { window, kept: std::rc::Rc::downgrade(&kept), colours });
    LibraryHold { _kept: kept }
}

/// Whether `window` may paint the library's theme now: it may unless another window holds it, the newest hold that still stands being the one that counts, and a hold that was let go of holds nothing.
pub fn library_is_open_to(window: gpui_kit::EntityId, cx: &gpui_kit::App) -> bool {
    cx.try_global::<LibraryHeld>().and_then(|held| held.holds.iter().rev().find(|hold| hold.stands())).is_none_or(|hold| hold.window == window)
}

/// `window` is dressed in `colours`. A window that holds the library keeps them, whether it may paint them on the library or not, for the day the windows above it let go (`library_released`):
/// they are what it wears by then, and not what it wore when it began.
pub fn library_wears(window: gpui_kit::EntityId, colours: &Theme, cx: &mut gpui_kit::App) {
    if !cx.has_global::<LibraryHeld>() {
        return;
    }
    if let Some(hold) = cx.global_mut::<LibraryHeld>().holds.iter_mut().find(|hold| hold.window == window && hold.stands()) {
        hold.colours = Some(*colours);
    }
}

/// The library goes back to `saved`, the colours of a window that is made while others try colours on, which are the look that is kept: every window that still holds the library is told these are what it
/// goes back to (`library_released`), where it knew the colours it tried. Whether any window holds the library, which is whether it may be in colours that no window keeps and has to be painted with `saved`.
pub fn library_falls_back_to(saved: &Theme, cx: &mut gpui_kit::App) -> bool {
    if !cx.has_global::<LibraryHeld>() {
        return false;
    }
    let mut any = false;
    for hold in cx.global_mut::<LibraryHeld>().holds.iter_mut().filter(|hold| hold.stands()) {
        hold.colours = Some(*saved);
        any = true;
    }
    any
}

/// `window` let go of its hold: the picker was put away, or the editor of a scheme closed. When its hold was the newest, the library is in its colours still, and it is the colours of the window whose
/// hold is under it, which still tries some on, that the library goes back to: these are returned, to be painted. Nothing when no other window tries colours on, or when a window that took the library up
/// after this one still does (it has the library, and the colours it has are its own).
pub fn library_released(window: gpui_kit::EntityId, cx: &mut gpui_kit::App) -> Option<Theme> {
    if !cx.has_global::<LibraryHeld>() {
        return None;
    }
    let held = cx.global_mut::<LibraryHeld>();
    let was_newest = held.holds.last().is_some_and(|hold| hold.window == window && !hold.stands());
    held.holds.retain(Held::stands);
    if was_newest { held.holds.last().and_then(|hold| hold.colours) } else { None }
}

/// The family that the words of the window are drawn in, as `ui_font` names it. Nothing is stored until a family has been named: a window that has none is drawn as the library draws it,
/// in the system's own (`.SystemUIFont`), which is what it always was.
struct WindowFont(String);

impl gpui_kit::Global for WindowFont {}

/// The family that `ui_font` named, if one was: the library's `Theme` is the window's, so naming a family there draws every word of the window in it, and the panes and the code, which name their own
/// family where they are drawn, keep it. Spaces round a name are no part of it and nothing but spaces names none.
fn window_font_named(cx: &gpui_kit::App) -> Option<gpui_kit::SharedString> {
    cx.try_global::<WindowFont>().map(|font| font.0.as_str()).filter(|word| !word.is_empty()).map(|word| gpui_kit::SharedString::from(word.to_string()))
}

/// Names the family of the words of the window (`ui_font`; empty is the system's own) and paints it over the library's theme at once, in every window that is open. It does nothing while the
/// name is the one that is kept, so the shell and the workspaces may each say it. A family that this machine does not list is drawn in the text system's own, as every family asked for by name is.
pub fn set_window_font(named: &str, cx: &mut gpui_kit::App) {
    use gpui_kit::component::Theme as ComponentTheme;
    let named = named.trim();
    let before = cx.try_global::<WindowFont>().map(|font| font.0.as_str()).unwrap_or_default();
    if before == named {
        return;
    }
    cx.set_global(WindowFont(named.to_string()));
    let family = window_font_named(cx).unwrap_or_else(library_family);
    // The number that a label of Medium is asked for is the family's: a family that has no Medium face is drawn in what it has.
    weight::settle(&family, cx.text_system());
    if cx.has_global::<ComponentTheme>() {
        ComponentTheme::update(cx, |theme| theme.font_family = family);
    }
}

/// The family that the library draws a window in until one is named: the system's own, as the library's own theme says it.
fn library_family() -> gpui_kit::SharedString {
    gpui_kit::component::Theme::default().font_family
}

/// The family that the library draws the words of the window in now, for the tests that read what a setting did.
#[cfg(all(test, feature = "offscreen"))]
pub fn window_family_now(cx: &gpui_kit::App) -> String {
    gpui_kit::component::Theme::global(cx).font_family.to_string()
}

/// What a scrollbar's fade and hover durations are for the given mode and motion setting: when the app was asked
/// for less motion (`cx.reduce_motion()`), the fade in, fade out, and thumb hover expansion are instant (`0 ms`)
/// and the hover entrance does not slide, while the idle hold (`2 s`) stays so a scrolled bar remains visible;
/// otherwise the kit's own defaults are used.
pub fn scrollbar_motion(
    mode: gpui_kit::base::ScrollbarMode,
    reduce_motion: bool,
) -> gpui_kit::base::ScrollbarMotion {
    use gpui_kit::base::{ScrollbarEntrance, ScrollbarMode, ScrollbarMotion};
    use std::time::Duration;

    if reduce_motion {
        ScrollbarMotion::default()
            .with_idle(Duration::from_secs(2))
            .with_enter(Duration::ZERO)
            .with_exit(Duration::ZERO)
            .with_expand(Duration::ZERO)
            .with_entrance(ScrollbarEntrance::Fade)
            .with_thumb_hover_entrance(ScrollbarEntrance::Fade)
    } else {
        let thumb_hover = match mode {
            ScrollbarMode::Scrolling | ScrollbarMode::Always => ScrollbarEntrance::Fade,
            ScrollbarMode::Hover => ScrollbarEntrance::SlideAndFade,
        };
        ScrollbarMotion::default()
            .with_idle(Duration::from_secs(2))
            .with_enter(crate::design::motion::SCROLLBAR_IN.time)
            .with_exit(crate::design::motion::SCROLLBAR_OUT.time)
            .with_expand(crate::design::motion::FAST)
            .with_entrance(ScrollbarEntrance::Fade)
            .with_thumb_hover_entrance(thumb_hover)
    }
}

/// Keeps `gpui_kit::base::Theme::global(cx).scrollbar` aligned with `cx.reduce_motion()`, including after
/// `ComponentTheme::update` rewrites the base theme on a scheme or light/dark change.
pub fn sync_scrollbar_motion(cx: &mut gpui_kit::App) {
    let reduce_motion = cx.reduce_motion();
    let theme = gpui_kit::base::Theme::global_mut(cx);
    let mode = theme.scrollbar.mode();
    theme.scrollbar = theme.scrollbar.clone().with_motion(scrollbar_motion(mode, reduce_motion));
}

/// The caret that the library's fields paint in a picture that must not depend on the time (a golden or ui-kit render). There the library's blink
/// (`BlinkCursor`: 500 ms, no setting to stop it, and it does not read Reduce Motion) decided by the clock whether a picture held a caret, which made
/// four of the Quick Entry's pictures differ by about 20 pixels at every golden check (fix96, p3, b315). Its alpha is not nothing: the library reads a
/// colour with none as "unset" and paints the text's colour in its place (`InputEditorStyle::resolved`), which is what `transparent_black()` was
/// here, so the caret was never hidden and only changed colour. At this alpha no pixel of an 8-bit picture changes (`caret_tests`); the baselines
/// hold no caret.
const UNSEEN_CARET: Hsla = Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 / 65536.0 };

/// The colour of the caret of the library's fields: the text's own, and the unseen one where the picture must not depend on the time (`hidden`).
/// A person's own window is never `hidden`: a person with Reduce Motion still has the library's blink, which only a change of the library can
/// make solid, and a field with no caret at all is not one that can be typed in.
fn caret_ink(text: Hsla, hidden: bool) -> Hsla {
    if hidden { UNSEEN_CARET } else { text }
}

/// What the library paints with, said in the colours of Cursio's theme: the text and its dimmer kinds, the tones of the Calm
/// design (`design.rs`: a well, a pane, what floats), the accent for what is the one thing to do. The library draws no stroke of
/// its own here (`border` is nothing); the ring that says where the keyboard is stays.
fn paint_component_theme(theme: &mut gpui_kit::component::Theme, ours: &Theme) {
    use crate::design::{self, Tone};
    use gpui_kit::{px, transparent_black};
    let dark = ours.appearance == Appearance::Dark;
    let (primary, quiet) = (design::primary(ours), design::quiet(ours));
    let (danger_hover, danger_active) = design::pressable(ours.danger, ours.on_fill);
    let colors = &mut theme.colors;
    // What the library calls the background is a surface it paints on top of what is there (the raised choice of a row of
    // choices, the cap of a key): a pane. The window is see-through all the same: see `open_window`.
    colors.background = ours.raised;
    colors.foreground = ours.text;
    colors.muted = ours.sunken;
    // Where a field's placeholder is drawn (the library gives a field no colour of its own for it), and the keys at the end of a menu's row,
    // the markers of a list and the bar of a quotation in the Thread's markdown: the faintest ink, which reads 4.5 : 1 on every surface
    // (`FAINT_LEAST`). It was the quiet ink, so a placeholder was as loud as a label.
    colors.muted_foreground = ours.text_faint;
    // The head of a table in the Thread names the column over what is in it: the quiet ink (the library's own grey read 2.25 : 1 on Cursio Dark).
    colors.table_head_foreground = ours.text_dim;
    colors.border = transparent_black();
    colors.input = ours.sunken;
    // Where the keyboard is, in every widget of the library that draws it: the text's own colour, not the accent (`Theme::focus`).
    colors.ring = ours.focus;
    // A picture that must not depend on the time has no caret to blink (`caret_ink`).
    #[cfg(feature = "offscreen")]
    let hidden = crate::widgets::deterministic_clock();
    #[cfg(not(feature = "offscreen"))]
    let hidden = false;
    colors.caret = caret_ink(ours.text, hidden);
    colors.selection = ours.term.selection;
    colors.link = ours.accent;
    colors.link_hover = ours.accent;
    colors.link_active = ours.accent;
    colors.overlay = ours.scrim;
    colors.popover = ours.overlay;
    colors.popover_foreground = ours.text;
    // What is pointed at in a menu (it floats), and in a list (it is on a pane): the one wash, which is the same step over either.
    colors.accent = design::wash(ours);
    colors.accent_foreground = ours.text;
    colors.list = transparent_black();
    colors.list_hover = design::wash(ours);
    colors.list_active = design::selected(ours, Tone::Raised);
    colors.list_active_border = transparent_black();
    colors.list_even = transparent_black();
    colors.list_head = transparent_black();
    // The one thing to do: the primary button's fill (see `design::primary`, which is `button_primary` below). The library reads `primary` for what is ON in a switch and for nothing
    // that the window draws, so it is the accent at full strength, as `Theme::switch_track` says.
    colors.primary = ours.switch_track(true);
    colors.primary_hover = primary.hover;
    colors.primary_active = primary.pressed;
    colors.primary_foreground = ours.on_pick;
    colors.button_primary = primary.fill;
    colors.button_primary_hover = primary.hover;
    colors.button_primary_active = primary.pressed;
    colors.button_primary_foreground = primary.ink;
    // Something else that can be done: a tone, no stroke (`design::quiet`).
    colors.secondary = quiet.fill;
    colors.secondary_hover = quiet.hover;
    colors.secondary_active = quiet.pressed;
    colors.secondary_foreground = quiet.ink;
    colors.button = quiet.fill;
    colors.button_hover = quiet.hover;
    colors.button_active = quiet.pressed;
    colors.button_foreground = quiet.ink;
    colors.button_secondary = quiet.fill;
    colors.button_secondary_hover = quiet.hover;
    colors.button_secondary_active = quiet.pressed;
    colors.button_secondary_foreground = quiet.ink;
    // What is dangerous, and what went well or needs a look.
    colors.danger = ours.danger;
    colors.danger_hover = danger_hover;
    colors.danger_active = danger_active;
    colors.danger_foreground = ours.on_fill;
    colors.button_danger = ours.danger;
    colors.button_danger_hover = danger_hover;
    colors.button_danger_active = danger_active;
    colors.button_danger_foreground = ours.on_fill;
    colors.success = ours.done;
    colors.success_foreground = ours.on_fill;
    colors.warning = ours.waiting;
    colors.warning_foreground = ours.on_fill;
    // A switch is the card veiled when it is off, with a thumb that is lit; the accent when it is on (`primary` above).
    colors.switch = ours.switch_track(false);
    colors.switch_thumb = if dark { ours.text } else { ours.raised };
    colors.scrollbar = transparent_black();
    colors.scrollbar_thumb = ours.text_faint;
    colors.scrollbar_thumb_hover = ours.text_dim;
    // A row of choices is drawn by `controls::segmented` and no longer by the library's tab bar, so the library's tab colours are not mapped.
    colors.sidebar = ours.sidebar;
    colors.sidebar_foreground = ours.text;
    colors.sidebar_border = transparent_black();
    colors.sidebar_accent = design::selected(ours, Tone::Raised);
    colors.sidebar_accent_foreground = ours.text;
    colors.sidebar_primary = ours.pick;
    colors.sidebar_primary_foreground = ours.on_pick;
    theme.radius = px(design::Form::Control.corner().points());
    theme.radius_lg = px(design::Form::Popup.corner().points());
    theme.shadow = false;
}

/// A colour as the terminal holds it.
fn to_rgb(color: Hsla) -> Rgb {
    let part = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    let rgb = color.to_rgb();
    Rgb { r: part(rgb.r), g: part(rgb.g), b: part(rgb.b) }
}

/// The least that a hue of the terminal (red to cyan, normal and bright) may be to 1 on the terminal's own background, and the
/// least that the selection may be, laid on it.
const HUE_LEAST: f32 = 3.0;
pub const SELECTION_LEAST: f32 = 1.5;
/// The least that the words of the terminal may read on the selection, to 1: the row "text in the selection" of the table of the look. A selection
/// that a person chose (`selection_look`) is held to the same number as the look's own.
pub const SELECTION_TEXT_LEAST: f32 = 2.5;

/// The least that the terminal's text may read on a match that the find bar lights, as it is in a selection (3 to 1: a scheme whose own text is soft,
/// Solarized's at 4.7 to 1 on its ground, cannot have a match that is seen and words on it at 4.5).
const FOUND_LEAST: f32 = 3.0;

/// What the find bar paints behind a match, for a pane of this `bg` with this `fg`: `preferred` (an amber, an orange for the match that the search is on, each with its
/// alpha) where the text is read on it, and a hundredth less of its alpha at a time where it is not, no further than it takes. The orange at 75 per cent was 1.0 to 1
/// under the text of Solarized Dark and 2.0 to 2.9 under that of eleven more; the colour is the same and only as much of it is laid on.
fn found(bg: Hsla, fg: Hsla, preferred: Hsla) -> Hsla {
    (0..=(preferred.a * 100.0) as u32)
        .map(|n| Hsla { a: preferred.a - n as f32 * 0.01, ..preferred })
        .find(|fill| contrast(fg, over(*fill, bg)) >= FOUND_LEAST)
        .unwrap_or(preferred)
}

/// A scheme's terminal colours, with the ones that cannot be read on its own background made readable. A published palette may
/// keep a yellow at 2.2 to 1 on its paper, or a red at 2.7 on its dark ground: the colour of a prompt that nobody can read.
/// Each of the twelve hues is moved in lightness only (it stays the colour it is), towards the dark on a light ground and
/// towards the light on a dark one, in small steps and no further than it takes. Black, white and their bright kinds are the
/// ground and the paper themselves and stay as they are. The selection is taken towards the text's colour as far as it
/// takes to be told from the ground.
fn legible(term: TermPalette) -> TermPalette {
    let (ground, text) = (to_hsla(term.bg), to_hsla(term.fg));
    let step = if luminance(ground) > 0.4 { -0.01 } else { 0.01 };
    let mut term = term;
    for (at, hue) in term.ansi.iter_mut().enumerate() {
        if matches!(at, 0 | 7 | 8 | 15) {
            continue;
        }
        let start = to_hsla(*hue);
        // Held to what the terminal will really paint: a colour is whole numbers of red, green and blue.
        let moved = (0..=100).map(|n| to_rgb(Hsla { l: (start.l + step * n as f32).clamp(0.0, 1.0), ..start }));
        if let Some(moved) = moved.into_iter().find(|moved| contrast(to_hsla(*moved), ground) >= HUE_LEAST) {
            *hue = moved;
        }
    }
    let solid = Hsla { a: 1.0, ..term.selection };
    let selections = (0..=25).map(|n| Hsla { a: term.selection.a, ..mix(solid, text, n as f32 * 0.02) });
    if let Some(moved) = selections.into_iter().find(|moved| contrast(over(*moved, ground), ground) >= SELECTION_LEAST) {
        term.selection = moved;
    }
    term
}

/// What a picked row is filled with, for a scheme with this accent: the accent itself where white words can be read on
/// it, and the accent taken towards black, as far as that takes, where they cannot (a dark scheme's accent is pale). A
/// dark scheme's is always taken a little, so that the row is deep as well as readable.
fn pick_of(accent: Hsla, dark: bool) -> Hsla {
    let least = if dark { 0.30 } else { 0.0 };
    (0..=18)
        .map(|step| mix(accent, black(), (least + step as f32 * 0.05).min(0.95)))
        .find(|fill| contrast(white(), *fill) >= 4.5)
        .unwrap_or_else(|| mix(accent, black(), 0.95))
}

#[cfg(test)]
mod outline_tests;

// `scheme_contrast`: the table of the pairs the window draws, in every scheme.
#[cfg(test)]
mod contrast_tests;

// The letter under the block of the cursor: the background unless a scheme says another, and which schemes need one.
#[cfg(test)]
mod cursor_letter_tests;

// The dark look a new person gets (`Theme::dark`) keeps its id and its name, so that a saved choice still finds it.
#[cfg(test)]
mod default_dark_tests;

// `caret_ink`: the caret of the library's fields in a picture that must not depend on the time (fix96, p3).
#[cfg(test)]
mod caret_tests;

// `chrome_rest`: the picture of an icon button of the frame at rest, in every scheme (build128, b674).
#[cfg(test)]
mod chrome_rest_tests;

// The key caps and the letters of a card's rows, read in every scheme (build155, C6).
#[cfg(test)]
mod keycap_tests;

// How far the boxes of a Light look stand from their ground, in numbers: a card's ring, the open tab, a tool's well, a block of code, the field and a card of the Thread.
#[cfg(test)]
mod light_grounds_tests;
// `text_contrast`, the `higher` step: the words of a finished theme in every scheme, as it is, as the Glass and on Mica (b2025).
#[cfg(test)]
mod text_contrast_tests;
// The floor of a terminal's text where the programs chose their colours for the other ground (`RAISED_MIN_CONTRAST`, b4939).
#[cfg(test)]
mod raised_contrast_tests;

// Where a grey of the words stands over the pane as the screen has it, as a number (`level`), and the aim of the quiet words (`DIM_AIM`) that the window test of the Files chip reads.
#[cfg(test)]
pub(crate) mod ink_ladder_tests;

// `diff_colours`: the colours of a change in every scheme, solid and as the Glass.
#[cfg(test)]
mod diff_colours_tests;

// `light_inks`, `diff_tint`: the marks of a state on the Glass of a light look, the rows of a patch, the picture of a button at rest and the unlit tab, as relations (the Light look pack).
#[cfg(test)]
mod light_inks_tests;

// `glass_amount`: the glass at each step along its table, on every platform's table.
#[cfg(test)]
mod glass_amount_tests;

// `ui_font`: the family of the words of the window, painted over the library's theme and kept over a change of look.
#[cfg(test)]
mod window_font_tests;
// `medium`: the number that a family is asked for to draw its Medium face, and that no label of the window asks for the raw 500.
#[cfg(test)]
mod weight_tests;
// What the words of a look in the settings come to once the window reads them (they were asked in the tests of `config`).
#[cfg(test)]
mod config_pair_tests;

// `pane_line`: the line round the pane that has the keyboard is as clear as the ring of a finished Thread, in every look.
#[cfg(test)]
mod pane_line_tests;

#[cfg(test)]
mod builtin_tests {
    use super::builtin::{all, find};
    use super::{Appearance, Theme, contrast, luminance, over, to_hsla};
    use std::collections::HashSet;

    #[test]
    fn builtins_and_desktop_share_terminal_defaults_and_extended_tables() {
        for family in [Appearance::Dark, Appearance::Light] {
            let builtin = super::builtin::default_for(family).term;
            let desktop = Theme::new(family).term;
            assert_eq!(builtin, desktop);
            let table = builtin.with_extended().extended.unwrap();
            assert!(std::ptr::eq(table, desktop.with_extended().extended.unwrap()));
            assert_eq!(*table, super::extended::generate(builtin.bg, builtin.fg, &builtin.ansi));
        }
    }

    /// The nine that build118 t2 added are the last nine, in this order, after the sixteen the picker had; each is of the family its name says;
    /// every one of them is a look the file can name (`config::SCHEME_IDS`); and no look is another's ground and text under a new name. The
    /// rules that follow (text read on the ground, what programs write quietly, the tones, the ring, and the pairs of `scheme_contrast`) walk
    /// `all()`, so they walk these nine too: this is the one place that says which they are.
    #[test]
    fn the_nine_looks_that_were_added_stand_at_the_end_and_are_known_to_the_file() {
        use Appearance::{Dark, Light};
        let added = [
            ("one-light", Light), ("rose-pine-dawn", Light), ("tokyo-night-day", Light), ("everforest-light", Light), ("kanagawa-lotus", Light),
            ("ayu-light", Light), ("monokai", Dark), ("github-dark", Dark), ("material", Dark),
        ];
        let ids: Vec<&str> = all().iter().map(|scheme| scheme.id).collect();
        // Mended to the new fact (b3359): eight looks of Cursio's own stand after these nine (`the_eight_looks_of_cursios_own_stand_after_the_nine_and_are_known_to_the_file`), so the nine are the slice 16 to 25.
        assert_eq!(ids[16..25], added.map(|(id, _)| id), "the order of the older sixteen is kept and the nine come after them");
        for (id, family) in added {
            let scheme = find(id).unwrap();
            assert_eq!(scheme.family, family, "{id}");
            assert!(crate::config::SCHEME_IDS.contains(&id), "{id} is a look that the file can name");
            let paper = luminance(to_hsla(scheme.term.bg)) > 0.4;
            assert_eq!(paper, family == Light, "{id}: a look of the {family:?} family has the ground that says so");
        }
        let pairs: HashSet<([u8; 3], [u8; 3])> = all().iter().map(|scheme| ([scheme.term.bg.r, scheme.term.bg.g, scheme.term.bg.b], [scheme.term.fg.r, scheme.term.fg.g, scheme.term.fg.b])).collect();
        assert_eq!(pairs.len(), all().len(), "no look is another's ground and text under a new name");
    }

    /// The eight of Cursio's own (b3359) are the last eight, in this order, after the nine; each is of the family its place in the list says, is a look that the file can name
    /// (`config::SCHEME_IDS`), has the ground that says its family, and is no other look's ground and text under a new name. The rules that walk `all()` walk them too.
    #[test]
    fn the_eight_looks_of_cursios_own_stand_after_the_nine_and_are_known_to_the_file() {
        use Appearance::{Dark, Light};
        let own = [
            ("ember", Dark), ("moss", Dark), ("graphite", Dark), ("amethyst", Dark), ("rosewood", Dark), ("lagoon", Light), ("wisteria", Light), ("pebble", Light),
        ];
        let ids: Vec<&str> = all().iter().map(|scheme| scheme.id).collect();
        assert_eq!(ids[25..], own.map(|(id, _)| id), "the eight come after the twenty-five that were there");
        for (id, family) in own {
            let scheme = find(id).unwrap();
            assert_eq!(scheme.family, family, "{id}");
            assert!(crate::config::SCHEME_IDS.contains(&id), "{id} is a look that the file can name");
            let paper = luminance(to_hsla(scheme.term.bg)) > 0.4;
            assert_eq!(paper, family == Light, "{id}: a look of the {family:?} family has the ground that says so");
        }
    }

    /// The look made from the Apache-2.0 palette of Material Theme is shown as `Slate`, and no look carries that name in its own (`NOTICES.md` says the
    /// name is not used on purpose). Its id stays `material`, so that a file that says `theme = "material"` still names it (`config::SCHEME_IDS`).
    #[test]
    fn the_look_of_the_material_palette_is_shown_as_slate_and_no_look_is_named_material() {
        for scheme in all() {
            assert!(!scheme.name.to_ascii_lowercase().contains("material"), "{}: a look is not named for Material Theme", scheme.name);
        }
        assert_eq!(find("material").map(|scheme| scheme.name), Some("Slate"), "the id `material` is the look that is shown as Slate");
        assert!(crate::config::SCHEME_IDS.contains(&"material"), "a file that says theme = \"material\" must still name a look");
    }

    /// What is written is read at 4.5 to 1 and what is drawn is seen at 3 to 1, on each of the four tones (not only on the pane of
    /// the terminal): the text and the dim text, the icons at rest and lit, and the ring of the keyboard (`Theme::focus`).
    /// A miss is mended by moving the scheme's tones (`Theme::from_scheme`), never by a special case.
    #[test]
    fn text_icons_and_the_focus_mark_read_on_every_tone_of_every_scheme() {
        use crate::controls::{State, ink};
        use crate::design::{Tone, fill};
        use gpui_kit::Hsla;
        let mut misses = String::new();
        for scheme in all() {
            let theme = Theme::from_scheme(scheme);
            let mut worst = [f32::MAX; 4];
            for tone in Tone::LADDER {
                let on = Hsla { a: 1.0, ..fill(&theme, tone) };
                let drawn = [
                    ("text", theme.text, 4.5),
                    ("dim text", theme.text_dim, 4.5),
                    ("icon at rest", ink(State::Rest, &theme), 3.0),
                    ("focus mark", theme.focus, 3.0),
                ];
                for (at, (what, colour, least)) in drawn.into_iter().enumerate() {
                    let got = contrast(over(colour, on), on);
                    worst[at] = worst[at].min(got);
                    if got < least {
                        misses.push_str(&format!("{:<18} {tone:?}: {what} is {got:.2}:1 (least {least})\n", scheme.name));
                    }
                }
                // Icons that are lit are the text's own colour, which is held to more already; named so that a change of `ink` is seen.
                let lit = contrast(over(ink(State::Active, &theme), on), on);
                if lit < 4.5 {
                    misses.push_str(&format!("{:<18} {tone:?}: icon lit is {lit:.2}:1 (least 4.5)\n", scheme.name));
                }
            }
            println!("{:<18} worst: text {:.2}, dim text {:.2}, icon {:.2}, focus mark {:.2}", scheme.name, worst[0], worst[1], worst[2], worst[3]);
        }
        assert!(misses.is_empty(), "what cannot be read or seen (scheme, tone, what, contrast):\n{misses}");
    }

    /// The ring of the keyboard is the scheme's own text, as strong as it needs to be to be seen: `Theme::focus` laid over each of the five
    /// surfaces a field lies on (the four tones of the ladder and the composer's own fill, which is lighter than all of them on a dark scheme)
    /// reads at least 3 to 1, and over the worst desktop behind a glass window it does too. It is not the accent: its colour is the text's,
    /// only its alpha is its own (so a scheme with a soft or a warm text has a soft or a warm ring, and no ring has the accent's hue). The
    /// accent is for what you can press (the calm rules of the design, rule 5). The lowest reading is named, as the test of the focus mark names its own.
    #[test]
    fn the_ring_of_the_keyboard_is_the_schemes_own_grey_and_reads_3_to_1_on_every_surface() {
        use crate::design::{Tone, fill};
        use super::FOCUS_LEAST;
        use gpui_kit::{Hsla, black, white};
        let saturation = |colour: Hsla| {
            let rgb = colour.to_rgb();
            let (top, bottom) = (rgb.r.max(rgb.g).max(rgb.b), rgb.r.min(rgb.g).min(rgb.b));
            if top <= 0.0 { 0.0 } else { (top - bottom) / top }
        };
        let mut misses = String::new();
        let mut lowest = (f32::MAX, "", "", "");
        let mut warmest = (0.0_f32, "");
        for scheme in all() {
            let flat = Theme::from_scheme(scheme);
            let text = flat.text;
            let own = saturation(Hsla { a: 1.0, ..text });
            if own > warmest.0 {
                warmest = (own, scheme.name);
            }
            let glass = flat.glassy();
            let dark = scheme.family == Appearance::Dark;
            // On glass the card lets the desktop through, and words are held to the worst there could be: white behind a dark card, black behind a light one.
            let worst = over(glass.card, if dark { white() } else { black() });
            let mut ladder: Vec<(&str, Hsla)> = Tone::LADDER.iter().map(|tone| ("a tone of the ladder", Hsla { a: 1.0, ..fill(&flat, *tone) })).collect();
            ladder.push(("the composer's own fill", flat.field_ground()));
            for (look, theme, surfaces) in [("flat", flat, ladder), ("glass", glass, vec![("the worst desktop", worst)])] {
                assert_ne!(theme.focus, theme.accent, "{}: the ring of the keyboard is not the accent", scheme.name);
                let colour = (theme.focus.h, theme.focus.s, theme.focus.l);
                assert!(colour == (text.h, text.s, text.l) || colour == (theme.text.h, theme.text.s, theme.text.l), "{}: the ring of the keyboard is the scheme's own text, with an alpha of its own", scheme.name);
                for (what, surface) in surfaces {
                    let seen = over(theme.focus, surface);
                    let got = contrast(seen, surface);
                    if got < lowest.0 {
                        lowest = (got, scheme.name, look, what);
                    }
                    if got < FOCUS_LEAST {
                        misses.push_str(&format!("{:<18} {look}: on {what} the ring reads {got:.2}:1 (least {FOCUS_LEAST})\n", scheme.name));
                    }
                }
            }
        }
        println!("lowest reading of the ring of the keyboard: {:.2}:1 ({}, {}, on {})", lowest.0, lowest.1, lowest.2, lowest.3);
        println!("most colour in the ring of the keyboard: saturation {:.2} ({}: the text's own)", warmest.0, warmest.1);
        assert!(misses.is_empty(), "what is not seen (scheme, surface, reading):\n{misses}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::builtin::{HOLLOW_CURSOR, HOLLOW_LEAST};
    use crate::testkit::mutate::thread_cpu_time;
    use std::time::Duration;

    fn derived() -> impl Iterator<Item = &'static Scheme> {
        schemes::all().iter().filter(|scheme| matches!(scheme.chrome, Chrome::Derived { .. }))
    }

    /// What a quiet colour reads as on a surface, as the web counts contrast.
    fn reads(color: Hsla, on: Hsla) -> f32 {
        contrast(over(color, on), on)
    }

    #[test]
    fn cursio_dark_and_light_are_what_there_were_before_the_names() {
        let dark = Theme::from_scheme(schemes::default_for(Appearance::Dark));
        let light = Theme::from_scheme(schemes::default_for(Appearance::Light));
        assert_eq!(dark, Theme::dark());
        assert_eq!(light, Theme::light());
        assert_eq!(dark.term, Theme::dark().term);
        assert_eq!(light.term, Theme::light().term);
        assert!(!dark.glass && !light.glass, "the glass is off until it is asked for");
        assert_eq!((dark.scheme, light.scheme), ("dark", "light"));
    }

    #[test]
    fn the_words_of_a_derived_scheme_are_readable_on_all_it_lies_on() {
        for scheme in derived() {
            let theme = Theme::from_scheme(scheme);
            let ground = to_hsla(scheme.term.bg);
            for surface in [ground, theme.overlay, theme.sidebar] {
                let name = scheme.name;
                assert!(reads(theme.text, surface) >= 4.5, "{name}: text {}", reads(theme.text, surface));
                assert!(reads(theme.text_dim, surface) >= 4.5, "{name}: dim {}", reads(theme.text_dim, surface));
                assert!(reads(theme.text_faint, surface) >= FAINT_LEAST, "{name}: faint {}", reads(theme.text_faint, surface));
                // Words of a state are read, so 4.5; the dot of a state is only seen, so 3.
                for (what, color) in [("danger", theme.danger), ("warn", theme.warn), ("ok", theme.ok)] {
                    assert!(reads(color, surface) >= 4.5, "{name}: {what} {}", reads(color, surface));
                }
                for (what, color) in [("waiting", theme.waiting), ("done", theme.done)] {
                    assert!(reads(color, surface) >= 3.0, "{name}: {what} {}", reads(color, surface));
                }
            }
            assert!(contrast(theme.on_fill, theme.accent) >= 4.5, "{}: what is written on the accent", scheme.name);
            assert!(contrast(theme.accent, ground) >= 3.0, "{}: the accent on the ground", scheme.name);
        }
    }

    /// The table of the ink: on every surface that quiet words are drawn on (every tone at rest, pointed at and picked, a press apart),
    /// in every scheme, the faintest read 4.5 : 1 and there are still three steps, the quiet words `DIM_OVER_FAINT` times as far above 1
    /// as the faintest and the text further out than the quiet words. Run it with `-- --nocapture` for the numbers of the report.
    #[test]
    fn the_faintest_words_read_four_and_a_half_to_one_on_every_surface_of_every_scheme_and_the_three_steps_are_still_three() {
        use crate::design::{self, Tone};
        let mut misses = String::new();
        let mut table = String::from("scheme             dim a  faint a  least dim  least faint  least faint pressed  steps dim/faint  steps text/dim\n");
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = to_hsla(scheme.term.bg);
            // Every surface, listed here apart from the rule's own list (`ink_surfaces`), which has to cover at least these.
            let mut held = vec![ground, theme.sidebar, over(theme.card, ground), over(theme.chip, ground), over(theme.pill_hover, ground), theme.field_ground()];
            let mut pressed = Vec::new();
            for tone in Tone::ALL {
                held.extend([Hsla { a: 1.0, ..design::fill(&theme, tone) }, design::hover(&theme, tone), design::selected(&theme, tone)]);
                pressed.push(design::pressed(&theme, tone));
            }
            let (own, own_pressed) = theme.ink_surfaces();
            for surface in &held {
                assert!(own.iter().any(|one| one == surface), "{}: the rule does not know a surface the ink is drawn on", scheme.name);
            }
            for surface in &pressed {
                assert!(own_pressed.iter().any(|one| one == surface), "{}: the rule does not know a pressed surface", scheme.name);
            }
            let least = |ink: Hsla, on: &[Hsla]| on.iter().map(|surface| reads(ink, *surface)).fold(f32::MAX, f32::min);
            let steps = |ink: Hsla, on: &[Hsla]| on.iter().map(|surface| above_one(ink, *surface)).collect::<Vec<f32>>();
            let every: Vec<Hsla> = held.iter().chain(&pressed).copied().collect();
            let (faint_held, faint_pressed, dim_all) =
                (least(theme.text_faint, &held), least(theme.text_faint, &pressed), least(theme.text_dim, &every));
            let (faint_steps, dim_steps, text_steps) = (steps(theme.text_faint, &every), steps(theme.text_dim, &every), steps(theme.text, &every));
            let over_faint = dim_steps.iter().zip(&faint_steps).map(|(dim, faint)| dim / faint).fold(f32::MAX, f32::min);
            let over_dim = text_steps.iter().zip(&dim_steps).map(|(text, dim)| text / dim).fold(f32::MAX, f32::min);
            table.push_str(&format!(
                "{:<18} {:5.2}  {:5.2}    {dim_all:5.2}      {faint_held:5.2}        {faint_pressed:5.2}                {over_faint:5.2}           {over_dim:5.2}\n",
                scheme.name, theme.text_dim.a, theme.text_faint.a
            ));
            if faint_held < FAINT_LEAST {
                misses.push_str(&format!("{}: the faintest words read {faint_held:.2} on a surface (least {FAINT_LEAST})\n", scheme.name));
            }
            if faint_pressed < FAINT_PRESSED_LEAST {
                misses.push_str(&format!("{}: the faintest words read {faint_pressed:.2} on a surface that is pressed (least {FAINT_PRESSED_LEAST})\n", scheme.name));
            }
            if dim_all < 4.5 {
                misses.push_str(&format!("{}: the quiet words read {dim_all:.2} on a surface (least 4.5)\n", scheme.name));
            }
            if over_faint < DIM_OVER_FAINT - 0.005 {
                misses.push_str(&format!("{}: the quiet words are only {over_faint:.2} times as far from a surface as the faintest (least {DIM_OVER_FAINT})\n", scheme.name));
            }
            if over_dim <= 1.0 {
                misses.push_str(&format!("{}: the text is no further from a surface than the quiet words ({over_dim:.2} times)\n", scheme.name));
            }
        }
        println!("{table}");
        assert!(misses.is_empty(), "ink that is not read, or is not in three steps:\n{misses}");
    }

    #[test]
    fn cursio_light_has_its_quiet_words_raised_so_that_the_faintest_could_come_up_to_four_and_a_half() {
        let (light, dark) = (Theme::light(), Theme::dark());
        // The faintest was 44 per cent of black and 3 : 1: the owner's floor takes it to about 55, and to about 58 where the picked tab's pill is read too; the quiet words
        // were 60 per cent and would have been 1.26 times as far out as the faintest, and are raised until they are 1.3.
        assert!(light.text_faint.a > 0.50 && light.text_faint.a < 0.60, "light faint {}", light.text_faint.a);
        assert!(light.text_dim.a > 0.60, "light dim is raised from 60 per cent: {}", light.text_dim.a);
        assert!(dark.text_faint.a > 0.44 && dark.text_faint.a < 0.60, "dark faint {}", dark.text_faint.a);
        assert!(dark.text_dim.a >= 0.62 && dark.text_dim.a < 0.80, "dark dim {}", dark.text_dim.a);
        assert_eq!((light.text_faint.l, light.text_dim.l), (0.0, 0.0), "Cursio Light's quiet words are black at an alpha");
        assert_eq!((dark.text_faint.l, dark.text_dim.l), (1.0, 1.0), "Cursio Dark's quiet words are white at an alpha");
    }

    #[test]
    fn the_picked_row_of_every_scheme_is_deep_and_its_words_read_on_it() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let name = scheme.name;
            assert!(contrast(theme.on_pick, theme.pick) >= 4.5, "{name}: what is written on the picked row");
            assert!(contrast(theme.pick, theme.overlay) >= 1.3, "{name}: the picked row stands out of the sheet it is in");
            // The pane that has the keyboard has a line that is more than the others'.
            assert!(theme.pane_focus.a > theme.card_border.a, "{name}: the focused pane's line");
        }
    }

    /// Every pair of colours the chrome draws one on the other, with the least contrast it may have: words (4.5), the
    /// quieter words (3.0), words on a fill of the accent or of the danger red (4.5), the lines that the eye has to find
    /// (the focus ring: 3.0, the line round the pane that has the keyboard: 1.5), the twelve hues of a terminal on its
    /// background (3.0) and the selection on it (1.5; the words in it, 2.5). The hairlines of a card are not here: they are
    /// 1.1 on purpose, a card is told by its fill, and `hairlines_are_there_and_no_more` holds them to that.
    fn chrome_pairs(theme: &Theme) -> Vec<(String, Hsla, Hsla, f32)> {
        let ground = to_hsla(theme.term.bg);
        let mut pairs = Vec::new();
        let stands_on = [
            ("the terminal", ground),
            ("a card", over(theme.card, ground)),
            ("the sheet", theme.overlay),
            ("the sidebar", theme.sidebar),
            ("a chip", over(theme.chip, ground)),
        ];
        let surfaces = stands_on.into_iter().chain([
            ("what is pointed at", over(theme.pill_hover, ground)),
            ("a picked row", crate::design::selected(theme, crate::design::Tone::Floating)),
        ]);
        for (name, surface) in surfaces {
            pairs.push((format!("text on {name}"), theme.text, surface, 4.5));
            pairs.push((format!("text_dim on {name}"), theme.text_dim, surface, 4.5));
            pairs.push((format!("text_faint on {name}"), theme.text_faint, surface, FAINT_LEAST));
        }
        // What is pointed at is the one wash and what is pressed the one press (`design::wash`, `design::press`), over every surface a
        // thing stands on and not only over the pane: the words on a thing are read when it is lit. A press is held to less for the
        // faintest (`FAINT_PRESSED_LEAST`: nobody reads a caption through a press).
        for (name, surface) in stands_on {
            for (what, lit, faintest) in [
                ("pointed at", crate::design::hover_over(theme, surface), FAINT_LEAST),
                ("pressed", crate::design::pressed_over(theme, surface), FAINT_PRESSED_LEAST),
            ] {
                pairs.push((format!("text on {name} {what}"), theme.text, lit, 4.5));
                pairs.push((format!("text_dim on {name} {what}"), theme.text_dim, lit, 4.5));
                pairs.push((format!("text_faint on {name} {what}"), theme.text_faint, lit, faintest));
            }
        }
        pairs.extend(picked_pairs(theme));
        // What an agent's state is written in, on the three surfaces it stands on.
        for (name, surface) in [("the terminal", ground), ("the sheet", theme.overlay), ("the sidebar", theme.sidebar)] {
            for (what, words) in [("danger", theme.danger), ("warn", theme.warn), ("ok", theme.ok)] {
                pairs.push((format!("{what} words on {name}"), words, surface, 4.5));
            }
        }
        pairs.push(("on_fill on the accent".to_string(), theme.on_fill, theme.accent, 4.5));
        pairs.push(("on_fill on the danger red".to_string(), theme.on_fill, theme.danger, 4.5));
        pairs.push(("on_pick on the picked row".to_string(), theme.on_pick, theme.pick, 4.5));
        pairs.push(("the focus ring on the terminal".to_string(), theme.focus, ground, FOCUS_LEAST));
        pairs.push(("the focus ring on the sheet".to_string(), theme.focus, theme.overlay, FOCUS_LEAST));
        pairs.push(("the line round the focused pane".to_string(), theme.pane_focus, ground, 1.5));
        for (at, hue) in theme.term.ansi.iter().enumerate() {
            if matches!(at, 0 | 7 | 8 | 15) {
                continue;
            }
            pairs.push((format!("ANSI {at} on the terminal"), to_hsla(*hue), ground, 3.0));
        }
        let selected = over(theme.term.selection, ground);
        pairs.push(("the selection on the terminal".to_string(), selected, ground, SELECTION_LEAST));
        pairs.push(("text in the selection".to_string(), to_hsla(theme.term.fg), selected, SELECTION_TEXT_LEAST));
        pairs
    }

    /// The words on the pill of the picked tab, which is what it really is (`design::picked_look`) and not `pill_active`. In a window
    /// that is not `glass` nothing of ours is painted under the bar (a dark pill is thin there too, over the system's glass in the
    /// app), so the pill is read over the terminal's ground. On the glass it is thin over a bar that is mostly the card, so what the
    /// words stand on is a matter of the desktop: over the bar over each of the two worst, white and black. The title is held at the
    /// pill's top and at its foot; the quiet words of a row of the sidebar stand lower, in the middle, where the shadow that is
    /// painted under the whole pill has darkened what lies behind it a little (a thin pill is one step lighter than that, and the
    /// faintest words need the darkening; a pill of paper hides it, being solid). On the glass of macOS 26, whose tint the hold counts, the two
    /// desktops are read under it as the hold reads them (`Theme::held_desktop`).
    fn picked_pairs(theme: &Theme) -> Vec<(String, Hsla, Hsla, f32)> {
        let look = crate::design::picked_look(theme);
        let mut pairs = Vec::new();
        let mut on = |what: String, words: &[(&str, Hsla, f32)], surface: Hsla| {
            for (name, colour, least) in words {
                pairs.push((format!("{name} on {what}"), *colour, surface, *least));
            }
        };
        let (text, dim, faint) =
            (("text", theme.text, 4.5), ("text_dim", theme.text_dim, 4.5), ("text_faint", theme.text_faint, FAINT_LEAST));
        // Mended to the new fact (b2898, the owner's A1024): on the Glass the quiet words are read on a typical desktop (below) and over the worst two keep only a mark's 3 to 1.
        let quiet = if theme.glass {
            [("text_dim", theme.text_dim, QUIET_WORST_LEAST), ("text_faint", theme.text_faint, QUIET_WORST_LEAST)]
        } else {
            [dim, faint]
        };
        let behind: Vec<(String, Hsla)> = if theme.glass {
            [("white", white()), ("black", black())]
                .iter()
                .map(|(name, desktop)| (format!(" on the glass over {name}"), over(theme.bar, theme.held_desktop(*desktop))))
                .collect()
        } else {
            vec![(String::new(), to_hsla(theme.term.bg))]
        };
        for (at, bar) in behind {
            let shaded = over(Hsla { a: look.shadow.color.a, ..black() }, bar);
            on(format!("the top of what is picked{at}"), &[text], over(look.top, bar));
            on(format!("the foot of what is picked{at}"), &[text], over(look.bottom, bar));
            on(format!("the middle of what is picked{at}"), &[text, quiet[0], quiet[1]], over(mix(look.top, look.bottom, 0.5), shaded));
        }
        if theme.glass {
            on("the middle of what is picked on the glass over a typical desktop".to_string(), &[dim, faint], theme.picked_pill_over(typical_desktop()));
        }
        pairs
    }

    #[test]
    fn the_pairs_the_chrome_uses_read_in_every_scheme() {
        let mut misses = String::new();
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            for (what, top, ground, least) in chrome_pairs(&theme).into_iter().chain(picked_pairs(&theme.glassy())) {
                let got = reads(top, ground);
                if got < least {
                    misses.push_str(&format!("{:<18} {:<34} {got:5.2} (least {least})\n", scheme.name, what));
                }
            }
        }
        assert!(misses.is_empty(), "pairs that cannot be read (scheme, pair, contrast):\n{misses}");
    }

    /// The title of the picked tab on the glass of macOS 26 (build298), read as `picked_pairs` reads it, over the desktops under the tint that the hold counts. The pane keeps 0.62 there, and twelve of the dark
    /// looks read the top of the pill at 3.98 to 4.49 to 1 on a white desktop (Everforest Dark and Nord the least) where the older Mac's 0.82 reads 4.5 in all: their words are white already and no colour of
    /// them mends it, and the pane that would (about 0.72, where the pill reads as it does at 0.82) is what the change was asked not to be. So the shortfall is pinned as it was measured and the list may only shrink:
    /// a look that is not in it and reads under 4.5 fails here, and a look that is in it and reads is welcome (take it out of the list). Cursio Dark, the default look, is not in it.
    #[test]
    fn the_title_of_the_picked_tab_on_the_glass_of_macos_26_reads_in_every_dark_look_but_the_ones_listed() {
        const SHORT: [&str; 12] =
            ["Solarized Dark", "Gruvbox Dark", "Nord", "Dracula", "Tokyo Night", "Catppuccin Mocha", "One Dark", "Everforest Dark", "Kanagawa", "Ayu Mirage", "Monokai", "Slate"];
        let mut new = Vec::new();
        for scheme in schemes::all() {
            let tinted = Theme::from_scheme(scheme).glassy_on(crate::glass_style::Platform::MacTinted, crate::glass_style::Strength::Calm);
            for (what, top, ground, least) in picked_pairs(&tinted) {
                let got = reads(top, ground);
                let listed = SHORT.contains(&scheme.name) && what == "text on the top of what is picked on the glass over white";
                if got < least && !listed {
                    new.push(format!("{:<18} {:<34} {got:5.2} (least {least})", scheme.name, what));
                }
            }
        }
        assert!(new.is_empty(), "pairs that cannot be read and are not in the list:\n{}", new.join("\n"));
    }

    #[test]
    fn the_outline_of_the_cursor_of_a_pane_without_the_keyboard_is_its_own_text_and_quiet() {
        let mut quietest = (f32::MAX, "");
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let (ground, text) = (to_hsla(theme.term.bg), to_hsla(theme.term.fg));
            let hollow = theme.term.hollow_cursor();
            assert_eq!(hollow.a, 1.0, "{}: an outline is solid", scheme.name);
            assert_ne!(hollow, to_hsla(theme.term.cursor), "{}: it is not the block of the pane that has the keyboard", scheme.name);
            let seen = contrast(hollow, ground);
            assert!(seen < contrast(text, ground), "{}: quieter than the text itself", scheme.name);
            assert!(seen >= 2.0, "{}: still there ({seen:.2}:1)", scheme.name);
            if seen < quietest.0 {
                quietest = (seen, scheme.id);
            }
            // Half of the way to the text's own colour, as the doc says (a look whose text is soft goes on to 2 : 1): no part of it is the accent.
            let towards = mix(ground, text, HOLLOW_CURSOR);
            if contrast(towards, ground) >= HOLLOW_LEAST {
                assert_eq!(hollow, towards, "{}", scheme.name);
            }
        }
        eprintln!("the least that the hollow cursor reads on its pane: {:.2}:1 ({})", quietest.0, quietest.1);
    }

    #[test]
    fn hairlines_are_there_and_no_more() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = to_hsla(theme.term.bg);
            for (what, line, on) in [
                ("card_border", theme.card_border, over(theme.card, ground)),
                ("overlay_border", theme.overlay_border, theme.overlay),
                ("pill_active_border", theme.pill_active_border, over(theme.pill_active, ground)),
            ] {
                let got = reads(line, on);
                assert!((1.04..=1.8).contains(&got), "{}: {what} is {got:.2} on what it borders", scheme.name);
            }
        }
    }

    #[test]
    fn what_is_derived_follows_the_family() {
        for scheme in derived() {
            let theme = Theme::from_scheme(scheme);
            assert_eq!(theme.appearance, scheme.family, "{}", scheme.name);
            assert_eq!(theme.scheme, scheme.id);
            let ground = luminance(to_hsla(scheme.term.bg));
            match scheme.family {
                Appearance::Dark => assert!(ground < 0.2, "{}: a dark scheme's ground is dark ({ground})", scheme.name),
                Appearance::Light => assert!(ground > 0.4, "{}: a light scheme's ground is light ({ground})", scheme.name),
            }
        }
    }

    #[test]
    fn a_scheme_with_the_glass_keeps_its_words_readable_on_the_worst_desktop() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme).glassy();
            assert!(theme.glass, "{}", scheme.name);
            let wanted = if scheme.family == Appearance::Dark { GLASS_DARK } else { GLASS_LIGHT };
            assert!((theme.card.a - wanted).abs() < 1e-6 && theme.bar == theme.card, "{}", scheme.name);
            // White behind a dark card and black behind a light one are the worst there is; both are tried.
            for desktop in [white(), black()] {
                // The pane as the screen has it, its card on the window's ground (`fix412`: it was the card over the bare desktop, which the screen never draws).
                let ground = theme.pane_over(desktop);
                let name = scheme.name;
                assert!(reads(theme.text, ground) >= 4.5, "{name}: text on {desktop:?}: {}", reads(theme.text, ground));
                // Mended to the new fact (b2898, the owner's A1024, W1): the quiet words keep a mark's 3 to 1 over the worst desktops, and read their own floors over a typical one.
                assert!(reads(theme.text_dim, ground) >= QUIET_WORST_LEAST - 0.01, "{name}: dim on {desktop:?}: {}", reads(theme.text_dim, ground));
                assert!(reads(theme.text_faint, ground) >= QUIET_WORST_LEAST - 0.01, "{name}: faint on {desktop:?}: {}", reads(theme.text_faint, ground));
            }
            let typical = theme.pane_over(theme.held_desktop(typical_desktop()));
            assert!(reads(theme.text_dim, typical) >= 4.5, "{}: dim on a typical desktop: {}", scheme.name, reads(theme.text_dim, typical));
            assert!(reads(theme.text_faint, typical) >= FAINT_LEAST - 0.01, "{}: faint on a typical desktop: {}", scheme.name, reads(theme.text_faint, typical));
        }
    }

    #[test]
    fn the_glass_asks_for_the_alpha_that_was_chosen() {
        // fix414 (his point, the glass of Zeron and of Rex) asked for 0.74 and the pill of the picked tab stops it at 0.82 (`glass_style::GLASS_DARK`), which the range already had: that is the glass with
        // no tint of the system's over its blur (a Mac before macOS 26, and every test). build298 (his A865: the glass of Rex shows more of the desktop) gave the glass of macOS 26, whose tint the hold
        // counts, a range of its own, a dark pane of 0.62 (`GLASS_DARK_TINTED`), of which 25 per cent of the desktop shows through the tint.
        assert!((0.80..=0.88).contains(&GLASS_DARK), "dark cards before macOS 26: {GLASS_DARK}");
        assert!((0.60..=0.64).contains(&GLASS_DARK_TINTED), "dark cards on the glass of macOS 26: {GLASS_DARK_TINTED}");
        assert!((GLASS_LIGHT - 0.72).abs() < 1e-6, "light cards: {GLASS_LIGHT}");
        let dark = Theme::from_scheme(schemes::default_for(Appearance::Dark));
        assert!(dark.glassy().card.a > dark.card.a, "a dark card is the more solid for it");
        assert_eq!(dark.bar.a, 0.0, "the bar has no fill without the glass");
    }

    /// The pane lets what is behind it through on the glass, and wherever the card is only a part of itself; a card that is solid is the pane
    /// itself, the terminal's own colour. Said for every scheme, plain and on the glass, and printed as a table (`-- --nocapture`) for the report
    /// of `fix50_sticky_ground_light`: the stand under the sticky card of a Thread keeps its solid fill only where the pane is not see-through.
    #[test]
    fn the_pane_is_see_through_on_the_glass_and_where_the_card_is_only_a_part_of_itself() {
        let solid = |theme: Theme| Theme { card: Hsla { a: 1.0, ..theme.card }, ..theme };
        let stand = |theme: Theme| if theme.pane_is_see_through() { "no fill" } else { "solid" };
        let mut table = String::from("| scheme | family | card.a | stand | card.a on the glass | stand on the glass |\n|---|---|---|---|---|---|");
        for scheme in schemes::all() {
            let (plain, glass, name) = (Theme::from_scheme(scheme), Theme::from_scheme(scheme).glassy(), scheme.name);
            assert_eq!(plain.pane_is_see_through(), plain.card.a < 1.0, "{name}: with no glass it is the card that says it");
            assert!(glass.pane_is_see_through() && glass.card.a < 1.0, "{name}: the glass lets the desktop through");
            assert!(!solid(plain).pane_is_see_through(), "{name}: a solid card with no glass is the pane's own colour");
            assert!(Theme { glass: true, ..solid(plain) }.pane_is_see_through(), "{name}: the glass is see-through whatever its card says");
            table.push_str(&format!("\n| {name} | {:?} | {:.2} | {} | {:.2} | {} |", scheme.family, plain.card.a, stand(plain), glass.card.a, stand(glass)));
        }
        eprintln!("{table}");
    }

    #[test]
    fn what_lies_over_a_surface_is_mixed_with_it() {
        let half = over(white().opacity(0.5), black());
        assert!((luminance(half) - luminance(rgb(0x808080).into())).abs() < 0.01);
        assert!((contrast(white(), black()) - 21.0).abs() < 0.01);
        assert!((contrast(white(), white()) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn working_out_a_scheme_takes_next_to_no_time() {
        // The picker does this at every step: it must not be anything one would feel.
        // It is held to the thread's own CPU time and not to the wall clock: one working out takes about 0.17 ms and the bound is twelve times that, so a thread
        // that a loaded machine gives less than a twelfth of a core reads more than 2 ms for the same work, and the mean of thousands of calls does not average that away.
        let (rounds, count) = (200, schemes::all().len() as u32);
        let began = thread_cpu_time();
        let mut colours = 0;
        for _ in 0..rounds {
            for scheme in schemes::all() {
                colours += Theme::from_scheme(scheme).glassy().term.ansi.len();
            }
        }
        let each = thread_cpu_time().saturating_sub(began) / (rounds * count);
        eprintln!("one scheme worked out, with the glass: {each:?} ({colours} colours)");
        assert!(each < Duration::from_millis(2), "{each:?}");
    }

    #[test]
    fn scrollbar_motion_is_still_when_asked_for_less_and_keeps_kit_fades_otherwise() {
        use gpui_kit::base::{ScrollbarEntrance, ScrollbarMode};

        for mode in [ScrollbarMode::Scrolling, ScrollbarMode::Hover, ScrollbarMode::Always] {
            let still = scrollbar_motion(mode, true);
            assert_eq!(still.idle(), Duration::from_secs(2));
            assert_eq!(still.enter(), Duration::ZERO);
            assert_eq!(still.exit(), Duration::ZERO);
            assert_eq!(still.expand(), Duration::ZERO);
            assert_eq!(still.entrance(), ScrollbarEntrance::Fade);
            assert_eq!(still.thumb_hover_entrance(), ScrollbarEntrance::Fade);

            let moving = scrollbar_motion(mode, false);
            assert_eq!(moving.idle(), Duration::from_secs(2));
            assert_eq!(moving.enter(), Duration::from_millis(100));
            assert_eq!(moving.exit(), Duration::from_millis(800));
            assert_eq!(moving.expand(), Duration::from_millis(100));
            assert_eq!(moving.entrance(), ScrollbarEntrance::Fade);
            let wanted_hover = match mode {
                ScrollbarMode::Hover => ScrollbarEntrance::SlideAndFade,
                ScrollbarMode::Scrolling | ScrollbarMode::Always => ScrollbarEntrance::Fade,
            };
            assert_eq!(moving.thumb_hover_entrance(), wanted_hover);
        }
    }

    // The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_library_paints_a_placeholder_in_the_faintest_ink_and_the_head_of_a_table_in_the_quiet_one_in_every_scheme(cx: &mut gpui_kit::TestAppContext) {
        use crate::design::{self, Tone};
        cx.update(|cx| {
            gpui_kit::init(cx);
            for scheme in schemes::all() {
                let theme = Theme::from_scheme(scheme);
                apply_component_theme(&theme, cx);
                let colors = &gpui_kit::component::Theme::global(cx).colors;
                // A field's placeholder is the library's `muted_foreground`: nothing in a field sets another.
                assert_eq!(colors.muted_foreground, theme.text_faint, "{}: the placeholder takes the faintest ink", scheme.name);
                assert_eq!(colors.table_head_foreground, theme.text_dim, "{}: the head of a table takes the quiet ink", scheme.name);
                // And each is read on what it is written on: the well of a field, the sheet of the palette, the field of a thread, the pane.
                let on = [
                    ("a well", design::fill(&theme, Tone::Sunken)),
                    ("the sheet", design::fill(&theme, Tone::Floating)),
                    ("the field of a thread", theme.field_ground()),
                    ("the pane", to_hsla(scheme.term.bg)),
                ];
                for (what, surface) in on {
                    let (placeholder, head) = (reads(colors.muted_foreground, surface), reads(colors.table_head_foreground, surface));
                    assert!(placeholder >= FAINT_LEAST, "{}: a placeholder on {what} reads {placeholder:.2}", scheme.name);
                    assert!(head >= 4.5, "{}: the head of a table on {what} reads {head:.2}", scheme.name);
                }
            }
        });
    }

    // The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn scrollbar_motion_follows_reduce_motion_and_survives_scheme_changes(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(false);
            apply_component_theme(&Theme::dark(), cx);
            crate::controls::tune(cx);
            sync_scrollbar_motion(cx);

            let moving = gpui_kit::base::Theme::global(cx).scrollbar.motion();
            assert_eq!(moving.idle(), Duration::from_secs(2));
            assert_eq!(moving.enter(), Duration::from_millis(100));
            assert_eq!(moving.exit(), Duration::from_millis(800));
            assert_eq!(moving.expand(), Duration::from_millis(100));

            cx.set_reduce_motion(true);
            sync_scrollbar_motion(cx);
            let still = gpui_kit::base::Theme::global(cx).scrollbar.motion();
            assert_eq!(still.idle(), Duration::from_secs(2));
            assert_eq!(still.enter(), Duration::ZERO);
            assert_eq!(still.exit(), Duration::ZERO);
            assert_eq!(still.expand(), Duration::ZERO);

            for scheme in schemes::all() {
                let theme = Theme::from_scheme(scheme);
                apply_component_theme(&theme, cx);
                crate::controls::tune(cx);
                sync_scrollbar_motion(cx);
                let after = gpui_kit::base::Theme::global(cx).scrollbar.motion();
                assert_eq!(after.idle(), Duration::from_secs(2), "{}: idle hold stays", scheme.name);
                assert_eq!(after.enter(), Duration::ZERO, "{}: scheme change must not bring enter fade back", scheme.name);
                assert_eq!(after.exit(), Duration::ZERO, "{}: scheme change must not bring exit fade back", scheme.name);
                assert_eq!(after.expand(), Duration::ZERO, "{}: scheme change must not bring expand back", scheme.name);
            }
        });
    }

    #[test]
    fn terminal_contrast_floor_lifts_unreadable_pairs_and_leaves_concealed_and_dim_alone() {
        let floor = TERMINAL_MIN_CONTRAST;
        let dark_bg = to_hsla(c(0x0d0f12));
        // Concealed text (`fg == bg`) is returned unchanged.
        assert_eq!(readable(dark_bg, dark_bg, floor), dark_bg);
        let light_bg = to_hsla(c(0xf7f7f9));
        assert_eq!(readable(light_bg, light_bg, floor), light_bg);

        // Normal dim text already at or above the floor (~3.2 : 1 against #0d0f12) is returned unchanged.
        let dim_fg = to_hsla(c(0x5e6268));
        assert!(contrast(dim_fg, dark_bg) >= 3.0 && contrast(dim_fg, dark_bg) < 3.6);
        assert_eq!(readable(dim_fg, dark_bg, floor), dim_fg);

        // The four unreadable pairs from emit_contrast.py are lifted to at least floor - 0.05, preserving hue.
        for (name, fg_hex, bg_hex) in [
            ("SGR 30 #1d1f21 on #0d0f12", 0x1d1f21, 0x0d0f12),
            ("256-colour 233 #121212 on #0d0f12", 0x121212, 0x0d0f12),
            ("#1e1e22 on #131313", 0x1e1e22, 0x131313),
            ("blue #2850b4 on blue #2248aa", 0x2850b4, 0x2248aa),
        ] {
            let (fg, bg) = (to_hsla(c(fg_hex)), to_hsla(c(bg_hex)));
            assert!(contrast(fg, bg) < 1.3, "{name}: starts unreadable");
            let lifted = readable(fg, bg, floor);
            assert!(
                contrast(lifted, bg) >= floor - 0.05,
                "{name}: lifted contrast {:.2} is below {:.2}",
                contrast(lifted, bg),
                floor - 0.05
            );
            if fg.s > 0.1 {
                assert!((lifted.h - fg.h).abs() <= 0.02, "{name}: hue moved from {} to {}", fg.h, lifted.h);
            }
            // Idempotent and never changes bg.
            assert_eq!(readable(lifted, bg, floor), lifted, "{name}: must be idempotent");
        }

        // Works the other way round on a light ground (light grey on #f7f7f9 is darkened to the floor).
        let pale_fg = to_hsla(c(0xebebef));
        assert!(contrast(pale_fg, light_bg) < 1.3);
        let darkened = readable(pale_fg, light_bg, floor);
        assert!(darkened.l < pale_fg.l, "light ground darkens fg: {darkened:?} vs {pale_fg:?}");
        assert!(contrast(darkened, light_bg) >= floor - 0.05, "contrast {:.2}", contrast(darkened, light_bg));
        assert_eq!(readable(darkened, light_bg, floor), darkened);
    }
}
