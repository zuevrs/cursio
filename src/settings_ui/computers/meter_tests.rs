//! Which Computer a reading of load is of. What a Computer says of its load is kept by its name: its readings (`Extras::meters`), the question that is on its way and the connection that asks it. A name does not
//! always mean the same Computer: the file may point it at another host, `Remove` and `Add` may give it to another, a hand may take it out of the file and put another in its place. What the old one said, and what
//! it is still going to say when its answer comes, is no word about the one that stands under the name now. These tests give each host a far end of its own, in this process, that says its CPU (that is what tells the
//! reading of one host from the reading of another) and let the questions of the window go to them: nothing is dialled and no ssh is run.

use super::move_tests::{file_of, machine, with_view};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::io::{BufRead, Write};

/// What the window's clock says in these tests: what is heard is dated by it.
const NOW: i64 = 1_000;

/// What a stand-in far end does when it is asked for its load.
#[derive(Clone, Copy)]
enum Says {
    /// It answers at once with this CPU. The other two figures are the same everywhere.
    Cpu(f32),
    /// It is not there: the connection to it cannot be made.
    Down,
}

/// The hosts that were asked for their load, in the order that the questions came.
type Asked = Arc<Mutex<Vec<String>>>;

fn hosts(asked: &Asked) -> Vec<String> {
    asked.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// A far end in this process, joined to the window's side by sockets, that says it is ready and answers each question with a load of `cpu`. It writes down the host of every question.
fn serving(host: String, cpu: f32, asked: Asked) -> crate::far::Dial {
    Arc::new(move || {
        let (window_in, far_in) = crate::os_socket::Stream::pair()?;
        let (mut far_out, window_out) = crate::os_socket::Stream::pair()?;
        let (host, asked) = (host.clone(), asked.clone());
        std::thread::spawn(move || {
            let _ = writeln!(far_out, "{} {}", crate::far::READY, crate::far::VERSION);
            for line in std::io::BufReader::new(far_in).lines() {
                let Ok(line) = line else { break };
                let Some(id) = serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|question| question["id"].as_u64()) else { continue };
                asked.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(host.clone());
                if writeln!(far_out, r#"{{"id":{id},"load":{{"cpu":{cpu:?},"memory":20.0,"disk":30.0,"at":1}}}}"#).is_err() {
                    break;
                }
            }
        });
        let (hangs, hangs_too) = (window_in.try_clone()?, window_out.try_clone()?);
        Ok(crate::far::Line {
            input: Box::new(window_in),
            output: Box::new(window_out),
            said: Arc::new(Mutex::new(String::new())),
            hang_up: Box::new(move || {
                let _ = hangs.shutdown(std::net::Shutdown::Both);
                let _ = hangs_too.shutdown(std::net::Shutdown::Both);
            }),
        })
    })
}

/// How a test makes the connection to each Computer: to the far end that `says` tells of its host.
fn far_ends(says: fn(&str) -> Says, asked: &Asked) -> Arc<dyn Fn(&MachineConfig) -> Arc<Far> + Send + Sync> {
    let asked = asked.clone();
    Arc::new(move |spec: &MachineConfig| {
        let dial: crate::far::Dial = match says(&spec.host) {
            Says::Cpu(cpu) => serving(spec.host.clone(), cpu, asked.clone()),
            Says::Down => Arc::new(|| Err(std::io::Error::other("nothing answers there"))),
        };
        Far::over(spec.host.clone(), Duration::from_secs(3600), dial)
    })
}

/// The old host says 11, the new one 77, and no other is there.
fn old_11_new_77(host: &str) -> Says {
    match host {
        "me@old" => Says::Cpu(11.0),
        "me@new" => Says::Cpu(77.0),
        _ => Says::Down,
    }
}

/// The old host is gone, the new one says 77.
fn old_down_new_77(host: &str) -> Says {
    match host {
        "me@new" => Says::Cpu(77.0),
        _ => Says::Down,
    }
}

