//! `Continue where it stopped` (`build156_when_things_go_away`, D5) seen from omp's side. omp refuses `--restore` together with `--mode`, so an omp that died in
//! the middle of a turn and was opened again (`Resume Thread`) cannot be started in the turn; the Thread's button says plain words as the person's message,
//! `Continue where you stopped.` (`chat_ui/continue_where.rs`, which pins the words: omp's own `/retry` runs again a turn that failed, and a real omp answered it
//! with `Nothing to retry.` for a turn that was cut off inside a tool, 2026-11-05, where these words made it run the tool again). This is the line going the whole
//! way that a message goes (the engine, the bridge, the stand-in omp of `omp_standin.rs`): it arrives as a `prompt` whose message is those words and nothing else,
//! a message and no command, and no session is begun or switched by it. No real omp is run.

use super::omp_standin::*;
use super::*;

/// What the button of `Continue where it stopped` says (the headless build has no `chat_ui`, so the words are written here and pinned there as well).
const WORDS: &str = "Continue where you stopped.";

/// The messages of the `prompt` commands that reached omp, in order.
fn prompts(omp: &FakeOmp) -> Vec<String> {
    omp.got.iter().filter(|frame| frame["type"] == "prompt").filter_map(|frame| frame["message"].as_str().map(str::to_string)).collect()
}

#[test]
fn the_words_of_continue_where_it_stopped_reach_a_resumed_omp_as_a_plain_message() {
    let folder = work_folder("omp-continue-words");
    let kept = vec![OmpSession::new("old-1", &folder, &[("user", "fix the build"), ("assistant", "I am reading the build")])];
    let mut wired = Wired::start(omp_rpc_options(&folder, Some("old-1")), kept);
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, told: 2 })), "the Thread is back in the session with its two rows: {told:?}");
    assert!(prompts(&wired.omp).is_empty(), "nothing was said to omp by the load: {:?}", wired.omp.types());
    let before = wired.omp.switched_to();

    wired.talk.says(chat::Input::Say { text: WORDS.into(), files: Vec::new() });
    wired.run();

    assert_eq!(prompts(&wired.omp), vec![WORDS.to_string()], "omp is told the words, whole, as a prompt: {:?}", wired.omp.types());
    assert!(!WORDS.starts_with('/'), "a message and no command: omp's own `/retry` is for a turn that failed, and answered `Nothing to retry.` to one cut off inside a tool");
    assert_eq!(wired.omp.switched_to(), before, "the press opens no other session: it goes on in the one that was opened");
    assert!(!wired.omp.types().iter().any(|kind| kind == "new_session"), "and begins none: {:?}", wired.omp.types());
}
