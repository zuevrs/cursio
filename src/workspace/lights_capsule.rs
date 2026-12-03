//! The capsule behind the window's own buttons in the bar along the top (b4430). Rex Beta lays every group of its toolbar in a capsule while the toolbar hides, and the group of the window's three
//! buttons is one of them: the same thickness and the same fill as the capsules beside it, the buttons concentric with its ends (0x1000f9568, the rule that the pill of `chrome_pill.rs` already
//! follows at the pill's thickness). The window had them bare on the bar, beside capsules (his A1158a, picture 3). The capsule is drawn only where the buttons stand in this row: a bar that stays is
//! flat, as Rex's is, and has none; the bar at the foot leaves the buttons to the head of the first pane; a window in full screen, or one of Windows, has none of the system's. What it takes at the
//! left of the bar is what the bar's first piece keeps clear of (`bar_lead`), so that the menu of the project's chip, which hangs from that place, stands where the chip does.

use super::*;
use crate::design::{Form, Shaped, Surface, rhythm};
use crate::sidebar::reveal::{CAPSULE, EDGE, LightsSize};

/// The capsule behind the window's buttons, in design points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LightsCapsule {
    /// How thick it is: the row's capsule, as thick as the others of the row.
    pub thick: f32,
    /// How far its left edge is from the window's, and how wide it is: two pitches of the buttons and its own thickness.
    pub left: f32,
    pub width: f32,
}

impl LightsCapsule {
    /// How far its right edge is from the window's left edge.
    pub(super) fn right(self) -> f32 {
        self.left + self.width
    }
}

/// The capsule of the window's buttons for a bar that lays its pieces in capsules (`capsules`) along the top (`at_foot` is false), in a window that has the system's three buttons at its left (not one of Windows, not in
/// full screen) and no list at its left edge (`list_left` is how far the list reaches): none otherwise. `thick` is the row's capsule, `size` what the system draws the buttons at.
pub(super) fn lights_capsule_of(capsules: bool, at_foot: bool, windows: bool, fullscreen: bool, list_left: f32, thick: f32, size: LightsSize) -> Option<LightsCapsule> {
    if !capsules || at_foot || windows || fullscreen || list_left > 0.0 {
        return None;
    }
    // The buttons are the system's and are not scaled, so where they stand and how wide the capsule is are real points that the bar lays out in design ones; and the capsule they are centred in is
    // `thick` design points thick, which the interface's scale makes `lens(thick)` real ones: it is that, not `thick`, that sets how far in the first of them stands and how wide the capsule is.
    Some(LightsCapsule { thick, left: crate::scale::design(EDGE), width: crate::scale::design(size.capsule_in(crate::scale::lens(thick))) })
}

/// How far from the window's left edge the bar's first piece stands: `room`, which keeps clear of the window's buttons where they are bare, or, where they have their capsule, clear of its right edge and
/// the gap that the bar keeps between two capsules.
pub(super) fn lights_lead(room: f32, capsule: Option<LightsCapsule>) -> f32 {
    capsule.map_or(room, |capsule| room.max(capsule.right() + rhythm::BETWEEN_CAPSULES))
}

/// The capsule drawn: what floats (`Surface::plate`, the fill, rim and shadow of the capsules beside it) in a pill of the row's thickness, standing in the middle of the row's `row` points. It takes no room in the
/// row, and it is a place to take the window by, as the rest of the bar's left end is.
pub(super) fn capsule_element(theme: &Theme, capsule: LightsCapsule, row: f32) -> gpui_kit::Div {
    let plate = div().plate(theme).shaped(Form::Plate).absolute().top(px((row - capsule.thick) / 2.0)).left(px(capsule.left)).w(px(capsule.width)).h(px(capsule.thick));
    crate::caption::drags_the_window(plate)
}

impl Workspace {
    /// Whether the bar along the top lays its pieces in capsules in this frame, from the window's own facts: the strip hides and is drawn (the list of the vertical tabs is not beside it, and no sheet covers it).
    /// `render_bar` knows the same of its own locals; the window's buttons are placed before it is made, so they ask here.
    pub(super) fn bar_capsules(&self, window_width: f32) -> bool {
        let listed = self.list_edges(window_width).list() > 0.0;
        let hides = self.list_hides(window_width);
        let put_away = self.list_put_away(window_width) && !hides;
        let vertical = self.vertical() && (listed || hides || put_away);
        super::bar::strip_is_drawn(vertical, self.gallery) && self.strip_in_capsules()
    }

    /// The capsule behind the window's buttons in this frame, if the bar has one for them (`lights_capsule_of`).
    pub(super) fn lights_capsule(&self, window: &Window) -> Option<LightsCapsule> {
        let width = f32::from(crate::scale::viewport(window).width);
        lights_capsule_of(
            self.bar_capsules(width),
            self.bar_at_foot(),
            crate::caption::windows_window(),
            window.is_fullscreen(),
            self.list_edges(width).left,
            self.capsule_height(),
            self.sidebar.one_row.lights_size(),
        )
    }