/// The settings on the Computers page, with every Computer reached, a clock of its own, and the far ends of the test for the load. The page polls only when the test says so.
fn window(cx: &mut TestAppContext, machines: &[MachineConfig], says: fn(&str) -> Says) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<SettingsView>, Asked) {
    let (guard, handle, view) = crate::settings_ui::window_tests::settings_window(cx, Page::Computers, &file_of(machines));
    let asked = Asked::default();
    with_view(cx, handle, &view, |view, _, _| {
        view.computers.meters_polling = None;
        view.computers.meters_clock = Some(NOW);
        view.computers.far_for = Some(far_ends(says, &asked));
        for computer in machines {
            view.standing.insert(computer.name.clone(), Standing::Reached(None));
        }
    });
    (guard, handle, view, asked)
}

fn polls(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    with_view(cx, handle, view, |view, _, cx| view.poll_meters_once(cx));
}

/// The CPU of each reading that is kept of a Computer (or `THIS_MAC_KEY`), oldest first.
fn cpus(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Vec<Option<f32>> {
    cx.update(|cx| view.read(cx).computers.meters.get(name).map(|ring| ring.readings().iter().map(|reading| reading.cpu).collect::<Vec<_>>()).unwrap_or_default())
}

#[gpui_kit::test]
fn a_reading_that_was_on_its_way_when_a_computer_was_pointed_elsewhere_is_not_put_on_it(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, &[old], old_11_new_77);
    // The old host is asked for its load, and the file is edited before it answers: the name means the other host now, whose check has passed, and which is asked for its load in its turn.
    with_view(cx, handle, &view, |view, _, cx| {
        view.poll_meters_once(cx);
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        view.standing.insert("box".into(), Standing::Reached(None));
        view.poll_meters_once(cx);
    });
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)], "what the old host said is no reading of the host that the name means now");
    assert!(hosts(&asked).contains(&"me@new".to_string()), "the host that the name means now is asked for itself: {:?}", hosts(&asked));
}

#[gpui_kit::test]
fn a_computer_that_is_pointed_elsewhere_shows_nothing_of_the_old_one_until_it_answers(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, &[old], old_11_new_77);
    polls(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(11.0)], "the old host answered");
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        // Its check has passed, and it has not been asked for its load yet.
        view.standing.insert("box".into(), Standing::Reached(None));
        assert_eq!(view.meter_state_of("box"), MeterState::Waiting, "the readings of the old host are not the readings of the new one");
    });
    assert_eq!(cpus(cx, &view, "box"), Vec::<Option<f32>>::new());
}

#[gpui_kit::test]
fn a_computer_that_is_pointed_elsewhere_is_asked_for_its_load_through_a_connection_of_its_own(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, &[old], old_11_new_77);
    polls(cx, handle, &view);
    cx.run_until_parked();
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        view.standing.insert("box".into(), Standing::Reached(None));
        view.poll_meters_once(cx);
    });
    cx.run_until_parked();
    assert_eq!(hosts(&asked), ["me@old", "me@new"], "the connection that was made for the old host is not asked about the new one");
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)]);
}

#[gpui_kit::test]
fn a_name_that_is_given_again_after_remove_is_asked_for_itself_and_takes_no_late_reading_of_the_one_that_had_it(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, &[old], old_11_new_77);
    with_view(cx, handle, &view, |view, _, cx| {
        // The old one is asked, and `Remove` on its line comes before it answers. The file loses it, and the name is given to the other host, which answers its check and is asked in its turn.
        view.poll_meters_once(cx);
        view.forget_machine("box".into(), cx);
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        view.standing.insert("box".into(), Standing::Reached(None));
        view.poll_meters_once(cx);
    });
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)], "what the one that was removed said when it answered is no reading of the one that took its name");
}

