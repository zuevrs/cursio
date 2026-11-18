//! The line that installs Cursio from a web address (b2218). The head of `release/install.sh` says that `cursio.dev/install.sh` is where the file is meant to be served from and that
//! nothing serves it yet. A page that gives the line as the way in sends a person to an address that answers nothing, so while the head says so the README and `docs/INSTALL.md` name
//! the installer by its path and say that the way in is the disk image of the release page; when something serves the address and the head stops saying so, the line is on both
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

#[test]
fn until_it_is_served_the_pages_name_the_installer_by_its_path_and_the_release_page_as_the_way_in() {
    if served() {
        return;
    }
    for page in PAGES {
        let text = text(page);
        assert!(text.contains("`release/install.sh`") && text.contains("sh release/install.sh"), "{page} names neither the installer nor how it runs today");
        assert!(text.to_lowercase().contains("release page") || text.contains("Releases page"), "{page} does not send a person to the release page for the disk image");
        assert!(text.contains("Nothing serves it from a web address yet"), "{page} does not say that nothing serves the installer from a web address");
    }
}
