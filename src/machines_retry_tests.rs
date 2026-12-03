//! What the row of a computer says in the moments after the button of a new try (`Reconnect now`, `Try again`) was pressed (`Machines::reconnect`, `RETRY_SHOWN`): that it
//! is being reached, for as long as it takes to be read, whatever the shell says of the try in that time, and then what the shell said last.

use super::*;
use gpui_kit::{AppContext as _, TestAppContext};

/// This Mac and a computer called `retry-box` over ssh in `status` (a name of its own: a close of it ends the forwards that are kept by name).
fn with_box(cx: &mut TestAppContext, status: Status) -> Entity<Machines> {
    cx.new(|_| {
        let mut machines = Machines::new("laptop".into(), vec![]);
        machines.chips.push(Chip { name: "retry-box".into(), host: Some("retry-box.example.org".into()), status, attention: 0 });
        machines
    })
}

fn row(cx: &mut TestAppContext, machines: &Entity<Machines>) -> Status {
    machines.read_with(cx, |machines, _| machines.chips[1].status)
}

fn wait(cx: &mut TestAppContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    cx.run_until_parked();
}

const LOGIN: Status = Status::Stuck("needs a login");

#[gpui_kit::test]
fn a_try_that_is_refused_at_once_is_still_shown_as_being_made_for_a_moment_and_then_the_refusal_is_said(cx: &mut TestAppContext) {
    let machines = with_box(cx, LOGIN);
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    assert_eq!(row(cx, &machines), Status::Reconnecting(1), "the press is answered by the row at once");
    // The shell's word comes back in a few milliseconds: the same refusal.
    machines.update(cx, |machines, cx| machines.set_status("retry-box", LOGIN, cx));
    wait(cx, 1400);
    assert_eq!(row(cx, &machines), Status::Reconnecting(1), "the refusal does not take the row before the moment is over");
    wait(cx, 200);
    assert_eq!(row(cx, &machines), LOGIN, "and the row says what the shell said when it is");
}

#[gpui_kit::test]
fn a_try_that_succeeds_at_once_shows_being_made_and_then_ready(cx: &mut TestAppContext) {
    let machines = with_box(cx, LOGIN);
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    wait(cx, 80);
    machines.update(cx, |machines, cx| machines.set_status("retry-box", Status::Ready, cx));
    wait(cx, 1000);
    assert_eq!(row(cx, &machines), Status::Reconnecting(1), "ready at 80 ms is not shown before 1.5 s");
    wait(cx, 500);
    assert_eq!(row(cx, &machines), Status::Ready);
}

#[gpui_kit::test]
fn what_the_shell_says_of_the_number_of_the_try_is_shown_as_it_comes(cx: &mut TestAppContext) {
    let machines = with_box(cx, Status::Reconnecting(2));
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    assert_eq!(row(cx, &machines), Status::Reconnecting(2), "a computer that is being reached already says so itself");
    machines.update(cx, |machines, cx| machines.set_status("retry-box", Status::Reconnecting(3), cx));
    assert_eq!(row(cx, &machines), Status::Reconnecting(3), "the shell's number is the one shown");
    wait(cx, 1600);
    assert_eq!(row(cx, &machines), Status::Reconnecting(3), "and it stays as the shell left it");
}

#[gpui_kit::test]
fn when_the_shell_says_nothing_the_row_goes_back_to_what_it_said_before_the_press(cx: &mut TestAppContext) {
    let machines = with_box(cx, LOGIN);
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    wait(cx, 1600);
    assert_eq!(row(cx, &machines), LOGIN, "nothing was tried that said anything: the row is not left saying a try that nobody is making");
}

#[gpui_kit::test]
fn a_second_press_in_the_moment_does_not_make_it_longer_and_a_closed_computer_leaves_no_moment(cx: &mut TestAppContext) {
    let machines = with_box(cx, LOGIN);
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    wait(cx, 1000);
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    wait(cx, 600);
    assert_eq!(row(cx, &machines), LOGIN, "1.6 s after the first press the moment is over, whatever the second press did");
    // A computer that is closed while its moment runs takes it with it.
    machines.update(cx, |machines, cx| machines.reconnect(1, cx));
    machines.update(cx, |machines, cx| machines.remove(1, cx));
    wait(cx, 1600);
    assert_eq!(machines.read_with(cx, |machines, _| machines.chips.len()), 1);
    machines.read_with(cx, |machines, _| assert!(machines.retrying.is_empty()));
}

#[gpui_kit::test]
fn the_banner_is_told_the_number_of_the_try_for_as_long_as_the_row_says_it_and_its_button_is_a_press_like_the_chips(cx: &mut TestAppContext) {
    let machines = with_box(cx, LOGIN);
    assert_eq!(machines.read_with(cx, |machines, _| machines.retry_shown("retry-box")), None, "nothing was pressed");
    // The banner's button asks by the name of the computer.
    machines.update(cx, |machines, cx| machines.show_a_retry_of("retry-box", cx));
    assert_eq!(row(cx, &machines), Status::Reconnecting(1));
    assert_eq!(machines.read_with(cx, |machines, _| machines.retry_shown("retry-box")), Some(1));
    machines.update(cx, |machines, cx| machines.set_status("retry-box", Status::Reconnecting(3), cx));
    assert_eq!(machines.read_with(cx, |machines, _| machines.retry_shown("retry-box")), Some(3), "the shell's number is the one the banner says too");
    wait(cx, 1600);
    assert_eq!(machines.read_with(cx, |machines, _| machines.retry_shown("retry-box")), None, "and nothing when the moment is over");
    // This Mac has no link to try again, and a name that nobody has is nobody.
    machines.update(cx, |machines, cx| {
        machines.show_a_retry_of("laptop", cx);
        machines.show_a_retry_of("nobody", cx);
    });
    machines.read_with(cx, |machines, _| assert!(machines.retrying.is_empty()));
}
