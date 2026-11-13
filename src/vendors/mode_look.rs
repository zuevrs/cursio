//! What KIND of mode each of an agent's modes is, for the picture that stands before it in the Thread's menus and on the chip of the bar
//! (`design39_rich_cards_modes_limits_hover`, the owner's words "иконки режимам бы тоже пригодились": MonoCode draws a lock, a pencil, a list
//! and an open lock before the same four rows). The window draws one picture for each kind (`chat_ui::mode_rows`); which of an agent's modes is
//! which kind is a fact of THAT agent, so it is a row of its card and not a guess of the window from the words of a mode (the words that the
//! chip's colour is read from stay where they are, `chat_ui::cards::risk_of`). The agent's own line about a mode is never reworded: it stands
//! under the name as the agent said it.
//!
//! A mode that the card does not name is the kind `Other` and is drawn as a quiet dot, which claims nothing. The kind of a mode is written only
//! where the agent's own words for it say it: Claude's `dontAsk` ("deny if not pre-approved") asks nothing and refuses what it was not told it may
//! do, which is none of these kinds, so it is `Other` on purpose.
//!
//! This is plain data, with no window in it, because the headless build reads the table of vendors too.

/// How an agent acts in one of its modes, as far as a picture can say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModeKind {
    /// It asks before it changes anything (a lock).
    AsksFirst,
    /// It makes the edits that are asked of it without asking about each, and asks for the rest (a pencil).
    EditsOnly,
    /// It plans and changes nothing (a list).
    Plan,
    /// A judge of the agent's own decides what is asked and what is not (a sparkle).
    Auto,
    /// It asks about nothing and is stopped by nothing (an open lock).
    FullAccess,
    /// It can only read (an eye).
    ReadOnly,
    /// The card says nothing of it (a dot).
    Other,
}

impl ModeKind {
    /// Every kind, so that a test can say each has a picture.
    pub const ALL: [ModeKind; 7] =
        [ModeKind::AsksFirst, ModeKind::EditsOnly, ModeKind::Plan, ModeKind::Auto, ModeKind::FullAccess, ModeKind::ReadOnly, ModeKind::Other];
}

/// The modes of one agent and what each is. Both lists are searched as written (an id is the agent's own word for it: `acceptEdits`,
/// `workspace-write`), the second after the first by the id of the setting too, for the agents whose sandbox or approval is a setting of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeLook {
    /// The values of the agent's `Mode` setting, each with its kind.
    pub modes: &'static [(&'static str, ModeKind)],
    /// The values of its other settings that say how far it may go: the setting's id, the value and its kind (`sandbox` and `approval`, and a
    /// collaboration mode that is a plan).
    pub others: &'static [(&'static str, &'static str, ModeKind)],
}

/// The look of an agent whose card says nothing of its modes: every row is a dot.
pub const NO_MODE_LOOK: ModeLook = ModeLook { modes: &[], others: &[] };

impl ModeLook {
    /// The kind of the value of the `Mode` setting, or none where the card does not name it (the chip of the bar then keeps the lead it had).
    pub fn mode_kind(&self, value: &str) -> Option<ModeKind> {
        self.modes.iter().find(|(id, _)| *id == value).map(|(_, kind)| *kind)
    }

    /// The kind of a value of another setting (`setting` is its id), or none where the card does not name it.
    pub fn other_kind(&self, setting: &str, value: &str) -> Option<ModeKind> {
        self.others.iter().find(|(id, word, _)| *id == setting && *word == value).map(|(_, _, kind)| *kind)
    }
}
