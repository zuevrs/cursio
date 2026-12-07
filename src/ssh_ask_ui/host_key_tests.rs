//! What the card of ssh's first meeting with a host takes from the words of a question: the host, the kind of its key and its fingerprint, and nothing else taken for one.
use super::HostKey;

#[test]
fn the_key_of_a_host_that_ssh_has_not_met_is_read_from_what_ssh_says_and_nothing_else_is_taken_for_one() {
    let key = |host: &str, kind: &str, fingerprint: &str| Some(HostKey { host: host.to_string(), kind: kind.to_string(), fingerprint: fingerprint.to_string() });
    // The words of a recent ssh, with the line that says that the key has no other name, and the blank that ends the prompt.
    let recent = "The authenticity of host 'devbox (10.0.0.4)' can't be established.\nED25519 key fingerprint is SHA256:Zk3+9/abcDEF.\n\
                  This key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
    assert_eq!(HostKey::of(recent), key("devbox (10.0.0.4)", "ED25519", "SHA256:Zk3+9/abcDEF"));
    // An older ssh: no address, another kind of key, the fingerprint in hex pairs, and lines that end as a terminal's do.
    let older = "The authenticity of host 'box' can't be established.\r\nRSA key fingerprint is 12:34:ab:cd:ef.\r\nAre you sure you want to continue connecting (yes/no)? ";
    assert_eq!(HostKey::of(older), key("box", "RSA", "12:34:ab:cd:ef"));
    // A key that the picture of `VisualHostKey` follows, and one that a security key made.
    let drawn = "The authenticity of host 'box (::1)' can't be established.\nECDSA-SK key fingerprint is SHA256:abc.\n+---[ECDSA-SK 256]---+\n|   .o.   |\n+----[SHA256]-----+\nAre you sure?";
    assert_eq!(HostKey::of(drawn), key("box (::1)", "ECDSA-SK", "SHA256:abc"));

    // What is not ssh's first meeting with a host is no key: a passphrase, the use of a key, a prompt with only one of the two lines, and nothing.
    for text in [
        "Enter passphrase for key '/Users/me/.ssh/id_ed25519':",
        "Allow use of key SHA256:abc?",
        "Are you sure you want to continue connecting (yes/no/[fingerprint])?",
        "The authenticity of host 'box' can't be established.",
        "ED25519 key fingerprint is SHA256:abc.",
        "",
    ] {
        assert_eq!(HostKey::of(text), None, "{text:?}");
    }
    // What a person is to trust is what ssh wrote on one line: a blank in the kind, a control character in the name or an empty fingerprint is not a key.
    for (host, kind, fingerprint) in [("box", "The ED25519", "SHA256:abc."), ("bo\u{7}x", "ED25519", "SHA256:abc."), ("", "ED25519", "SHA256:abc."), ("box", "ED25519", ".")] {
        let words = format!("The authenticity of host '{host}' can't be established.\n{kind} key fingerprint is {fingerprint}\nAre you sure (yes/no)? ");
        assert_eq!(HostKey::of(&words), None, "{words:?}");
    }
}
