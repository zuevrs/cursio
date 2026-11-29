//! The small picture of where a pane stands among the others of its tab (Rex Beta's `PaneMinimap`: a card 76 points wide, a tile for each pane laid out as the window lays
//! them out, the pane the card is for lit and the others quiet). It hangs from the tile of a pane's head as the tile's tooltip, so that a pane the pointer rests on says which
//! one of the tab's panes it is, and a zoomed pane says where it stands among the ones that are put away. A tab of one pane has no picture: there is nothing to say.
//! The geometry (`picture`) is a plain function of the places the panes have, so that it is tested with no window; the card is `widgets::tip_picture`.

use super::*;
use crate::design::{Form, Shaped};

/// How wide the picture is, in points (Rex's `PaneMinimap` width).
pub(super) const WIDTH: f32 = 76.0;
/// How far a tile is drawn in from the edge of its pane's place, so that two panes that touch are two tiles with a line of room between them.
pub(super) const INSET: f32 = 1.0;
/// How low and how high the picture may be: a tab as wide as a screen and one as tall as a pole are both a picture, and neither is a hair or a column.
pub(super) const LOWEST: f32 = 16.0;
pub(super) const HIGHEST: f32 = 2.0 * WIDTH;
/// How strong the tile of the pane the card is for is drawn, and the tiles of the others, as parts of the text colour.
const LIT: f32 = 0.55;
const QUIET: f32 = 0.22;

/// One pane's tile, in the picture's own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tile {
    pub pane: PaneId,
    pub at: Rect,
}

/// The picture of a tab: its size and the tile of each of its panes, in the order the panes were given.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Minimap {
    pub size: (f32, f32),
    pub tiles: Vec<Tile>,
}

/// The picture of the panes `panes` (each with the place the window gives it) for the pane `this`: none where there is nothing to compare it with (it is the only pane), where it is not
/// among them (a floating pane is in no tree), or where the places have no room.
pub(super) fn picture(panes: &[(PaneId, Rect)], this: PaneId) -> Option<Minimap> {
    if panes.len() < 2 || !panes.iter().any(|(pane, _)| *pane == this) {
        return None;
    }
    let left = panes.iter().map(|(_, rect)| rect.x).fold(f32::INFINITY, f32::min);
    let top = panes.iter().map(|(_, rect)| rect.y).fold(f32::INFINITY, f32::min);
    let right = panes.iter().map(|(_, rect)| rect.right()).fold(f32::NEG_INFINITY, f32::max);
    let bottom = panes.iter().map(|(_, rect)| rect.bottom()).fold(f32::NEG_INFINITY, f32::max);
    let (whole_w, whole_h) = (right - left, bottom - top);
    if !(whole_w.is_finite() && whole_h.is_finite() && whole_w > 0.0 && whole_h > 0.0) {
        return None;
    }
    let height = (whole_h * WIDTH / whole_w).clamp(LOWEST, HIGHEST);
    let (across, down) = (WIDTH / whole_w, height / whole_h);
    let tiles = panes
        .iter()
        .map(|(pane, rect)| Tile { pane: *pane, at: drawn_in(Rect::new((rect.x - left) * across, (rect.y - top) * down, rect.w * across, rect.h * down)) })
        .collect();
    Some(Minimap { size: (WIDTH, height), tiles })
}

/// A tile drawn in by `INSET` on each side, and never to less than a point each way (a pane that has almost no room is still there, as a point).
fn drawn_in(at: Rect) -> Rect {
    let (w, h) = (at.w.max(1.0), at.h.max(1.0));
    let by_x = INSET.min((w - 1.0) / 2.0);
    let by_y = INSET.min((h - 1.0) / 2.0);
    Rect::new(at.x + by_x, at.y + by_y, w - 2.0 * by_x, h - 2.0 * by_y)
}

/// The picture as an element: the tile of `this` lit and the others quiet, in the colour of the text. Nothing in it takes a press.
pub(super) fn view(map: &Minimap, this: PaneId, theme: &Theme) -> gpui_kit::AnyElement {
    let (width, height) = map.size;
    probe::named(
        div().relative().flex_none().w(px(width)).h(px(height)).children(map.tiles.iter().map(|tile| {
            let strength = if tile.pane == this { LIT } else { QUIET };
            div().absolute().left(px(tile.at.x)).top(px(tile.at.y)).w(px(tile.at.w)).h(px(tile.at.h)).shaped(Form::Mark).bg(theme.text.opacity(strength))
        })),
        move || format!("pane-minimap-{this}"),
    )
    .into_any_element()
}

impl Workspace {
    /// Where the panes of the tab in front stand, as the window would draw them with none of them zoomed: what the window draws now, and for a zoomed tab the tree laid out in
    /// the room the zoomed pane fills (`rect`), which is the room all of them share.
    fn minimap_places(&self, rect: Rect) -> Vec<(PaneId, Rect)> {
        match self.tabs.get(self.active) {
            Some(tab) if tab.zoomed.is_some() => tab.root.layout(Rect::new(0.0, 0.0, rect.w, rect.h), pane_gap()).panes,
            _ => self.layout.panes.clone(),
        }
    }

    /// The card that the tile of the head of `id` gives (`rect` is the pane's own place): where the pane stands among the others of its tab, as a picture and in words (`Pane 2 of 3`),
    /// with what the tile says of the pane first when it has something to say (`said`). None where the tab holds no other pane, and for a pane that is in no tree.
    pub(super) fn tile_tip(&self, id: PaneId, rect: Rect, said: &str, theme: Theme) -> Option<impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static + use<>> {
        let places = self.minimap_places(rect);
        let map = picture(&places, id)?;
        let number = places.iter().position(|(pane, _)| *pane == id)? + 1;
        let place = tr_f!("Pane {number} of {total}", number = number, total = places.len());
        let (label, hint) = if said.is_empty() { (place, None) } else { (said.to_string(), Some(place)) };
        let map = std::rc::Rc::new(map);
        Some(widgets::tip_picture(label, hint, move || view(&map, id, &theme), theme))
    }
}
