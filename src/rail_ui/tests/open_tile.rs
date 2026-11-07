//! The tile of the rail whose card is open (`build161_landing_rail` item 3, his A586 and A614: the landing's open tile is ONE lighter square with a
//! 1 px ring, ours was a lit plate with a darker tile inside it, his picture 17): a tile that has only the neutral ground of an agent without a colour
//! has none of its own then and the glyph stands on the lit plate; a tile of a colour keeps its colour.

use super::*;
use crate::theme::{Appearance, luminance};
use crate::vendors::MarkInk;
use crate::widgets::tile_look;

#[test]
fn an_open_tile_has_no_inner_square() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        // An agent with no colour of its own has the neutral card in the tile look: open, it has no ground and the plate is the one square.
        let neutral = tile_look::painted(MarkInk::Mono, false, theme, true, 0);
        assert!(neutral_ground(&neutral, theme), "the card of a mark with no colour is the neutral one");
        assert_eq!(tile_fill(true, &neutral, theme), None, "an open tile has no ground of its own: the lit plate is the one square");
        assert_eq!(tile_fill(false, &neutral, theme), Some(neutral.plate), "a tile that is not open keeps its card");
        // The other looks of the agent icons have the quiet well for it, which goes the same way.
        let quiet = widgets::Painted { plate: widgets::quiet_tile(theme), shaded: false, on: theme.text, bands: None, card: None };
        assert_eq!(tile_fill(true, &quiet, theme), None, "the quiet well of the other looks is no colour either");
        // A tile of a colour keeps its colour, open or not: the colour is what tells it.
        let coloured = tile_look::painted(MarkInk::Solid(0x5a2ee0), false, theme, true, 0);
        assert!(!neutral_ground(&coloured, theme), "a card of a colour is not the neutral one");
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
