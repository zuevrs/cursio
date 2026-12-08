//! The Board's filter on its first lane: what waits for the person, kept to what one Automation made. A night of runs leaves many cards under `Needs you`, and the person who wants
//! to read what the nightly one left says `from this Automation`. It is chips in the header row (`Workspace::automation_chips`), one for each Automation that made a card of the lane, and no
//! panel of its own. The other lanes are not touched, and neither is the number on the bar's button (`Workspace::board_alerts` lays the Board out with no filter): the filter is a way to
//! read the lane, and the person is still told how many things wait.
//!
//! What is decided here is data in and data out, so that a test makes the tabs up: which Automations made the cards of the lane (`names_of`) and which cards the filter takes out of the
//! Board (`keep_from`). Which run made which pane is `Workspace::automation_of_tab`, from the history of the runs, and a helper's card is its Manager's (`made_by`).

use super::*;

/// How many Automations the header offers as chips; a lane that holds the work of more is read as a whole.
const MOST_CHIPS: usize = 4;

/// The most letters of an Automation's name that a chip says.
const NAME_MOST: usize = 24;

/// What the header row says of the filter: the Automations that made the cards of the first lane, and which of them is on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct FromChips {
    pub(super) names: Vec<String>,
    pub(super) on: Option<String>,
}

/// The Automation that made the card at `ix`: the one that made its tab (`direct[ix]`), else the one that made the card it stands under, so that a question of a helper that an Automation's
/// agent started is read with the Automation's own cards. None for a card that no Automation made.
pub(super) fn made_by(placed: &[Placed], direct: &[Option<String>], ix: usize) -> Option<String> {
    let mut at = ix;
    // A family is no deeper than the cards there are; the bound keeps a head that stands in a circle from going round for ever.
    for _ in 0..=placed.len() {
        if let Some(name) = direct.get(at).and_then(|by| by.as_ref()) {
            return Some(name.clone());
        }
        at = placed.get(at)?.head?;
    }
    None
}

/// The Automations that made the cards of the first lane, each once, in the order of the tabs. `made_by[ix]` is the Automation that made the tab at `ix`; a card of another lane is not
/// counted, and nor is a tab of plain shells, which has no card.
pub(super) fn names_of(placed: &[Placed], made_by: &[Option<String>]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (tab, by) in placed.iter().zip(made_by) {
        if tab.shell || tab.column != Column::NeedsInput {
            continue;
        }
        if let Some(name) = by
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    names
}

/// The filter that stands: `from` where an Automation of that name made a card of the first lane (`names`), else none. A filter for an Automation that has no card in the lane any
/// more would show the lane empty while other cards wait, and no chip would be left to let it go.
pub(super) fn effective(names: &[String], from: Option<&str>) -> Option<String> {
    from.filter(|from| names.iter().any(|name| name == from)).map(str::to_string)
}

/// Takes out of the Board the cards of the first lane that the Automation `from` did not make: each is marked as having no card (`Placed::shell`), as a tab of plain shells is, so that
/// the lane, its head's number and the keys that walk it all say the same. A card of another lane stays, whoever made it.
pub(super) fn keep_from(placed: &mut [Placed], made_by: &[Option<String>], from: &str) {
    for (tab, by) in placed.iter_mut().zip(made_by) {
        if !tab.shell && tab.column == Column::NeedsInput && by.as_deref() != Some(from) {
            tab.shell = true;
        }
    }
}

impl Workspace {
    /// The first lane is kept to the Automation `from`, or shows every card again (`None`).
    pub(super) fn board_from(&mut self, from: Option<String>, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        overview.from = from;
        cx.notify();
    }

    /// The chips of the filter, for the header row: the word `From` and one chip for each Automation that made a card of the first lane, the one that is on filled. A press on a chip
    /// that is off keeps the lane to that Automation; a press on the one that is on lets the filter go. Nothing where no Automation made a card of the lane, so that a person who
    /// has none sees no change.
    pub(super) fn automation_chips(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let Some(overview) = self.overview.as_ref() else {
            return Vec::new();
        };
        let chips = overview.chips.borrow().clone();
        if chips.names.is_empty() {
            return Vec::new();
        }
        let theme = self.theme;
        let word = div().flex_none().text_size(px(13.0)).text_color(theme.text_faint).child(tr!("From"));
        let mut row = vec![probe::named(word, || "overview-from-word".to_string()).into_any_element()];
        for (at, name) in chips.names.iter().enumerate().take(MOST_CHIPS) {
            let on = chips.on.as_deref() == Some(name.as_str());
            let kind = if on { widgets::Kind::Secondary } else { widgets::Kind::Quiet };
            let label = crate::graphemes::head(name, NAME_MOST).to_string();
            let pressed = name.clone();
            let chip = widgets::button(("overview-from", at), label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.board_from(if on { None } else { Some(pressed.clone()) }, cx);
            }));
            row.push(probe::named(chip, move || format!("overview-from-{at}")).into_any_element());
        }
        row
    }
}
