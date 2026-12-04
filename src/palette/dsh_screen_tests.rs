//! The row of dsh in the palette: `⌥↵` goes to its screen only where dsh has one (a `tui` profile in its home), and what it starts is
//! `dsh --profile tui`, never the bare `dsh` that stops with `--profile <name> is required`. The rows come from `agents::available`, which
//! looks for the profile in a home made for the test (`vendors::dsh::TestHome`), never the home of the person who runs it.

use super::*;
use crate::vendors::dsh::screen_command;
use crate::testkit::vendors::dsh::TestHome;

/// The row of dsh, as the palette is given it where dsh and `npx` are installed, in a window on this Mac.
fn dsh_row() -> Agent {
    let found: std::collections::HashSet<String> = ["dsh".to_string(), "npx".to_string()].into();
    crate::agents::available(&crate::agents::candidates(&crate::config::Config::default()), &found, true)
        .into_iter()
        .find(|agent| agent.name == "dsh")
        .expect("dsh is offered")
}

#[test]
fn where_dsh_has_no_screen_its_row_says_thread_only_and_has_no_alt_enter() {
    let _home = TestHome::new("palette-none");
    let dsh = dsh_row();
    assert_eq!(Forms::of(&dsh), Forms::Only(Form::Chat));
    assert_eq!(agent_detail(&dsh), "Thread only  \u{b7}  dsh --profile acp");
    let keys = Forms::of(&dsh).keys();
    assert!(keys.iter().all(|(key, _)| *key != "\u{2325}\u{21b5}"), "no `\u{2325}\u{21b5}`: {keys:?}");
    // What `⌥↵` would have started is not there either: the row has no other form.
    assert_eq!(dsh.other_form(), None);
}

#[test]
fn where_the_profile_is_made_alt_enter_starts_the_screen_command_and_not_the_bare_program() {
    let home = TestHome::new("palette-tui");
    home.make_the_screen();
    let dsh = dsh_row();
    assert_eq!(Forms::of(&dsh), Forms::Both { first: Form::Chat });
    assert_eq!(agent_detail(&dsh), "Thread & Terminal  \u{b7}  dsh --profile acp");
    assert!(Forms::of(&dsh).keys().contains(&("\u{2325}\u{21b5}", "in terminal")));
    // What the window starts for `⌥↵` is the other form of the row (`run_choice`): it is `dsh --profile tui`.
    let other = dsh.other_form().expect("the other form");
    assert_eq!(other.command, screen_command());
    assert_ne!(other.command, "dsh");
    // The row is drawn as it always was: the form that `↵` starts.
    assert_eq!(Entry::agent(&dsh).detail.as_deref(), Some("Thread  \u{b7}  dsh --profile acp"));
}
