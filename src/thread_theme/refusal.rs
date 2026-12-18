//! Why a theme file was not taken, said so that a person can act on it and a test can tell the causes apart.

use std::fmt;

/// The cause, by kind. A test asks this and never the words, which are another language for some people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The bytes are no text, or no TOML, or it is some other file and not a theme (`format` says something else).
    NotATheme,
    /// A theme of a newer file version than this Cursio reads.
    Newer,
    /// Larger than a theme may be, or holding more than one may hold (pictures, scenes, bytes, pixels).
    TooBig,
    /// A name of a picture that is not a plain one, or leads out of the folder it would be put in.
    UnsafePath,
    /// A picture that is none: another kind of file, cut short, damaged, or with more pixels than a scene may have.
    BadPicture,
    /// A key that would run something, ask for a permission or put something where a theme has nothing, and any key this Cursio does not know.
    Code,
    /// What was said of the file's own parts no longer holds: a checksum, a size, a number.
    Corrupt,
    /// A scene or a setting that the rules of a plugin's scenes refuse.
    Scene,
}

/// A theme file that was not taken: the kind of the fault, and what exactly is wrong (names and numbers, in English).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub reason: Reason,
    pub detail: String,
}

impl Refusal {
    pub(super) fn new(reason: Reason, detail: impl Into<String>) -> Refusal {
        Refusal { reason, detail: detail.into() }
    }

    /// The one sentence that says what kind of fault it is.
    pub(crate) fn headline(&self) -> String {
        let words = match self.reason {
            Reason::NotATheme => tr!("This is not a Thread theme file"),
            Reason::Newer => tr!("This theme was made by a newer Cursio"),
            Reason::TooBig => tr!("This theme file holds more than a theme may"),
            Reason::UnsafePath => tr!("A picture in this theme file has a name that is not allowed"),
            Reason::BadPicture => tr!("A picture in this theme file is not usable"),
            Reason::Code => tr!("This theme file holds more than a look: it names something that would run or ask for a permission"),
            Reason::Corrupt => tr!("This theme file is damaged"),
            Reason::Scene => tr!("A scene in this theme file does not follow the rules of scenes"),
        };
        words.to_string()
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            write!(out, "{}", self.headline())
        } else {
            write!(out, "{}: {}", self.headline(), self.detail)
        }
    }
}

impl std::error::Error for Refusal {}
