//! Cursio's own licence is the Apache License 2.0 and no other: the manifest says so, `LICENSE` is that licence, and the two files that the project had when it was
//! offered under two licences are not in the tree. The licences of the software inside the app are other people's and stay as they came (`NOTICES.md`,
//! `assets/*/LICENSE`, `plugins/open-scenes/LICENSE`): this test reads none of them.

use super::root;

#[test]
fn cursio_itself_is_under_the_apache_license_alone_the_manifest_says_so_license_is_its_text_and_the_files_of_the_two_licences_are_gone() {
    let tree = root();
    let mut faults: Vec<String> = Vec::new();

    let manifest = std::fs::read_to_string(tree.join("Cargo.toml")).expect("the tree has a Cargo.toml");
    let manifest: toml::Table = manifest.parse().expect("Cargo.toml is TOML");
    let said = manifest.get("package").and_then(|package| package.get("license")).and_then(|licence| licence.as_str());
    if said != Some("Apache-2.0") {
        faults.push(format!("Cargo.toml says license = {said:?}, and the licence of Cursio itself is \"Apache-2.0\" alone"));
    }

    match std::fs::read_to_string(tree.join("LICENSE")) {
        Ok(text) => {
            for phrase in ["Apache License", "Version 2.0"] {
                if !text.contains(phrase) {
                    faults.push(format!("LICENSE is not the Apache License 2.0: it has no {phrase:?}"));
                }
            }
        }
        Err(error) => faults.push(format!("LICENSE cannot be read: {error}")),
    }

    for old in ["LICENSE-MIT", "LICENSE-APACHE"] {
        if tree.join(old).exists() {
            faults.push(format!("{old} is in the tree, and Cursio has one licence, in LICENSE"));
        }
    }

    assert!(faults.is_empty(), "the licence of Cursio itself is not the Apache License 2.0 alone:\n{}", faults.join("\n"));
}
