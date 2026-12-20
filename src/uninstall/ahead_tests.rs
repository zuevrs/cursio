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
