//! Which ground the programs of this server chose their colours for, and which windows are drawn on the other one (b4939; Rex Beta's `RaisedTextContrastNotice`: "Another device in dark mode is using this
//! terminal, so programs chose colors for dark background. Rex raises text contrast until you use the terminal on ...").
//!
//! The server keeps ONE palette for the programs that ask a terminal for their colours (`Request::Palette`: what the window that spoke last has), and a program that starts chooses its colours for it. A second
//! window in the other mode (a laptop in the dark, a desk in the light) draws what those programs print on a ground that they did not choose for, and a grey that read on the one does not read on the other. A window of
//! this build says with its palette which ground it is drawn on (`Request::Palette::dark`), and by saying it says that it reads `Reply::ProgramsFor`: it is told which ground the programs chose for, which is the ground of
//! the window that sent the palette last, and it raises the text contrast of its panes where its own is the other. A window of an older build says no ground and is told nothing (a word that it cannot read ends
//! its conversation), and a command line is no window.
//!
//! The programs are told the same ground in their own words. One that asks to be told when the colours turn (`CSI ? 2031 h`, which pi sends at its start) is told when that ground changes (`CSI ? 997 ; 1 n`
//! for a dark one and `2 n` for a light one), one that asks for the colours as they are (`CSI ? 996 n`) is answered from it (`osc::Taps::ground`), and one that starts here is given `COLORFGBG` for it. One that
//! asks whether the mode is there at all (`CSI ? 2031 $ p`, which opencode sends at its start) is told so whether a window has spoken or not: set (`;1$y`) or reset (`;2$y`), never `not recognised`.

use super::*;

/// What the windows said of the ground they are drawn on, and the ground that the programs chose for.
#[derive(Default)]
pub(super) struct Appearances {
    /// The ground each window said it is drawn on, dark or not, with its palette. A window that said none has no entry, and is told nothing.
    pub(super) said: Mutex<HashMap<u64, bool>>,
    /// The ground that the programs chose for: the ground of the window that sent the palette last. It stays when that window goes (the server keeps the palette it sent), and is none until a window that says
    /// its ground has sent one.
    pub(super) chosen: Mutex<Option<bool>>,
}

/// What `COLORFGBG` says to a program that starts in a pane on this ground: the default text colour and the background as numbers of the sixteen colours, the way rxvt made it up and the
/// way vim, bat, delta and the like read it to choose a dark or a light theme (white on black, black on white).
pub(super) fn colorfgbg(dark: bool) -> &'static str {
    if dark { "15;0" } else { "0;15" }
}

impl Server {
    /// A window sent the palette that programs are told of (`Request::Palette`), with the ground it is drawn on where it says one: the programs that start from now choose for that ground. The windows that have said theirs are
    /// told which ground that is when it changes, and a window that says its ground for the first time (or says another) is told at once what stands.
    pub(super) fn palette_given(&self, client: &Client, dark: Option<bool>) {
        let Some(dark) = dark else {
            return;
        };
        let new_word = lock(&self.appearances.said).insert(client.id, dark) != Some(dark);
        // A change is told to every window that said its ground, this one among them.
        if self.choose(dark) {
            return;
        }
        if new_word {
            self.tell_chosen(Some(client.id));
        }
    }

    /// A connection is gone: what it said of itself goes with it. The ground that the programs chose for stays what it was, since the palette they were given stays.
    pub(super) fn forget_appearance(&self, client: &Client) {
        lock(&self.appearances.said).remove(&client.id);
    }

    /// The programs choose for this ground now. Says whether that is a change, in which case every window that has said its ground is told, and so is every pane whose program asked for it.
    fn choose(&self, dark: bool) -> bool {
        let changed = {
            let mut chosen = lock(&self.appearances.chosen);
            let changed = *chosen != Some(dark);
            *chosen = Some(dark);
            changed
        };
        if changed {
            self.tell_chosen(None);
            self.tell_panes_scheme(dark);
        }
        changed
    }

    /// The ground that the programs of this server choose their colours for, dark or not: the ground of the window that sent the palette last, and where that window said none (an older build) the
    /// background of the palette it sent. None before any palette came, and then nothing is told to a program that asks (`osc::Taps::ground`) and no variable is made up for one that starts.
    pub(super) fn ground(&self) -> Option<bool> {
        if let Some(dark) = *lock(&self.appearances.chosen) {
            return Some(dark);
        }
        lock(&self.palette).get(wire::PALETTE_BACKGROUND).map(|ground| wire::colour_is_dark([ground.r, ground.g, ground.b]))
    }

    /// Tells every pane whose program asked to be told when the colours turn dark or light (`CSI ? 2031 h`) which they are now (`CSI ? 997 ; 1|2 n`). Each pane is looked at alone and its lock is let go of
    /// before the next, as the lightening of idle panes does it.
    pub(super) fn tell_panes_scheme(&self, dark: bool) {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        for pane in panes {
            let mut guard = lock(&pane.inner);
            let inner = &mut *guard;
            inner.taps.ground = Some(dark);
            if inner.taps.scheme_notices {
                pane.reply(osc::scheme_report(dark).into_bytes());
            }
        }
    }

    /// Tells the windows that have said their ground which ground the programs chose for (`Reply::ProgramsFor`): all of them, or only the window `only`. Nothing while there is no ground that they chose for.
    fn tell_chosen(&self, only: Option<u64>) {
        let chosen = *lock(&self.appearances.chosen);
        let Some(dark) = chosen else {
            return;
        };
        let said: Vec<u64> = lock(&self.appearances.said).keys().copied().collect();
        let windows: Vec<Arc<Client>> =
            lock(&self.clients).iter().filter(|client| said.contains(&client.id) && only.is_none_or(|id| id == client.id)).cloned().collect();
        for window in windows {
            window.reply(&Reply::ProgramsFor { dark });
        }
    }
}
