//! Only call controls and executable command prefixes have local meaning.
//! Natural-language intent belongs to V3, including punctuation and quotes.
use super::*;

pub(super) fn eligible(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && !line.starts_with(['/', '!']) && !line.contains('\0')
        && !spoken_hang_up(line) && control::control(line).is_none()
}
