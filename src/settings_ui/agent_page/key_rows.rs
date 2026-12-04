//! The rows of the keys of the agent's own settings file that a press changes, in the group `Files` of the fold `More`, under the row of the file: Cursor Agent's Vim keys and thinking, pi's theme and
//! its hiding of thinking (`crate::agent_page::file_keys` says which, and what each stands for; this file draws them). Each is the kit's one row: the name, the one line of what it changes and where
//! the value comes from, and at the right the library's switch or the select of the page. A press goes through the one writer of the settings sheet (`agent_sheet::write`, from `starts`), with an
//! `Undo` in the line under the row, and the row says what the file holds after it, read again; a file that cannot be read, or whose folder is not there, has the value said and nothing to press.
//! The controls are the page's own: no control is new here.

use super::starts::Said;
use super::*;
use crate::agent_page::file_keys::{self as model, Control};
use crate::agent_page::starts::{Choice, Source, Writes};

/// The name that the menu of a key is known by to a script: a name of a select is `'static` (`controls::select`), so each key that has a menu has its own.
fn menu_name(id: &str) -> &'static str {
    match id {
        "theme" => "agent-page-key-theme",
        _ => "agent-page-key-menu",
    }
}

impl SettingsView {
    /// The rows of the keys that a press changes, for the agent of `data`: none for an agent that has none.
    fn agent_page_key_rows(&self, data: &Data) -> Vec<model::KeyRow> {
        let facts = data.facts.as_ref();
        let unreadable = data.file.as_ref().and_then(|file| match &file.state {
            FileState::Unreadable(why) => Some(why.as_str()),
            _ => None,
        });
        let label = data.file.as_ref().map(|file| file.label.as_str());
        model::rows(data.vendor, facts.map_or(&[][..], |facts| facts.settings.as_slice()), label, facts.is_some_and(|facts| facts.can_change()), unreadable)
    }

    /// The lines of the rows, each with what the last press on it did under it.
    pub(super) fn agent_page_key_lines(&self, data: &Data, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut lines: Vec<AnyElement> = Vec::new();
        for row in &self.agent_page_key_rows(data) {
            lines.push(self.agent_page_key_row(data.vendor, row, cx));
            lines.extend(self.agent_page_key_said(data.vendor, row.id, cx));
        }
        lines
    }

    fn agent_page_key_row(&self, vendor: VendorId, row: &model::KeyRow, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = row.id;
        // A name that a script knows is made of words and hyphens, as every other name of the page is: the id `hide_thinking` is `hide-thinking` there.
        let name = format!("agent-page-key-{}", id.replace('_', "-"));
        let ink = if matches!(row.source, Source::Unreadable(..)) { theme.warn } else { theme.text_dim };
        let hint = Some((SharedString::from(format!("{} \u{b7} {}", row.about, row.source.words(vendor.spec().display_name))), ink));
        let (control, flip): (AnyElement, Option<Flip>) = match &row.control {
            Control::Switch { on } => {
                let switched = self.switched(SharedString::from(name.clone()).into(), name.clone(), *on, move |this, now, cx| this.agent_page_flip_key(vendor, id, now, cx), cx);
                (switched.el.into_any_element(), Some(switched.flip))
            }
            Control::Menu { choices, lit, stands } => (self.agent_page_key_menu(vendor, id, choices, *lit, stands, cx), None),
            Control::Said { words } => (self.more_value(format!("{name}-value"), words.clone()), None),
        };
        let line = Row { flip, ..self.more_row(row.title, hint, control) };
        self.more_line(format!("{name}-row"), line)
    }

    /// The select of a key that is one of a few words: the entry `Default` takes the key out of the file. A press on the entry that is lit changes nothing.
    fn agent_page_key_menu(&self, vendor: VendorId, id: &'static str, choices: &[Choice], lit: Option<usize>, stands: &str, cx: &mut Context<Self>) -> AnyElement {
        let name = menu_name(id);
        let labels: Vec<SharedString> = choices.iter().map(|choice| SharedString::from(choice.shown.clone())).collect();
        let values: Vec<Option<String>> = choices.iter().map(|choice| choice.value.clone()).collect();
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if Some(at) == lit {
                return;
            }
            if let Some(value) = values.get(at).cloned() {
                this.update(cx, |this, cx| this.agent_page_start_pick(vendor, Writes::File(id), value, cx));
            }
        };
        controls::select(name, labels, lit, self.theme, on_pick).empty(SharedString::from(stands.to_string())).within(self.scroll.bounds()).stop(self.stop(name, cx)).into_any_element()
    }

    /// What the last press on the key `id` did: the sentence, with `Undo` where the key can be put back as it was.
    fn agent_page_key_said(&self, vendor: VendorId, id: &'static str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let agent = vendor.spec().display_name;
        let (_, said) = self.catalogue.agent_page.said.iter().find(|(held, _)| *held == id)?;
        Some(match said {
            Said::Wrote(_) => self.agent_page_start_done(vendor, id, tr_f!("Saved. {agent} reads it the next time it starts", agent = agent), true, cx),
            Said::PutBack => self.agent_page_start_done(vendor, id, tr_f!("Put back. {agent} reads it the next time it starts", agent = agent), false, cx),
            Said::Refused(words) => self.agent_page_start_says(format!("agent-page-{}-refused", id.replace('_', "-")), words.clone(), theme.warn),
            Said::Took(_) | Said::Absent => return None,
        })
    }

    /// The rows for a script and a test: `key ID: switch on | where the value comes from`, `key ID: menu WORD | where | the words of the menu`, or `key ID: said WORDS | where`.
    pub(super) fn agent_page_key_describe(&self, data: &Data) -> String {
        let agent = data.vendor.spec().display_name;
        let mut out = String::new();
        for row in &self.agent_page_key_rows(data) {
            let (kind, value, menu) = match &row.control {
                Control::Switch { on } => ("switch", String::from(if *on { "on" } else { "off" }), String::new()),
                Control::Menu { choices, lit, stands } => {
                    let chip = lit.and_then(|at| choices.get(at)).map_or(stands.as_str(), |choice| choice.shown.as_str());
                    let words: Vec<&str> = choices.iter().map(|choice| choice.shown.as_str()).collect();
                    ("menu", chip.to_string(), format!(" | {}", words.join(", ")))
                }
                Control::Said { words } => ("said", words.clone(), String::new()),
            };
            out.push_str(&format!("    key {}: {kind} {value} | {}{menu}\n", row.id, row.source.words(agent)));
        }
        out
    }
}
