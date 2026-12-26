use std::path::Path;

pub(super) fn plain(root: &str, path: &str) -> bool {
    !path.contains(['\\', ':'])
            && !path.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
            && path.split('/').all(|part| !matches!(part, "" | "." | "..") && !part.eq_ignore_ascii_case(".git"))
            && Path::new(root).is_absolute() && Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(_)))
        && path.len() <= 512
        && !path.split('/').any(|piece| piece.starts_with(".env") || piece.ends_with(".pem") || piece.ends_with(".key"))
}

/// A read-only report can retain historical counts without a patch.
/// An edit needs a complete anchor to become the baseline of a later look.
pub(super) fn can_keep(has_place: bool, anchor: Option<&str>, partial: bool) -> bool {
    !has_place || anchor.is_some() && !partial
}

/// A missing observation never agrees with another missing observation.
pub(super) fn same_snapshot(saved: Option<&str>, observed: Option<&str>, partial: bool, current: bool) -> bool {
    current && !partial && saved.is_some() && saved == observed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbound_edits_do_not_poison_a_second_look() {
        assert!(can_keep(false, None, false));
        assert!(!can_keep(true, None, false));
        assert!(!can_keep(true, Some("snapshot"), true));
        assert!(can_keep(true, Some("snapshot"), false));
    }

    #[test]
    fn only_a_complete_and_matching_snapshot_can_keep_a_pass() {
        let then = Some("before");
        assert!(same_snapshot(then, then, false, true));
        assert!(!same_snapshot(then, Some("after"), false, true));
        assert!(!same_snapshot(None, None, false, true));
        assert!(!same_snapshot(then, None, false, true));
        assert!(!same_snapshot(then, then, true, true));
        assert!(!same_snapshot(then, then, false, false));
    }

    #[test]
    fn restart_names_cannot_escape_or_disguise_a_file() {
        let root = std::env::temp_dir();
        let root = root.to_str().unwrap();
        assert!(plain(root, "src/parser.rs"));
        for bad in ["../other", "src/./a", "src//a", "src/.git/config", "/etc/passwd", "src/.env.local",
            "x:secret", "a.key", "src/cert.pem", "src/a\\b", "src/a\nb", "src/a\u{202e}b", ""] {
            assert!(!plain(root, bad));
        }
        assert!(!plain("relative", "src/parser.rs"));
    }
}
