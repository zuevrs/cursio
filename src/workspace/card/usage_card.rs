//! The card that the foot opens (group 2).

use super::usage_foot::Facts;
use super::*;

pub(super) fn layer(_ws: &Workspace, _facts: &Facts, _window: &Window, _cx: &mut Context<Workspace>) -> gpui_kit::AnyElement {
    div().into_any_element()
}
