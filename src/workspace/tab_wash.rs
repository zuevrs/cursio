//! The colour a person gave a tab (`Color` in its menu, or the sheet `Mark agent...`), laid over the whole of the tab where it stands: the pill of the strip and the row of the
//! list. The tile of its mark says it in a point of the tab; the wash says it on the tab. It is a layer of the colour that lets the pill under it show through, so that the
//! pill in front and the pill that is pointed at keep their step of light and the title keeps the ink it has on a plain pill in every look. It is the person's own act, so the
//! rule that quietens the colours of the agents' pictures (`tab_icon_colour`) does not take it away.

use super::*;
use crate::design::Shaped;

/// How much of the colour the wash is: enough to be told from a plain pill at a glance, and little enough to leave the title as readable as on one.
const SHARE: f32 = 0.15;

/// The wash of `rgb` for a pill or a row with this corner, to be the FIRST child of it (it is drawn under the tile and the words that come after it).
pub(super) fn wash(rgb: u32, corner: crate::design::Corner) -> gpui_kit::Div {
    div().absolute().top_0().left_0().right_0().bottom_0().rounded_by(corner).bg(gpui_kit::Hsla::from(gpui_kit::rgb(rgb)).opacity(SHARE))
}

impl Workspace {
    /// The colour that the person gave the tab, when they gave one: the colour of the mark of the pane that names it (`naming_pane`), which is the pane that the menu of the tab marks.
    pub(super) fn tab_wash(&self, tab: &Tab) -> Option<u32> {
        self.panes.get(&self.naming_pane(tab)).and_then(|pane| pane.mark.tint_rgb())
    }
}
