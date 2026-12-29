//! A question of ssh that the person put away, or that nobody answered, is told as that (`Needs::Unanswered`) and not as a login that no key opens: nothing is known to be wrong with
//! the key or the computer, and asking again is the cure. The one function from the words that ssh gave to the need (`needs_of`) is a table; the words that an attempt makes when it
//! ends for want of an answer are read back as the need in either language of the window; and a Cancel changes only the words of a login that is refused. ssh is a stand-in script that
//! says what it is told and ends, and the window is a stand-in that says whether the person said no.

use super::*;
#[cfg(unix)]
use crate::testkit::{scratch::Scratch, stage};

const REFUSED: &str = "me@devbox: Permission denied (publickey,password).";

/// What a connection said, as a person meets it, and what the person is to be told that it needs. The words of an attempt that ended for want of an answer are first: what ssh says
/// after a question is put away (`Permission denied`) is the same as what it says of a key that is wrong, so the two are not told apart by ssh's words.
fn said_and_needed() -> Vec<(&'static str, String, Option<Needs>)> {
    vec![
        ("nobody answered", format!("{UNANSWERED} (me@devbox): it was ended"), Some(Needs::Unanswered)),
        ("a cancel", format!("{CANCELLED} (me@devbox): it was ended"), Some(Needs::Unanswered)),
        ("nobody answered, as explained", unanswered_words(UNANSWERED, "me@devbox"), Some(Needs::Unanswered)),
        ("a cancel, as explained", unanswered_words(CANCELLED, "me@devbox"), Some(Needs::Unanswered)),
        ("the refusal of ssh after a cancel", format!("{CANCELLED} (me@devbox): it was ended\n{REFUSED}"), Some(Needs::Unanswered)),
        ("the refusal of ssh after ten minutes", format!("{UNANSWERED} (me@devbox): it was ended\n{REFUSED}"), Some(Needs::Unanswered)),
        // A key that is wrong, or none, is a login, as it was.
        ("permission denied", REFUSED.into(), Some(Needs::Login)),
        ("permission denied, again", "Permission denied, please try again.".into(), Some(Needs::Login)),
        ("too many keys", "Received disconnect from 10.0.0.7 port 22:2: Too many authentication failures".into(), Some(Needs::Login)),
        // What a person says no to in the question of a host key is an answer: it stays a host key.
        ("a host key never trusted", "Host key verification failed.".into(), Some(Needs::HostKey { changed: false })),
        (
            "a host key that changed",
            "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nOffending ECDSA key in /Users/me/.ssh/known_hosts:12\nHost key verification failed.".into(),
            Some(Needs::HostKey { changed: true }),
        ),
        ("no Cursio there", "zsh:1: command not found: cursio".into(), Some(Needs::Cursio)),
        ("a computer that is away", "ssh: connect to host devbox port 22: Operation timed out".into(), None),
        ("nothing said", String::new(), None),
    ]
}

#[test]
fn the_words_that_ssh_gave_are_told_as_the_need_that_they_are_and_what_was_not_answered_is_told_before_what_ssh_says_after_it() {
    for (name, said, needs) in said_and_needed() {
        assert_eq!(needs_of(&said), needs, "{name}: {said}");
    }
}

#[test]
fn what_the_window_told_of_an_unanswered_question_is_read_back_as_the_need_in_either_language() {
    for speaking in [crate::i18n::Lang::En, crate::i18n::Lang::Ru] {
        let _speaking = crate::i18n::forced::speak(speaking);
        for why in [UNANSWERED, CANCELLED] {
            let told = unanswered_words(why, "me@devbox");
            assert_eq!(needs_of(&told), Some(Needs::Unanswered), "{speaking:?}: {told}");
            // The paragraph after the line is the need's own sentence, and not the one that a login that is refused is told.
            assert!(told.ends_with(&Needs::Unanswered.hint("me@devbox")), "{speaking:?}: {told}");
            assert!(!told.contains(&Needs::Login.hint("me@devbox")), "{speaking:?}: {told}");
        }
    }
}

#[test]
fn what_is_kept_of_a_need_as_its_words_is_read_back_as_the_need() {
    for needs in Needs::ALL {
        assert_eq!(Needs::of_short(needs.short()), Some(needs), "{}", needs.short());
    }
    assert_eq!(Needs::of_short("something else"), None);
    // Asking again is what mends it, in the window: a line to type by hand is not offered.
    assert!(!Needs::Unanswered.asks_by_hand());
}

