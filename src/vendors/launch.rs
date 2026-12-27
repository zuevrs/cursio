//! Executable identity for a terminal sign-in and the process it replaces.
use crate::agents::recovery::login::installation::{Installation, Program};
use std::path::{Path, PathBuf};

#[derive(PartialEq, Eq)]
struct File {
    path: PathBuf,
    program: Option<Program>,
}

impl File {
    fn new(path: &Path) -> Self {
        Self { path: path.to_owned(), program: Program::at(path) }
    }

    fn current(&self) -> bool {
        self.program.as_ref().is_some_and(|program| program.still_at(&self.path))
    }
}

/// Keep roles distinct even if two launchers happen to use the same runtime.
#[derive(PartialEq, Eq)]
pub(crate) struct Launch {
    executable: File,
    entry: Option<File>,
    cli: Option<File>,
}

impl Launch {
    pub(crate) fn capture(program: &Path, entry: Option<&Path>, cli: Option<&Path>) -> Self {
        Self {
            executable: File::new(program),
            entry: entry.map(File::new),
            cli: cli.map(File::new),
        }
    }

    fn current(&self) -> bool {
        self.executable.current()
            && self.entry.as_ref().is_none_or(File::current)
            && self.cli.as_ref().is_none_or(File::current)
    }

    pub(crate) fn permits(&self, next: &Self) -> bool {
        self == next && self.current()
    }

    pub(crate) fn direct(&self) -> bool {
        self.entry.is_some()
    }
}

/// A card can run its own CLI while the thread runs an installed adapter.
/// Keep the registry launcher separate: it is required only when actually used.
pub(crate) struct SignIn {
    launcher: Installation,
    card: Installation,
}

impl SignIn {
    pub(crate) fn capture(start: &str, wrapped: &str, card: Option<&str>, resolve: impl Fn(&str) -> PathBuf) -> Self {
        Self {
            launcher: Installation::capture([start, wrapped], &resolve),
            card: Installation::capture(card, resolve),
        }
    }

    pub(crate) fn verified(
        &self,
        running: &Launch,
        start: &str,
        word: &str,
        resolve: impl Fn(&str) -> PathBuf,
    ) -> Option<&Path> {
        if !running.current() {
            return None;
        }
        let card = self.card.verified(word, &resolve).filter(|path| {
            running.cli.as_ref().is_none_or(|cli| cli.path == *path)
        });
        if running.direct() {
            // Never run an uninstalled registry launcher for a terminal retry.
            return card.filter(|_| word != start);
        }
        let launcher = self.launcher.verified(start, resolve)?;
        if word == start {
            return (launcher == running.executable.path).then_some(launcher);
        }
        card
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::agents::recovery::login::installation::login_environment;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Command;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!(
                "launch-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            fs::create_dir(&folder).unwrap();
            Self(folder)
        }

        fn put(&self, name: &str, body: &str) -> PathBuf {
            let file = self.0.join(name);
            fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
            file
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn installed_adapter_retries_without_registry_and_checks_its_entry() {
        let local = Folder::new();
        let runtime = local.put("runtime", r#"exec "$@""#);
        let entry = local.put("adapter entry", r#"exec "$1" --version"#);
        let cli = local.put("tool", r#"
            if [ "$1" = --version ]; then echo 4.12.3; exit 0; fi
            [ "$TEAM" = "$1" ] && exit "$2"
            exit 8
        "#);
        let resolve = |word: &str| local.0.join(word);
        let installation = SignIn::capture("npx", "npx", Some("tool"), resolve);
        let build = || Launch::capture(&runtime, Some(&entry), Some(&cli));
        let running = build();
        let login = || installation.verified(&running, "npx", "tool", resolve);
        assert!(installation.verified(&running, "npx", "npx", resolve).is_none());
        assert!(installation.verified(&running, "npx", "another", resolve).is_none());
        let profile = local.0.join("project one");
        for code in [2, 0, 0] {
            let mut cmd = Command::new(login().unwrap());
            cmd.env_clear().arg(&profile).arg(code.to_string());
            login_environment(&mut cmd, &[("TEAM".into(), "other".into())], Some(("TEAM", Some(&profile))));
            assert_eq!(cmd.status().unwrap().code(), Some(code));
            assert!(login().is_some());
            if code == 0 {
                assert!(running.permits(&build()));
                let out = Command::new(&runtime).env_clear().arg(&entry).arg(&cli).output().unwrap();
                assert!(out.status.success());
                assert_eq!(out.stdout, b"4.12.3\n");
            }
        }
        let other = local.put("different", "exit 1");
        let mismatched = Launch::capture(&runtime, Some(&entry), Some(&other));
        assert!(!running.permits(&mismatched));
        assert!(installation.verified(&mismatched, "npx", "tool", resolve).is_none());
        assert!(!running.permits(&Launch::capture(&runtime, None, Some(&cli))));
        fs::remove_file(&entry).unwrap();
        assert!(login().is_none());
        assert!(!running.permits(&build()));
        fs::rename(other, &entry).unwrap();
        assert!(!running.permits(&build()));
        let reopened = build();
        assert!(reopened.permits(&build()));
        assert!(!local.0.join("npx").exists());
    }

    #[test]
    fn a_relink_during_login_cannot_redirect_the_next_spawn() {
        let local = Folder::new();
        let selected = local.put("selected", "echo 8.3.1");
        let stale = local.put("earlier", "echo 7.9.4");
        let link = local.0.join("cli");
        symlink(&selected, &link).unwrap();
        let resolve = |word: &str| local.0.join(word);
        let installation = SignIn::capture("cli", "cli", Some("cli"), resolve);
        let running = Launch::capture(&link, None, None);
        let login = || installation.verified(&running, "cli", "cli", resolve);
        assert_eq!(login(), Some(link.as_path()));
        let output = Command::new(login().unwrap()).env_clear().arg("login").output().unwrap();
        assert_eq!(output.stdout, b"8.3.1\n");
        fs::remove_file(&link).unwrap();
        symlink(stale, &link).unwrap();
        assert!(login().is_none());
        assert!(!running.permits(&Launch::capture(&link, None, None)));
        fs::remove_file(&link).unwrap();
        symlink(selected, &link).unwrap();
        assert!(running.permits(&Launch::capture(&link, None, None)));
        assert_eq!(login(), Some(link.as_path()));
    }
}
