//! The miniature of Classic shows what the Classic window shows. On Windows the window lays the scheme's own solid ground over whatever the system draws behind it, Mica included
//! (`glass::sees_through`), so a miniature that drew the grey of Mica for it drew a window that nobody has: it is the solid ground and the scheme's own words wherever the window
//! sees nothing of its backdrop.

use super::*;
use crate::settings_ui::miniature::ground_of;

#[test]
fn the_classic_miniature_over_mica_is_the_solid_ground_and_the_words_of_the_scheme_in_every_scheme() {
    for scheme in schemes::all() {
        let plain = Theme::from_scheme(scheme);
        let card = classic_look(plain, Backdrop::Mica);
        assert_eq!(ground_of(&card), Hsla { a: 1.0, ..design::fill(&plain, Tone::Ground) }, "{}: the ground of the Classic miniature over Mica is the scheme's own, solid", scheme.name);
        assert_eq!((card.text, card.text_dim, card.text_faint), (plain.text, plain.text_dim, plain.text_faint), "{}: and its words are the scheme's, not words moved to read on a grey", scheme.name);
        assert_eq!(classic_look(plain, Backdrop::Solid), plain, "{}: over nothing the look is the scheme as it is", scheme.name);
    }
}
