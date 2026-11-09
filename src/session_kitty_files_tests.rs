//! What a pane says when a picture that a program named by a file is not taken, and which panes are asked to read files at all
//! (`fix150`, b461). The store's own refusals are tested in `term_images_kitty_media_tests.rs`; here are the two places that use them:
//! the sink that feeds a pane (it says the refusal once, in the pane), and the session that registers it (it says where the program is).

use super::*;
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

fn sink() -> (Arc<Sink>, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols: 80, rows: 24 }, proxy.clone())));
    (Sink::new(term, proxy), rx)
}

/// What the pane was told as a problem since the last call.
fn problems(rx: &mut UnboundedReceiver<Incoming>) -> Vec<String> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|told| match told {
            Incoming::Problem(words) => Some(words),
            _ => None,
        })
        .collect()
}

/// The bytes of a program that sends a picture that is a file named `name`.
fn names(name: &str) -> Vec<u8> {
    format!("\x1b_Ga=T,f=100,t=f,i=1;{}\x1b\\", crate::mcp::base64(name.as_bytes())).into_bytes()
}

#[test]
fn a_picture_that_was_refused_is_said_once_in_the_pane_and_again_when_the_words_are_others() {
    let (sink, mut rx) = sink();
    sink.feed(&names("picture.png"));
    assert_eq!(problems(&mut rx), ["a picture was not shown: the name of the file is not a whole path"]);
    sink.feed(&names("picture.png"));
    sink.feed(b"ordinary output\r\n");
    assert!(problems(&mut rx).is_empty(), "the same words are not said at every picture of a program that tries again and again");
    // A whole path on every system: a path with no drive is no whole path on Windows, and would be refused in the words that were said already.
    let gone = std::env::temp_dir().join("cursio-no-such-folder").join("picture.png");
    sink.feed(&names(&gone.to_string_lossy()));
    let said = problems(&mut rx);
    assert!(said.len() == 1 && said[0].starts_with("a picture was not shown: the file cannot be read"), "{said:?}");
}

#[test]
fn a_pane_registered_in_a_session_of_another_computer_is_asked_to_read_no_file() {
    let dir = std::env::temp_dir().join(format!("cursio-kitty-register-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("picture.png");
    std::fs::write(&file, crate::term_images::encode_uncompressed_png(2, 2, 6, &[255; 16]).unwrap()).unwrap();
    let session = Session::connect(false).expect("a server of its own");
    let (here, _rx_here) = sink();
    session.register(61, here.clone());
    *lock(&session.shared.machine) = Some("devbox".to_string());
    let (there, mut rx_there) = sink();
    session.register(62, there.clone());

    let bytes = names(&file.to_string_lossy());
    here.feed(&bytes);
    there.feed(&bytes);
    assert_eq!(lock(&here.images).len(), 1, "a program of this computer names a file of this computer");
    assert_eq!(lock(&there.images).len(), 0, "a program of a Computer over ssh names a file that is not here");
    assert_eq!(problems(&mut rx_there).len(), 1, "and the pane says why");
    assert!(file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
