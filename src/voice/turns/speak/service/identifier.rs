// The loopback engine expects model and voice names. Keep repository/model
// identifiers, but reject filesystem paths and URI schemes before sending text.
pub(super) fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && name.trim() == name
        && !name.chars().any(char::is_control)
        && !name.contains("://")
        && !name.starts_with(['/', '~'])
        && !name.contains('\\')
        && !name.contains("..")
        && !name.as_bytes().get(..2).is_some_and(|prefix| prefix[0].is_ascii_alphabetic() && prefix[1] == b':')
        && !name.split('/').any(|part| part.is_empty() || part == ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_names_survive_retry_but_paths_never_qualify() {
        for path in [" /voices/a", r"Q:\packs\alto", "D:/packs/b", "x/./y", "~/pack", "a//b", "repo/../b", "file:///a"] {
            assert!(!valid(path));
        }
        for name in ["vendor/speech-v2", "contralto 3", "model:stable", "北風"] {
            assert!(valid(name));
        }
    }
}
