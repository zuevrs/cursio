//! The name of a model in a row of its list, when the row has no room for all of it (`fix204` t6, b920). The row's own `truncate` cuts at a `char`, which
//! tears a family of emoji or a letter from its accents where the room ends inside one, and it says nothing of what was cut. A name that does not fit is cut here
//! first, at the end of the last WHOLE cluster that fits with the ellipsis after it (`graphemes::head`), and the row's tooltip says the whole name.

use crate::graphemes;

/// What a row shows of a name: the text, and whether it is the whole name.
pub(super) struct Shown {
    pub text: String,
    pub whole: bool,
}

const ELLIPSIS: &str = "\u{2026}";

/// The name as a row shows it in `room` points, where `measure` is the width of a text in the row's own font (the window's, or a stand-in in a test). A name that
/// fits is whole. Otherwise it is the longest head of the name, whole clusters only, that fits with the ellipsis after it, and a space or a mark of punctuation that
/// the cut leaves at the end is not kept (a dash before an ellipsis reads as a minus); where not even a letter fits, the ellipsis alone says that there is more.
pub(super) fn shown(name: &str, room: f32, measure: &dyn Fn(&str) -> f32) -> Shown {
    if measure(name) <= room {
        return Shown { text: name.to_string(), whole: true };
    }
    let head = |count: usize| -> String {
        let kept = graphemes::head(name, count).trim_end_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
        format!("{kept}{ELLIPSIS}")
    };
    // The width of a head grows with its count, so the count that fits is found by halves: `fits` is one that does (or none: the ellipsis alone), `over` one that does
    // not (the whole name and the ellipsis after it is wider than the name, which did not fit).
    let (mut fits, mut over) = (0usize, name.chars().count());
    while over - fits > 1 {
        let middle = fits + (over - fits) / 2;
        if measure(&head(middle)) <= room {
            fits = middle;
        } else {
            over = middle;
        }
    }
    Shown { text: head(fits), whole: false }
}

/// What the tooltip of a row says: the whole name where it was cut, and then what the row said before; where the name is whole, what the row said before.
pub(super) fn tip_for(shown: &Shown, name: &str, tip: Option<&str>) -> Option<String> {
    match (shown.whole, tip) {
        (true, tip) => tip.map(str::to_string),
        (false, Some(tip)) => Some(format!("{name}\n{tip}")),
        (false, None) => Some(name.to_string()),
    }
}
