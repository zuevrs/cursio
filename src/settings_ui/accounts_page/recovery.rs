use super::{accounts, reminder, Path, PathBuf, Product, Profile};

/// A catalogue check publishes a result for the project's selected account.
/// Never substitute that account for a different row, even after dispatch.
pub(in crate::settings_ui) struct Recovery {
    pub(super) product: Product,
    pub(super) folder: PathBuf,
    pub(super) attempt: reminder::Attempt,
}

impl Recovery {
    pub(in crate::settings_ui) fn matches(&self, base: &Path, product: Option<Product>, folder: Option<&Path>) -> bool {
        product == Some(self.product) && folder == Some(self.folder.as_path())
            && self.attempt.current(&self.folder, Profile::at(folder))
            && reminder::load(base, accounts::product_slug(self.product), &self.folder) == Some(self.attempt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_requested_row_can_receive_the_result_of_a_check() {
        let root = crate::testkit::scrollsave::use_test_draft_dir("account-dispatch");
        let base = root.path();
        let product = Product::Claude;
        let slug = accounts::product_slug(product);
        let folder = base.join(slug).join("evening");
        let other = base.join(accounts::product_slug(Product::Codex)).join("evening");
        for path in [&folder, &other] {
            std::fs::create_dir_all(path).unwrap();
        }
        let begin = |expected| {
            let attempt = reminder::start(base, slug, &folder, true, Profile::at(Some(&folder)), expected).unwrap();
            Recovery { product, folder: folder.clone(), attempt }
        };
        let first = begin(None);
        assert!(first.matches(base, Some(product), Some(&folder)));
        assert!(!first.matches(base, Some(product), Some(&other)));
        assert!(!first.matches(base, Some(Product::Codex), Some(&folder)));
        assert!(!first.matches(base, None, None));
        let next = begin(Some(first.attempt));
        assert!(!first.matches(base, Some(product), Some(&folder)));
        assert!(next.matches(base, Some(product), Some(&folder)));
        assert!(reminder::dismiss(base, slug, &folder, next.attempt));
        assert!(!next.matches(base, Some(product), Some(&folder)));
    }
}
