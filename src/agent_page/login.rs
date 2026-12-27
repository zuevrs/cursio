//! A command can fail to answer. Keep that distinct from both a missing
//! command and an explicit refusal. The selected ACP program speaks last.
use crate::catalogue::{Checked, Reply, State};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Login {
    #[default]
    Unsupported,
    Asked(Option<bool>),
}

impl Login {
    pub(crate) fn probe<C>(command: Option<C>, run: impl FnOnce(C) -> Option<bool>) -> Self {
        match command {
            Some(command) => Self::Asked(run(command)),
            None => Self::Unsupported,
        }
    }

    /// Keep a refusal from the adapter even if the default CLI still
    /// recognises a login. Listing methods alone proves neither outcome.
    pub(crate) fn resolve(self, checked: &mut Checked) -> Option<Option<bool>> {
        if refused(checked) {
            return Some(Some(false));
        }
        if let Some(Reply::Initialized { signed_in: Some(true), not_required, .. }) = &checked.reply {
            return (!not_required).then_some(Some(true));
        }
        let answer = match self {
            Self::Asked(answer) => answer,
            Self::Unsupported => {
                if matches!(&checked.reply, Some(Reply::Initialized { ways, .. }) if !ways.is_empty()) {
                    checked.state = State::Found;
                    return Some(None);
                }
                return None;
            }
        };
        if let Some(Reply::Initialized { not_required: false, .. }) = &checked.reply {
            checked.state = match answer {
                Some(true) => State::Ready,
                Some(false) => State::NeedsSignIn,
                None => State::Found,
            };
        }
        Some(answer)
    }
}

/// The next background CLI batch cannot reverse a scoped refusal.
pub(crate) fn refused(checked: &Checked) -> bool {
    matches!(&checked.reply, Some(Reply::AuthRequired(_) | Reply::Initialized { signed_in: Some(false), .. }))
}

/// The method id comes from another process and will become a shell word.
/// Leave the choice to the interactive adapter if it cannot be passed as a
/// single literal argument across all the supported shells.
pub(crate) fn terminal_method(ways: &[crate::catalogue::Way]) -> &[crate::catalogue::Way] {
    let Some(way) = ways.iter().find(|way| way.terminal).or_else(|| ways.first()) else { return &[] };
    if way.id.is_empty() || way.id.starts_with('-') || !way.id.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.:/@+".contains(&c)) {
        return &[];
    }
    std::slice::from_ref(way)
}

