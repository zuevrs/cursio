//! Deleting a custom look from the window (the bin on a look's row and ⌘⌫ in the picker, build118 t1). The picker of looks has the action on the row of every look of the
//! folder of looks (⌘⌫ with nothing typed, or the bin at the end of the row) and none on a look of Cursio's own. The window asks once, in the line
//! that other questions are asked in, and then takes the file away (`theme::custom::delete`: into the system's bin where there is one, removed
//! for good where there is not, and then the question said so and gave the file's path). It reads the folder again at once; when the window was
//! wearing the look, or `theme`, `theme_light` or `theme_dark` named it, the window goes back to Cursio's own look of the same family and says so
//! in one quiet line. Another window hears of the file going from the watcher of the folder (`shell/schemes_heard.rs`) and does what it does for
//! any file that goes.

use super::*;
use crate::palette::Ask;
use crate::theme::custom::delete::{self, Fate};
use crate::theme::{Appearance, schemes};

/// The question that is asked once before a look goes.
const ASKED: &str = "delete-look";

impl Workspace {
    /// The picker of looks (or the person's own word) asked to delete the look `id`: what is going to happen to its file is worked out and
    /// asked once. A look that is not one of the folder of looks is refused in a line, and a file that is already gone is not asked about.
    pub(super) fn ask_delete_look(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The picker was trying the look on: it is put away first, so that the window is what it was while the question stands.
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        self.ask_delete_look_with(id, None, window, cx);
    }

    /// `bin_said_no` is why the bin did not take the file when it was tried: the question is then the one for removing it for good.
    fn ask_delete_look_with(&mut self, id: &str, bin_said_no: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let dir = crate::import::schemes_dir();
        let name = schemes::find(id).map_or_else(|| id.to_string(), |scheme| scheme.name.to_string());
        let bin = if bin_said_no.is_some() { None } else { delete::system_bin() };
        match delete::plan(&dir, id, bin.as_ref()) {
            Err(refused) => self.say_here(refused.words(), true, cx),
            Ok(Fate::Gone { .. }) => self.look_deleted(id, true, false, window, cx),
            Ok(fate) => {
                // The bin that did not take it is called as the system calls it: the bin of a Mac, the Recycle Bin of Windows.
                let bin_name = delete::system_bin().map_or("bin", |bin| bin.name());
                let hint = match &bin_said_no {
                    Some(why) => tr_f!("The {bin_name} did not take it: {why}. {}", fate.question(&name), bin_name = bin_name, why = why),
                    None => fate.question(&name),
                };
                let state = if bin_said_no.is_some() { format!("{id}:for-good") } else { id.to_string() };
                let ask = Ask { what: ASKED, state, hint, preset: String::new() };
                let theme = self.theme;
                let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
                self.show_palette(palette, window, cx);
            }
        }
    }

    /// A line that was asked for has been answered: true when it was the question of this file's, which the others must not see.
    pub(super) fn look_asks_answered(&mut self, what: &str, state: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what != ASKED {
            return false;
        }
        let (id, for_good) = state.split_once(':').map_or((state, false), |(id, _)| (id, true));
        // The folder is looked at again: the file may have gone, or become something else, between the question and the answer.
        let bin = if for_good { None } else { delete::system_bin() };
        match delete::plan(&crate::import::schemes_dir(), id, bin.as_ref()) {
            Err(refused) => self.say_here(refused.words(), true, cx),
            Ok(fate) => match delete::run(&fate) {
                Ok(()) => self.look_deleted(id, matches!(fate, Fate::Gone { .. }), matches!(fate, Fate::Bin { bin: delete::Bin::Recycle, .. }), window, cx),
                // The bin would not take it: nothing is removed for good unless the person says so, so it is asked again in those words.
                Err(why) if matches!(fate, Fate::Bin { .. }) => {
                    let why = why.rsplit(": ").next().unwrap_or(&why).to_string();
                    self.ask_delete_look_with(id, Some(why), window, cx);
                }
                Err(why) => self.say_here(why, true, cx),
            },
        }
        true
    }

