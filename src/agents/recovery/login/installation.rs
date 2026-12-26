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
}

impl Program {
    pub(crate) fn at(path: &Path) -> Option<Self> {
        let meta = path.metadata().ok()?;
        if !path.is_absolute() || !meta.is_file() {
            return None;
        }
        let file = identity(path, &meta)?;
        Some(Self { path: path.to_owned(), file, size: meta.len(), modified: meta.modified().ok()? })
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
        let Some((volume, number)) = path.metadata().ok().filter(|meta| meta.is_dir()).and_then(|meta| identity(path, &meta)) else {
            return Self::Unknown;
        };
        Self::Managed(volume, number)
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
        if profile.is_some_and(|(key, _)| name.eq_ignore_ascii_case(key))
            || ["HOME", "USERPROFILE", "PATH", "XDG_CONFIG_HOME", "APPDATA", "LOCALAPPDATA"]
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
