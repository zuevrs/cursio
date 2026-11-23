//! The guide (`docs/GUIDE.md`) from the palette, `Open the guide`: the file itself when the app carries its docs (a bundle with a folder
//! `docs` in `Contents/Resources`, or a folder `docs` beside the program), else its page on GitHub, which is opened the way every link
//! of a Thread is (`links::open`: the system's browser, and in a scripted run only a line in the file that `CURSIO_OPENED` names).

use std::path::{Path, PathBuf};

/// The repository the guide's page is in when the build does not name another one (`update_check::release_repo`): the one repository of
/// Cursio, `zuevrs/cursio`.
pub(crate) const REPO: &str = "zuevrs/cursio";

/// Where the guide is in the repository and in the docs that the app carries, and the branch its page is read at.
const FILE: &str = "docs/GUIDE.md";
const BRANCH: &str = "main";

/// What the guide is opened as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The file that the app carries.
    File(PathBuf),
    /// Its page on the web.
    Page(String),
}

/// The page of a file of the repository `repo` (`OWNER/NAME`), on the main branch: the guide (`docs/GUIDE.md`), the list of the settings
/// (`docs/REFERENCE.md`), the notices (`NOTICES.md`).
pub fn page_of(repo: &str, file: &str) -> String {
    format!("https://github.com/{repo}/blob/{BRANCH}/{file}")
}

/// The file that the app has, as a path from the folder it is carried in (`docs/GUIDE.md`, `THIRD-PARTY-LICENSES.txt`): looked for where a
/// bundle keeps its resources and beside the program, and nowhere else: a folder of docs that happens to be higher up in the tree is not the app's.
pub fn file_in(program: &Path, file: &str) -> Option<PathBuf> {
    let beside = program.parent().filter(|folder| !folder.as_os_str().is_empty())?;
    [beside.join("..").join("Resources").join(file), beside.join(file)].into_iter().find(|path| path.is_file())
}

/// What to open for a file of the docs: the app's own file, else the page of the repository that the build names, else of the one repository
/// there is.
pub fn target_of(program: Option<&Path>, repo: Option<&str>, file: &str) -> Target {
    match program.and_then(|program| file_in(program, file)) {
        Some(found) => Target::File(found),
        None => Target::Page(page_of(repo.unwrap_or(REPO), file)),
    }
}

/// Opens the guide. A scripted run opens nothing and writes the address where `CURSIO_OPENED` says, as a link of a Thread does (a file
/// as the `file:` address it stands for).
pub fn open(cx: &gpui_kit::App) {
    open_doc(FILE, cx);
}

/// Opens a file of the docs (`docs/REFERENCE.md`) as the guide is opened.
pub fn open_doc(file: &str, cx: &gpui_kit::App) {
    let program = std::env::current_exe().ok();
    open_target(target_of(program.as_deref(), crate::update_check::release_repo().as_deref(), file), cx);
}

/// Opens what `target` names: the page in the system's browser, the file with the program that the system keeps for it (in a scripted run, as a link).
pub fn open_target(target: Target, cx: &gpui_kit::App) {
    match target {
        Target::Page(url) => crate::links::open(&url, cx),
        Target::File(file) if std::env::var_os("CURSIO_SCRIPT").is_some() => crate::links::open(&crate::acp::file_uri(&file), cx),
        Target::File(file) => cx.open_with_system(&file),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guide, which is what these tests were written about: the one file of the docs that the palette opens.
    fn page(repo: &str) -> String {
        page_of(repo, FILE)
    }

    fn file_of(program: &Path) -> Option<PathBuf> {
        file_in(program, FILE)
    }

    fn target(program: Option<&Path>, repo: Option<&str>) -> Target {
        target_of(program, repo, FILE)
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "# Guide\n").unwrap();
    }

    #[test]
    fn the_page_is_the_guide_in_the_repository_on_the_main_branch() {
        assert_eq!(page("zuevrs/cursio"), "https://github.com/zuevrs/cursio/blob/main/docs/GUIDE.md");
        assert_eq!(page("someone/fork"), "https://github.com/someone/fork/blob/main/docs/GUIDE.md");
    }

    #[test]
    fn the_file_is_the_one_a_bundle_carries_or_the_one_beside_the_program_and_no_other() {
        let root = crate::testkit::scratch::fresh("guide-file");
        // A bundle: Cursio.app/Contents/MacOS/cursio with the docs in Contents/Resources.
        let bundle = root.join("Cursio.app").join("Contents");
        std::fs::create_dir_all(bundle.join("MacOS")).unwrap();
        let program = bundle.join("MacOS").join("cursio");
        assert_eq!(file_of(&program), None, "no docs, no file");
        touch(&bundle.join("Resources").join(FILE));
        assert!(file_of(&program).is_some_and(|file| file.is_file() && file.ends_with("Resources/docs/GUIDE.md")));
        // A program with a folder `docs` beside it.
        let loose = root.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        let program = loose.join("cursio");
        assert_eq!(file_of(&program), None);
        touch(&loose.join(FILE));
        assert!(file_of(&program).is_some_and(|file| file.ends_with("docs/GUIDE.md")));
    }

    #[test]
    fn a_folder_of_docs_higher_up_in_the_tree_is_not_the_apps() {
        let root = crate::testkit::scratch::fresh("guide-higher");
        touch(&root.join(FILE));
        let deep = root.join("target").join("release");
        std::fs::create_dir_all(&deep).unwrap();
        assert_eq!(file_of(&deep.join("cursio")), None, "the checkout's docs are two levels up from a build: not beside the program");
        assert_eq!(file_of(Path::new("cursio")), None, "a program with no folder to look in");
    }

    #[test]
    fn what_is_opened_is_the_file_when_the_app_has_it_and_else_the_page() {
        let root = crate::testkit::scratch::fresh("guide-target");
        let program = root.join("cursio");
        assert_eq!(target(Some(&program), None), Target::Page("https://github.com/zuevrs/cursio/blob/main/docs/GUIDE.md".to_string()));
        assert_eq!(target(None, Some("someone/fork")), Target::Page(page("someone/fork")), "the build's own repository");
        assert_eq!(target(None, None), Target::Page(page(REPO)));
        touch(&root.join(FILE));
        match target(Some(&program), Some("someone/fork")) {
            Target::File(file) => assert!(file.is_file() && file.ends_with("docs/GUIDE.md"), "{file:?}"),
            other => panic!("the guide that the app carries is the one that is opened: {other:?}"),
        }
    }
}
