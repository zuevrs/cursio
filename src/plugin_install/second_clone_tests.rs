//! When a first, shallow clone of a ref that failed is followed by a whole one (`ref_for_a_whole_clone`).

use super::*;

#[test]
fn a_ref_that_git_did_not_take_gets_a_whole_clone_and_a_network_that_did_not_answer_does_not() {
    // What git says when a shallow clone is given a commit, and when the address is not one that it can clone: the whole clone is tried, as it always was.
    for said in [
        "fatal: Remote branch 0123abcd not found in upstream origin",
        "fatal: repository 'https://example.com/plugin.git/' not found",
        "fatal: unable to access 'https://example.com/plugin.git/': The requested URL returned error: 503",
    ] {
        assert_eq!(ref_for_a_whole_clone(Some("0123abcd"), said), Some("0123abcd"), "{said}");
    }
    // Nothing answered, or not in time: a second clone meets the same network and waits as long again.
    for said in [
        "git timed out after 120s",
        "fatal: unable to access 'https://example.com/plugin.git/': Could not resolve host: example.com",
        "fatal: unable to access 'https://example.com/plugin.git/': Failed to connect to example.com port 443 after 75003 ms: Couldn't connect to server",
        "fatal: unable to access 'https://example.com/plugin.git/': Failed to connect to example.com port 443: Connection refused",
        "fatal: unable to access 'https://example.com/plugin.git/': Operation timed out after 30001 milliseconds with 0 bytes received",
        "ssh: connect to host example.com port 22: Connection timed out",
        "ssh: connect to host example.com port 22: No route to host",
        "ssh: Could not resolve hostname example.com: nodename nor servname provided, or not known",
        "error: RPC failed; curl 56 Recv failure: Connection reset by peer",
        "fatal: unable to access 'https://example.com/plugin.git/': Failed to connect to example.com port 443: Network is unreachable",
    ] {
        assert_eq!(ref_for_a_whole_clone(Some("0123abcd"), said), None, "{said}");
    }
    // No ref was asked for: there is nothing to check out in a second clone, whatever the first said.
    assert_eq!(ref_for_a_whole_clone(None, "fatal: Remote branch main not found in upstream origin"), None);
}
