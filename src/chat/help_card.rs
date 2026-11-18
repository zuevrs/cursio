//! What `/help` lists (b2401): the commands of a Thread at the time it was asked, as a row of the Thread that the window makes. It is made of the rows that the `/` menu lists for a bare slash,
//! so the card and the menu say the same. It is no part of the agent's own session, so a Thread that is loaded from the agent's file has none, and it is not kept.

/// One command of the card: its name with the slash before it, and what it says of itself.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub struct HelpRow {
    pub name: String,
    pub note: String,
}

/// The commands of a Thread: the window's own, and then the agent's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub struct HelpCard {
    /// What the Thread calls its agent: the head of the agent's part.
    pub who: String,
    pub window: Vec<HelpRow>,
    pub agent: Vec<HelpRow>,
}

impl HelpCard {
    /// The line that a script reads the card by: whose Thread it is, and how many commands each part has.
    pub fn line(&self) -> String {
        format!("help of {}: {} of the window, {} of the agent", self.who, self.window.len(), self.agent.len())
    }
}
