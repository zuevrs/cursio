//! Who owns a file, by the CODEOWNERS file of a repository: a long list of changes is narrowed to the files of one owner. GitHub reads the first of `.github/CODEOWNERS`, `CODEOWNERS` and
//! `docs/CODEOWNERS`; a line is a pattern and the owners of what it matches, and of the lines that match a path the LAST one says who owns it (a line with a pattern and no owner takes the
//! owners of the earlier lines away). The patterns are those of a `.gitignore` (the same rules for `*`, `**`, a slash at the start and one at the end), which is what the `ignore` crate matches.
//! One difference stays: a pattern such as `docs/*` takes the files in the folders under `docs` as well, where GitHub leaves them out.

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// The places GitHub looks for the file, in its order.
const PLACES: [&str; 3] = [".github/CODEOWNERS", "CODEOWNERS", "docs/CODEOWNERS"];

/// The most bytes of a file that are read: GitHub reads no CODEOWNERS file of more than 3 MB.
const MOST_BYTES: u64 = 3 << 20;

/// The most rules (lines that are no blank line or comment) that a file may hold to be used: every path that is asked about is matched against the rules one after the other, and
/// the owners of a path are asked for each file of a long list of changes on the thread of the window.
const MOST_RULES: usize = 10_000;

/// The text of the file at `path`, when it is a plain file of a size that GitHub reads. A repository that was cloned is another person's, and may hold a link to a device that has no
/// end or a pipe that never answers in the place of the file: the read of one holds the window for good, or fills the memory.
fn text_of(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MOST_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// The lines of one CODEOWNERS file.
pub struct Owners {
    /// Each line's pattern and the owners it names, in the order of the file.
    lines: Vec<(Gitignore, Vec<String>)>,
    /// The owners found for a path already: a list is asked about every frame, and a file of rules is long.
    known: RefCell<HashMap<String, Vec<String>>>,
}

impl Owners {
    /// The file of the repository at `root`, where there is one that can be used: a plain file that GitHub would read (`MOST_BYTES`), of no more rules than `MOST_RULES`.
    pub fn read(root: &Path) -> Option<Owners> {
        let text = PLACES.iter().find_map(|place| text_of(&root.join(place)))?;
        let rules = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).count();
        (rules <= MOST_RULES).then(|| Owners::parse(root, &text))
    }

    /// The lines of a file: blank lines and comments are none, and a comment after the owners ends them.
    pub fn parse(root: &Path, text: &str) -> Owners {
        let mut lines = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut words = line.split_whitespace();
            let Some(pattern) = words.next() else { continue };
            let owners: Vec<String> = words.take_while(|word| !word.starts_with('#')).map(str::to_string).collect();
            let mut builder = GitignoreBuilder::new(root);
            if builder.add_line(None, pattern).is_err() {
                continue;
            }
            if let Ok(matcher) = builder.build() {
                lines.push((matcher, owners));
            }
        }
        Owners { lines, known: RefCell::new(HashMap::new()) }
    }

    /// The owners of a path (relative to the root, with slashes), as the last line that matches it names them: none where no line matches.
    pub fn of(&self, path: &str) -> Vec<String> {
        if path.is_empty() || Path::new(path).has_root() {
            return Vec::new();
        }
        if let Some(found) = self.known.borrow().get(path) {
            return found.clone();
        }
        let found = self
            .lines
            .iter()
            .rev()
            .find(|(matcher, _)| matcher.matched_path_or_any_parents(Path::new(path), false).is_ignore())
            .map(|(_, owners)| owners.clone())
            .unwrap_or_default();
        self.known.borrow_mut().insert(path.to_string(), found.clone());
        found
    }

    /// The owners that some of `paths` have, each with how many of the paths are theirs: the most first, and by name among as many.
    pub fn counted<'a>(&self, paths: impl IntoIterator<Item = &'a str>) -> Vec<(String, usize)> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for path in paths {
            for owner in self.of(path) {
                *counts.entry(owner).or_insert(0) += 1;
            }
        }
        let mut counted: Vec<(String, usize)> = counts.into_iter().collect();
        counted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        counted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# who looks at what\n\n* @core\n/docs/ @writers @core\n*.rs @rust-team # the compiler people\n/tests/ @qa\n/src/chat/\n/web/**/*.ts dev@example.com\n";

    fn owners() -> Owners {
        Owners::parse(Path::new("/repo"), FILE)
    }

    #[test]
    fn the_last_line_that_matches_a_path_names_its_owners() {
        let owners = owners();
        assert_eq!(owners.of("README.md"), ["@core"], "the first line takes what no other line does");
        assert_eq!(owners.of("docs/guide/intro.md"), ["@writers", "@core"], "a folder's line takes the files under it, and may name several");
        assert_eq!(owners.of("src/app.rs"), ["@rust-team"], "a later line wins over the first, and its comment is not an owner");
        assert_eq!(owners.of("tests/chat.rs"), ["@qa"], "a line after `*.rs` wins over it");
        assert_eq!(owners.of("web/ui/list.ts"), ["dev@example.com"], "an owner may be an address, and `**` crosses folders");
    }

    #[test]
    fn a_line_with_no_owner_takes_the_owners_away() {
        assert!(owners().of("src/chat/view.rs").is_empty());
    }

    #[test]
    fn a_pattern_with_a_slash_at_the_start_is_of_the_root_only() {
        let owners = owners();
        assert_eq!(owners.of("lib/tests/a.txt"), ["@core"], "`/tests/` is the folder at the root, not one at any depth");
        assert_eq!(owners.of("tests/a.txt"), ["@qa"]);
    }

    #[test]
    fn nothing_is_owned_where_no_line_matches_and_a_strange_path_is_no_one_s() {
        let owners = Owners::parse(Path::new("/repo"), "/docs/ @writers\n");
        assert!(owners.of("src/app.rs").is_empty());
        assert!(owners.of("").is_empty());
        assert!(owners.of("/etc/passwd").is_empty(), "a path with a root is not under the repository");
    }

    #[test]
    fn the_owners_of_a_list_are_counted_the_most_first() {
        let owners = owners();
        let counted = owners.counted(["README.md", "docs/a.md", "src/a.rs", "src/b.rs", "tests/a.rs", "src/chat/x.rs"]);
        assert_eq!(
            counted,
            vec![("@core".to_string(), 2), ("@rust-team".to_string(), 2), ("@qa".to_string(), 1), ("@writers".to_string(), 1)],
            "README.md and docs/a.md are @core's; src/chat/x.rs is no one's"
        );
    }

    #[test]
    fn the_file_is_read_from_the_places_github_looks_in_and_in_its_order() {
        let root = std::env::temp_dir().join(format!("cursio-owners-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".github")).unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        assert!(Owners::read(&root).is_none(), "no file, no owners");
        std::fs::write(root.join("docs/CODEOWNERS"), "* @third\n").unwrap();
        assert_eq!(Owners::read(&root).unwrap().of("a.txt"), ["@third"]);
        std::fs::write(root.join("CODEOWNERS"), "* @second\n").unwrap();
        assert_eq!(Owners::read(&root).unwrap().of("a.txt"), ["@second"], "the root's file comes before the one in docs");
        std::fs::write(root.join(".github/CODEOWNERS"), "* @first\n").unwrap();
        assert_eq!(Owners::read(&root).unwrap().of("a.txt"), ["@first"], "and `.github` before both");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod hostile_tests;
