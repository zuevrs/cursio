//! What is typed in the three text areas of Settings (`Custom instructions` and the two asks of `Commit and pull request asks`) and not kept yet, kept in a file of drafts after a short pause.
//!
//! The areas write the file of Settings when the keyboard leaves them or `Use` is pressed, and the shell writes what is still owed when the window is put away (`typed_picks`). A window
//! that is killed, or a Mac that loses its power, does none of these, and a text of some lines that took minutes to write was gone. So the words are also written into the folder of
//! drafts (`scrollsave`, one file for each area) when nothing has been typed for a moment, and only for as long as they are not what the file of Settings says: once they are, the
//! file is taken away. The next window starts an area with them, where `Use` is lit as it was before.

use super::*;
use crate::scrollsave;
use ask_words::Ask;
use std::path::Path;
use std::time::Duration;

/// How long the words are left alone before they are written: the typing of one line is one write.
const PAUSE: Duration = Duration::from_millis(300);

/// The text areas that keep a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Area {
    Instructions,
    Ask(Ask),
}

impl Area {
    /// What the draft of the area is called in the folder of drafts.
    pub(super) fn key(self) -> String {
        match self {
            Area::Instructions => "settings-typed:custom-instructions".to_string(),
            Area::Ask(Ask::Commit) => "settings-typed:ask-commit".to_string(),
            Area::Ask(Ask::PullRequest) => "settings-typed:ask-pull-request".to_string(),
        }
    }

    /// The words as the file of Settings keeps them (trimmed, and cut where it cuts them): what two texts are compared by.
    fn kept(self, text: &str) -> String {
        match self {
            Area::Instructions => config::instructions_of(text),
            Area::Ask(_) => config::ask_words_of(text),
        }
    }
}

/// The words that a window before left in the draft of `area`, where they are not what the file of Settings says (`said`) now. A draft that is what the file says is taken away.
pub(super) fn brought_back(state: &Path, area: Area, said: &str) -> Option<String> {
    let key = [area.key()];
    let words = scrollsave::read_draft_in(state, &key)?;
    if area.kept(&words) == area.kept(said) {
        scrollsave::clear_draft_in(state, &key);
        return None;
    }
    Some(words)
}

/// What a text area starts with: the words of a draft that a window before left, and where there are none, what the file of Settings says.
pub(super) fn start_with(area: Area, said: &str) -> String {
    scrollsave::draft_state_dir().and_then(|state| brought_back(&state, area, said)).unwrap_or_else(|| said.to_string())
}

/// Makes the draft of `area` say what is typed, or takes it away where that is what the file of Settings says (`said`), or nothing.
pub(super) fn keep(state: &Path, area: Area, typed: &str, said: &str) {
    let key = [area.key()];
    if area.kept(typed) == area.kept(said) {
        scrollsave::clear_draft_in(state, &key);
    } else {
        let _ = scrollsave::write_draft_in(state, &key, typed);
    }
}

/// The pause that the words are written after: a word typed or a change of the file of Settings begins it again.
#[derive(Default)]
pub(super) struct Keeper(Option<Task<()>>);

impl SettingsView {
    /// What each text area holds now, and what the file of Settings says of it.
    fn typed_areas(&self, cx: &gpui_kit::App) -> [(Area, String, String); 3] {
        let asked = |ask: Ask| (Area::Ask(ask), self.asks.state(ask).read(cx).value().to_string(), ask.said(&self.config).to_string());
        [(Area::Instructions, self.instructions.read(cx).value().to_string(), self.config.custom_instructions.clone()), asked(Ask::Commit), asked(Ask::PullRequest)]
    }

    /// Writes the drafts after the pause, if nothing has been typed or kept in it.
    pub(super) fn typed_kept_later(&mut self, cx: &mut Context<Self>) {
        self.typed_kept.0 = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |this, cx| this.typed_kept_now(cx));
        }));
    }

    /// Makes the drafts say what the areas hold now.
    fn typed_kept_now(&mut self, cx: &mut Context<Self>) {
        self.typed_kept.0 = None;
        let Some(state) = scrollsave::draft_state_dir() else { return };
        for (area, typed, said) in self.typed_areas(cx) {
            keep(&state, area, &typed, &said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch;

    #[test]
    fn a_draft_is_what_the_area_starts_with_unless_it_is_what_the_file_says() {
        let state = scratch::fresh("typed-kept-draft");
        keep(&state, Area::Instructions, "Answer in French.", "");
        assert_eq!(brought_back(&state, Area::Instructions, "").as_deref(), Some("Answer in French."), "words that the file does not have come back");
        assert_eq!(brought_back(&state, Area::Instructions, "Answer in German.").as_deref(), Some("Answer in French."), "and so do words that the file has other words than");
        assert!(brought_back(&state, Area::Ask(Ask::Commit), "").is_none(), "the draft of one area is not another's");

        assert_eq!(brought_back(&state, Area::Instructions, "  Answer in French.\n").as_deref(), None, "words that the file keeps as they are (trimmed) are no news");
        assert!(scrollsave::read_draft_in(&state, &[Area::Instructions.key()]).is_none(), "and their draft is taken away");
    }

    #[test]
    fn typing_back_to_what_the_file_says_takes_the_draft_away() {
        let state = scratch::fresh("typed-kept-undone");
        keep(&state, Area::Ask(Ask::PullRequest), "Open it against the base.", "");
        assert!(scrollsave::read_draft_in(&state, &[Area::Ask(Ask::PullRequest).key()]).is_some());
        keep(&state, Area::Ask(Ask::PullRequest), "Open it against the base.", "Open it against the base.");
        assert!(scrollsave::read_draft_in(&state, &[Area::Ask(Ask::PullRequest).key()]).is_none());
    }
}
