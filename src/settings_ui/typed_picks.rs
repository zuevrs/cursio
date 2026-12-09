//! What the three text areas of Settings (`Custom instructions` and the two asks of `Commit and pull request asks`) still owe the file when the window is put away.
//!
//! They are written when the keyboard leaves the area or `Use` is pressed. A window that is closed with the keyboard still in one (Command W, the red button, the
//! cross, Escape on the page) is dropped, and a drop sends no word of the keyboard leaving, so what was typed went with it. The shell asks for what is owed before it lets
//! the window go (`Shell::put_the_settings_away`); this is the one place that says which picks those are, and they are the very picks that `Use` makes.

use super::*;

impl SettingsView {
    /// The picks that what is typed in the text areas comes to, for each one whose text is not what the file says already. None where nothing was typed.
    pub(crate) fn typed_picks(&self, cx: &gpui_kit::App) -> Vec<Pick> {
        self.instructions_owed(cx).into_iter().chain(self.asks_owed(cx)).collect()
    }
}
