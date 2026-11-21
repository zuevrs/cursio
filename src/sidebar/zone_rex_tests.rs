//! The numbers of Rex's own window for the zone of the tab list (his A1044a-b of 2026-11-21, rule 18: the shape of the app follows Rex), each one the test that was red before the number
//! went in: the one time and curve of everything that moves with the list's edge, the swipe's travel and its slope, and the glide of the window's top buttons under the pointer. The
//! numbers were read from Rex's code and are set here as Cursio's own. No window: the numbers themselves; the window's side of each is read where the window is
//! (`workspace::list_curve_tests`, `workspace::sidebar_hide_tests`, `workspace::chrome_pill_tests::rex_numbers`).

use crate::design::motion::{Curve, SIDEBAR};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// ---- the list: one curve, one time -------------------------------------------------------------------------------------------------------------

#[test]
fn the_list_takes_300_ms_on_the_curve_that_opens_and_shuts_and_everything_at_its_edge_takes_the_same() {
    assert_eq!((SIDEBAR.time, SIDEBAR.curve), (ms(300), Curve::OUT_STRONG), "the table's row for the list");
    assert_eq!(crate::widgets::MOTION, SIDEBAR.time, "what the panes, the drawer and the panel at the edge wait for is the list's own time");
    // The curve settles: most of the way is done by the middle of the time, and the end is exact.
    assert!(SIDEBAR.curve.at(0.5) > 0.85);
    assert_eq!(SIDEBAR.curve.at(1.0), 1.0);
}

