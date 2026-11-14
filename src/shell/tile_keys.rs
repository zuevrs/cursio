//! The keys of the rail's tiles: Ctrl-Opt-1 to Ctrl-Opt-9 open the card of the first nine tiles, in the order they are drawn, from any app, as Ctrl-Opt-I
//! opens the card of the one that wants the person most. A key is held only for a tile that is drawn and is given back when the tile goes
//! (`rail::keep_tile_keys`); one that another program has is not shown on the tile's bubble, and says nothing.

use super::*;

/// What the system gave for the key of each tile, from the first, and how many tiles the rail drew the last time it was put in order: the keys follow them.
#[cfg(target_os = "macos")]
#[derive(Default)]
pub(super) struct Held {
    keys: Vec<Option<hotkey::Registration>>,
    tiles: usize,
    /// A scripted run asks the system for no key, so a script that wants the keys on the bubbles for a picture says so (`raildo keys on`).
    pretend: bool,
}

impl Shell {
    /// Brings the keys of the tiles in line with the tiles the rail draws (`tiles`), and tells the bubbles which of them work. A test and a script touch no
    /// key of the system; with the keys off in the settings, the rail off, or a shortcut being recorded, none is held.
    #[cfg(target_os = "macos")]
    pub(super) fn keep_tile_keys(&mut self, tiles: usize) {
        self.tile_keys.tiles = tiles;
        let on = self.config.rail.tile_keys && self.config.rail.show != Show::Never && !self.shortcuts_paused && !self.scripted;
        rail::keep_tile_keys(&mut self.tile_keys.keys, on, tiles, |number| {
            let slot = hotkey::Slot::tile(number)?;
            let key = rail::tile_hotkey(number)?;
            hotkey::register(slot, key, summon::TILE_KEYS[number - 1]).ok()
        });
        if self.tile_keys.pretend {
            rail::tile_keys_work(&vec![Some(()); tiles.min(rail::TILE_KEYS)]);
        } else {
            rail::tile_keys_work(&self.tile_keys.keys);
        }
    }

    /// A script's `raildo keys on`: the bubbles of the tiles show their keys as if the system had given them all, and `off` takes them away again.
    #[cfg(target_os = "macos")]
    pub(super) fn pretend_tile_keys(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.tile_keys.pretend = on;
        self.refresh_rail(window, cx);
    }

    /// The shortcuts of the config are being registered again: the keys of the tiles go back first, so that a key a person chose for something else
    /// is theirs, and are asked for again after the others (`keep_tile_keys`), for the tiles that are drawn.
    #[cfg(target_os = "macos")]
    pub(super) fn give_back_tile_keys(&mut self) {
        self.tile_keys.keys.clear();
    }

    /// The tiles the rail was last put in order with, which the keys were asked for.
    #[cfg(target_os = "macos")]
    pub(super) fn tiles_with_keys(&self) -> usize {
        self.tile_keys.tiles
    }

    /// The key of the `number`th tile (counting from 1): the card of that tile, with the keyboard, as the inbox key brings the first; the same key again puts
    /// it away, and a number that has no tile drawn does nothing.
    pub(super) fn open_tile(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        let agents = self.rail_entries(cx);
        let brought = self.rail_card.clone().filter(|_| self.rail_inbox);
        match rail::tile_key(&agents, number, brought.as_ref()) {
            rail::TileKey::Open(key) => self.open_card(key, window, cx),
            rail::TileKey::Close => {
                self.rail_card = None;
                self.refresh_rail(window, cx);
            }
            rail::TileKey::Nothing => {}
        }
    }
}