#[gpui_kit::test]
fn a_name_that_the_file_lost_by_hand_and_gave_again_is_asked_for_itself_and_takes_no_late_reading(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, &[old], old_11_new_77);
    with_view(cx, handle, &view, |view, _, cx| {
        // The same without the window's own `Remove`: the file is edited, twice.
        view.poll_meters_once(cx);
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        view.standing.insert("box".into(), Standing::Reached(None));
        view.poll_meters_once(cx);
    });
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)], "the new Computer is asked at once, and shows only what it said");
}

#[gpui_kit::test]
fn a_late_failure_of_the_computer_that_had_the_name_does_not_take_the_connection_of_the_one_that_has_it(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, &[old], old_down_new_77);
    with_view(cx, handle, &view, |view, _, cx| {
        view.poll_meters_once(cx);
        view.forget_machine("box".into(), cx);
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        view.standing.insert("box".into(), Standing::Reached(None));
        view.poll_meters_once(cx);
    });
    cx.run_until_parked();
    let kept = cx.update(|cx| view.read(cx).computers.meter_fars.get("box").map(|far| far.host().to_string()));
    assert_eq!(kept.as_deref(), Some("me@new"), "the failure of the old host is not the failure of the new one, whose connection is kept");
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)]);
    let state = cx.update(|cx| view.read(cx).meter_state_of("box"));
    assert!(matches!(state, MeterState::Live(_)), "and the new Computer is not said to be offline: {state:?}");
}

#[gpui_kit::test]
fn a_computer_that_is_only_called_by_another_name_keeps_its_readings_and_is_asked_the_same_host_again(cx: &mut TestAppContext) {
    let (before, after) = (machine("box", "me@old"), machine("crate", "me@old"));
    let (_guard, handle, view, asked) = window(cx, &[before], old_11_new_77);
    polls(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(11.0)]);
    // `Rename` on its line: the window moves what it keeps of the Computer, and then the file says it.
    with_view(cx, handle, &view, |view, _, cx| {
        view.machine_renamed("box", "crate");
        view.show(&file_of(&[after]), ThemeChoice::Auto, cx);
    });
    assert_eq!(cpus(cx, &view, "crate"), vec![Some(11.0)], "its readings go with it, for it is the same host");
    assert_eq!(cpus(cx, &view, "box"), Vec::<Option<f32>>::new(), "and none stay under the name that is free");
    polls(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "crate"), vec![Some(11.0), Some(11.0)], "the history goes on");
    assert_eq!(hosts(&asked), ["me@old", "me@old"]);
}

#[gpui_kit::test]
fn a_reading_that_was_on_its_way_when_a_computer_was_renamed_is_let_go_and_the_next_question_is_asked(cx: &mut TestAppContext) {
    let (before, after) = (machine("box", "me@old"), machine("crate", "me@old"));
    let (_guard, handle, view, _asked) = window(cx, &[before], old_11_new_77);
    with_view(cx, handle, &view, |view, _, cx| {
        view.poll_meters_once(cx);
        view.machine_renamed("box", "crate");
        view.show(&file_of(&[after]), ThemeChoice::Auto, cx);
    });
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "crate"), Vec::<Option<f32>>::new(), "what came for the old name is put on nothing");
    assert_eq!(cpus(cx, &view, "box"), Vec::<Option<f32>>::new());
    polls(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "crate"), vec![Some(11.0)], "the Computer is asked again, by its new name");
}