#[cfg(unix)]
fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// What the window knows of an attempt: whether ssh waits for a person, and whether the person said no.
#[cfg(unix)]
struct Window {
    asking: bool,
    refused: bool,
}

#[cfg(unix)]
impl Asked for Window {
    fn ready(&self, _: &mut Command) {}

    fn is_asking(&self) -> bool {
        self.asking
    }

    fn patience(&self) -> Duration {
        Duration::from_millis(300)
    }

    fn is_refused(&self) -> bool {
        self.refused
    }
}

/// A stand-in for ssh that says `words` on its error output and ends as ssh does when it gives up (the file is `ssh-NUMBER`, so that one folder holds every stand-in of a table).
#[cfg(unix)]
fn ssh_that_ends(folder: &Path, number: usize, words: &str) -> PathBuf {
    stage::executable(&folder.join(format!("ssh-{number}")), format!("#!/bin/sh\nprintf '%s\\n' '{words}' >&2\nexit 255\n"))
}

#[cfg(unix)]
#[test]
fn a_cancel_changes_the_words_of_a_login_that_no_key_opens_and_of_nothing_else() {
    let scratch = Scratch::new("not-answered");
    scratch.create();
    // What ssh says at its end, whether the person said no to a question of the attempt, and what the person is then told that the Computer needs.
    let table = [
        (REFUSED, false, Some(Needs::Login)),
        (REFUSED, true, Some(Needs::Unanswered)),
        ("Permission denied, please try again.\nme@devbox: Permission denied (publickey).", true, Some(Needs::Unanswered)),
        ("Received disconnect from 10.0.0.7 port 22:2: Too many authentication failures", true, Some(Needs::Unanswered)),
        ("Host key verification failed.", true, Some(Needs::HostKey { changed: false })),
        ("zsh:1: command not found: cursio", true, Some(Needs::Cursio)),
        ("ssh: connect to host devbox port 22: Connection refused", true, None),
    ];
    for (number, (said, refused, needs)) in table.into_iter().enumerate() {
        let ssh = ssh_that_ends(scratch.path(), number, said);
        let window = Window { asking: false, refused };
        let error = connect_inner(ssh.to_str().unwrap(), &devbox(), crate::testkit::slack_for(Duration::from_secs(30)), Some(&window)).expect_err(said).to_string();
        assert_eq!(needs_of(&error), needs, "{said} (said no: {refused}): {error}");
        // The cause is told in this program's words where it is the question, and ssh's own words are not what a person reads then.
        let question = needs == Some(Needs::Unanswered);
        assert_eq!(error.contains(CANCELLED), question, "{said} (said no: {refused}): {error}");
        assert_eq!(error.contains("Permission denied"), !question && said.contains("Permission denied"), "{said} (said no: {refused}): {error}");
    }
    // A connection that is not asked through the window has no person to say no: it ends as it always did.
    let ssh = ssh_that_ends(scratch.path(), table.len(), REFUSED);
    let error = connect_inner(ssh.to_str().unwrap(), &devbox(), crate::testkit::slack_for(Duration::from_secs(30)), None).expect_err("ssh refused").to_string();
    assert_eq!(needs_of(&error), Some(Needs::Login), "{error}");
}

#[cfg(unix)]
#[test]
fn a_question_that_nobody_answered_in_the_time_that_answers_are_given_is_told_as_not_answered() {
    let scratch = Scratch::new("not-answered-late");
    scratch.create();
    // ssh waits for the person for ever (it is `exec`ed, so that the end that is given to it is the end of the program that waits).
    let ssh = stage::executable(&scratch.path().join("ssh"), "#!/bin/sh\nexec sleep 60\n");
    let window = Window { asking: true, refused: false };
    let error = connect_inner(ssh.to_str().unwrap(), &devbox(), Duration::from_secs(300), Some(&window)).expect_err("nobody answered").to_string();
    assert_eq!(needs_of(&error), Some(Needs::Unanswered), "{error}");
    assert!(error.contains(UNANSWERED) && !error.contains(CANCELLED), "{error}");
}
