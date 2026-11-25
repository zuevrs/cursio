//! The tab pictures of `gh`, `man` and `curl` (b4166; Rex Beta tells all three by a picture of their own): each is told by a mark that the table already has for its kind of program, and none
//! by the prompt of a stranger. The GitHub CLI is the branch that git has, a manual is the page that the editors have, and `curl` is the key of the other programs that talk to a computer
//! over the network (`ssh`, `mosh` and `sftp`). No new drawing: the picture of each is one that the window draws already.

use super::*;

#[test]
fn gh_is_the_branch_man_is_the_page_and_curl_is_the_key_whatever_stands_before_their_names() {
    for (said, want) in [
        ("gh", Glyph::Git),
        ("man", Glyph::Editor),
        ("curl", Glyph::Key),
        ("GH", Glyph::Git),
        ("/usr/bin/man", Glyph::Editor),
        ("/usr/bin/curl", Glyph::Key),
        ("-curl", Glyph::Key),
        ("sudo curl -sSL https://example.org", Glyph::Key),
        ("env LANG=C man ls", Glyph::Editor),
        ("time gh pr list", Glyph::Git),
    ] {
        assert_eq!(program_glyph(Some(said)), want, "{said:?}");
    }
}

#[test]
fn a_name_that_only_begins_with_one_of_them_is_a_stranger_still() {
    for said in ["ghc", "gh-ost", "mandb", "manpath", "manim", "curlie", "curl-config", "ghostty"] {
        assert_eq!(program_glyph(Some(said)), Glyph::Prompt, "{said:?}");
    }
}
