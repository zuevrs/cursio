//! The build in a welcome (`Reply::Welcome::build`) is data that a window and a server of two builds meet across an update: a welcome from before the word has none, and a welcome that
//! names none does not write the key, so a window of the build before reads it as it always did.

use super::*;

fn welcome(build: Option<&str>) -> Reply {
    Reply::Welcome {
        version: VERSION,
        server_id: 7,
        pid: 1,
        panes: Vec::new(),
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: false,
        manager: true,
        wake: None,
        park: true,
        reads: reads(),
        build: build.map(str::to_string),
    }
}

#[test]
fn a_welcome_names_the_build_of_its_server_and_one_from_before_the_word_names_none() {
    // What a server says is read back as it said it (a build of a tree with changes in it ends in `+` and a hash), and a server that names none is read as none.
    for build in [Some("0123abcde"), Some("0123abcde+4f5e6d7c8"), None] {
        let bytes = control(&welcome(build));
        let Outgoing::Reply(Reply::Welcome { build: said, .. }) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a welcome") };
        assert_eq!(said.as_deref(), build);
    }
    // The greeting of the build before the word, as it was on the wire: no `build` in it, read as none. A welcome with none writes none.
    let before = br#"{"Welcome":{"version":2,"server_id":7,"pid":1,"panes":[]}}"#;
    let Reply::Welcome { build, .. } = serde_json::from_slice(before).unwrap() else { panic!("not a welcome") };
    assert_eq!(build, None, "a server from before the word names no build");
    assert!(!String::from_utf8_lossy(&control(&welcome(None))).contains("build"), "a welcome that names no build says no word of it");
}
