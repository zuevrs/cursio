//! A line that ends before any mark or any look at the front can see it (build139's follow, b917). In a shell that says nothing of its commands (no
//! `OSC 133`) a line that takes less than the server's look at the front (700 ms) is never seen in front and never told to be over, so the row would
//! wait ten minutes and be let go. What the tab does say is that it printed, went quiet, and has the shell's prompt on its screen again under the
//! line that was typed. Pure: the text of a screen, a time and a stage; no window, no tab, no program.

use super::follow::{self, Front, Seen, Stage};
use std::time::Duration;

const LINE: &str = "claude update";

fn secs(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

#[test]
fn a_quiet_tab_with_its_prompt_back_ends_a_line_that_was_never_seen_to_run_and_a_shell_in_front_alone_still_does_not() {
    // The shell says nothing of its commands and the program was never in front: the sights are the shell, and then the quiet with the prompt back.
    let mut stage = Stage::Typed;
    for seen in [Seen::Front(Front::Shell), Seen::Front(Front::Shell), Seen::PromptBack] {
        stage = stage.after(seen);
    }
    assert_eq!(stage, Stage::Reading, "the version is read again, as after the shell's own word");
    // The line that waits for Return is a shell in front for as long as the person takes, and that is still not an end.
    assert_eq!(Stage::Typed.after(Seen::Front(Front::Shell)), Stage::Typed);
}

#[test]
fn a_program_in_front_is_not_ended_by_quiet_and_what_was_read_or_is_over_stays() {
    // An installer that prints nothing for a while is still running: only the shell coming back ends it.
    assert_eq!(Stage::Running.after(Seen::PromptBack), Stage::Running);
    assert_eq!(Stage::Reading.after(Seen::PromptBack), Stage::Reading);
    let over = Stage::Over(follow::Ending::Closed);
    assert_eq!(over.clone().after(Seen::PromptBack), over);
}

/// The screen as the tab gives it (`Terminal::tail_text`): the rows that have something in them, the last at the bottom.
#[test]
fn the_prompt_is_back_when_a_row_with_something_in_it_stands_under_the_row_that_holds_the_line() {
    let back = [
        // It failed at once.
        "Last login: Thu Nov  5 16:02:11 on ttys004\n~ % claude update\nzsh: command not found: claude\n~ % \n",
        // It said something and ended.
        "~ % claude update\nAlready up to date\n~ % \n",
        // A prompt of two rows, the line on the second.
        "~/cursio main\n❯ claude update\nerror: no such command\n~/cursio main\n❯ \n",
        // The output says the line again; what is under the last of it is the prompt.
        "~ % claude update\nRun `claude update` to update\n~ % \n",
    ];
    for screen in back {
        assert!(follow::prompt_is_back(screen, LINE), "{screen:?}");
    }
    let not_back = [
        // The line waits for Return: nothing is under it, whatever else is above.
        "Last login: Thu Nov  5 16:02:11 on ttys004\n~ % claude update\n",
        // The prompt has a right side and a suggestion on the same row: still the row of the line.
        "~ % claude update --self              16:02:11\n",
        // Rows with nothing in them under the line are no prompt.
        "~ % claude update\n\n   \n",
        // The line was typed twice (Update was pressed again): what counts is under the last one.
        "~ % claude update\nok\n~ % claude update\n",
        // The line is not on the screen: the shell is still starting, or an edit changed it, or a narrow pane split it.
        "Last login: Thu Nov  5 16:02:11 on ttys004\n~ % \n",
        "~ % claude upd\nate\n~ % \n",
        "",
    ];
    for screen in not_back {
        assert!(!follow::prompt_is_back(screen, LINE), "{screen:?}");
    }
}

#[test]
fn the_screen_is_read_once_for_each_quiet_and_again_only_after_the_tab_printed() {
    let mut read = false;
    // The tab prints, so it is not quiet yet.
    assert!(!follow::is_to_be_read(secs(0.2), follow::QUIET, &mut read));
    assert!(!follow::is_to_be_read(follow::QUIET - secs(0.1), follow::QUIET, &mut read));
    // It is quiet: read it now, and not at the next look of the same quiet.
    assert!(follow::is_to_be_read(follow::QUIET, follow::QUIET, &mut read));
    assert!(!follow::is_to_be_read(follow::QUIET + secs(1.0), follow::QUIET, &mut read));
    assert!(!follow::is_to_be_read(follow::QUIET + secs(2.0), follow::QUIET, &mut read));
    // The tab printed (the person pressed Return): the next quiet is read.
    assert!(!follow::is_to_be_read(secs(0.3), follow::QUIET, &mut read));
    assert!(follow::is_to_be_read(follow::QUIET + secs(0.5), follow::QUIET, &mut read));
}

#[test]
fn the_quiet_is_far_longer_than_the_servers_look_at_the_front_so_a_program_that_could_be_seen_has_been() {
    // The server looks every 700 ms (`watch_panes`) and calls a typed line over only after five seconds (`START_GRACE`).
    assert_eq!(follow::QUIET, Duration::from_secs(5));
    assert!(follow::QUIET >= Duration::from_millis(700) * 4);
    assert!(follow::WATCH_EVERY < follow::QUIET && follow::WATCH_EVERY >= Duration::from_millis(500), "a look is cheap and is not made many times a second");
}
