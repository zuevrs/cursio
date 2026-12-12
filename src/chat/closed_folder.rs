//! The note of a folder that macOS keeps from the app (`acp/engine/folder.rs`): its words are said here, once, so that the engine makes the note and the window knows it again by them and gives
//! it its one button (`chat_ui/notes/closed_folder.rs`), as it knows the note of an instruction file (`instruction_note`). A note carries no mark of what it is, only its words, and they are in the
//! language of the program that said them: a window that speaks Russian is shown the note that a server in English made as well as the one that it made itself.

/// The words of the note, with `{shown}` where the folder stands as the Thread shows it. They name the pane that allows the folder, and the button of the note opens it.
pub const KEPT_BY_MACOS: &str = tr_const!("macOS keeps {shown} from Cursio, so the agent cannot work there. Open System Settings, Privacy & Security, Files & Folders, switch Cursio on, then start a new Thread.");

/// The note for the folder `shown`, in the language of this program (a server that has no window says it in English).
pub fn kept_by_macos(shown: &str) -> String {
    crate::i18n::told(KEPT_BY_MACOS, &[], &[("shown", &shown)])
}

/// Whether `text` is the note that `kept_by_macos` makes, for any folder, in English or in the language of this window.
pub fn is_kept_by_macos(text: &str) -> bool {
    [KEPT_BY_MACOS, crate::i18n::text(KEPT_BY_MACOS)].into_iter().any(|template| made_from(template, text))
}

/// Whether `text` is `template` with its one hole filled by a name: it begins and ends as the template does, and has something between.
fn made_from(template: &str, text: &str) -> bool {
    let Some((head, tail)) = template.split_once("{shown}") else { return false };
    text.len() > head.len() + tail.len() && text.starts_with(head) && text.ends_with(tail)
}
