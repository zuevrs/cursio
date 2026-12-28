//! A terminal login is a second launch. A name can resolve differently by the
//! time the browser is abandoned, or while the terminal is in the user's hands.
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Program {
    path: PathBuf,
    file: (u64, u64),
    size: u64,
    modified: std::time::SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
}

impl Program {
    pub(crate) fn at(path: &Path) -> Option<Self> {
        let meta = path.metadata().ok()?;
        if !path.is_absolute() || !meta.is_file() {
            return None;
        }
        let file = identity(path, &meta)?;
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt as _;
        Some(Self {
            path: path.to_owned(), file, size: meta.len(), modified: meta.modified().ok()?,
            #[cfg(unix)]
            changed: (meta.ctime(), meta.ctime_nsec()),
        })
    }

    pub(crate) fn still_at(&self, path: &Path) -> bool {
        self.path == path && Self::at(path).as_ref() == Some(self)
    }
}

fn identity(_path: &Path, _meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some((_meta.dev(), _meta.ino()))
    }
    #[cfg(windows)]
    {
        crate::os_query::file_identity(_path)
    }
}

/// Keep the executable of a direct CLI override for the card's login
/// and logout. Adapter flags are not terminal arguments. A launcher or
/// a different adapter does not identify the provider's CLI.
pub(crate) fn account_command(
    configured: &[String],
    command: &str,
    quote: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    let Some(executable) = configured.first() else { return Some(command.to_owned()) };
    let (binary, tail) = command.split_once(' ').unwrap_or((command, ""));
    let path = Path::new(executable);
    let Some(name) = path.file_name().and_then(|word| word.to_str()) else { return None };
    let same = if cfg!(windows) {
        name.eq_ignore_ascii_case(binary) || name.eq_ignore_ascii_case(&format!("{binary}.exe"))
    } else {
        name == binary
    };
    if !same || executable == binary {
        return Some(command.to_owned());
    }
    // A terminal opens in a different working directory. Never resolve a
    // relative path there, or fall back to another copy on PATH.
    if !path.is_absolute() || executable.chars().any(char::is_control) {
        return None;
    }
    #[cfg(windows)]
    if executable.contains(['%', '!']) {
        return None;
    }
    let program = quote(executable)?;
    #[cfg(windows)]
    let program = crate::limits::spelt_for(Path::new(&crate::pty::user_shell()), &program);
    Some(if tail.is_empty() { program } else { format!("{program} {tail}") })
}

/// A stored file may survive expiration, logout or an interrupted login.
/// For a card with a status command only the live reply can confirm it.
/// The caller supplies the bounded runner and selects the default account.
pub(crate) fn live_status(
    program: &Path,
    check: &crate::firstrun::Check,
    run: impl FnOnce(&Path, &[&str]) -> (crate::firstrun::Ran, String),
) -> Option<bool> {
    let args = check.command?;
    let original = Program::at(program)?;
    let (ended, text) = run(program, args);
    if !original.still_at(program) {
        return None;
    }
    crate::firstrun::signed_in_said(check, &|_| false, &|_| false, Some((&ended, &text)))
}

/// A profile can be removed and re-created with the very same label.
/// Login updates the contents of the folder, so its timestamp is immaterial.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Profile {
    #[default]
    Default,
    Managed(u64, u64),
    Unknown,
}

impl Profile {
    pub(crate) fn at(folder: Option<&Path>) -> Self {
        let Some(path) = folder else { return Self::Default };
        // A link to an existing account would otherwise inherit its identity
        // even on the first read after a restart.
        let Ok(meta) = path.symlink_metadata() else { return Self::Unknown };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 { // FILE_ATTRIBUTE_REPARSE_POINT
                return Self::Unknown;
            }
        }
        if !meta.is_dir() { return Self::Unknown }
        let Some((volume, number)) = identity(path, &meta) else {
            return Self::Unknown;
        };
        Self::Managed(volume, number)
    }

    /// A confirmation belongs to the row that was drawn, even if
    /// a subsequent read has already found a replacement at this path.
    pub(crate) fn confirmed(self, shown: Self, folder: &Path) -> bool {
        self == shown && self.matches(Some(folder))
    }

    pub(crate) fn matches(self, folder: Option<&Path>) -> bool {
        self != Self::Unknown && self == Self::at(folder)
    }
}

