//! The window without the colours of its look on it (`tint_with_theme = false`, b3480; Rex Beta has a switch of the same name that leaves the surfaces of its window neutral
//! under a terminal in the theme's colours).
//!
//! It is a pass over a theme that is made already and never a part of making one, as `text_contrast` is, so that `tint_with_theme = true` is every look exactly as it was
//! and a look is made the one way whatever the setting says. The surfaces of the WINDOW (the ground it lies on, the strip of the bar, the list at the side, what floats above the
//! panes, and the tint of the glass behind it) are Cursio's own for the family of the look, the dark one or the light one; the panes, the colours of the terminals, the accent and the
//! marks of a state stay the look's, so the look is still seen where a person works. The words are held to the surfaces they now stand on, as every look's are.

use super::*;

/// The least that the main words read on the neutral surfaces, as the web counts contrast: the look's own floor for them (`derive` asks 7).
const NEUTRAL_TEXT_LEAST: f32 = 7.0;

impl Theme {
    /// This theme with the surfaces of the window in Cursio's own colours of the same family and nothing else moved. The two looks Cursio began with ARE those colours, so they are
    /// handed back as they are, and so is any theme that already has them.
    pub fn with_neutral_chrome(self) -> Theme {
        let ours = Theme::from_scheme(schemes::default_for(self.appearance));
        if self.scheme == ours.scheme {
            return self;
        }
        let neutral = Theme {
            ground: ours.ground,
            sunken: ours.sunken,
            bar: ours.bar,
            tint: ours.tint,
            tint_counted: ours.tint_counted,
            sidebar: ours.sidebar,
            overlay: ours.overlay,
            overlay_border: ours.overlay_border,
            scrim: ours.scrim,
            ..self
        };
        // The look's words were worked out for the surfaces the look has: they are worked out again for these, moved only as far as they must (a look whose words already read
        // on them keeps them).
        let text = readable_on(neutral.text, &[neutral.ground, neutral.sunken, neutral.sidebar, neutral.overlay, neutral.raised], NEUTRAL_TEXT_LEAST);
        Theme { text, ..neutral }.inked(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn derived() -> impl Iterator<Item = &'static Scheme> {
        schemes::all().iter().filter(|scheme| matches!(scheme.chrome, Chrome::Derived { .. }))
    }

    #[test]
    fn the_two_looks_cursio_began_with_are_their_own_neutral_chrome() {
        for family in [Appearance::Dark, Appearance::Light] {
            let own = Theme::from_scheme(schemes::default_for(family));
            assert_eq!(own.with_neutral_chrome(), own, "{family:?}");
        }
    }

    #[test]
    fn a_look_that_is_not_cursios_own_keeps_its_panes_and_terminal_and_takes_cursios_own_surfaces_for_the_window() {
        let mut seen = 0;
        for scheme in derived() {
            let (worn, ours) = (Theme::from_scheme(scheme), Theme::from_scheme(schemes::default_for(scheme.family)));
            let neutral = worn.with_neutral_chrome();
            seen += 1;
            assert_eq!((neutral.ground, neutral.sidebar, neutral.overlay, neutral.sunken, neutral.bar), (ours.ground, ours.sidebar, ours.overlay, ours.sunken, ours.bar), "{}", scheme.name);
            assert_eq!((neutral.tint, neutral.scrim, neutral.overlay_border), (ours.tint, ours.scrim, ours.overlay_border), "{}", scheme.name);
            assert_eq!((neutral.term, neutral.raised, neutral.card, neutral.accent), (worn.term, worn.raised, worn.card, worn.accent), "{}: the panes are the look's", scheme.name);
            assert_eq!((neutral.scheme, neutral.appearance), (worn.scheme, worn.appearance), "{}: it is still the look that is worn", scheme.name);
        }
        assert!(seen > 10, "the looks were walked: {seen}");
    }

    #[test]
    fn the_words_of_every_look_read_on_the_neutral_surfaces_they_stand_on() {
        for scheme in derived() {
            let neutral = Theme::from_scheme(scheme).with_neutral_chrome();
            for (name, ink, least) in [("text", neutral.text, 4.5), ("text_dim", neutral.text_dim, 4.5), ("text_faint", neutral.text_faint, 4.5)] {
                for (surface_name, surface) in [("ground", neutral.ground), ("sidebar", neutral.sidebar), ("overlay", neutral.overlay), ("sunken", neutral.sunken)] {
                    let read = contrast(over(ink, surface), surface);
                    assert!(read >= least, "{}: {name} reads {read:.2} on {surface_name}", scheme.name);
                }
            }
        }
    }

    #[test]
    fn the_glass_is_made_from_the_neutral_surfaces_when_the_window_is_not_tinted() {
        let tone = |colour: Hsla| (colour.h, colour.s, colour.l);
        for scheme in derived() {
            let (worn, ours) = (Theme::from_scheme(scheme), Theme::from_scheme(schemes::default_for(scheme.family)));
            let glass = worn.with_neutral_chrome().glassy();
            assert_eq!(tone(glass.glass_fills.side), tone(ours.sidebar), "{}: the list at the side", scheme.name);
            assert_eq!(tone(glass.glass_fills.well), tone(ours.sunken), "{}: a well", scheme.name);
            assert_eq!(tone(glass.glass_fills.panel), tone(worn.raised), "{}: a panel beside the panes is the look's own, as the panes are", scheme.name);
            assert_eq!(tone(glass.ground), tone(ours.ground), "{}: the window", scheme.name);
        }
    }
}
