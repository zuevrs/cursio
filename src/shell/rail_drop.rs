//! Files let go on a tile of the rail: the tile's card opens with the paths in its reply, as words, and nothing is sent. The person reads them, adds what they
//! want to say, and sends it with the key that sends; a drop that is sent by itself would be a file in an agent's hands that nobody looked at.

use super::*;
use std::path::PathBuf;

impl Shell {
    /// Files were let go on the tile of `key`: its card opens with the keyboard in the reply, and the paths are in it as words (`rail::drop_text`). A tile whose card has
    /// no reply (an agent that runs outside Cursio, a computer that cannot be reached, the schedules' runs) takes nothing: its bubble never said it would, and a drop
    /// that comes another way than the pill's own (a script's `raildo drop`) is looked at again here.
    pub(super) fn drop_on_tile(&mut self, key: rail::Key, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let takes = self.rail_entries(cx).iter().any(|agent| agent.key == key && rail::takes_a_drop(agent));
        if !takes || paths.is_empty() {
            return;
        }
        self.open_card(key, window, cx);
        // The card's window is there once the rail has been put in order, as the keyboard is given to it.
        cx.defer_in(window, move |this, _, cx| this.put_in_the_reply(&paths, cx));
    }

    /// The paths go into the reply of the card that is open, and the keyboard with them, for what the person writes next.
    fn put_in_the_reply(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let (Some(handle), Some(view)) = (self.rail.card_handle(), self.rail.card_view()) else {
            return;
        };
        let _ = handle.update(cx, |_, window, cx| {
            view.update(cx, |card, cx| card.drop_paths(paths, window, cx));
        });
    }
}
