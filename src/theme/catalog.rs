//! The looks the window offers: the built-in ones (`schemes.rs`, named `builtin` here), and after them the ones that were
//! made of another terminal's colours by `cursio import` (`custom`). Everything outside `theme` asks this module for a look
//! by its id or for the list, as it asked the built-in file before. Until `custom::reload` has been called, which the
//! window does when it opens and after an import, the list is the built-in one and nothing is read from disk.

use super::{Appearance, Scheme, builtin, custom};

pub use super::builtin::{CURSIO_DARK, CURSIO_LIGHT};

/// Every scheme, in the order the picker lists them: Cursio's two first, the other built-in ones, then those that came
/// from another terminal.
pub fn all() -> &'static [Scheme] {
    custom::all()
}

/// The scheme with this id (the config's `theme = "..."`), as it is written, in any case.
pub fn find(id: &str) -> Option<&'static Scheme> {
    builtin::find(id).or_else(|| custom::find(&id.trim().to_ascii_lowercase()))
}

/// Whether this id is a look of the folder of looks (`schemes/NAME.toml`, from another terminal or written by hand) and not one of Cursio's own:
/// the looks that a person may delete (`custom::delete`).
pub fn is_custom(id: &str) -> bool {
    builtin::find(id).is_none() && custom::find(&id.trim().to_ascii_lowercase()).is_some()
}

/// The scheme a family has when none of its others was picked.
pub fn default_for(family: Appearance) -> &'static Scheme {
    builtin::default_for(family)
}
