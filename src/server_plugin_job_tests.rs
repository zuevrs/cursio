//! A job of a plugin (an install, an update, a roll back, a look for newer ones) begins with a word to the window that it is at work, and the window says so until it is told how
//! the job ended. The job tells that itself; where its thread could not be made, or died of a panic in the middle, `run_plugin_job` tells it, as a failure.
//!
//! No program is run and no plugin is touched: the jobs here are closures of the test.

use super::*;
use crate::testkit::slack_for;

/// A window, seated, with the queue of what it is sent.
fn seat() -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client { id: 1, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: false, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    (client, queue)
}

/// What one frame of the queue says of a job: which job, the words, whether it is over, and whether it failed.
fn progress(frame: Frame) -> (String, String, bool, bool) {
    let mut bytes: &[u8] = &frame;
    match wire::read_raw(&mut bytes).expect("a whole frame").into_outgoing().expect("a word of the server") {
        wire::Outgoing::Reply(Reply::PluginProgress { what, text, done, error }) => (what, text, done, error),
        _ => panic!("a word about a job was expected"),
    }
}

#[test]
fn a_job_whose_thread_could_not_be_made_is_told_to_the_window_as_failed() {
    let (client, queue) = seat();
    let _refused = threads::refuse("plugin-install");
    Server::run_plugin_job(&client, "plugin-install", "install:somewhere".to_string(), || panic!("a job runs on the thread that was not made"));
    let (what, text, done, error) = progress(queue.try_recv().expect("the window was told at once"));
    assert_eq!((what.as_str(), done, error), ("install:somewhere", true, true));
    assert!(text.starts_with("It could not be started"), "{text}");
    assert!(queue.try_recv().is_err(), "and told once");
}

#[test]
fn a_job_that_dies_of_a_panic_is_told_to_the_window_as_failed() {
    let (client, queue) = seat();
    Server::run_plugin_job(&client, "plugin-update", "update:somewhere".to_string(), || panic!("the job failed in the middle"));
    let frame = queue.recv_timeout(slack_for(Duration::from_secs(10))).expect("the window was told that the job stopped");
    let (what, text, done, error) = progress(frame);
    assert_eq!((what.as_str(), done, error), ("update:somewhere", true, true));
    assert_eq!(text, "It stopped before it was done");
}

#[test]
fn a_job_that_ends_by_itself_tells_the_window_only_what_it_says() {
    let (client, queue) = seat();
    let says = client.clone();
    let (ended, wait) = mpsc::channel::<()>();
    Server::run_plugin_job(&client, "plugin-outdated", "outdated".to_string(), move || {
        says.reply(&Reply::PluginProgress { what: "outdated".to_string(), text: "All plugins are up to date".to_string(), done: true, error: false });
        let _ = ended.send(());
    });
    wait.recv_timeout(slack_for(Duration::from_secs(10))).expect("the job ran");
    let (what, text, done, error) = progress(queue.try_recv().expect("what the job said"));
    assert_eq!((what.as_str(), text.as_str(), done, error), ("outdated", "All plugins are up to date", true, false));
    assert!(queue.try_recv().is_err(), "a job that ended well is not told again as one that failed");
}
