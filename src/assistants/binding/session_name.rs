/// Session names are opaque. Reject a name that would need rewriting.
pub fn valid(text: &str, most: usize) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '@' | '+' | '=');
    !text.is_empty() && text.len() <= most && !text.starts_with(['-', '.']) && text.chars().all(allowed)
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn only_exact_provider_names_are_accepted() {
        for raw in ["", " ", " item", "item ", "item\n", ".hidden", "-option", "a/b", "abcde"] {
            assert!(!valid(raw, 4));
        }
        for raw in ["a", "A-12", "a.b", "a:b", "b+c="] {
            assert!(valid(raw, 4));
        }
    }
}
