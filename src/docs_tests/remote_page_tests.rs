//! What the page for other computers says about the programs for Linux that the copy of Cursio for Windows has, read against the script that makes the zip.
use std::path::Path;

/// A file of the repository, with one kind of line end.
fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

#[test]
fn the_page_for_other_computers_does_not_say_that_the_copy_of_cursio_for_windows_has_no_program_for_linux_where_the_script_of_the_zip_puts_them_in() {
    let script = read("release/windows/package.ps1");
    assert!(
        script.contains("<version>\\remote\\") && script.contains("-NoLinuxPrograms"),
        "the script of the zip puts the programs for Linux in the folder `remote` of the version unless it is told not to: mend this test with it"
    );
    let page = read("docs/remote.md");
    assert!(!page.contains("The copy of Cursio for Windows has none"), "the zip has them, and the page says that the copy has none");
    assert!(page.contains("the folder `remote`"), "the page names the folder that the zip keeps them in");
}
