//! The edge under the head of a page, without a window: when the body has moved far enough to cast it and how dark its shadow starts. (What is painted is
//! read on a picture; this host draws none.)

use super::*;
use crate::settings_ui::head_edge::head_shadow;

#[test]
fn the_head_casts_nothing_at_the_top_of_a_page_and_a_shadow_once_the_rows_have_gone_up_under_it() {
    // The numbers are those of Rex Beta's page head: black at 7 per cent on a light scheme and 18 on a dark one (pack_zone_s04, S4-SH09).
    assert_eq!(head_shadow(0.0, false), None, "at the top of a page there is nothing under the head");
    assert_eq!(head_shadow(-1.0, true), None, "a point of give is no scroll: the same rule as the list of pages");
    assert_eq!(head_shadow(-2.0, false), Some(0.07));
    assert_eq!(head_shadow(-640.0, false), Some(0.07), "how far it went does not change the shadow");
    assert_eq!(head_shadow(-2.0, true), Some(0.18), "a dark look takes more black to be seen at all");
}
