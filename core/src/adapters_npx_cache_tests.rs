//! Whether `npx` has a package already (`adapters::npx_has_it`): a start through `npx` of a package that it has at the exact version that is asked fetches nothing, so the Thread says no
//! fetch for it however slow the start is. The cache is a folder of the test's own, laid out as npm lays it (`_npx/HASH/node_modules/PACKAGE`).

use super::own::npx_has_in;
use crate::testkit::scratch::Scratch;
use std::path::Path;

/// What `npx` leaves in its cache for a package it fetched: the package's own `package.json` under the hash of the line that asked for it.
fn cached(cache: &Path, hash: &str, package: &str, version: &str) {
    let folder = package.split('/').fold(cache.join("_npx").join(hash).join("node_modules"), |path, part| path.join(part));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("package.json"), format!(r#"{{"name":"{package}","version":"{version}"}}"#)).unwrap();
}

fn line(spec: &str) -> Vec<String> {
    ["npx", "-y", spec].iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_package_that_npx_has_at_the_version_that_is_asked_is_no_fetch_and_nothing_else_is_that() {
    let scratch = Scratch::new("adapters-npx-cache");
    scratch.create();
    let cache = scratch.join("npm");
    let claude = "@agentclientprotocol/claude-agent-acp";
    assert!(!npx_has_in(&cache, &line(&format!("{claude}@0.115.1"))), "a computer with no cache has to fetch");
    cached(&cache, "0123456789abcdef", claude, "0.114.0");
    assert!(!npx_has_in(&cache, &line(&format!("{claude}@0.115.1"))), "another version of the package is not the one that is asked for");
    cached(&cache, "fedcba9876543210", claude, "0.115.1");
    assert!(npx_has_in(&cache, &line(&format!("{claude}@0.115.1"))), "the version that is asked for is there, under whatever hash npx gave it");
    // A line that names no exact version asks the registry which one is the newest at every start: it is told as a fetch.
    for asks_the_registry in [claude.to_string(), format!("{claude}@latest"), format!("{claude}@^0.115.0"), format!("{claude}@")] {
        assert!(!npx_has_in(&cache, &line(&asks_the_registry)), "{asks_the_registry}");
    }
    assert!(!npx_has_in(&cache, &line("pi-acp@0.0.9")), "the package of another agent is not in it");
    assert!(!npx_has_in(&cache, &["claude".to_string(), "--acp".to_string()]), "a program that is no `npx` line fetches nothing and says nothing of it");
}
