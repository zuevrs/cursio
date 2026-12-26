use std::io;
use std::path::{Path, PathBuf};

/// Only resolve a bare launcher. Explicit paths (including project-relative
/// wrappers) belong to the caller. Never let a failed lookup reach PATH again.
pub(crate) fn bind(command: &mut [String], find: impl FnOnce(&str) -> Option<PathBuf>) -> io::Result<()> {
    let program = command.first_mut().ok_or(io::ErrorKind::InvalidInput)?;
    if Path::new(program).components().count() > 1 || Path::new(program).is_absolute() {
        return Ok(());
    }
    let path = find(program).filter(|path| path.is_absolute()).ok_or(io::ErrorKind::NotFound)?;
    *program = path.into_os_string().into_string().map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    #[test]
    fn one_launcher_survives_a_change_between_probe_and_resume() {
        let root = std::env::temp_dir().join(format!("launcher-{}-{}", std::process::id(), std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let install = |folder: &str| {
            let dir = root.join(folder);
            fs::create_dir(&dir).unwrap();
            let file = dir.join("omp");
            fs::write(&file, "#!/bin/sh\necho \"$0\"\n").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
            file
        };
        let first = install("other");
        let chosen = install("chosen copy");
        let mut line = vec!["omp".to_owned(), "--mode".into(), "rpc".into()];
        bind(&mut line, |_| Some(chosen.clone())).unwrap();
        let run = |words: &[String]| {
            Command::new(&words[0]).env_clear().env("PATH", first.parent().unwrap())
                .args(&words[1..]).output().map(|out| String::from_utf8(out.stdout).unwrap().trim_end().to_owned())
        };
        assert_eq!(run(&line).unwrap(), chosen.to_str().unwrap());
        line.extend(["--resume".into(), "s".into()]);
        bind(&mut line, |_| panic!("already selected")).unwrap();
        fs::remove_file(&chosen).unwrap();
        assert_eq!(run(&line).unwrap_err().kind(), io::ErrorKind::NotFound);
        fs::copy(&first, &chosen).unwrap();
        assert_eq!(run(&line).unwrap(), chosen.to_str().unwrap());
        let mut next = vec!["omp".to_owned()];
        bind(&mut next, |_| Some(first.clone())).unwrap();
        assert_eq!(run(&next).unwrap(), first.to_str().unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unresolved_names_never_reach_the_child_search_path() {
        let mut line = vec!["omp".to_owned()];
        for answer in [None, Some(PathBuf::from("project/omp"))] {
            assert_eq!(bind(&mut line, |_| answer).unwrap_err().kind(), io::ErrorKind::NotFound);
            assert_eq!(line[0], "omp");
        }
        line[0] = "./omp".into();
        bind(&mut line, |_| panic!("explicit launcher")).unwrap();
        assert_eq!(line[0], "./omp");
    }
}
