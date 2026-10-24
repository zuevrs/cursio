//! The copy of omp's own `config.yml` as it was before Cursio first changed it (`config.yml.cursio-backup`), the name that the other
//! agents' files have (`install::rewrite_keeping_first`): the first change makes it with the bytes the file had, a later change leaves
//! it alone, a file that was not there has none, it is as private as the file, and it is beside the config of the profile that omp
//! runs under. Every file is in a folder of the test's own.

use crate::acp::omp_rpc::{OmpModelConfig, with_test_omp_agent_dir};
use crate::sessions::Product;
use crate::vendors::omp::{omp_folder, try_omp_role_slash, with_test_omp_env};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

const COPY: &str = "config.yml.cursio-backup";

/// One way to say where omp's folder is: its name, what is set in the environment, the base of the accounts, and the folder that it
/// comes to.
type Shape<'a> = (&'a str, Vec<(&'a str, &'a Path)>, Option<&'a Path>, PathBuf);

/// What a person's config said before Cursio touched it: a comment, a theme and a preset are theirs, and all are in the copy.
const OWN: &str = "# mine\ntheme: dark\nmodelRoles:\n  default: a/b\nmodelPresets:\n  fast:\n    default: a/b\n    smol: c/d\n";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-omp-backup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|why| panic!("{} cannot be read: {why}", path.display()))
}

fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn the_first_change_keeps_the_config_as_it_was_and_a_later_change_leaves_the_copy_alone() {
    let dir = folder("first");
    std::fs::write(dir.join("config.yml"), OWN).unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert_eq!(read(&dir.join(COPY)), OWN, "the copy has the bytes that the config had before the change");
    assert!(read(&dir.join("config.yml")).contains("smol: x/y"), "and the config has the change");
    OmpModelConfig::set_role_in_dir(&dir, "slow", "x/z").unwrap();
    assert_eq!(read(&dir.join(COPY)), OWN, "a later change does not write over the copy");
    OmpModelConfig::apply_preset_in_dir(&dir, "fast").unwrap().expect("the preset is in the file");
    assert_eq!(read(&dir.join(COPY)), OWN, "and neither does a preset");
    assert_eq!(names_in(&dir), ["config.yml", COPY], "nothing else is left beside the two");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_that_is_not_there_needs_no_copy_and_a_change_that_writes_nothing_makes_none() {
    let dir = folder("none");
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert!(dir.join("config.yml").is_file(), "the config is made");
    assert!(!dir.join(COPY).exists(), "there was nothing to keep");
    let other = folder("nothing");
    std::fs::write(other.join("config.yml"), OWN).unwrap();
    assert!(OmpModelConfig::apply_preset_in_dir(&other, "no-such-preset").unwrap().is_none());
    assert!(!other.join(COPY).exists(), "a preset that is not there changes nothing, so nothing is kept");
    assert_eq!(read(&other.join("config.yml")), OWN);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn the_copy_is_as_private_as_the_config_that_a_token_is_in() {
    let dir = folder("mode");
    let config = dir.join("config.yml");
    std::fs::write(&config, "token: s3cret\nmodelRoles:\n  default: a/b\n").unwrap();
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o600)).unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert_eq!(read(&dir.join(COPY)), "token: s3cret\nmodelRoles:\n  default: a/b\n");
    assert_eq!(mode_of(&dir.join(COPY)), 0o600, "a copy of a config with a token in it was made readable by others");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_commands_of_a_thread_keep_the_copy_as_the_sheet_and_the_calls_do() {
    let dir = folder("commands");
    std::fs::write(dir.join("config.yml"), OWN).unwrap();
    let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/role smol x/y").expect("a role command of omp's"));
    assert!(!said.bad, "{}", said.note);
    assert_eq!(read(&dir.join(COPY)), OWN, "/role keeps the config as it was");
    let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/slow x/z").expect("a role command of omp's"));
    assert!(!said.bad, "{}", said.note);
    let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/modelpreset fast").expect("a preset command of omp's"));
    assert!(!said.bad, "{}", said.note);
    assert_eq!(read(&dir.join(COPY)), OWN, "/slow and /modelpreset leave the copy of the first change alone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_copy_is_beside_the_config_of_the_profile_that_omp_runs_under() {
    let tmp = folder("profiles");
    let home = tmp.join("home");
    let accounts = tmp.join("accounts");
    let (omp_env, pi_env, pi_rel) = (tmp.join("from-omp-env"), tmp.join("from-pi-env"), Path::new(".omp-custom"));
    std::fs::create_dir_all(&home).unwrap();
    let work = crate::accounts::add_in(&accounts, Product::Omp, "work", 0).unwrap();
    crate::accounts::use_profile_in(&accounts, Product::Omp, "work", 0).unwrap();
    let default = home.join(".omp").join("agent");
    // Each way to say where omp's folder is, with the folder it resolves to. The default is last: the others must not have made a
    // thing in it by the time they are done.
    let shapes: [Shape; 5] = [
        ("account", vec![], Some(accounts.as_path()), work.dir.clone()),
        ("config dir", vec![("PI_CONFIG_DIR", pi_rel)], Some(accounts.as_path()), home.join(".omp-custom").join("agent")),
        ("pi", vec![("PI_CODING_AGENT_DIR", pi_env.as_path()), ("PI_CONFIG_DIR", pi_rel)], Some(accounts.as_path()), pi_env.clone()),
        ("omp", vec![("OMP_CODING_AGENT_DIR", omp_env.as_path()), ("PI_CODING_AGENT_DIR", pi_env.as_path())], Some(accounts.as_path()), omp_env.clone()),
        ("default", vec![], None, default.clone()),
    ];
    for (name, vars, base, expected) in shapes {
        with_test_omp_env(&home, &vars, base, || {
            let dir = omp_folder();
            assert_eq!(dir, expected, "{name}: the folder omp runs in");
            std::fs::create_dir_all(&dir).unwrap();
            let own = format!("# the {name} profile\n{OWN}");
            std::fs::write(dir.join("config.yml"), &own).unwrap();
            let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/role smol x/y").expect("a role command of omp's"));
            assert!(!said.bad, "{name}: {}", said.note);
            assert_eq!(read(&dir.join(COPY)), own, "{name}: the copy is in the folder of the profile that was changed");
            assert!(read(&dir.join("config.yml")).contains("smol: x/y"), "{name}");
            if dir != default {
                assert!(!default.join(COPY).exists() && !default.join("config.yml").exists(), "{name}: omp's default folder was not touched");
            }
        });
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_link_to_the_config_keeps_the_copy_beside_the_file_it_points_at() {
    let dir = folder("link");
    let real = dir.join("dotfiles").join("omp.yml");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, OWN).unwrap();
    let link = dir.join("config.yml");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link was replaced by a file");
    assert_eq!(read(&real.with_file_name("omp.yml.cursio-backup")), OWN, "the copy is of the file that the link points at, as for any agent's file");
    assert!(!dir.join(COPY).exists(), "and not a second one beside the link");
    let _ = std::fs::remove_dir_all(&dir);
}
