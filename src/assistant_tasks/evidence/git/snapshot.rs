// Size, timestamp and line counts can all survive an edit. Include the
// bounded diff and additions in the saved state without storing their text.
pub(super) fn key(head: &str, patch: &[u8], fresh: &str) -> String {
    format!("{head}\0{}\0{}", crate::sha256::hex(patch), crate::sha256::hex(fresh.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_length_rewrites_invalidate_checks_even_with_preserved_times() {
        let saved = key("rev", b"+one", "+two");
        assert_ne!(saved, key("rev", b"+six", "+two"));
        assert_ne!(saved, key("rev", b"+one", "+ten"));
    }
}
