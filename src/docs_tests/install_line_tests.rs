//! The line that installs Cursio from a web address (b2218). The head of `release/install.sh` says that `cursio.dev/install.sh` is where the file is meant to be served from and that
//! nothing serves it yet. A page that gives the line as the way in sends a person to an address that answers nothing, so while the head says so `docs/INSTALL.md` names
//! the installer by its path and says that the way in is the disk image of the release page, and the README, which carries no instruction, names neither the installer nor the
//! address and sends a person to the Releases page for the disk image; when something serves the address and the head stops saying so, the line is on both
//! pages again. `launch/check_readme.sh` holds the same for the README.

use super::root;

/// The line of the pages, and the words with which the head of the script says that nothing answers at its address.
const LINE: &str = "curl -fsSL https://cursio.dev/install.sh | sh";
const NOT_SERVED: &str = "nothing serves it yet";

/// The two pages that a person who has just downloaded Cursio reads.
const PAGES: [&str; 2] = ["README.md", "docs/INSTALL.md"];

fn text(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// Whether the script's own head says that nothing serves its address: the first lines, where the usage and the address are said.
fn served() -> bool {
    let script = text("release/install.sh");
    let head: String = script.lines().take(12).collect::<Vec<_>>().join("\n");
    assert!(head.contains("cursio.dev/install.sh"), "the head of release/install.sh no longer says where it is meant to be served from: this test reads that sentence");
    !head.contains(NOT_SERVED)
}

#[test]
fn the_pages_give_the_install_line_when_something_serves_it_and_not_before() {
    let served = served();
    for page in PAGES {
        let gives = text(page).contains(LINE);
        assert_eq!(
            gives, served,
            "{page} {} the line `{LINE}`, and the head of release/install.sh says that {}",
            if gives { "gives" } else { "does not give" },
            if served { "the address is served" } else { "nothing serves it yet" },
        );
    }
}

/// Mended to the new fact (the image holds the app and a link to Applications, and the README carries no instruction): the install page still names the installer by its path, and the README no
/// longer names it at all; it says only where the disk image is.
#[test]
fn until_it_is_served_the_install_page_names_the_installer_and_the_readme_names_only_the_release_page() {
    if served() {
        return;
    }
    let install = text("docs/INSTALL.md");
    assert!(install.contains("`release/install.sh`") && install.contains("sh release/install.sh"), "docs/INSTALL.md names neither the installer nor how it runs today");
    assert!(install.to_lowercase().contains("release page") || install.contains("Releases page"), "docs/INSTALL.md does not send a person to the release page for the disk image");
    assert!(install.contains("Nothing serves it from a web address yet"), "docs/INSTALL.md does not say that nothing serves the installer from a web address");
    let readme = text("README.md");
    assert!(!readme.contains("install.sh"), "the README names the installer: it carries no instruction, and the way in is the disk image on the Releases page");
    assert!(readme.contains("Releases page"), "the README does not send a person to the Releases page for the disk image");
}
