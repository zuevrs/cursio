//! The doors of the About page: the guide, the page where a fault, a request or a question is told, and the licenses of the software that Cursio is made of stand in its card, and the list of the
//! settings behind `More`. A row has one button, `Open`, and it opens one thing: the app's own file where the app carries it (the docs of a bundle's `Resources`, or beside the program: `guide`),
//! and else the page of the repository on GitHub that says the same.

use super::*;
use crate::guide::{self, Target};
use std::path::Path;

/// The list of the settings, as the docs of the app carry it and as the repository has it (the guide is `guide::open`'s, the palette's).
const REFERENCE_FILE: &str = "docs/REFERENCE.md";
/// The licenses of the software that a release is made of (`release/gen_notices.py` writes it into a bundle's `Resources` and beside the program of a
/// zip). A build that is made from the source has none.
const LICENSES_FILE: &str = "THIRD-PARTY-LICENSES.txt";
/// What the repository has to say of them where the app has no file: the notices of the project, at its root.
const NOTICES_FILE: &str = "NOTICES.md";

/// What a button of the card opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Door {
    Guide,
    Reference,
    Feedback,
    Licenses,
}

impl Door {
    /// The doors that the search knows, in the order they stand in on the page.
    pub(super) const ALL: [Door; 4] = [Door::Guide, Door::Feedback, Door::Licenses, Door::Reference];

    /// The doors that are rows of the card itself; the list of the settings is behind `More`.
    pub(super) const PAGE: [Door; 3] = [Door::Guide, Door::Feedback, Door::Licenses];

    /// The name of its button, which the tests and the scripts press it by.
    pub(super) fn probe(self) -> &'static str {
        match self {
            Door::Guide => "about-help-guide",
            Door::Reference => "about-help-reference",
            Door::Feedback => "about-feedback",
            Door::Licenses => "about-licenses",
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Door::Guide => tr_const!("Guide"),
            Door::Reference => tr_const!("List of settings"),
            Door::Feedback => tr_const!("Send feedback"),
            Door::Licenses => tr_const!("Open source licenses"),
        }
    }

    pub(super) fn detail(self) -> &'static str {
        match self {
            Door::Guide => tr_const!("How to use Cursio, from the first window"),
            Door::Reference => tr_const!("Every setting, what it does and its key in the file"),
            Door::Feedback => tr_const!("A fault, a request or a question: the project\u{2019}s page opens in your browser"),
            Door::Licenses => tr_const!("The licenses of the software that Cursio is made of"),
        }
    }

    /// What the row says under its name: only the list of the settings has a line, because its name does not say what the list is; the other names carry what they open.
    pub(super) fn hint(self) -> &'static str {
        match self {
            Door::Reference => self.detail(),
            _ => "",
        }
    }

    /// What a search for the row is matched against besides what it says.
    pub(super) fn words(self) -> &'static str {
        match self {
            Door::Guide => "guide help docs documentation manual how to use learn start read tutorial",
            Door::Reference => "list of settings reference every setting keys config file docs documentation toml options",
            Door::Feedback => "feedback report fault bug problem issue idea suggest request feature question ask discussion support github tell contact",
            Door::Licenses => "open source licenses licences license licence third party notices credits legal copyright software crates mit apache",
        }
    }

    /// Opens what the button is for. A scripted run opens nothing and writes where `CURSIO_OPENED` says, as a link of a Thread does.
    pub(super) fn open(self, cx: &gpui_kit::App) {
        let program = std::env::current_exe().ok();
        let repo = crate::update_check::release_repo();
        match self {
            Door::Guide => guide::open(cx),
            Door::Reference => guide::open_doc(REFERENCE_FILE, cx),
            Door::Feedback => crate::links::open(&feedback_page(repo.as_deref()), cx),
            Door::Licenses => guide::open_target(licenses_target(program.as_deref(), repo.as_deref()), cx),
        }
    }
}

/// Where a fault, a request or a question is told: the page of the repository that offers the three (`.github/ISSUE_TEMPLATE`), in the repository that the
/// build names and else in the one there is.
pub(super) fn feedback_page(repo: Option<&str>) -> String {
    format!("https://github.com/{}/issues/new/choose", repo.unwrap_or(guide::REPO))
}

