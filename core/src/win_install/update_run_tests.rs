//! An update from the first byte to the new window, in folders of the test's own (build238, item 6): the REAL `curl` of the system fetches the zip of a release and its `.sha256` from a server
//! on this computer's own address, the sum is made here, the REAL `tar` of the system opens the zip beside a build that runs, the new build is asked who it is and made current, and the small
//! program that stands beside the folders is started for real. The release is made by the test (its zip and its sum); the answers of the new build are the test's own, because a program of
//! Windows cannot be made here (what a build says is held by `says_tests`, and each step alone by the tests of the download, of `beside` and of the zip). It runs where the `tar` of the
//! system reads a zip: Windows and a Mac.

#![cfg(any(windows, target_os = "macos"))]

use super::beside::{check, install_around, put_beside, start, switch};
use super::says::{Language, Said};
use super::zip_tests::{release, write_zip};
use super::{CURRENT, EXE, STUB};
use crate::testkit::release_server::{ReleaseServer, system_curl};
use crate::testkit::scratch::fresh;
use crate::update_check::download::{Outcome, Tools, asset_name, fetch, file_url};
use std::path::Path;
use std::time::{Duration, Instant};

const REPO: &str = "cursio-dev/cursio";
const RUNNING: &str = "0.1.0-alpha.4";
const NEW: &str = "0.1.0-alpha.5";

/// The small program that stands beside the folders, made of what the system has so that it can be started: on Windows a copy of `whoami.exe` (it says who runs it and ends), on a Mac a
/// script that leaves a mark where `mark` says (a script is no program of Windows, which is why a PC makes none).
#[cfg(windows)]
fn small_program(at: &Path, _mark: &Path) {
    let from = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join("whoami.exe");
    std::fs::copy(&from, at).unwrap_or_else(|error| panic!("a copy of {}: {error}", from.display()));
}

#[cfg(unix)]
fn small_program(at: &Path, mark: &Path) {
    crate::testkit::stage::executable(at, format!("#!/bin/sh\necho started > '{}'\n", mark.display()));
}

/// Whether the small program was started: a Mac's leaves its mark within a few seconds; the copy of `whoami.exe` on Windows leaves none, and that it was started is `start` giving `Ok`.
fn started(mark: &Path) -> bool {
    if cfg!(windows) {
        return true;
    }
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while !mark.is_file() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    mark.is_file()
}

/// What the new build says when it is asked who it is: the version that was meant, in the language `wire`.
fn said(wire: u32) -> impl FnOnce(&Path) -> Result<Said, String> {
    move |_| Ok(Said { version: NEW.to_string(), wire })
}

#[test]
fn an_update_goes_from_a_server_through_curl_and_tar_to_a_new_build_that_is_current_and_started_while_the_old_one_stays() {
    let world = fresh("win-install-update-run");
    let curl = system_curl();
    assert!(curl.is_file(), "{} is not there: the program asks for the file through the curl of the system", curl.display());

    // The release: the zip that the package makes (the files of a build at its root) and its sum, as a page of a release holds them.
    let zip = std::fs::read(write_zip(&world, "made.zip", &release(NEW, b"the new build"))).unwrap();
    let (name, tag) = (asset_name(NEW), format!("v{NEW}"));
    let place = |file: &str| file_url("", REPO, &tag, file);
    let server = ReleaseServer::start(vec![(place(&name), zip.clone()), (place(&format!("{name}.sha256")), format!("{}  {name}\n", crate::sha256::hex(&zip)).into_bytes())]);

    // The install that runs: a build, the pointer that names it, and the small program beside the folders.
    let root = world.join("Programs").join("Cursio");
    let running = root.join(RUNNING).join(EXE);
    std::fs::create_dir_all(running.parent().unwrap()).unwrap();
    std::fs::write(&running, b"the build that runs").unwrap();
    std::fs::write(root.join(CURRENT), format!("{RUNNING}\r\n")).unwrap();
    let mark = world.join("started");
    small_program(&root.join(STUB), &mark);
    let install = install_around(&running).expect("a program in <root>\\<build>\\cursio.exe has an install");

    // The file comes through the curl of the system into the folder of Cursio's own, whole, and the sum that is made here says it is the one of the release.
    let data = world.join("data");
    let outcome = fetch(&Tools::stand_in(curl.as_os_str(), &server.origin()), REPO, NEW, &data);
    let Outcome::Whole(file) = outcome else { panic!("the file did not come whole: {outcome:?}") };
    assert_eq!(std::fs::read(&file).unwrap(), zip, "the bytes of the file are the bytes that were served");
    let asked = server.asked();
    assert!(asked.contains(&format!("GET {}", place(&name))) && asked.contains(&format!("GET {}", place(&format!("{name}.sha256")))), "the file and its sum were asked for: {asked:?}");

    // The tar of the system opens it beside the build that runs, and nothing is current until the new build has answered.
    put_beside(&install, NEW, &file).unwrap();
    assert_eq!(std::fs::read(install.exe(NEW).unwrap()).unwrap(), b"the new build");
    assert_eq!(install.current().as_deref(), Some(RUNNING));

    // It answers (as the test says it does) in the language of the panes that run, or in another that the card has to say first; only then is it made current, and the old build stays.
    let ours = crate::wire::VERSION;
    assert_eq!(check(&install, NEW, ours, said(ours)).unwrap().language, Language::Same);
    assert_eq!(check(&install, NEW, ours, said(ours + 1)).unwrap().language, Language::Another { theirs: ours + 1 });
    switch(&install, NEW).unwrap();
    assert_eq!((install.current().as_deref(), install.previous().as_deref()), (Some(NEW), Some(RUNNING)), "the new build is current and the old one is the way back");
    assert_eq!(std::fs::read(&running).unwrap(), b"the build that runs", "the folder of the build that ran is as it was");

    // The small program beside the folders is started, as the window starts it after it has saved what it holds.
    start(&install).unwrap();
    assert!(started(&mark), "the small program was started and left its mark");
}
