//! A link in the folder that a plugin is installed from. A Unix makes it again in the copy; Windows cannot make a link again for every account (a symbolic link needs a right that an ordinary account lacks), so there a link is
//! read for what it leads to: one that leads to a place INSIDE the plugin's folder is copied as what it leads to, a folder or a file, and one that leads out of it, or that cannot be read, is left out and the line that tells
//! what the install did says how many were left out and the name of the first. A junction is the link that every account can make; a file symbolic link is tried where the account may make one.

use super::*;
use crate::testkit::scratch::Scratch;

fn options(root: &Path) -> InstallOptions {
    InstallOptions {
        plugins_dir: root.join("config_plugins"),
        data_dir: root.join("data"),
        catalogs: Vec::new(),
        from_pane: false,
        max_total_bytes: MAX_TOTAL_BYTES,
        max_file_bytes: MAX_SINGLE_FILE_BYTES,
        git_timeout: Duration::from_secs(30),
        budgets: Budgets::default(),
    }
}

/// A plugin folder `name` under `root`: a manifest, the program it runs and a folder `real` with a file in it.
fn plugin(root: &Path, name: &str) -> PathBuf {
    let folder = root.join(name);
    std::fs::create_dir_all(folder.join("real")).expect("the folders");
    let manifest = format!("id = \"{name}\"\nname = \"Links\"\nversion = \"0.1.0\"\ndescription = \"Links for tests\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n\n[[commands]]\nid = \"ping\"\ntitle = \"Ping\"\n");
    std::fs::write(folder.join("plugin.toml"), manifest).expect("the manifest");
    std::fs::write(folder.join("run.sh"), "#!/bin/sh\n").expect("the program");
    std::fs::write(folder.join("real").join("data.txt"), "inside").expect("a file in the folder");
    folder
}

/// A junction `link` that leads to the folder `to`.
#[cfg(windows)]
fn junction(link: &Path, to: &Path) {
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(to).output().expect("the system's own command is started");
    assert!(made.status.success(), "the junction was not made: {} {}", String::from_utf8_lossy(&made.stdout), String::from_utf8_lossy(&made.stderr));
}

#[cfg(windows)]
#[test]
fn a_junction_that_leads_inside_the_folder_is_copied_as_what_it_leads_to_and_one_that_leads_out_is_left_out_and_said() {
    let scratch = Scratch::new("plugin-links");
    let root = scratch.create();
    let source = plugin(root, "linked");
    let outside = root.join("outside-folder");
    std::fs::create_dir_all(&outside).expect("a folder outside");
    std::fs::write(outside.join("secret.txt"), "secret").expect("a file outside");
    junction(&source.join("inside-link"), &source.join("real"));
    junction(&source.join("outside-link"), &outside);
    let opts = options(root);
    let outcome = install_plugin(&source.to_string_lossy(), None, false, &opts).expect("the plugin is installed");
    let copy = opts.plugins_dir.join("linked");
    assert_eq!(std::fs::read_to_string(copy.join("real").join("data.txt")).expect("the folder itself is copied"), "inside");
    assert_eq!(std::fs::read_to_string(copy.join("inside-link").join("data.txt")).expect("the junction is copied as the folder that it leads to"), "inside");
    assert!(!std::fs::symlink_metadata(copy.join("inside-link")).expect("it is there").file_type().is_symlink(), "and as a folder, not as a link");
    assert!(std::fs::symlink_metadata(copy.join("outside-link")).is_err(), "a junction that leads out of the folder is left out");
    assert!(outside.join("secret.txt").is_file(), "what it leads to is as it was");
    assert!(outcome.summary_text.contains("outside-link"), "the line of the install names the link that was left out: {}", outcome.summary_text);
    assert!(!outcome.summary_text.contains("inside-link"), "and only that one: {}", outcome.summary_text);
}

#[cfg(windows)]
#[test]
fn a_file_link_that_leads_inside_is_copied_as_the_file_and_one_that_leads_out_is_left_out_where_the_account_may_make_one() {
    use std::os::windows::fs::symlink_file;
    let scratch = Scratch::new("plugin-file-links");
    let root = scratch.create();
    let source = plugin(root, "filelinked");
    let outside = root.join("outside.txt");
    std::fs::write(&outside, "secret").expect("a file outside");
    if let Err(refused) = symlink_file(source.join("real").join("data.txt"), source.join("inside.txt")) {
        println!("SKIPPED: this account may not make a symbolic link ({refused})");
        return;
    }
    symlink_file(&outside, source.join("outside.txt")).expect("the second link is made where the first was");
    let opts = options(root);
    let outcome = install_plugin(&source.to_string_lossy(), None, false, &opts).expect("the plugin is installed");
    let copy = opts.plugins_dir.join("filelinked");
    assert_eq!(std::fs::read_to_string(copy.join("inside.txt")).expect("the link is copied as the file that it leads to"), "inside");
    assert!(!std::fs::symlink_metadata(copy.join("inside.txt")).expect("it is there").file_type().is_symlink(), "a file, not a link");
    assert!(std::fs::symlink_metadata(copy.join("outside.txt")).is_err(), "a link that leads out of the folder is left out");
    assert!(outcome.summary_text.contains("outside.txt"), "{}", outcome.summary_text);
}