#[gpui_kit::test]
fn the_readings_of_this_mac_are_no_computers_and_stay_when_computers_are_changed(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, &[old], old_11_new_77);
    // The first look at this Mac, which the page makes when it opens, is over; then it has three readings of its own.
    cx.run_until_parked();
    let own = |at: i64| Reading { cpu: Some(at as f32), memory: 1.0, disk: 2.0, at };
    with_view(cx, handle, &view, |view, _, _| {
        let mut ring = Ring::default();
        for at in 1..=3 {
            ring.push(own(at));
        }
        view.computers.meters.insert(THIS_MAC_KEY.into(), ring);
    });
    let three = vec![Some(1.0), Some(2.0), Some(3.0)];
    with_view(cx, handle, &view, |view, _, cx| {
        // A Computer is pointed elsewhere, taken off, given its name again, called by another name.
        view.show(&file_of(&[new.clone()]), ThemeChoice::Auto, cx);
        view.forget_machine("box".into(), cx);
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        view.show(&file_of(&[new]), ThemeChoice::Auto, cx);
        view.machine_renamed("box", "crate");
        view.show(&file_of(&[machine("crate", "me@new")]), ThemeChoice::Auto, cx);
    });
    assert_eq!(cpus(cx, &view, THIS_MAC_KEY), three, "this Mac is not one of them");
    // And it is asked for its own reading as it was.
    polls(cx, handle, &view);
    cx.run_until_parked();
    assert!(cpus(cx, &view, THIS_MAC_KEY).starts_with(&three), "what was read of this Mac stays, and what it says now is put after it");
}

/// What the far end says to a load question: a reading with this CPU.
fn told(cpu: f32) -> Result<crate::far::Told, String> {
    Ok(crate::far::Told { load: Some(Reading { cpu: Some(cpu), memory: 20.0, disk: 30.0, at: 1 }), ..Default::default() })
}

/// The old host is asked for its load, the file points the name at the new host (whose check has passed), and that one is asked in its turn: the numbers of the two questions.
fn old_then_new(view: &mut SettingsView, cx: &mut Context<SettingsView>) -> (u64, u64) {
    let first = view.computers.meter_asked("box");
    view.show(&file_of(&[machine("box", "me@new")]), ThemeChoice::Auto, cx);
    view.standing.insert("box".into(), Standing::Reached(None));
    (first, view.computers.meter_asked("box"))
}

#[gpui_kit::test]
fn an_answer_that_comes_late_does_not_end_the_question_of_the_computer_that_took_its_name(cx: &mut TestAppContext) {
    let (_guard, handle, view, _asked) = window(cx, &[machine("box", "me@old")], old_11_new_77);
    cx.run_until_parked();
    with_view(cx, handle, &view, |view, _, cx| {
        let through = no_far("box");
        let (first, second) = old_then_new(view, cx);
        assert_ne!(first, second, "each question has a number of its own");
        assert!(first > 0 && second > 0, "and none is numbered as the question of this Mac is");
        // The answer of the old host comes now: it is of no question that stands, and the new host is still waited for.
        view.metered("box", first, &through, told(11.0), cx);
        assert_eq!(view.computers.meters_in_flight.get("box"), Some(&second), "the question of the new host is still on its way, and none is asked beside it");
        assert!(view.computers.meters.get("box").is_none(), "and nothing is put on the Computer");
        // Its own answer is taken, once.
        view.metered("box", second, &through, told(77.0), cx);
        assert!(!view.computers.meters_in_flight.contains_key("box"));
        view.metered("box", second, &through, told(5.0), cx);
    });
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)]);
}

#[gpui_kit::test]
fn two_answers_that_come_out_of_order_leave_only_what_the_question_that_stands_said(cx: &mut TestAppContext) {
    let (_guard, handle, view, _asked) = window(cx, &[machine("box", "me@old")], old_11_new_77);
    cx.run_until_parked();
    // The newer one answers first, and the older comes after it.
    with_view(cx, handle, &view, |view, _, cx| {
        let through = no_far("box");
        let (first, second) = old_then_new(view, cx);
        view.metered("box", second, &through, told(77.0), cx);
        view.metered("box", first, &through, told(11.0), cx);
    });
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0)], "the older answer is not put after the newer one, where it would be the latest reading");
    // The next question is asked as any other, and is not held up by what came late.
    with_view(cx, handle, &view, |view, _, cx| {
        assert!(view.computers.meters_in_flight.get("box").is_none());
        view.poll_meters_once(cx);
        assert!(view.computers.meters_in_flight.contains_key("box"));
    });
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(77.0), Some(77.0)]);
}

