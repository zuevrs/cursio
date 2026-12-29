//! Tests only: where the checkout is, for the tests that read the repository's own files (its pages, its sources, its workflows). A test does not
//! take the place from the build (`env!("CARGO_MANIFEST_DIR")` says where the crate that is compiled stands, which is the manifest of the engine
//! once the engine is built apart): it asks here, and the answer is found when the test runs.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder of this checkout: `CURSIO_REPO` where it names a folder, else the folder that `cargo test` says it runs the package of
/// (`CARGO_MANIFEST_DIR` of the run), else the first folder upward from the working directory whose `Cargo.toml` is Cursio's own, else the folder
/// this program was built in.
pub fn repo_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let here = std::env::current_dir().ok();
        find(std::env::var_os("CURSIO_REPO"), std::env::var_os("CARGO_MANIFEST_DIR"), here.as_deref(), Path::new(env!("CARGO_MANIFEST_DIR")))
    })
}

fn find(told: Option<OsString>, run: Option<OsString>, from: Option<&Path>, built_in: &Path) -> PathBuf {
    let workspace = |path: PathBuf| {
        if path.file_name().is_some_and(|name| name == "core" || name == "testkit")
            && let Some(parent) = path.parent() && is_this_package(&parent.join("Cargo.toml")) {
            return parent.to_path_buf();
        }
        path
    };
    let run = run.map(|word| workspace(word.into()).into_os_string());
    for word in [told, run].into_iter().flatten().filter(|word| !word.is_empty()) {
        let folder = PathBuf::from(word);
        if folder.is_dir() {
            return folder;
        }
    }
    from.and_then(|from| from.ancestors().find(|folder| is_this_package(&folder.join("Cargo.toml")))).map(Path::to_path_buf).unwrap_or_else(|| workspace(built_in.to_path_buf()))
}

/// Whether the manifest at `path` is the package `cursio`: a `name = "cursio"` in its `[package]`, and not that of a workspace, of one of
/// its binaries or of a package that sits in a folder of the checkout.
fn is_this_package(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    let mut in_package = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && line.replace(' ', "") == "name=\"cursio\"" {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    /// A folder that has a manifest of the package `cursio`, with a folder two deep inside it.
    fn checkout(scratch: &Scratch) -> (PathBuf, PathBuf) {
        let folder = scratch.create().to_path_buf();
        std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"cursio\"\nversion = \"0.1.0\"\n").unwrap();
        let inside = folder.join("src").join("acp");
        std::fs::create_dir_all(&inside).unwrap();
        (folder, inside)
    }

    #[test]
    fn the_checkout_the_tests_read_is_this_one() {
        let root = repo_root();
        assert!(is_this_package(&root.join("Cargo.toml")), "{root:?} has the manifest of the package");
        assert!(root.join("src").join("main.rs").is_file(), "{root:?} has the program's sources");
    }

    /// The pin of the walk: from the test's own working directory, with nothing told, the first folder upward that has the package's manifest is
    /// this checkout.
    #[test]
    fn the_checkout_is_found_from_the_working_directory_of_the_test() {
        let here = std::env::current_dir().expect("a working directory");
        let found = find(None, None, Some(&here), Path::new("/nonexistent-cursio-repo"));
        assert!(is_this_package(&found.join("Cargo.toml")), "{found:?} from {here:?}");
        assert!(found.join("src").join("main.rs").is_file(), "{found:?} has the program's sources");
        assert!(here.starts_with(&found), "{found:?} is not above {here:?}");
    }

    #[test]
    fn the_checkout_is_found_from_a_folder_inside_it_and_what_is_told_comes_first() {
        let scratch = Scratch::new("repo-root");
        let (folder, inside) = checkout(&scratch);
        let nowhere = Path::new("/nonexistent-cursio-repo");
        assert_eq!(find(None, None, Some(&inside), nowhere), folder, "a folder inside the checkout leads up to it");
        assert_eq!(find(None, None, Some(&folder), nowhere), folder);
        assert_eq!(find(None, None, Some(Path::new("/")), nowhere), nowhere, "no manifest above the folder: the place the program was built in");
        assert_eq!(find(None, None, None, nowhere), nowhere, "and with nowhere to look from, the same");
        for member in ["core", "testkit"] {
            let path = folder.join(member);
            std::fs::create_dir(&path).unwrap();
            assert_eq!(find(None, Some(path.clone().into_os_string()), None, nowhere), folder);
            assert_eq!(find(None, None, None, &path), folder);
        }
        let told = inside.clone().into_os_string();
        assert_eq!(find(Some(told.clone()), None, Some(&folder), nowhere), inside, "CURSIO_REPO first");
        assert_eq!(find(None, Some(told), Some(&folder), nowhere), inside, "then the folder of the run");
        assert_eq!(find(Some(nowhere.into()), Some(OsString::new()), Some(&inside), nowhere), folder, "a word that names no folder, and an empty one, are passed");
    }

    #[test]
    fn only_the_manifest_of_this_package_is_this_package() {
        let scratch = Scratch::new("repo-root-manifests");
        let folder = scratch.create().to_path_buf();
        let write = |name: &str, text: &str| {
            let path = folder.join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        assert!(is_this_package(&write("a.toml", "[package]\nname = \"cursio\"\nversion = \"0.1.0\"\n")));
        assert!(is_this_package(&write("b.toml", "[package]\nversion = \"0.1.0\"\nname=\"cursio\"\n")));
        assert!(!is_this_package(&write("c.toml", "[package]\nname = \"cursio-launch\"\n")), "another package of the name's kind");
        assert!(!is_this_package(&write("d.toml", "[workspace]\nmembers = [\"a\"]\n[[bin]]\nname = \"cursio\"\n")), "a name that is not the package's");
        assert!(!is_this_package(&folder.join("missing.toml")));
    }

    /// The pin: a test that wants a file of the checkout asks `repo_root` (through `tree::root`), and none says where the crate was compiled. The
    /// files that still name the build's own variable are `repo_root`'s last resort above, the words of `tree.rs` about it, and the lint that looks
    /// for it in the engine, which says it in its words.
    #[test]
    fn no_test_takes_the_place_of_the_checkout_from_the_build() {
        let needle = ["env!(\"CARGO_MANIFEST", "_DIR\")"].concat();
        let naming: Vec<&str> = crate::testkit::sources::rust_files().iter().filter(|(_, text)| text.contains(&needle)).map(|(path, _)| path.as_str()).collect();
        assert_eq!(naming, ["src/core_rules.rs", "src/testkit/repo.rs", "src/testkit/tree.rs"], "ask `crate::testkit::tree::root()` instead");
    }
}
