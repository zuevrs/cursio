//! A page that did not load says what the person can try, in a line under the reason, for the reasons that have such a remedy and for no other.
use super::*;
use std::io::{Error, ErrorKind};

fn said(error: Error) -> String {
    crate::io_words::why(&error)
}

#[test]
fn a_name_that_no_server_answers_for_a_refusal_and_a_silence_each_has_a_step_of_its_own() {
    // Mended to the new fact (a failed page says one plain sentence in the window's language): the Mac said a name that no server answers for as `no such host`, which is no sentence of the
    // window's, and says what the PC says, in the words that both hosts make it of.
    let name = next_step(tr!("The server's name could not be found")).expect("a name that is not found has a step");
    let refused = next_step(&said(Error::from(ErrorKind::ConnectionRefused))).expect("a refusal has a step");
    let silent = next_step(&said(Error::from(ErrorKind::TimedOut))).expect("a server that does not answer has a step");
    let offline = next_step(&said(Error::from(ErrorKind::NetworkUnreachable))).expect("a network that is gone has a step");
    let secure = next_step(tr!("The page is not on a secure connection")).expect("a page that is not on https has a step");
    let all = [name, refused, silent, offline, secure];
    for (n, one) in all.iter().enumerate() {
        assert!(!one.trim().is_empty());
        for other in &all[n + 1..] {
            assert_ne!(one, other, "each of these says its own way out");
        }
    }
    assert_eq!(next_step(&said(Error::from(ErrorKind::ConnectionReset))), Some(silent), "a server that hangs up is as a server that is down or busy");
    assert_eq!(next_step(&format!("  {}  ", said(Error::from(ErrorKind::ConnectionRefused)))), Some(refused), "the spaces round the reason are none of its meaning");
    assert_eq!(next_step(&capital(&said(Error::from(ErrorKind::ConnectionRefused)))), Some(refused), "the first letter of the reason, small on the Mac and a capital on the PC, is none of its meaning");
}

#[test]
fn a_reason_with_no_remedy_to_name_has_no_step() {
    assert_eq!(next_step(""), None);
    assert_eq!(next_step("The site's certificate has expired"), None, "what the person cannot mend by trying again is not given a step that suggests it");
    assert_eq!(next_step("The page could not be loaded"), None);
    assert_eq!(next_step("The secure connection could not be made"), None);
}
