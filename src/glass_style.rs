//! The numbers of the Glass interface style, in one place (`interface_style = "glass"`, build119). Classic is today's look and has no
//! numbers here: it is every other file of the window with `Theme::glass` off, and a picture of it does not move when a number below does.
//! Glass is `Theme::glassy`, which reads this file and nothing else for how see-through a surface is, so a person who wants the glass
//! calmer or clearer turns one number here and every surface follows (`.par/runs/build119_rex_p3b_two_interface_styles/surfaces.md` lists
//! the surfaces and the number each reads).
//!
//! Every number is the share of a surface's OWN colour that is kept: 0.84 is 84 per cent of the pane's colour over 16 per cent of what lies
//! behind the window. The words, the rings and the lines on each surface are held to the worst desktop there could be behind it (white behind
//! a dark look, black behind a light one), as far as is needed and no further, by `Theme::glassy`.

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
    /// The alphas of this strength on a dark look or a light one.
    pub fn alphas(self, dark: bool) -> Alphas {
        let (pane, side, panel, well) =
            if dark { (GLASS_DARK, SIDE_DARK, PANEL_DARK, WELL_DARK) } else { (GLASS_LIGHT, SIDE_LIGHT, PANEL_LIGHT, WELL_LIGHT) };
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
    fn nothing_but_calm_ships() {
        // The release build, and a test that sets no variable, wear the calm glass.
        assert_eq!(Strength::default(), Strength::Calm);
        assert_eq!(strength(), Strength::Calm);
    }
}
