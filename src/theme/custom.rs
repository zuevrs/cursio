//! The looks that were made of another terminal's colours (`cursio import`): a file `schemes/imported-NAME.toml` beside the
//! config for each, read into a `Scheme` like the built-in ones and added to the end of the list (`theme::schemes`).
//! The file's words and what is checked in them are `import::SchemeFile`, which has no window.
//!
//! The list is made once when the window opens and again after an import or an undo (`reload`); a look is a few hundred
//! bytes that are kept for as long as the program runs, which is what lets a `Scheme` stay what it has always been: a
//! plain value with words that live for ever.

use super::{Appearance, Chrome, Scheme, TermPalette, builtin, to_hsla};
use crate::import::SchemeFile;
use alacritty_terminal::vte::ansi::Rgb;
use std::path::Path;
use std::sync::RwLock;

/// The built-in looks and then the others, once `reload` has made it; the built-in ones alone before.
static LIST: RwLock<Option<&'static [Scheme]>> = RwLock::new(None);

/// Every look: the built-in ones, then those that came from another terminal.
pub fn all() -> &'static [Scheme] {
    let list = *LIST.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    list.unwrap_or_else(builtin::all)
}

/// The look that came from another terminal with this id.
pub fn find(id: &str) -> Option<&'static Scheme> {
    all().get(builtin::all().len()..)?.iter().find(|scheme| scheme.id == id)
}

fn rgb(colour: [u8; 3]) -> Rgb {
    Rgb { r: colour[0], g: colour[1], b: colour[2] }
}

/// A look of the window from a file's colours. Its words are made to live as long as the program does.
pub fn scheme_of(file: &SchemeFile) -> Option<Scheme> {
    let id = crate::import::intern(&file.id)?;
    let name: &'static str = Box::leak(file.name.clone().into_boxed_str());
    Some(Scheme {
        id,
        name,
        family: if file.light { Appearance::Light } else { Appearance::Dark },
        term: TermPalette {
            fg: rgb(file.fg),
            bg: rgb(file.bg),
            cursor: rgb(file.cursor),
            cursor_text: rgb(file.bg),
            selection: to_hsla(rgb(file.selection)),
            ansi: file.ansi.map(rgb),
        },
        chrome: Chrome::Derived { accent: rgb(file.accent) },
    })
}

/// Reads the looks in `dir` and makes them the ones after the built-in ones. What could not be read is returned, one
/// line each.
pub fn reload(dir: &Path) -> Vec<String> {
    let (files, broken) = crate::import::read_schemes(dir);
    let mut list: Vec<Scheme> = builtin::all().to_vec();
    for file in &files {
        if let Some(scheme) = scheme_of(file)
            && !list.iter().any(|known| known.id == scheme.id)
        {
            list.push(scheme);
        }
    }
    let leaked: &'static [Scheme] = Box::leak(list.into_boxed_slice());
    *LIST.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(leaked);
    broken
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, contrast};

    fn file(id: &str, light: bool, bg: [u8; 3], fg: [u8; 3]) -> SchemeFile {
        let mut ansi = [[0u8; 3]; 16];
        for (at, slot) in ansi.iter_mut().enumerate() {
            *slot = [at as u8 * 16, 255 - at as u8 * 16, 128];
        }
        SchemeFile { id: id.into(), name: format!("Imported: {id}"), light, bg, fg, cursor: fg, selection: [60, 60, 90], accent: [10, 120, 200], ansi }
    }

    #[test]
    fn a_file_makes_a_look_the_window_can_dress_in() {
        let dark = scheme_of(&file("imported-test-dark", false, [0x20, 0x20, 0x28], [0xe0, 0xe0, 0xe0])).unwrap();
        assert_eq!((dark.id, dark.family), ("imported-test-dark", Appearance::Dark));
        assert_eq!(dark.term.bg, Rgb { r: 0x20, g: 0x20, b: 0x28 });
        assert_eq!(dark.term.cursor_text, dark.term.bg);
        let theme = Theme::from_scheme(&dark);
        assert_eq!(theme.scheme, "imported-test-dark");
        assert!(contrast(theme.text, theme.card) >= 4.5, "the window's own text is readable on a look from a file");
        let light = scheme_of(&file("imported-test-light", true, [0xf8, 0xf8, 0xf0], [0x20, 0x20, 0x20])).unwrap();
        assert_eq!(light.family, Appearance::Light);
        assert!(scheme_of(&file("not-imported", false, [0; 3], [255; 3])).is_none(), "an id that is not of a look that was brought along");
    }

    #[test]
    fn the_list_has_the_built_in_looks_first_and_what_is_in_the_folder_after() {
        // The folder's own list is checked without touching the one the program has: tests share it.
        let dir = crate::import::tests_folder("custom-list");
        let good = file("imported-test-one", false, [0x10, 0x10, 0x10], [0xee, 0xee, 0xee]);
        std::fs::write(dir.join("imported-test-one.toml"), good.render()).unwrap();
        std::fs::write(dir.join("imported-test-two.toml"), "name = ").unwrap();
        let (files, broken) = crate::import::read_schemes(&dir);
        assert_eq!(files.len(), 1);
        assert_eq!(broken.len(), 1);
        assert_eq!(builtin::all().len(), 16);
        assert_eq!(all().len(), 16, "nothing is added until the program says to read the folder");
        assert!(find("imported-test-one").is_none());
    }
}