    /// How thick the capsule behind the window's buttons is in this frame, in real points, where the bar has one for them, else the corner's (`CAPSULE`, which the buttons have always been placed for): what
    /// `put_the_lights` places them for.
    pub(super) fn lights_capsule_thick(&self, window: &Window) -> f32 {
        self.lights_capsule(window).map_or(CAPSULE, |capsule| crate::scale::lens(capsule.thick))
    }

    /// How far from the window's left edge the first piece of the bar along the top stands (`bar.rs`, `pad_left`): the room of the window's buttons, and where they have a capsule, the capsule's end and a gap.
    /// The menu of the project's chip hangs from there too.
    pub(super) fn bar_lead(&self, window: &Window) -> f32 {
        lights_lead(left_room(window.is_fullscreen(), crate::scale::factor()), self.lights_capsule(window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEM: LightsSize = LightsSize { diameter: 14.0, height: 16.0, pitch: 20.0 };

    #[test]
    fn the_capsule_is_two_pitches_and_its_own_thickness_wide_whatever_the_buttons_are() {
        for thick in [32.0, 34.0] {
            let capsule = lights_capsule_of(true, false, false, false, 0.0, thick, SYSTEM).expect("the bar in capsules has one");
            assert_eq!(capsule.thick, thick);
            assert!((capsule.width - (2.0 * SYSTEM.pitch + thick)).abs() < 0.01, "{capsule:?}");
            // The first button stands as far in from the capsule's end as it is from its top, so that it is concentric with the end.
            assert!((SYSTEM.pad_in(thick) - (thick - SYSTEM.diameter) / 2.0).abs() < 0.01);
        }
        let usual = lights_capsule_of(true, false, false, false, 0.0, 34.0, LightsSize::USUAL).unwrap();
        assert!((usual.width - 74.0).abs() < 0.01, "the usual buttons (12 across on a pitch of 20) in a capsule of 34: {usual:?}");
    }

    #[test]
    fn at_another_scale_of_the_interface_the_buttons_are_still_centred_in_their_capsule() {
        use crate::config::{Density, UiScale};
        for percent in [85, 125, 140] {
            crate::scale::set(UiScale(percent), Density::Comfortable);
            let scale = crate::scale::factor();
            let capsule = lights_capsule_of(true, false, false, false, 0.0, 34.0, SYSTEM).expect("the bar in capsules has one");
            // Real points: the capsule is 34 design points thick, as the chrome's own `px` draws it (to the half point), and the buttons (which the system does not scale) stand as far in from its
            // left end as from its top.
            let (width, thick) = (capsule.width * scale, crate::scale::lens(capsule.thick));
            assert!((width - (2.0 * SYSTEM.pitch + thick)).abs() < 0.05, "at {percent}: {width} real points wide, {thick} thick");
            let (first, _, placed) = lights_fit_in(23.0, SYSTEM, crate::scale::lens(34.0));
            assert!((first - EDGE - (thick - SYSTEM.diameter) / 2.0).abs() < 0.05, "at {percent}: the first button stands at {first}");
            assert!((placed - width).abs() < 0.05, "at {percent}: the placing and the drawing agree on the width, {placed} and {width}");
        }
    }

    #[test]
    fn only_a_bar_in_capsules_along_the_top_of_a_window_with_the_systems_buttons_has_one() {
        let has = |capsules, at_foot, windows, fullscreen, list_left| lights_capsule_of(capsules, at_foot, windows, fullscreen, list_left, 34.0, SYSTEM).is_some();
        assert!(has(true, false, false, false, 0.0));
        assert!(!has(false, false, false, false, 0.0), "a bar that stays is flat, and its buttons are bare as Rex's are");
        assert!(!has(true, true, false, false, 0.0), "the bar at the foot leaves the buttons to the first head");
        assert!(!has(true, false, true, false, 0.0), "a window of Windows has none of the system's");
        assert!(!has(true, false, false, true, 0.0), "in full screen the system draws them in its own bar");
        assert!(!has(true, false, false, false, 240.0), "a list at the left holds the buttons in its own row");
    }

    #[test]
    fn the_first_piece_stands_clear_of_the_capsule_by_the_gap_between_capsules_and_never_nearer_than_before() {
        let capsule = lights_capsule_of(true, false, false, false, 0.0, 34.0, SYSTEM);
        let lead = lights_lead(crate::workspace::BAR_LEFT, capsule);
        assert!(lead >= capsule.unwrap().right() + rhythm::BETWEEN_CAPSULES - 0.01, "clear of the capsule: {lead}");
        assert_eq!(lights_lead(crate::workspace::BAR_LEFT, None), crate::workspace::BAR_LEFT, "bare buttons keep the room they had");
        assert!(lead >= crate::workspace::BAR_LEFT, "the bar does not give the room back");
    }
}
