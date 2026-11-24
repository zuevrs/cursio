//! Tests only: what a Thread's view holds of the settings that the window gives every open Thread (`Workspace::apply_config`), one line for each, so that a test outside this module can compare the
//! views that draw a Thread's rows: the Thread's own and the one of an open side card (b2958).

use super::*;

impl ChatView {
    /// What this view holds for each setting that the window pushes into every Thread, by the name that `apply_config` has for it, in the words of the debug form.
    pub(crate) fn settings_held(&self) -> Vec<(&'static str, String)> {
        vec![
            ("this_mac", self.this_mac.clone()),
            ("web_links", format!("{:?}", self.web_links)),
            ("thoughts_shown", format!("{:?}", self.thought_rows)),
            ("calls_grouped", format!("{:?}", self.calls)),
            ("hide_calls", format!("{:?}", self.hide_calls)),
            ("new_page", self.new_page.to_string()),
            ("column_look", format!("{:?}", self.column_look)),
            ("send_keys", format!("{:?}", self.send_choice)),
            ("draws_visuals", self.draws_visuals.to_string()),
        ]
    }
}
