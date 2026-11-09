//! The tile of the rail whose card is open (`build161_landing_rail` item 3, his A586 and A614: the landing's open tile is ONE lighter square with a
//! 1 px ring, ours was a lit plate with a darker tile inside it, his picture 17): a tile that has only the neutral ground of an agent without a colour
//! has none of its own then and the glyph stands on the lit plate; a tile of a colour keeps its colour.

use super::*;
use crate::config::AgentIcons;
use crate::theme::{Appearance, luminance};
use crate::vendors::MarkInk;

#[test]
fn an_open_tile_has_no_inner_square() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        // An agent with no colour of its own has the quiet well: open, it has no ground and the plate is the one square.
        let neutral = widgets::painted(AgentIcons::Colour, MarkInk::Mono, theme);
        assert!(neutral_ground(&neutral, theme), "the plate of a mark with no colour is the quiet one");
        assert_eq!(tile_fill(true, &neutral, theme), None, "an open tile has no ground of its own: the lit plate is the one square");
        assert_eq!(tile_fill(false, &neutral, theme), Some(neutral.plate), "a tile that is not open keeps its plate");
        // The plain look has the quiet well for every agent, which goes the same way.
        let quiet = widgets::painted(AgentIcons::Plain, MarkInk::Solid(0x5a2ee0), theme);
        assert_eq!(tile_fill(true, &quiet, theme), None, "the quiet well of the plain look is no colour either");
        // A tile that has the colour of its agent in its plate keeps it, open or not: the colour is what tells it. (An original is put in the plate only where it is seen on the
        // quiet well as it is, so each theme is given a colour that reads on it: a light one on the dark theme and a deep one on the light theme.)
        let own = if appearance == Appearance::Dark { 0xB6B1FA } else { 0x3731F5 };
        let coloured = widgets::painted(AgentIcons::Colour, MarkInk::Solid(own), theme);
        assert_ne!(coloured.plate, widgets::quiet_tile(theme), "the colour of the original is in the plate");
        assert!(!neutral_ground(&coloured, theme), "a plate of a colour is not the neutral one");
        assert_eq!(tile_fill(true, &coloured, theme), Some(coloured.plate));
        assert_eq!(tile_fill(false, &coloured, theme), Some(coloured.plate));
        // The ring in the plate's edge reads against the PLATE: it stands on the text's side of it (lighter on a dark look, darker on a light one),
        // and the plate stands on the text's side of the pill. The edge of the pill's own tone would lie between the two, and be no line at all.
        let (pill, plate, ring) = (design::fill(&theme, Tone::Floating), design::selected(&theme, Tone::Floating), open_ring(&theme));
        let towards_text = |near: Hsla, far: Hsla| match appearance {
            Appearance::Dark => luminance(far) > luminance(near),
            _ => luminance(far) < luminance(near),
        };
        assert!(towards_text(pill, plate), "the lit plate is lighter than the pill on a dark look, darker on a light one");
        assert!(towards_text(plate, ring), "the ring is farther towards the text than the plate is");
    }
}
