//! The paragraph of `NOTICES.md` that says what the crates of the app are under (the third pass of the hunt of words and claims). It names the licences, and `deny.toml` is the list that the
//! build is held to, so a licence that `deny.toml` lets in and the paragraph does not name is a crate under something that the page does not say. ISC was one: `rustls-webpki` and `untrusted`
//! (the TLS of the network layer of the toolkit) and `libloading` are under it alone.

use super::root;

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// The licences under `allow` of the table `[licenses]` of `deny.toml`, each as it is written there.
fn allowed() -> Vec<String> {
    let deny = read("deny.toml");
    let table = deny.split("\n[licenses]").nth(1).expect("the table [licenses] of deny.toml");
    let list = table.split("allow = [").nth(1).and_then(|rest| rest.split(']').next()).expect("the list `allow` of the table [licenses]");
    list.lines().filter_map(|line| line.trim().strip_prefix('"')?.split('"').next().map(str::to_string)).collect()
}

#[test]
fn every_licence_that_deny_toml_lets_in_is_named_in_the_paragraph_of_notices_md_that_says_what_the_crates_are_under() {
    let notices = read("NOTICES.md");
    let paragraph = notices.lines().find(|line| line.contains("Each is under its own open-source licence")).expect("the paragraph of NOTICES.md that names the licences of the crates");
    let named: Vec<&str> = paragraph.split(|ch: char| matches!(ch, ',' | ':') || ch.is_whitespace()).collect();
    let allowed = allowed();
    assert!(allowed.len() >= 10, "deny.toml lists {} licences and listed twelve when this was written: the list is not read where it is", allowed.len());
    for licence in &allowed {
        // `Apache-2.0 WITH LLVM-exception` is Apache-2.0 with a clause that gives more: the paragraph names the first.
        let name = licence.split(" WITH ").next().unwrap_or_default();
        assert!(named.contains(&name), "NOTICES.md does not name {name}, which deny.toml lets in: a crate under it alone is in the app, and the paragraph says that each is under one of those it names");
    }
    assert!(paragraph.contains("`deny.toml` lists the licences that may be built in"), "the paragraph no longer says that deny.toml is the list: {paragraph}");
}
