//! Files that a task is told to read: only paths of the folder, never a secret by its name, and found again the same at the start.

use super::fixtures::Setup;
use super::refs::{Kind, Why, resolve, still_holds};

#[test]
fn a_file_and_a_folder_of_the_project_are_found_as_they_are() {
    let world = Setup::new("refs-found");
    world.make("docs/guide.md", "words\n");
    let file = resolve(&world.folder, "src/lib.rs").unwrap();
    assert_eq!((file.path.as_str(), file.kind, file.real.as_str()), ("src/lib.rs", Kind::File, "src/lib.rs"));
    let folder = resolve(&world.folder, "./docs/").unwrap();
    assert_eq!((folder.path.as_str(), folder.kind), ("docs", Kind::Folder));
}

#[test]
fn a_path_that_climbs_or_has_a_root_is_no_path_of_the_project() {
    let world = Setup::new("refs-climb");
    for raw in ["../x", "/etc/hosts", "src/../../x", "", "   ", ".", "src/\0lib.rs", "a\nb"] {
        assert_eq!(resolve(&world.folder, raw), Err(Why::NotAPath), "{raw:?}");
    }
    let long = "a/".repeat(200);
    assert_eq!(resolve(&world.folder, &long), Err(Why::NotAPath));
}

#[test]
fn a_path_that_is_not_there_is_missing() {
    let world = Setup::new("refs-missing");
    assert_eq!(resolve(&world.folder, "src/none.rs"), Err(Why::Missing));
    assert_eq!(resolve(&world.folder, "none/deeper/none.rs"), Err(Why::Missing));
}

#[test]
fn names_that_usually_hold_a_secret_and_gits_own_files_are_left_out_by_name() {
    let world = Setup::new("refs-names");
    let secrets = [
        ".env", ".env.local", ".envrc", "deploy.pem", "config/secrets.json", ".ssh/id_rsa", "keys/server.key", "app/credentials.toml", ".npmrc", "src/my_password.txt", ".pgpass",
        "infra/terraform.tfstate", "gcp/service-account-prod.json", "keys/id_ed25519_work",
    ];
    for name in secrets {
        world.make(name, "x\n");
        assert_eq!(resolve(&world.folder, name), Err(Why::Credential), "{name}");
    }
    world.make(".git/config", "[core]\n");
    assert_eq!(resolve(&world.folder, ".git/config"), Err(Why::GitInternals));
    for name in ["notes.txt", ".env.example", "keys/id_rsa.pub"] {
        world.make(name, "x\n");
        assert!(resolve(&world.folder, name).is_ok(), "{name}: a name that says nothing, a sample and a public key are used");
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_of_the_folder_is_outside_and_a_link_to_a_secret_is_known_by_where_it_leads() {
    let world = Setup::new("refs-links");
    let elsewhere = world.folder.parent().unwrap().join("elsewhere.txt");
    std::fs::write(&elsewhere, "not the project's\n").unwrap();
    crate::os_fs::symlink(&elsewhere, world.folder.join("out.txt")).unwrap();
    assert_eq!(resolve(&world.folder, "out.txt"), Err(Why::Outside));
    world.make(".env", "TOKEN=nope\n");
    crate::os_fs::symlink(".env", world.folder.join("innocent.txt")).unwrap();
    assert_eq!(resolve(&world.folder, "innocent.txt"), Err(Why::Credential), "its name says nothing and what it leads to does");
    crate::os_fs::symlink(".", world.folder.join("again")).unwrap();
    assert_eq!(resolve(&world.folder, "again"), Err(Why::Outside), "the folder itself is not a reference");
}

#[test]
fn a_reference_that_is_edited_still_holds_and_one_that_is_replaced_does_not() {
    let world = Setup::new("refs-swap");
    world.make("a.txt", "one\n");
    world.make("b.txt", "two\n");
    let shown = resolve(&world.folder, "a.txt").unwrap();
    assert_eq!(still_holds(&world.folder, &shown), Ok(()));

    world.make("a.txt", "one, edited\n");
    assert_eq!(still_holds(&world.folder, &shown), Ok(()), "the same file, with other words in it");

    std::fs::remove_file(world.folder.join("a.txt")).unwrap();
    assert_eq!(still_holds(&world.folder, &shown), Err(Why::Missing));

    std::fs::create_dir(world.folder.join("a.txt")).unwrap();
    assert_eq!(still_holds(&world.folder, &shown), Err(Why::Swapped), "a folder where the file was");
}

#[cfg(unix)]
#[test]
fn a_link_put_where_a_file_was_is_a_swap_and_one_that_leaves_is_outside() {
    let world = Setup::new("refs-link-swap");
    world.make("a.txt", "one\n");
    world.make("b.txt", "two\n");
    let shown = resolve(&world.folder, "a.txt").unwrap();

    std::fs::remove_file(world.folder.join("a.txt")).unwrap();
    crate::os_fs::symlink("b.txt", world.folder.join("a.txt")).unwrap();
    assert_eq!(still_holds(&world.folder, &shown), Err(Why::Swapped), "it leads to another file now");

    std::fs::remove_file(world.folder.join("a.txt")).unwrap();
    let elsewhere = world.folder.parent().unwrap().join("elsewhere.txt");
    std::fs::write(&elsewhere, "x\n").unwrap();
    crate::os_fs::symlink(&elsewhere, world.folder.join("a.txt")).unwrap();
    assert_eq!(still_holds(&world.folder, &shown), Err(Why::Outside));
}

#[test]
#[cfg(target_os = "linux")]
fn an_approval_cannot_alias_two_non_text_link_targets() {
    use std::ffi::OsStr;
    use std::os::unix::{ffi::OsStrExt, fs::symlink};

    let world = Setup::new("refs-byte-alias");
    let link = world.folder.join("document");
    for bytes in [b"item-\xff", b"item-\xfe"] {
        let name = OsStr::from_bytes(bytes);
        std::fs::write(world.folder.join(name), b"sample").unwrap();
        symlink(name, &link).unwrap();
        assert_eq!(resolve(&world.folder, "document"), Err(Why::NotAPath));
        std::fs::remove_file(&link).unwrap();
    }
}

#[test]
fn windows_aliases_are_rejected_before_touching_the_disk() {
    let world = Setup::new("refs-win-alias");
    for path in [r"C:relative", r"C:\src\file", r"\\server\share", r"src\..\file", "src/a:stream", "src/NUL.txt", "src/COM¹", "src/.git./config", "src/.. /file"] {
        assert_eq!(resolve(&world.folder, path), Err(Why::NotAPath));
    }
    assert_eq!(resolve(&world.folder, ".GiT/config"), Err(Why::GitInternals));
}