/// The adapter and its terminal entry can be different programs. Both
/// resolutions must survive the round trip, even when the names stay put.
pub(crate) struct Installation {
    programs: Vec<(String, Option<Program>)>,
}

impl Installation {
    pub(crate) fn capture<'a>(names: impl IntoIterator<Item = &'a str>, resolve: impl Fn(&str) -> PathBuf) -> Self {
        let mut programs = Vec::new();
        for name in names {
            if !programs.iter().any(|(known, _)| known == name) {
                programs.push((name.to_owned(), Program::at(&resolve(name))));
            }
        }
        Self { programs }
    }

    pub(crate) fn verified(&self, name: &str, resolve: impl Fn(&str) -> PathBuf) -> Option<&Path> {
        let mut selected = None;
        for (word, program) in &self.programs {
            let file = program.as_ref()?;
            if !file.still_at(&resolve(word)) {
                return None;
            }
            if word == name {
                selected = Some(file.path.as_path());
            }
        }
        selected
    }
}

/// The adapter can supply terminal options, but cannot select a different
/// home or search path. An inherited account stays inherited, including when
/// the user supplied its directory outside Cursio.
pub(crate) fn login_environment(
    run: &mut Command,
    offered: &[(String, String)],
    profile: Option<(&str, Option<&Path>)>,
) {
    for (name, value) in offered {
        // A custom launcher may be recognized only by the agent it
        // starts. Never let a terminal offer pick any card's other account.
        if name.is_empty() || name.contains(['=', '\0']) || value.contains('\0')
            || crate::vendors::all().iter().any(|vendor| {
                let spec = vendor.spec();
                spec.config_env_vars.iter().chain(spec.first_screen.signed_in.vars)
                    .any(|key| name.eq_ignore_ascii_case(key))
            })
            || profile.is_some_and(|(key, _)| name.eq_ignore_ascii_case(key))
            || ["HOME", "USERPROFILE", "HOMEDRIVE", "HOMEPATH", "PATH", "PATHEXT", "XDG_CONFIG_HOME",
                "XDG_DATA_HOME", "XDG_STATE_HOME", "APPDATA", "LOCALAPPDATA"]
                .iter().any(|key| name.eq_ignore_ascii_case(key))
        {
            continue;
        }
        run.env(name, value);
    }
    if let Some((key, Some(folder))) = profile {
        run.env(key, folder);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    struct Programs(PathBuf);

    impl Programs {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("login-{}-{:?}", std::process::id(), std::thread::current().id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn put(&self, name: &str, body: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            path
        }
    }

    impl Drop for Programs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reopening_a_direct_program_keeps_the_cli_and_drops_adapter_arguments() {
        let local = Programs::new();
        let cli = local.put("tool", r#"
            [ "$#" = 2 ] || exit 4
            [ "$1" = "account" ] || exit 5
            case "$2" in
                enter|leave) exit 0 ;;
                *) exit 7 ;;
            esac
        "#);
        let saved = vec![cli.to_str().unwrap().to_owned(), "--bridge".to_owned()];
        for action in ["enter", "leave", "enter"] {
            let line = format!("tool account {action}");
            let restored = account_command(&saved, &line, |word| Some(word.into())).unwrap();
            let mut words = restored.split_whitespace();
            assert_eq!(words.next(), cli.to_str());
            assert!(Command::new(&cli).env_clear().args(words).status().unwrap().success());
        }
        let custom = |name: &str| account_command(&[name.into()], "tool account enter", |word| Some(format!("'{word}'")));
        assert_eq!(custom("/team one/tool").as_deref(), Some("'/team one/tool' account enter"));
        assert!(custom("/team\nother/tool").is_none());
        assert!(custom("../other/tool").is_none());
        assert_eq!(custom("/team/adapter").as_deref(), Some("tool account enter"));
        assert!(account_command(&saved, "tool", |_| None).is_none());
    }

    #[test]
    fn expired_login_and_interrupted_retry_do_not_inherit_file_evidence() {
        use crate::firstrun::{Check, Ran};

        let local = Programs::new();
        let program = local.put("client", r#"
            [ "$1" = "status" ] || exit 5
            [ -d "$2" ] || exit 2
            [ -d "$2/active" ] || exit 1
        "#);
        let account = local.0.join("personal");
        let other = local.0.join("shared");
        fs::create_dir(&account).unwrap();
        fs::create_dir(&other).unwrap();
        let check = Check { command: Some(&["status"]), files: &["leftover"], ..Check::NOTHING };
        assert_eq!(crate::firstrun::signed_in_from(&check, &|_| false, &|_| true, None), Some(true));
        let read = |folder: &Path| live_status(&program, &check, |path, args| {
            let code = Command::new(path).env_clear().args(args).arg(folder).status().unwrap().code();
            (Ran::Ended { code, first_line: String::new() }, String::new())
        });
        fs::create_dir(other.join("active")).unwrap();
        for _ in 0..2 {
            fs::create_dir(account.join("active")).unwrap();
            assert_eq!(read(&account), Some(true));
            fs::remove_dir(account.join("active")).unwrap();
            assert_eq!(read(&account), Some(false));
            assert_eq!(read(&other), Some(true));
            assert_eq!(live_status(&program, &check, |_, _| (Ran::TimedOut, String::new())), None);
            assert_eq!(read(&local.0.join("missing")), None);
            assert_eq!(read(&account), Some(false));
        }
        let replacement = local.put("new", "exit 1");
        assert_eq!(live_status(&program, &check, |_, _| {
            fs::rename(replacement, &program).unwrap();
            (Ran::Ended { code: Some(0), first_line: String::new() }, String::new())
        }), None);
        assert_eq!(read(&account), Some(false));
    }

    #[test]
    fn confirmation_expires_on_replacement_and_a_link_cannot_restore_it() {
        let local = Programs::new();
        let row = local.0.join("selected");
        let previous = local.0.join("previous");
        fs::create_dir(&row).unwrap();
        let first = Profile::at(Some(&row));
        assert!(first.confirmed(first, &row));
        fs::rename(&row, &previous).unwrap();
        std::os::unix::fs::symlink(&previous, &row).unwrap();
        assert!(!first.confirmed(first, &row));
        let reopened = Profile::at(Some(&row));
        assert!(!reopened.confirmed(reopened, &row));
        fs::remove_file(&row).unwrap();
        fs::create_dir(&row).unwrap();
        let next = Profile::at(Some(&row));
        assert!(!first.confirmed(next, &row));
        assert!(!next.confirmed(first, &row));
        assert!(next.confirmed(next, &row));
    }

    #[test]
    fn reusing_a_label_cannot_reopen_another_assistants_profile() {
        let local = Programs::new();
        let folder = local.0.join("work");
        fs::create_dir(&folder).unwrap();
        let original = Profile::at(Some(&folder));
        assert!(original.matches(Some(&folder)));
        fs::create_dir(folder.join("new-state")).unwrap();
        assert!(original.matches(Some(&folder)));
        let away = local.0.join("elsewhere");
        fs::rename(&folder, &away).unwrap();
        assert!(!original.matches(Some(&folder)));
        assert!(!Profile::at(Some(&folder)).matches(Some(&folder)));
        fs::create_dir(&folder).unwrap();
        assert!(!original.matches(Some(&folder)));
        assert!(!original.matches(None));
        fs::remove_dir(&folder).unwrap();
        fs::rename(away, &folder).unwrap();
        assert!(original.matches(Some(&folder)));
    }

    #[test]
    fn a_replaced_status_command_cannot_confirm_its_successor() {
        let local = Programs::new();
        let program = local.put("read", "exit 0");
        let asked = Program::at(&program).unwrap();
        assert!(Command::new(&program).env_clear().status().unwrap().success());
        let next = local.put("next", "exit 9");
        let time = program.metadata().unwrap().modified().unwrap();
        fs::File::open(&next).unwrap().set_modified(time).unwrap();
        fs::rename(next, &program).unwrap();
        assert!(!asked.still_at(&program));
        assert!(!Command::new(&program).env_clear().status().unwrap().success());
        assert!(Program::at(&program).unwrap().still_at(&program));
    }

    #[test]
    fn an_unclassified_launcher_cannot_redirect_a_login_with_another_cards_environment() {
        let local = Programs::new();
        let executable = local.put("bridge", "exit 0");
        for vendor in crate::vendors::all() {
            let spec = vendor.spec();
            for key in spec.config_env_vars.iter().chain(spec.first_screen.signed_in.vars) {
                let mut run = Command::new(&executable);
                run.env_clear().env(key, "selected");
                let offered = [(key.to_lowercase(), "previous".into()), (key.to_string(), "other".into())];
                login_environment(&mut run, &offered, None);
                assert_eq!(run.get_envs().collect::<Vec<_>>(), vec![(std::ffi::OsStr::new(key), Some(std::ffi::OsStr::new("selected")))]);
            }
        }
        let mut run = Command::new(&executable);
        run.env_clear();
        login_environment(&mut run, &[("BAD=NAME".into(), "x".into()), ("OPTION".into(), "a\0b".into())], None);
        assert!(run.status().unwrap().success());
    }

    #[test]
    fn terminal_retry_uses_the_running_profile_and_rechecks_both_programs() {
        let local = Programs::new();
        local.put("adapter", "exit 0");
        let terminal = local.put("entry", r#"
            [ "$WORK_ROOT" = "$1" ] || exit 6
            [ "$MODE" = "interactive" ] || exit 8
            exit "$2"
        "#);
        let resolve = |word: &str| local.0.join(word);
        let install = Installation::capture(["adapter", "entry"], resolve);
        let other = local.put("other", "exit 0");
        let work = local.0.join("team one");
        let offer = [
            ("WORK_ROOT".into(), "unrelated".into()),
            ("MODE".into(), "interactive".into()),
            ("work_root".into(), "redirect".into()),
            ("PATH".into(), "other".into()),
        ];
        for code in [7, 0, 3, 0] {
            assert!(install.verified("entry", resolve).is_some());
            let mut run = Command::new(&terminal);
            run.env_clear().arg(&work).arg(code.to_string());
            login_environment(&mut run, &offer, Some(("WORK_ROOT", Some(&work))));
            assert_eq!(run.status().unwrap().code(), Some(code));
            assert!(install.verified("entry", resolve).is_some());
        }
        let mut own = Command::new(&terminal);
        own.env_clear().arg("default").arg("0").env("WORK_ROOT", "default");
        login_environment(&mut own, &offer, Some(("WORK_ROOT", None)));
        assert!(own.status().unwrap().success());
        assert!(install.verified("other", resolve).is_none());
        assert!(install.verified("entry", |_| other.clone()).is_none());
        fs::rename(other, local.0.join("adapter")).unwrap();
        assert!(install.verified("entry", resolve).is_none());
        let retry = Installation::capture(["adapter", "entry"], resolve);
        assert!(retry.verified("entry", resolve).is_some());
        fs::remove_file(terminal).unwrap();
        assert!(retry.verified("entry", resolve).is_none());
    }
}
