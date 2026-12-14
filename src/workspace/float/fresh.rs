//! `New floating pane` (b2273; Rex's `pane.new_floating`, its words `popup scratchpad`): a new shell in the folder of the pane under it, floating in the
//! next free corner at once.
//!
//! `pop_out` takes a pane OUT of the split, so it refuses the last tiled pane (`refusal`: "A tab keeps one pane in its split") and a tab with one pane could
//! never have a float. This starts a pane that was never in the split: the split is not touched, so a tab with one pane has a float too. A shell only (a Thread
//! never starts floating), the cap of three floats and the ring on the pane it floats over (`Float::owner`) are the floats' own, and there is no setting and
//! no key.

use super::*;

impl Workspace {
    /// `New floating pane` from the palette: over the pane that is under the keyboard, which is the tiled pane that has it, or the one that a float with it
    /// floats over. Whether a float was made.
    pub(in crate::workspace) fn new_floating_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let under = self.float.lead(tab);
        self.new_floating_pane_over(under, window, cx)
    }

    /// A new shell is started in the folder of the pane `pane` (or of the pane that it floats over, where it is a float itself), floats over that pane in the
    /// first corner that no float of its tab has, and has the keyboard. A tab keeps three floats at most: the note says so and no shell is started. Whether a
    /// float was made.
    pub(in crate::workspace) fn new_floating_pane_over(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tab_of_pane(pane) else { return false };
        let (tab_id, under, taken) = {
            let tab = &self.tabs[ix];
            let under = match self.float.get(tab.id, pane) {
                Some(float) => self.float.owner(tab, float),
                None => pane,
            };
            (tab.id, under, self.float.of(tab.id).iter().map(|float| float.corner).collect::<Vec<Corner>>())
        };
        // Only the cap and the room can refuse, whatever the split holds: `refusal` takes the tiled panes first, and two are enough for it.
        if let Some(why) = self.float_refusal(2, taken.len()) {
            self.say_here(why.words().to_string(), true, cx);
            return false;
        }
        let folder = self.folder_of_pane(under, cx).or_else(start_directory);
        let id = self.spawn_pane(folder, None, window, cx);
        self.float.add(tab_id, Float { pane: id, corner: model::free_corner(&taken), size: None, owner: under, home: None, minimized: false });
        self.tabs[ix].focused = id;
        self.after_float(window, cx);
        true
    }

    /// The line `New floating pane` of the menu of the pane `id`: greyed, with the reason, where its tab keeps three floats already or has no room across for one.
    pub(in crate::workspace) fn new_float_line(&self, id: PaneId) -> Option<menus::MenuLine> {
        let tab = self.tabs.get(self.tab_of_pane(id)?)?;
        let why_not = self.float_refusal(2, self.float.of(tab.id).len()).map(Refusal::words);
        Some(menus::MenuLine {
            enabled: why_not.is_none(),
            why_not,
            ..menus::MenuLine::new(tr!("New floating pane"), "float-new", "", menus::LineDo::Pane(PaneDo::NewFloat)).with_icon(menus::picture::NEW_FLOAT)
        })
    }
}