/// What `Open source licenses` opens: the file of the licenses that the app carries, and where it carries none (a build made from the source) the
/// notices of the project, which say the same of what the project itself is under.
pub(super) fn licenses_target(program: Option<&Path>, repo: Option<&str>) -> Target {
    match program.and_then(|program| guide::file_in(program, LICENSES_FILE)) {
        Some(file) => Target::File(file),
        None => Target::Page(guide::page_of(repo.unwrap_or(guide::REPO), NOTICES_FILE)),
    }
}

impl SettingsView {
    /// The rows of `doors`, each with its one `Open` button.
    pub(super) fn about_door_rows(&self, doors: &[Door], cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        doors
            .iter()
            .map(|&door| {
                let open = named(
                    widgets::button(door.probe(), tr!("Open"), Kind::Secondary, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| door.open(cx))),
                    move || door.probe().to_string(),
                );
                let hint = Some((tr!(door.hint()).to_string(), theme.text_dim));
                self.calm_told(door.title(), hint, door.words(), open)
            })
            .collect()
    }

    /// What a search looks through on the page: the same rows, without building a control, each with the line the row shows (`hint`, which is none for most). The list of the settings is behind `More`, and the entry says so.
    pub(super) fn about_links_searchable() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        Door::ALL
            .iter()
            .map(|door| (tr!(door.title()), tr!(door.hint()).to_string(), door.words(), (*door == Door::Reference).then_some(super::about_page::MORE_ID)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "licenses\n").unwrap();
    }

    #[test]
    fn the_feedback_page_is_the_one_that_offers_a_fault_a_request_and_a_question_in_the_repository_of_the_build() {
        assert_eq!(feedback_page(None), "https://github.com/zuevrs/cursio/issues/new/choose");
        assert_eq!(feedback_page(Some("someone/fork")), "https://github.com/someone/fork/issues/new/choose");
    }

    #[test]
    fn the_licenses_are_the_file_the_app_carries_and_else_the_notices_of_the_project() {
        let root = crate::testkit::scratch::fresh("about-licenses");
        let program = root.join("cursio");
        assert_eq!(
            licenses_target(Some(&program), None),
            Target::Page("https://github.com/zuevrs/cursio/blob/main/NOTICES.md".to_string()),
            "a build made from the source has no file of licenses: the notices of the project say what they can"
        );
        assert_eq!(licenses_target(None, Some("someone/fork")), Target::Page(guide::page_of("someone/fork", NOTICES_FILE)), "the repository of the build");
        touch(&root.join(LICENSES_FILE));
        match licenses_target(Some(&program), Some("someone/fork")) {
            Target::File(file) => assert!(file.is_file() && file.ends_with(LICENSES_FILE), "{file:?}"),
            other => panic!("the file that the app carries is the one that is opened: {other:?}"),
        }
    }

    #[test]
    fn a_bundle_carries_the_licenses_in_its_resources() {
        let root = crate::testkit::scratch::fresh("about-licenses-bundle");
        let contents = root.join("Cursio.app").join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        let program = contents.join("MacOS").join("cursio");
        touch(&contents.join("Resources").join(LICENSES_FILE));
        assert!(matches!(licenses_target(Some(&program), None), Target::File(file) if file.ends_with(LICENSES_FILE)));
    }

    #[test]
    fn each_door_has_its_own_button_and_its_own_words() {
        let probes: std::collections::BTreeSet<&str> = Door::ALL.iter().map(|door| door.probe()).collect();
        assert_eq!(probes.len(), Door::ALL.len(), "a button each");
        let titles: std::collections::BTreeSet<&str> = Door::ALL.iter().map(|door| door.title()).collect();
        assert_eq!(titles.len(), Door::ALL.len(), "a title each");
        for door in Door::ALL {
            assert!(!door.detail().is_empty() && !door.words().is_empty(), "{door:?} says what it is and is found by words");
            assert!(door.words().chars().all(|c| c.is_ascii_lowercase() || c == ' '), "the words that find {door:?} are lower case words: {}", door.words());
        }
    }
}
