//! The build that a server names in its welcome (`Reply::Welcome::build`), and what a window makes of it (`Session::server_build`, `server_build_against`). An update leaves the server and
//! its panes running, so a new window meets the server of the build before it. The ids have no order, so only "the same" is known, and a server that names none is older than the word.
//! The `Server` row of Settings, About tells it (`Session::holder`, `settings_ui/about_page.rs`).

use super::*;
use crate::remote::Build;

/// A server of this process that says welcome with `build` in it and then listens until the window hangs up, as a server that is out already does.
fn says_build(build: Option<&str>) -> UnixStream {
    let (window, server) = UnixStream::pair().expect("a socket pair");
    let build = build.map(str::to_string);
    std::thread::Builder::new()
        .name("a server that names its build".into())
        .spawn(move || {
            let mut write = server.try_clone().expect("the server's end of the pair twice");
            let mut read = BufReader::new(server);
            if wire::read_raw(&mut read).is_err() {
                return;
            }
            let welcome = Reply::Welcome {
                version: wire::VERSION,
                server_id: 1,
                pid: 1,
                panes: Vec::new(),
                chat_tokens: true,
                parent_panes: Vec::new(),
                plugins: false,
                manager: true,
                wake: None,
                park: true,
                reads: Vec::new(),
                build,
            };
            let _ = write.write_all(&wire::control(&welcome));
            while wire::read_raw(&mut read).is_ok() {}
        })
        .expect("a thread");
    window
}

#[test]
fn a_server_of_this_build_names_the_build_it_was_made_from_and_the_window_takes_it_for_the_same() {
    let session = Session::connect(false).expect("the window's own server");
    assert_eq!(session.server_build().as_deref(), Some(crate::BUILD), "the server did not name the build it was made from");
    assert_eq!(session.server_build_against(crate::BUILD), Build::Same);
    session.close();
}

#[test]
fn a_server_of_another_build_is_another_and_one_that_names_none_is_older() {
    for (said, against) in [(Some(crate::BUILD), Build::Same), (Some("0123abcde"), Build::Other("0123abcde".to_string())), (None, Build::Older)] {
        let session = Session::over(says_build(said), false, None).expect("a session");
        assert_eq!(session.server_build().as_deref(), said);
        assert_eq!(session.server_build_against(crate::BUILD), against, "a server that names {said:?}");
        session.close();
    }
}

#[test]
fn a_window_that_runs_its_panes_itself_is_the_holder_and_a_server_that_outlives_it_is_told_by_its_build() {
    use super::Holder;
    // The window's own server goes with it: there is no other server to be older than the window.
    let own = Session::connect(false).expect("the window's own server");
    assert_eq!(own.holder(), Holder::ThisWindow);
    own.close();
    // A server that outlives the window: what it said of its build, against this window's.
    for (said, holds) in [(Some(crate::BUILD), Build::Same), (Some("0123abcde"), Build::Other("0123abcde".to_string())), (None, Build::Older)] {
        let session = Session::over(says_build(said), true, None).expect("a session");
        assert_eq!(session.holder(), Holder::Server(holds), "a server that names {said:?}");
        session.close();
    }
}
