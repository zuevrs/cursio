//! Tests only: what the steps after the agents would do (`ahead`), as a window says it before the press: the links of the command that would go, how the login item and the session server stand. It
//! is read with nothing changed, from the same disk and the same questions that the steps use, so that what a sheet says is what the press then does.
//!
//! For a Unix only, as `steps_tests::world` is (it says why there).

use super::steps_tests::{Stand, world};
use super::*;

fn still_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

#[test]
fn it_says_the_link_the_login_item_and_the_server_and_changes_nothing_to_say_it() {
    let (_scratch, host, link) = world("uninstall-ahead");
    let stand = Stand::new(&link);
    let told = ahead(&host, &stand);
    assert_eq!(told, Ahead { links: vec!["~/.local/bin/cursio".to_string()], login: Login::On, server: Server::Running { panes: 3 }, in_a_pane: false });
    assert!(still_there(&link), "the link is where it was");
    assert!(stand.events.borrow().is_empty(), "nothing that changes was asked of the machine: {:?}", stand.events.borrow());
}

#[test]
fn what_it_says_is_what_the_steps_then_take_away() {
    let (_scratch, host, link) = world("uninstall-ahead-then");
    let stand = Stand::new(&link);
    let told = ahead(&host, &stand);
    let shown = told.links.clone();
    let mut out = Vec::new();
    let code = run_steps(&STEPS.iter().copied().filter(|step| step.how != "cursio completions uninstall").collect::<Vec<_>>(), &host, &stand, Options { dry: false, yes: true }, &mut "".as_bytes(), &mut out);
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
    assert_eq!(shown, ["~/.local/bin/cursio"]);
    assert!(!still_there(&link), "the link that was said to go is gone");
    // Said again, there is nothing left to say of the link, and the machine's answers are the ones that the stand-in now gives.
    let again = ahead(&host, &stand);
    assert!(again.links.is_empty(), "{again:?}");
}

#[test]
fn a_link_that_became_another_program_after_the_sheet_said_it_would_go_is_left_where_it_is() {
    let (_scratch, host, link) = world("uninstall-ahead-changed");
    let stand = Stand::new(&link);
    assert_eq!(ahead(&host, &stand).links, ["~/.local/bin/cursio"], "the sheet says that the link would be taken away");
    // While the sheet is up the name becomes a link to a program of the person's own: what the press finds is not what the sheet showed.
    let other = host.home().join("tools").join("other");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    crate::testkit::stage::executable(&other, "#!/bin/sh\nexit 0\n");
    std::fs::remove_file(&link).unwrap();
    crate::os_fs::symlink(&other, &link).unwrap();
    let ran = Runner::new(&host, &stand).step(LINK_AT, &[]);
    assert_eq!(ran.came, Came::Nothing, "the press looks at the name again and finds none of Cursio's: {ran:?}");
    assert_eq!(std::fs::read_link(&link).unwrap(), other, "what the person made is as it was");
    assert_eq!(first_run::read(&host.data), None, "nothing was taken away, so no mark of a removal is kept");
    assert!(stand.events.borrow().is_empty(), "nothing that changes was asked of the machine: {:?}", stand.events.borrow());
}

#[test]
fn with_nothing_left_it_says_nothing_for_the_link_and_the_two_that_are_off() {
    let (_scratch, host, link) = world("uninstall-ahead-none");
    std::fs::remove_file(&link).unwrap();
    let mut stand = Stand::new(&link);
    stand.server = Server::NotRunning;
    stand.login.set(Login::Off);
    assert_eq!(ahead(&host, &stand), Ahead { links: Vec::new(), login: Login::Off, server: Server::NotRunning, in_a_pane: false });
}

#[test]
fn a_link_that_leads_to_another_program_is_not_said_to_go() {
    let (_scratch, host, link) = world("uninstall-ahead-foreign");
    let other = host.home().join("tools").join("other");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    crate::testkit::stage::executable(&other, "#!/bin/sh\nexit 0\n");
    std::fs::remove_file(&link).unwrap();
    crate::os_fs::symlink(&other, &link).unwrap();
    let stand = Stand::new(&link);
    assert!(ahead(&host, &stand).links.is_empty());
    assert_eq!(std::fs::read_link(&link).unwrap(), other, "a link that is not Cursio's is as it was");
}