#[gpui_kit::test]
fn a_late_failure_does_not_take_the_connection_or_the_good_name_of_the_computer_that_took_the_name(cx: &mut TestAppContext) {
    let (_guard, handle, view, _asked) = window(cx, &[machine("box", "me@old")], old_down_new_77);
    cx.run_until_parked();
    with_view(cx, handle, &view, |view, _, cx| {
        let (old_far, new_far) = (no_far("me@old"), no_far("me@new"));
        let (first, second) = old_then_new(view, cx);
        view.computers.meter_fars.insert("box".into(), new_far.clone());
        // The old host did not answer, and it is told so now.
        view.metered("box", first, &old_far, Err("me@old did not answer".into()), cx);
        assert!(view.computers.meter_fars.get("box").is_some_and(|kept| Arc::ptr_eq(kept, &new_far)), "the connection of the new host is kept");
        assert!(view.computers.meters.get("box").is_none(), "and the new Computer is not said to be offline");
        view.metered("box", second, &new_far, told(77.0), cx);
        assert!(matches!(view.meter_state_of("box"), MeterState::Live(_)));
        // The question that stands does let go of the connection that failed, and says so.
        let third = view.computers.meter_asked("box");
        view.metered("box", third, &new_far, Err("me@new did not answer".into()), cx);
        assert!(!view.computers.meter_fars.contains_key("box"), "the next question is asked through a connection that is made again");
        assert_eq!(view.meter_state_of("box"), MeterState::Offline);
    });
}

#[gpui_kit::test]
fn the_question_that_is_on_its_way_to_this_mac_is_no_computers_and_stays_when_computers_are_changed(cx: &mut TestAppContext) {
    let (_guard, handle, view, _asked) = window(cx, &[machine("box", "me@old")], old_11_new_77);
    cx.run_until_parked();
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.meters_in_flight.insert(THIS_MAC_KEY.into(), 0);
        view.show(&file_of(&[machine("box", "me@new")]), ThemeChoice::Auto, cx);
        view.forget_machine("box".into(), cx);
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        view.show(&file_of(&[machine("box", "me@new")]), ThemeChoice::Auto, cx);
        view.machine_renamed("box", "crate");
        view.show(&file_of(&[machine("crate", "me@new")]), ThemeChoice::Auto, cx);
        assert_eq!(view.computers.meters_in_flight.get(THIS_MAC_KEY), Some(&0), "this Mac is asked, and not asked a second time, whatever happens to a Computer");
    });
}

#[gpui_kit::test]
fn a_computer_that_is_only_told_to_be_watched_keeps_its_readings_and_its_connection(cx: &mut TestAppContext) {
    let old = machine("box", "me@old");
    let (_guard, handle, view, asked) = window(cx, &[old.clone()], old_11_new_77);
    polls(cx, handle, &view);
    cx.run_until_parked();
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&file_of(&[MachineConfig { watch: true, ..old }]), ThemeChoice::Auto, cx);
        assert!(view.computers.meter_fars.contains_key("box"), "it is the same Computer: the connection that asks it stays");
        view.poll_meters_once(cx);
    });
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(11.0), Some(11.0)], "and its history goes on");
    assert_eq!(hosts(&asked), ["me@old", "me@old"]);
}

#[gpui_kit::test]
fn a_computer_that_is_reached_by_other_options_of_ssh_is_no_longer_the_one_that_was_read(cx: &mut TestAppContext) {
    let old = machine("box", "me@old");
    let (_guard, handle, view, _asked) = window(cx, &[old.clone()], old_11_new_77);
    polls(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(cpus(cx, &view, "box"), vec![Some(11.0)]);
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&file_of(&[MachineConfig { ssh_args: vec!["-p".into(), "2222".into()], ..old }]), ThemeChoice::Auto, cx);
        assert!(!view.computers.meter_fars.contains_key("box"), "a connection made another way is not the one that asks it now");
    });
    assert_eq!(cpus(cx, &view, "box"), Vec::<Option<f32>>::new(), "and what the other way said is not what this way says");
}