/// A return in another project must neither run nor consume this project's
/// request. A changed launch in the same project cancels the old request.
pub(crate) fn returning<E, P>(
    pending: &mut Vec<(E, Option<P>)>,
    project: Option<&P>,
    selected: impl Fn(&E) -> bool,
) -> Vec<E>
where
    P: PartialEq,
{
    let mut here = Vec::new();
    for (entry, folder) in std::mem::take(pending) {
        if folder.as_ref() != project {
            pending.push((entry, folder));
        } else if selected(&entry) {
            here.push(entry);
        }
    }
    here
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::Way;

    fn handshake(signed_in: Option<bool>) -> Checked {
        let ways = vec![Way { id: "local".into(), name: String::new(), terminal: true }];
        Checked {
            state: State::NeedsSignIn,
            reply: Some(Reply::Initialized { who: None, ways: ways.clone(), signed_in, not_required: false }),
            who: None,
            ways,
        }
    }

    #[test]
    fn returning_to_an_installed_override_checks_that_program_with_its_original_arguments() {
        use crate::catalogue::{self, Entry, Kind};
        use std::collections::HashSet;
        let dir = std::env::temp_dir().join(format!("login adapter {}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let program = crate::testkit::stage_windows::program(&dir, "local test", "#!/bin/sh\nexit 1\n", "exit /b 1");
        let word = program.to_str().unwrap().to_owned();
        let entry = Entry {
            id: "local-login".into(), name: "Local login".into(), kind: Kind::Acp,
            command: vec![word.clone(), "--scope".into(), "one two".into()],
            how_to_install: Vec::new(), homepage: String::new(), auth: Vec::new(),
            notes: String::new(), cwd: None, needs: word, own: true,
        };
        let mut pending = vec![(entry.clone(), Some(dir.clone()))];
        let selected = returning(&mut pending, Some(&dir), |current| current == &entry);
        for answer in [None, Some(false), Some(true)] {
            let mut checked = catalogue::check(&selected[0], &[], &HashSet::new(), false, &|launch| {
                assert_eq!(launch.program, program);
                assert_eq!(launch.args, ["--scope", "one two"]);
                handshake(answer).reply.unwrap()
            });
            Login::probe(None::<()>, |_| panic!("unexpected default login")).resolve(&mut checked);
            assert_eq!(checked.state, match answer {
                None => State::Found,
                Some(false) => State::NeedsSignIn,
                Some(true) => State::Ready,
            });
        }
        std::fs::remove_file(program).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_remote_method_cannot_add_terminal_input_or_select_another_option() {
        let mut ways = handshake(None).ways;
        ways[0].terminal = false;
        ways.push(Way { id: "org:sign-in".into(), name: String::new(), terminal: true });
        assert_eq!(terminal_method(&ways), &ways[1..]);
        for invalid in ["", "--cwd", "a\nb", "a' b", "%PATH%", "$(other)", "a|b", "é;exit"] {
            ways[1].id = invalid.to_owned();
            assert!(terminal_method(&ways).is_empty());
        }
    }

    #[test]
    fn a_failed_probe_is_retryable_and_does_not_confirm_a_previous_user() {
        let mut checked = handshake(None);
        for answer in [Some(true), None, Some(false), None, Some(true)] {
            let probe = Login::probe(Some(answer), |stub| stub);
            assert_eq!(probe.resolve(&mut checked), Some(answer));
            assert_eq!(checked.state, match answer {
                Some(true) => State::Ready,
                Some(false) => State::NeedsSignIn,
                None => State::Found,
            });
            assert!(!checked.ways.is_empty());
        }
    }

    #[test]
    fn unsupported_and_scoped_answers_do_not_borrow_the_default_login() {
        let absent = Login::probe(None::<()>, |_| panic!("unexpected command"));
        let mut custom = handshake(None);
        assert_eq!(absent.resolve(&mut custom), Some(None));
        assert_eq!(custom.state, State::Found);
        let mut no_login = handshake(Some(true));
        no_login.state = State::Ready;
        if let Some(Reply::Initialized { not_required, .. }) = &mut no_login.reply {
            *not_required = true;
        }
        assert_eq!(Login::Asked(Some(false)).resolve(&mut no_login), None);
        assert_eq!(no_login.state, State::Ready);
        for answer in [Some(false), None, Some(true)] {
            let mut denied = handshake(Some(false));
            assert_eq!(Login::Asked(answer).resolve(&mut denied), Some(Some(false)));
            assert_eq!(denied.state, State::NeedsSignIn);
            let mut failed = Checked { state: State::Failed(String::new()), reply: Some(Reply::Silent), ..handshake(None) };
            Login::Asked(answer).resolve(&mut failed);
            assert!(matches!(failed.state, State::Failed(_)));
        }
    }

    #[test]
    fn returns_are_consumed_once_for_the_same_project_and_command() {
        let mut pending = vec![(("a", "/old"), Some(8)), (("b", "/local b"), None), (("a", "/new"), Some(3))];
        assert_eq!(returning(&mut pending, Some(&3), |_| true), [("a", "/new")]);
        assert!(returning(&mut pending, Some(&3), |_| true).is_empty());
        assert!(returning(&mut pending, Some(&8), |(_, program)| *program == "/new").is_empty());
        assert_eq!(returning(&mut pending, None, |_| true), [("b", "/local b")]);
        assert!(pending.is_empty());
    }
}