#[test]
fn the_link_that_the_panes_use_is_not_said_to_go_because_the_command_leaves_it_where_it_is() {
    let (_scratch, mut host, link) = world("uninstall-ahead-panes");
    let panes = host.pane_bin.clone().expect("the world has the folder of the panes");
    std::fs::create_dir_all(&panes).unwrap();
    let panes_link = panes.join("cursio");
    crate::os_fs::symlink(host.gathered.binary.as_ref().unwrap(), &panes_link).unwrap();
    host.gathered.path.as_mut().unwrap().insert(0, panes);
    let stand = Stand::new(&link);
    assert_eq!(ahead(&host, &stand).links, ["~/.local/bin/cursio"], "only the link that the person's terminal finds");
    assert!(still_there(&panes_link));
}

#[test]
fn a_server_that_this_command_runs_in_is_not_said_to_end_and_a_trouble_is_not_a_pane_count() {
    let (_scratch, host, link) = world("uninstall-ahead-pane");
    let mut stand = Stand::new(&link);
    stand.in_a_pane = true;
    let told = ahead(&host, &stand);
    assert!(told.in_a_pane && told.server == Server::Running { panes: 3 }, "{told:?}");
    stand.server = Server::Troubled("it does not answer".to_string());
    assert_eq!(ahead(&host, &stand).server, Server::Troubled("it does not answer".to_string()));
}

/// The program of the Cursio app `app` in the Applications folder of the home of the test, where a second install of Cursio keeps its own.
fn program_of(host: &Host, app: &str) -> PathBuf {
    host.home().join("Applications").join(app).join("Contents").join("MacOS").join("cursio")
}

#[test]
fn a_link_that_another_install_made_over_the_name_after_the_sheet_was_read_is_not_said_to_go_and_is_left_by_the_press() {
    let (_scratch, host, link) = world("uninstall-ahead-another");
    let stand = Stand::new(&link);
    assert_eq!(ahead(&host, &stand).links, ["~/.local/bin/cursio"], "the sheet says that the link would be taken away");
    // While the sheet is up, another install of Cursio is set up and makes its own link over the name: it is Cursio's, and it is not this install's.
    let other = program_of(&host, "Cursio Beta.app");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    crate::testkit::stage::executable(&other, "#!/bin/sh\nexit 0\n");
    std::fs::remove_file(&link).unwrap();
    crate::os_fs::symlink(&other, &link).unwrap();
    // A sheet that is read now does not offer the link of another install to go: it says under the step that the link stays, and why.
    let said = ahead(&host, &stand).links;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("another install of Cursio") && said[0].contains("~/.local/bin/cursio") && !said[0].starts_with("~/.local/bin/cursio"), "{said:?}");
    let ran = Runner::new(&host, &stand).step(LINK_AT, &[]);
    assert_eq!(ran.came, Came::Skipped, "a link that is left is left to the person: {ran:?}");
    assert_eq!(ran.lines.last(), Some(&said[0]), "the press ends the step with the line that the sheet showed: {ran:?}");
    assert_eq!(std::fs::read_link(&link).unwrap(), other, "the link of the other install is as it was");
    assert_eq!(first_run::read(&host.data), None, "nothing was taken away, so no mark of a removal is kept");
    assert!(stand.events.borrow().is_empty(), "nothing that changes was asked of the machine: {:?}", stand.events.borrow());
}

#[test]
fn a_link_to_a_cursio_app_that_is_not_there_any_more_is_taken_away_by_the_press_as_the_sheet_said() {
    let (_scratch, host, link) = world("uninstall-ahead-dead");
    std::fs::remove_file(&link).unwrap();
    // The app that the command was linked to was moved away or deleted: the link goes nowhere, and no install's command runs through it.
    crate::os_fs::symlink(program_of(&host, "Cursio Old.app"), &link).unwrap();
    let stand = Stand::new(&link);
    assert_eq!(ahead(&host, &stand).links, ["~/.local/bin/cursio"]);
    let ran = Runner::new(&host, &stand).step(LINK_AT, &[]);
    assert_eq!(ran.came, Came::Done, "{ran:?}");
    assert!(!still_there(&link), "the link that went nowhere is gone");
    assert_eq!(first_run::read(&host.data), Some(Marker::Removed));
}
