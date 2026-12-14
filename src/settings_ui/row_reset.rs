//! The small button that puts ONE row back to what the program ships (b3476, after Rex Beta's `SettingsResetButton`): a row of choices or of a number whose value is not the default has it, to the
//! left of its control, and a press takes the keys of that row out of the file (`Pick::ResetRow`), so that the default answers and the file is left without the line.
//!
//! What the default is is not written down a second time. A pick is weighed by what it makes of a file that says nothing: the config that comes of it is the default config, or it is not. A row of
//! choices is at its default when the pick of the word that is chosen weighs so, and the keys that the button takes out are the ones that any word of the row writes; a number is told by the pick
//! of the value it shows (`stepper`'s `now`). A pick that does more than set keys (it adds an entry, it follows another key) is no row of this button, and a row in `This project` has its own
//! `Reset to general`, so neither is given one. A row whose keys the file leaves out has none either, whatever the control shows: there is no line to take out.

use super::*;
use crate::config_edit::{apply, Change};
use std::cell::RefCell;
use std::collections::HashMap;

/// What a pick comes to: the keys it sets, and whether the config of a file that says only that is the config of a file that says nothing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Weight {
    pub(super) keys: Vec<(&'static str, &'static str)>,
    pub(super) is_default: bool,
}

/// `pick` weighed. A pick that is worked out once is not worked out again in this thread: a page that is drawn weighs every one of its rows each time.
pub(super) fn weigh(pick: &Pick) -> Option<Weight> {
    thread_local! {
        static KNOWN: RefCell<HashMap<String, Option<Weight>>> = RefCell::new(HashMap::new());
    }
    // What a key that the file leaves out reads as can depend on the window (`tab_words`), so the weight is kept for each kind of window.
    let name = format!("{}{pick:?}", crate::config::persons_own_window());
    if let Some(known) = KNOWN.with(|known| known.borrow().get(&name).cloned()) {
        return known;
    }
    let weight = work_out(pick);
    KNOWN.with(|known| known.borrow_mut().insert(name, weight.clone()));
    weight
}

fn work_out(pick: &Pick) -> Option<Weight> {
    let changes = pick.changes();
    let mut keys = Vec::new();
    for change in &changes {
        match change {
            Change::Set { table, key, .. } => keys.push((*table, *key)),
            // More than a row's own value: it is not a row that this button puts back.
            _ => return None,
        }
    }
    if keys.is_empty() {
        return None;
    }
    let said = apply("", &changes).ok()?;
    let nothing = Config::parse("").ok()?;
    Some(Weight { keys, is_default: reads_as(&Config::parse(&said).ok()?, &nothing) })
}

/// Whether `said` reads as `nothing`, the config of a file that says nothing: a key that the program settles when the file leaves it out (`tab_words`, on in a person's own window) reads as what it
/// settles to, so a line that only says the same is no change, and the row it belongs to is not drawn with a Reset while it stands where it came from.
fn reads_as(said: &Config, nothing: &Config) -> bool {
    let settled = |config: &Config| Config { tab_words: Some(config.tab_words()), ..config.clone() };
    settled(said) == settled(nothing)
}

/// The keys of the config that the file leaves out. A key that the program decides when the file does not (`new_tab`, `padding_x`) is `None` in the config until its line is written, and any word that
/// the row writes differs from that, so the weighing alone would call the row moved while nothing is written. The config's own dump says which are left out: a field that reads `name: None`.
pub(super) fn absent_keys(config: &Config) -> HashSet<String> {
    let dump = format!("{config:?}");
    // Each piece of the dump that stands before a `None` ends with the name of that field; the last piece has no `None` after it.
    let pieces: Vec<&str> = dump.split(": None").collect();
    pieces[..pieces.len() - 1]
        .iter()
        .map(|piece| {
            let name: String = piece.chars().rev().take_while(|letter| letter.is_ascii_alphanumeric() || *letter == '_').collect();
            name.chars().rev().collect()
        })
        .collect()
}

/// The Reset of a row of choices that stands at `current`: none while the word that is chosen is the one that a file that says nothing reads as; else every key that any word of the row writes
/// (a word that writes two keys, as the place of the tabs does, is put back whole).
pub(super) fn of_choice<T: Clone>(values: &[T], current: &T, pick: fn(T) -> Pick) -> Option<Pick> {
    let now = weigh(&pick(current.clone()))?;
    if now.is_default {
        return None;
    }
    let mut keys = now.keys;
    for value in values {
        for key in weigh(&pick(value.clone())).map(|weight| weight.keys).unwrap_or_default() {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    Some(Pick::ResetRow(keys))
}

/// The Reset of a number that shows what `now` writes: none while that is the default.
pub(super) fn of_number(now: &Pick) -> Option<Pick> {
    let weight = weigh(now)?;
    (!weight.is_default).then_some(Pick::ResetRow(weight.keys))
}

impl SettingsView {
    /// `control` with the Reset to the left of it, where `reset` is a pick: the control stays at the right edge of its row, where the controls of the rows above and below it are. A row in
    /// `This project` has none (its `Reset to general` is the project's own).
    pub(super) fn with_reset(&self, id: &'static str, control: Div, reset: Option<Pick>, cx: &mut Context<Self>) -> Div {
        let left_out = |pick: &Pick| matches!(pick, Pick::ResetRow(keys) if keys.iter().all(|(_, key)| self.absent.contains(*key)));
        let Some(reset) = reset.filter(|pick| !self.in_project() && !left_out(pick)) else { return control };
        let theme = self.theme;
        let button = named(
            controls::small_button(SharedString::from(format!("{id}-reset")), assets::UNDO, theme)
                .on(Tone::Card)
                .tip(tr!("Reset to default"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.pick(reset.clone(), cx);
                })),
            move || format!("{id}-reset"),
        );
        div().flex_none().flex().items_center().gap(px(controls::XS)).child(button).child(control)
    }
}
