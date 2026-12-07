//! The badge that says how many places back the person is after a step of Back (`Workspace.FocusHistoryBadge` of Rex Beta: the arrow that turns back, `1 place back`, the count in figures of
//! one width; b5274). The run of steps and how long it lasts are the capsule's (`nav_buttons::Walk`); the capsule says the steps of the run on its own badge where it is drawn, and this is the
//! same run said where it is not, which is every window at rest (`nav_buttons` is off until a person turns it on). It counts the places that Forward would pass over, so a step forward
//! takes one away and the badge is gone at the newest place. It takes neither the keyboard nor the pointer.

use super::*;
use crate::design::{self, Surface as _};

/// How far under the top of the panes the badge stands: over the head row of the pane in front, clear of its name at the left.
const TOP: f32 = 8.0;
/// How far the badge rises into its place as it comes in, in points.
const RISE: f32 = 4.0;
/// Its words are 11 points and its room 9 across and 6 down, as Rex Beta's badge has them.
const WORDS: f32 = 11.0;
const ACROSS: f32 = 9.0;
const DOWN: f32 = 6.0;

impl Workspace {
    /// The badge over the panes, or nothing: where the capsule is drawn it counts the run itself, and where the run is over or the person is at the newest place there is nothing to say.
    /// `area` is where the panes are. It fades in and rises a little (`design::motion::CHROME_IN`) where motion is wanted (`widgets::moves()`).
    pub(super) fn render_place_back(&self, area: Rect) -> Option<gpui_kit::AnyElement> {
        let back = self.places_back_in_run();
        let Some(back) = back else {
            probe::forget_named("place-back");
            return None;
        };
        let theme = self.theme;
        let words = tr_n!(back, "{n} place back", "{n} places back");
        let body = div()
            .elevated(&theme, design::POP)
            .px(px(ACROSS))
            .py(px(DOWN))
            .flex()
            .items_center()
            .gap(px(design::XS + 1.0))
            .text_size(px(WORDS))
            .text_color(theme.text_dim)
            .child(glyph(assets::UNDO, controls::ICON_SMALL, theme.text_dim))
            .child(div().flex_none().font_features(controls::card_kit::tabular()).child(words));
        let body = probe::named(body, || "place-back".to_string());
        let motion = design::motion::CHROME_IN;
        let body = widgets::eased(widgets::moves(), body, "place-back-in", motion.time, move |body, done| {
            body.opacity(motion.curve.at(done)).mt(px(RISE * (1.0 - done)))
        });
        Some(div().absolute().left(px(area.x)).w(px(area.w)).top(px(area.y + TOP)).flex().justify_center().child(body).into_any_element())
    }

    /// How many places back the badge says: the places that Forward would pass over, while a run of steps is on (`Walk::badge`) and the capsule is not drawn. None otherwise, and none at the
    /// newest place, where the count would be nought.
    pub(super) fn places_back_in_run(&self) -> Option<usize> {
        if self.nav_buttons_shown() || self.nav.buttons.walk.badge(widgets::now()).is_none() {
            return None;
        }
        Some(self.places_back()).filter(|back| *back > 0)
    }
}
