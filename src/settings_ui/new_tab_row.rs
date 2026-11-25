//! The row `New tab opens` of the General page (`build115_new_tab_starts_calm`, t4; it stood on Appearance until build242): a Thread or a Terminal, written as
//! `new_tab`. The key was in the file and in `docs/REFERENCE.md` since `build77_thread_first`, and a person who wants a shell where a Thread opens had to
//! find it there. The row stands first under `Startup`, and under it the line names the key of the OTHER kind, which is there whichever is chosen, so that a
//! person who chose a Thread knows where the Terminal is, and the other way round.

use super::*;

/// What the search finds the row by, besides its title: the two kinds, the places that open one, and the words of a person who wants a shell.
pub(super) const NEW_TAB_WORDS: &str =
    "terminal shell new tab thread agent plain opens first plus button command t key window empty default what a new tab is option";

/// The line under the row: the key of the kind that a new tab is not, which is there either way (New Terminal and New Thread have a key of their own). A Mac says the
/// keys that it always has, and a PC the ones that the window binds there, in a PC's words (`keymap::live::keys_or`), or that the kind has no key where a person took it away.
pub(super) fn other_key(opens: config::NewTabOpens) -> String {
    other_key_as(crate::keymap::windows::windows_keys(), opens)
}

/// `other_key` for a window of a PC (`pc`) or not, so that one test says both.
pub(super) fn other_key_as(pc: bool, opens: config::NewTabOpens) -> String {
    let (keys, kind) = match opens {
        config::NewTabOpens::Thread => (crate::keymap::live::keys_or_as(pc, "new-terminal", "\u{2325}\u{2318}T"), tr!("Terminal")),
        config::NewTabOpens::Terminal => (crate::keymap::live::keys_or_as(pc, "new-thread", "\u{2325}\u{2318}N"), tr!("Thread")),
    };
    match keys {
        Some(keys) => tr_f!("{keys} opens a {kind}", keys = keys, kind = kind),
        None => tr_f!("A {kind} has no key here", kind = kind),
    }
}

impl SettingsView {
    /// The row: the two kinds as one choice, the chosen one raised, named `settings-new-tab` as a whole and `settings-new-tab-thread` and
    /// `settings-new-tab-terminal` each. What a window that a script drives has when the file says nothing is a Terminal (`Config::new_tab`), and
    /// the row shows what the window does.
    pub(super) fn new_tab_item(&self, cx: &mut Context<Self>) -> Item {
        let opens = self.config.new_tab();
        let choice = named(
            self.segments(
                "settings-new-tab",
                &[(tr!("Thread"), config::NewTabOpens::Thread), (tr!("Terminal"), config::NewTabOpens::Terminal)],
                opens,
                Pick::NewTab,
                cx,
            ),
            || "settings-new-tab".to_string(),
        );
        self.row_told(tr!("New tab opens"), Some((SharedString::from(other_key(opens)), self.theme.text_dim)), NEW_TAB_WORDS, choice)
    }
}