    /// The file of the look `id` is gone: the folder is read again, and a window that wore the look goes back to Cursio's own look of the
    /// same family, with one quiet line that says so. `was_gone` is a file that was not there when it was to be taken, and `recycled` a file that the Recycle Bin of Windows took in (the line then says where to find it).
    fn look_deleted(&mut self, id: &str, was_gone: bool, recycled: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (name, family) = schemes::find(id).map_or_else(|| (id.to_string(), Appearance::Dark), |scheme| (scheme.name.to_string(), scheme.family));
        // What the program holds is made to follow at once, as the watcher would do it in a moment (it then finds the same list).
        let _ = crate::theme::custom::reload(&crate::import::schemes_dir());
        // The look that went was taken away by this window and is told here: the watcher's word that follows (`relook`) must not say it again.
        self.look.known = schemes::all();
        let worn = self.theme.scheme == id || self.kept_scheme() == id;
        let named = |choice: ThemeChoice| matches!(choice, ThemeChoice::Scheme(word) if word == id);
        let (by_theme, by_light, by_dark) = (named(self.config.theme), named(self.config.theme_light), named(self.config.theme_dark));
        let own = schemes::default_for(family);
        if worn {
            self.look.settle();
            self.set_scheme(own, window, cx);
            self.look.remember(own);
            self.touch(cx);
        }
        // What the file says follows: a name that names no look would only fall back every time the window opens.
        if by_theme {
            cx.emit(WorkspaceEvent::Setting(Pick::Theme(ThemeChoice::from_word(own.id))));
        }
        if by_light {
            cx.emit(WorkspaceEvent::Setting(Pick::ThemeLight(ThemeChoice::Auto)));
        }
        if by_dark {
            cx.emit(WorkspaceEvent::Setting(Pick::ThemeDark(ThemeChoice::Auto)));
        }
        let said = deleted_words(&name, own.name, was_gone, recycled, worn || by_theme || by_light || by_dark);
        self.say_here(said, false, cx);
        cx.notify();
    }
}

/// What is said when the file of a look is gone: whole sentences, the one about the window is part of the sentence it follows, not a piece put after it. A file that the Recycle Bin of Windows
/// took in is told with where it is, since the bin has no folder that a person could look in by the name of the look.
fn deleted_words(name: &str, own: &str, was_gone: bool, recycled: bool, window_changed: bool) -> String {
    match (was_gone, recycled, window_changed) {
        (true, _, true) => tr_f!("The look {name} was already gone. The window is back in {own}.", name = name, own = own),
        (true, _, false) => tr_f!("The look {name} was already gone.", name = name),
        (false, true, true) => tr_f!("Deleted the look {name}: its file is in the Recycle Bin. The window is back in {own}.", name = name, own = own),
        (false, true, false) => tr_f!("Deleted the look {name}: its file is in the Recycle Bin.", name = name),
        (false, false, true) => tr_f!("Deleted the look {name}. The window is back in {own}.", name = name, own = own),
        (false, false, false) => tr_f!("Deleted the look {name}.", name = name),
    }
}

#[cfg(test)]
mod deleted_words_tests {
    use super::deleted_words;
    use crate::i18n::Lang;

    #[test]
    fn a_file_that_went_into_the_recycle_bin_is_told_so_and_one_that_went_anywhere_else_is_told_as_it_was() {
        assert_eq!(deleted_words("Midnight", "Cursio Dark", false, false, false), "Deleted the look Midnight.");
        assert_eq!(deleted_words("Midnight", "Cursio Dark", false, false, true), "Deleted the look Midnight. The window is back in Cursio Dark.");
        assert_eq!(deleted_words("Midnight", "Cursio Dark", false, true, false), "Deleted the look Midnight: its file is in the Recycle Bin.");
        assert_eq!(deleted_words("Midnight", "Cursio Dark", false, true, true), "Deleted the look Midnight: its file is in the Recycle Bin. The window is back in Cursio Dark.");
        // A file that was not there to be taken did not go anywhere.
        assert_eq!(deleted_words("Midnight", "Cursio Dark", true, true, false), "The look Midnight was already gone.");
        assert_eq!(deleted_words("Midnight", "Cursio Dark", true, false, true), "The look Midnight was already gone. The window is back in Cursio Dark.");
    }

    #[test]
    fn the_two_sentences_about_the_recycle_bin_are_said_in_russian() {
        let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
        assert_eq!(deleted_words("Midnight", "Cursio Dark", false, true, false), "Оформление Midnight удалено: его файл в Корзине.");
        assert_eq!(deleted_words("Midnight", "Cursio Dark", false, true, true), "Оформление Midnight удалено: его файл в Корзине. Окно снова в Cursio Dark.");
    }
}
