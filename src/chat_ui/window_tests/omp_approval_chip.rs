//! omp's approval mode as the access of a Thread of omp, in the window (a row of the model's first menu, the owner's A1399): what it says and its list holds, what a press does to omp's config (and that the session is told nothing),
//! what the Thread says of the change, and when no row is made at all. The data is `tests/omp_approval_rule.rs`. No real omp is run: `omp config` is a stand-in that holds the one
//! value (`ApprovalRunner`), put in the place of the program (`stand_in_for_omp`), and the Thread is told by hand what omp over its own protocol tells: its model and how much it
//! thinks, and no mode.

use super::model_notes::{lines, press, reds, seen, step};
use super::*;
use crate::chat_ui::access::{self, Level};
use crate::chat_ui::omp_approval::{ID, title_of};
use crate::omp_config::{Error, Out, Runner};
use crate::testkit::chat_options::fixtures;
use serde_json::json;
use std::sync::{Arc, Mutex};

const ASKED: &str = "config get tools.approvalMode --json";

/// omp's `config` for the one setting: it holds a value, says it for `get`, takes a new one for `set`, and writes down every call it was asked.
struct ApprovalRunner {
    held: Mutex<String>,
    calls: Mutex<Vec<String>>,
    /// What the next `set` fails with, as its stderr.
    refuses: Mutex<Option<String>>,
    /// The layer that `set` says decides the value above the config.
    overridden: Mutex<Option<String>>,
    /// `get` fails.
    unreadable: Mutex<bool>,
}

impl ApprovalRunner {
    fn holding(value: &str) -> Arc<Self> {
        Arc::new(Self {
            held: Mutex::new(value.to_string()),
            calls: Mutex::new(Vec::new()),
            refuses: Mutex::new(None),
            overridden: Mutex::new(None),
            unreadable: Mutex::new(false),
        })
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn held(&self) -> String {
        self.held.lock().unwrap().clone()
    }

    /// Somebody else changes the file: omp's own screen, or the settings sheet.
    fn changed_outside(&self, value: &str) {
        *self.held.lock().unwrap() = value.to_string();
    }

    fn refuse_next(&self, stderr: &str) {
        *self.refuses.lock().unwrap() = Some(stderr.to_string());
    }

    fn say_overridden_by(&self, layer: &str) {
        *self.overridden.lock().unwrap() = Some(layer.to_string());
    }

    fn cannot_be_read(&self) {
        *self.unreadable.lock().unwrap() = true;
    }

    /// `get` works again.
    fn can_be_read_again(&self) {
        *self.unreadable.lock().unwrap() = false;
    }
}

impl Runner for ApprovalRunner {
    fn run(&self, args: &[String]) -> Result<Out, Error> {
        self.calls.lock().unwrap().push(args.join(" "));
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let said = |stdout: String| Ok(Out { stdout, stderr: String::new(), status: 0 });
        let failed = |stderr: &str| Ok(Out { stdout: String::new(), stderr: stderr.to_string(), status: 1 });
        match words.as_slice() {
            ["config", "get", "tools.approvalMode", "--json"] => {
                if *self.unreadable.lock().unwrap() {
                    return failed("Error: could not read config.yml");
                }
                said(json!({"key": "tools.approvalMode", "value": self.held(), "type": "enum", "description": "When omp asks before it runs a tool"}).to_string())
            }
            ["config", "set", "tools.approvalMode", value, "--json"] => {
                if let Some(stderr) = self.refuses.lock().unwrap().take() {
                    return failed(&stderr);
                }
                if self.overridden.lock().unwrap().is_none() {
                    *self.held.lock().unwrap() = value.to_string();
                }
                let mut body = json!({"key": "tools.approvalMode", "value": value});
                if let Some(layer) = self.overridden.lock().unwrap().clone() {
                    body["overriddenBy"] = json!(layer);
                }
                said(body.to_string())
            }
            other => failed(&format!("unexpected args: {other:?}")),
        }
    }
}

/// What the window tells the program that keeps the access of the Thread when omp's config held `value` as it read it, or as the person picked it and the config took it (`picked`): the value and its title.
fn told_approval(value: &str, picked: bool) -> chat::Input {
    chat::Input::Approval { value: Some(value.to_string()), name: title_of(value).to_string(), picked }
}

/// What the window told the program of the approval since `forget_told`, and none of what else it told.
fn approvals() -> Vec<chat::Input> {
    said_so().into_iter().filter(|input| matches!(input, chat::Input::Approval { .. })).collect()
}

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }
}

/// What omp over its own protocol (`omp --mode rpc`) tells of what can be changed: its model and how much it thinks, and NO mode (`omp_rpc`).
fn native_settings() -> Event {
    let mut said = fixtures::omp_reasoning();
    said["configOptions"].as_array_mut().expect("omp has options").retain(|option| option["id"] != "mode");
    said.as_object_mut().expect("an object").remove("modes");
    Event::Settings { items: fixtures::learned(&said) }
}

/// A Thread of omp that is up, as omp's own protocol tells it.
fn omp_says() -> Vec<Event> {
    vec![hello("omp"), Event::Rewindable { can: true }, native_settings()]
}

/// What the program says first when it is begun again (an `Event::Hello` that is not ready): the same Thread, whose agent is not up yet.
fn begins_again() -> Event {
    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: Some("s-omp".into()) }
}

/// The program of the Thread goes away and is begun again, and `meanwhile` happens while it is gone; then omp over its own protocol says that it is up. The pane notifies its watchers after each batch (`hears` does not).
fn reconnects(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, meanwhile: impl FnOnce()) {
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&[begins_again()], cx); cx.notify(); }));
    cx.run_until_parked();
    meanwhile();
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&omp_says(), cx); cx.notify(); }));
    cx.run_until_parked();
}

/// The list of omp's approval, opened as a hand opens it (the owner's A1399): the chip of the model, and the row `Mode` of its first menu.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    press(cx, handle, "chat-setting-model");
    seen(cx, handle);
    press(cx, handle, "chat-opt-mode");
}

fn row_name(value: &str) -> String {
    format!("chat-setting-{ID}-{}", crate::probe::slug(value, || "value".to_string()))
}

/// What the chip says and holds now, as the bar is given it.
fn chip(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<access::Plan> {
    cx.update(|cx| {
        let setup = view.read(cx).setup(cx);
        access::plan_of(&setup.who, &setup.footer, None)
    })
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    chip(cx, view).map(|plan| plan.words).unwrap_or_default()
}

/// A Thread of omp over `said` with `omp`'s config in the place of the program, a turn in it when `after_a_turn`, drawn once.
fn omp_window(
    cx: &mut TestAppContext,
    omp: &Arc<ApprovalRunner>,
    after_a_turn: bool,
) -> (impl Drop + use<>, WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let in_place = crate::chat_ui::stand_in_for_omp(omp.clone());
    let mut said = omp_says();
    if after_a_turn {
        said.extend(one_turn());
    }
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.run_until_parked();
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    (in_place, guard, handle, terminal, view)
}

#[gpui_kit::test]
fn a_scheduled_omp_message_waits_if_the_effective_access_changed_or_is_being_checked(cx: &mut TestAppContext) {
    use crate::send_later::Held;
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("omp-later-access");
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, handle, _terminal, view) = omp_window(cx, &omp, false);
    forget_told();
    let now = 1_800_000_000;
    step(cx, handle, |window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("apply the fix", window, cx));
            view.later_choose("in 30m", now, window, cx).unwrap();
            assert!(view.approval_pick("yolo", cx));
            assert!(view.confirmed_approval(cx).is_none());
        });
    });
    cx.run_until_parked();
    step(cx, handle, |_, cx| {
        view.update(cx, |view, cx| {
            assert_eq!(view.confirmed_approval(cx), Some("yolo"));
            for tick in (now..=now + 1800).step_by(60) {
                view.later_look(tick, cx);
            }
            assert_eq!(view.later_item().and_then(|item| item.held()), Some(&Held::Rights));
        });
    });
    assert_eq!(super::send_recovery::said_count(), 0);
}

#[gpui_kit::test]
fn a_thread_of_omp_that_is_up_has_the_access_made_of_omps_config_and_its_list_has_a_row_for_each_value(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, handle, _terminal, view) = omp_window(cx, &omp, false);
    assert_eq!(omp.calls(), [ASKED], "read once, as the sheet reads it, when the window was made over a Thread that was up");
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    // omp begins in `yolo`, so its own start leaves no mark on the chip of the model, and the bar has no chip of the access.
    assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-opt-mode-mark"), "{:?}", names_with(&boxes, "chat-"));
    let plan = chip(cx, &view).expect("a chip");
    assert_eq!((plan.words.as_str(), plan.level), ("Full access", Some(Level::Full)), "omp asks about nothing unless it was told to, and the access says it");

    open_list(cx, handle);
    let open = seen(cx, handle);
    let at = |value: &str| *open.get(&row_name(value)).unwrap_or_else(|| panic!("a row of {value}: {:?}", names_with(&open, &format!("chat-setting-{ID}-"))));
    let (ask, write, yolo, remember) = (at("always-ask"), at("write"), at("yolo"), at("always-ask-cached"));
    assert!(ask.1 < write.1 && write.1 < yolo.1, "the levels from the most careful to the freest: {ask:?} {write:?} {yolo:?}");
    assert!(remember.1 > yolo.1 + yolo.3 - 1.0, "and the value that is no level under them: {yolo:?} {remember:?}");
    assert_eq!(names_with(&open, &format!("chat-setting-{ID}-")).len(), 4, "the four values of omp and nothing else: {:?}", names_with(&open, "chat-setting-"));
    assert!(!open.contains_key("chat-access-plan-track"), "no switch of a plan: omp's has none here");
}

#[gpui_kit::test]
fn a_thread_that_comes_up_after_its_window_is_given_the_chip_once_it_says_it_is_omp_and_no_other_agent_is_asked_about_it(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("write");
    let _in_place = crate::chat_ui::stand_in_for_omp(omp.clone());
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.run_until_parked();
    assert_eq!(omp.calls(), Vec::<String>::new(), "the Thread of Claude Code asks omp for nothing");
    assert!(chip(cx, &view).is_none(), "and has no chip of the approval");

    // The pane notifies its watchers after a batch of what the agent said (`hear_chat`'s caller); `hears` is the test's way in and does not, so the notice is made here.
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&omp_says(), cx); cx.notify(); }));
    cx.run_until_parked();
    assert_eq!(omp.calls(), [ASKED], "omp was said to be up: its config is read");
    assert_eq!(words_of(cx, &view), "Auto-accept edits", "and the chip says what the config holds");
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(boxes.contains_key("chat-opt-mode-mark"), "a value that is not omp's start leaves the mark: {:?}", names_with(&boxes, "chat-"));

    // What omp tells after that does not read the config again.
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&[hello("omp"), native_settings()], cx); cx.notify(); }));
    cx.run_until_parked();
    assert_eq!(omp.calls(), [ASKED], "once is enough: the chip is kept by the Thread");
}

#[gpui_kit::test]
fn a_level_picked_in_the_menu_is_written_to_omps_config_and_not_said_to_the_session_the_chip_says_it_and_the_thread_notes_it(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, true);
    forget_told();
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("always-ask"));
    assert_eq!(words_of(cx, &view), "Supervised", "the chip says the pick at once, before omp has answered");
    cx.run_until_parked();
    assert_eq!(omp.calls(), [ASKED, "config set tools.approvalMode always-ask --json"], "the config is written, by the sheet's own call");
    assert_eq!(omp.held(), "always-ask");
    // Mended to the new fact: a Thread of omp on its own protocol has the approval of omp's config for its access, so the program that keeps it is told what the config took, once. No setting is told to the session.
    assert_eq!(said_so(), [told_approval("always-ask", true)], "the session is told no setting (the approval is a setting of omp's config, no option of the session), and the program is told what the config took");
    assert_eq!(lines(cx, &terminal), ["Approval mode set to Supervised."], "the Thread says it as it says the change of any setting");
    assert_eq!(words_of(cx, &view), "Supervised");
    let drawn = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(drawn.contains_key("chat-opt-mode-mark"), "the chip of the model has the picture of its level: {:?}", names_with(&drawn, "chat-"));

    // A second pick says its own words in the place of the first: one line.
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("always-ask-cached"));
    cx.run_until_parked();
    assert_eq!(omp.held(), "always-ask-cached");
    assert_eq!(lines(cx, &terminal), ["Approval mode set to Ask and remember."], "one line, with the last of the run");
    let plan = chip(cx, &view).expect("a chip");
    assert_eq!((plan.words.as_str(), plan.level), ("Ask and remember", None), "the value that is no level says omp's words, and no level row is lit");

    // Back to where the run began: nothing to say, and the line goes.
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("yolo"));
    cx.run_until_parked();
    assert_eq!(omp.held(), "yolo");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "the Thread is as it was before the first press");
    // Mended to the new fact: each pick that the config took was told to the program once, and no setting was told to the session.
    assert_eq!(said_so(), [told_approval("always-ask", true), told_approval("always-ask-cached", true), told_approval("yolo", true)]);
    let back = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!back.contains_key("chat-opt-mode-mark"), "and the mark is gone with the pick that is omp's start: {:?}", names_with(&back, "chat-"));
}

#[gpui_kit::test]
fn a_pick_in_a_thread_where_nobody_has_written_leaves_no_line_and_the_pick_that_is_already_on_changes_nothing(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, false);
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("write"));
    cx.run_until_parked();
    assert_eq!(omp.held(), "write", "the config is written");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "no line in a Thread with no word of the person in it: the chip under the field says the value");
    assert_eq!(words_of(cx, &view), "Auto-accept edits");
    // The row that is lit says the same again: nothing is written.
    let before = omp.calls();
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("write"));
    cx.run_until_parked();
    assert_eq!(omp.calls(), before, "the value that is on is not written again");
}

#[gpui_kit::test]
fn picks_that_come_while_a_write_is_under_way_are_written_one_after_the_other_and_the_last_is_what_stays(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, _handle, terminal, view) = omp_window(cx, &omp, true);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            assert!(view.approval_pick("always-ask", cx), "the first is taken");
            assert!(view.approval_pick("always-ask-cached", cx), "and the second, which waits for the first");
            assert!(view.approval_pick("write", cx), "and the third, which takes the place of the second");
            assert!(!view.approval_pick("no such mode", cx), "a value that is none of omp's four is not taken");
        });
    });
    assert_eq!(words_of(cx, &view), "Auto-accept edits", "the chip says the last pick at once");
    cx.run_until_parked();
    assert_eq!(
        omp.calls(),
        [ASKED, "config set tools.approvalMode always-ask --json", "config set tools.approvalMode write --json"],
        "one call at a time, the pick that was overtaken is not written: two writers never race for the file"
    );
    assert_eq!(omp.held(), "write");
    assert_eq!(lines(cx, &terminal), ["Approval mode set to Auto-accept edits."]);
    assert_eq!(words_of(cx, &view), "Auto-accept edits");
}

#[gpui_kit::test]
fn a_write_that_omp_refuses_takes_the_chip_back_to_what_the_config_holds_and_the_thread_says_why(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, true);
    omp.refuse_next("Error: could not write config.yml: permission denied");
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("always-ask"));
    assert_eq!(words_of(cx, &view), "Supervised", "the chip says the pick until omp has said");
    cx.run_until_parked();
    assert_eq!(omp.held(), "yolo", "nothing was written");
    assert_eq!(words_of(cx, &view), "Full access", "the chip is back to what the config holds");
    assert_eq!(reds(cx, &terminal), ["The approval mode was not changed: could not write config.yml: permission denied"], "red, and in omp's own words of why");
    assert_eq!(lines(cx, &terminal), Vec::<String>::new(), "and no line says that the mode was set");
    // The next pick is written as usual.
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("always-ask"));
    cx.run_until_parked();
    assert_eq!((omp.held(), words_of(cx, &view)), ("always-ask".to_string(), "Supervised".to_string()));
}

#[gpui_kit::test]
fn a_pick_made_while_a_write_is_under_way_is_written_after_that_write_is_refused_and_the_thread_says_why_the_first_was_not(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, _handle, terminal, view) = omp_window(cx, &omp, true);
    omp.refuse_next("Error: could not write config.yml: permission denied");
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            assert!(view.approval_pick("always-ask", cx), "the first is taken, and its write begins");
            assert!(view.approval_pick("write", cx), "the second is taken, and waits for the first");
        })
    });
    assert_eq!(words_of(cx, &view), "Auto-accept edits", "the chip says the last pick at once");
    cx.run_until_parked();
    assert_eq!(
        omp.calls(),
        [ASKED, "config set tools.approvalMode always-ask --json", "config set tools.approvalMode write --json"],
        "the first write was refused, and the pick that came after it was still tried"
    );
    assert_eq!(omp.held(), "write", "so it is what the config holds");
    assert_eq!(words_of(cx, &view), "Auto-accept edits", "and what the chip says");
    assert_eq!(reds(cx, &terminal), ["The approval mode was not changed: could not write config.yml: permission denied"], "the Thread says why the first was not written, in omp's own words");
    assert_eq!(lines(cx, &terminal), ["Approval mode set to Auto-accept edits."], "and that the second was");
}

#[gpui_kit::test]
fn a_project_override_does_not_confirm_a_pick_that_it_prevents(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, true);
    forget_told();
    omp.say_overridden_by("project");
    open_list(cx, handle);
    seen(cx, handle);
    press(cx, handle, &row_name("always-ask"));
    cx.run_until_parked();
    // A profile write is no longer treated as a change of this Thread when the project's mode wins.
    assert_eq!(approvals(), [told_approval("yolo", false)]);
    assert_eq!(chip(cx, &view).unwrap().level, Some(Level::Full));
    assert_eq!(lines(cx, &terminal), ["This project's settings win here"]);
}

#[gpui_kit::test]
fn omp_cannot_confirm_a_pick_when_the_overriding_mode_can_no_longer_be_read(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, _handle, _terminal, view) = omp_window(cx, &omp, false);
    forget_told();
    omp.say_overridden_by("project");
    omp.cannot_be_read();
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.approval_pick("always-ask", cx))));
    cx.run_until_parked();
    assert_eq!(approvals(), [chat::Input::Approval { value: None, name: String::new(), picked: false }]);
    assert!(chip(cx, &view).is_none());
}

#[gpui_kit::test]
fn omp_rechecks_when_the_sheet_closes_during_a_pick_instead_of_approving_the_old_result(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, _handle, _terminal, view) = omp_window(cx, &omp, false);
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| {
        assert!(view.approval_pick("write", cx));
        view.approval_refresh(cx);
    }));
    cx.run_until_parked();
    assert_eq!(approvals(), [told_approval("write", false)]);
}

#[gpui_kit::test]
fn a_thread_whose_config_cannot_be_read_has_no_row_and_is_not_asked_again_until_it_comes_back_to_ready(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    omp.cannot_be_read();
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, false);
    assert!(chip(cx, &view).is_none(), "nothing is made up for a value that was not read");
    let boxes = step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    assert!(!boxes.contains_key("chat-opt-mode") && !boxes.contains_key("chat-opt-mode-mark"), "{:?}", names_with(&boxes, "chat-"));
    press(cx, handle, "chat-setting-model");
    assert!(!seen(cx, handle).contains_key("chat-model-row-mode"), "and the first menu has no row of it");
    step(cx, handle, close_menu);
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[native_settings(), native_settings()], cx)));
    cx.run_until_parked();
    assert_eq!(omp.calls(), [ASKED], "asked once and not at every word of omp's");
}

#[gpui_kit::test]
fn the_settings_sheet_that_is_closed_reads_the_mode_again_because_it_may_have_changed_it(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("yolo");
    let (_in_place, _guard, handle, _terminal, view) = omp_window(cx, &omp, false);
    assert_eq!(words_of(cx, &view), "Full access");
    let runner: Arc<dyn Runner + Send + Sync> = omp.clone();
    step(cx, handle, |window, cx| view.update(cx, |view, cx| view.open_omp_settings_with_runner(runner, None, None, window, cx)));
    cx.run_until_parked();
    // The sheet's Tools tab (or omp's own screen) writes the file.
    omp.changed_outside("write");
    assert_eq!(words_of(cx, &view), "Full access", "the chip does not know yet");
    step(cx, handle, |window, cx| view.update(cx, |view, cx| view.close_omp_settings(window, cx)));
    cx.run_until_parked();
    assert_eq!(words_of(cx, &view), "Auto-accept edits", "the sheet was closed: the file is read again");
}

#[gpui_kit::test]
fn the_key_that_steps_the_mode_of_an_agent_never_walks_omps_approval_whose_config_every_omp_shares(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, _handle, _terminal, view) = omp_window(cx, &omp, true);
    assert_eq!(words_of(cx, &view), "Supervised");
    forget_told();
    let stepped = cx.update(|cx| view.update(cx, |view, cx| view.step_mode(cx)));
    cx.run_until_parked();
    assert!(!stepped, "the key is left to the window, as it is for an agent with no mode");
    assert_eq!(omp.calls(), [ASKED], "nothing was written");
    assert_eq!((omp.held(), words_of(cx, &view)), ("always-ask".to_string(), "Supervised".to_string()));
    assert_eq!(said_so(), Vec::<chat::Input>::new());
}

#[gpui_kit::test]
fn omp_over_acp_keeps_its_own_list_of_modes_and_its_config_is_not_asked_at_all(cx: &mut TestAppContext) {
    // `omp acp` tells a Default and a Plan of its own: that list is the row's.
    let omp = ApprovalRunner::holding("yolo");
    let _in_place = crate::chat_ui::stand_in_for_omp(omp.clone());
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("omp"), Event::Settings { items: fixtures::learned(&fixtures::omp_reasoning()) }]);
    cx.run_until_parked();
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    press(cx, handle, "chat-setting-model");
    let boxes = seen(cx, handle);
    assert!(boxes.contains_key("chat-opt-mode"), "the row of its Default and Plan is in the first menu: {:?}", names_with(&boxes, "chat-"));
    let plan = chip(cx, &view).expect("a chip");
    assert!(plan.own.is_some() && plan.option == "mode", "its own list, not the approval: {plan:?}");
    assert_eq!(omp.calls(), Vec::<String>::new(), "omp's config is not asked");
}

#[gpui_kit::test]
fn a_thread_that_omp_was_started_on_with_a_flag_that_sets_the_mode_has_no_row_and_omp_is_not_asked(cx: &mut TestAppContext) {
    // `--approval-mode` (and `--auto-approve`, `--yolo`) win over the config for that run: a change of the config would not reach it, so the chip would say what is not so.
    let omp = ApprovalRunner::holding("yolo");
    let _in_place = crate::chat_ui::stand_in_for_omp(omp.clone());
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let line = "\"$CURSIO_BIN\" acp --name \"omp\" -- omp --mode rpc --approval-mode always-ask";
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.remember_chat_command(Some(line.to_string()))));
    assert!(cx.update(|cx| terminal.read(cx).chat_command().is_some()), "the Thread knows the line it was started with");
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| terminal.hears(&omp_says(), cx)));
    cx.run_until_parked();
    assert_eq!(omp.calls(), Vec::<String>::new(), "a run with a mode of its own is not asked about it");
    assert!(chip(cx, &view).is_none(), "and has no chip of the approval");
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    press(cx, handle, "chat-setting-model");
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("chat-opt-mode"), "{:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn a_thread_of_omp_that_comes_back_says_the_mode_that_the_config_holds_when_it_is_up_again_whichever_way_it_changed_while_the_program_was_away(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, false);
    assert_eq!(words_of(cx, &view), "Supervised");
    // The config is the one that every omp on the computer shares: omp's own screen, or another Thread, sets a wider mode while the program of this Thread is away.
    reconnects(cx, handle, &terminal, || omp.changed_outside("yolo"));
    assert_eq!(omp.calls(), [ASKED, ASKED], "the config is read again where the Thread is up again");
    let plan = chip(cx, &view).expect("a chip");
    assert_eq!((plan.words.as_str(), plan.level), ("Full access", Some(Level::Full)), "the chip says the mode in force now and not the one it had before");
    // And one that is narrower than the one before.
    reconnects(cx, handle, &terminal, || omp.changed_outside("write"));
    assert_eq!(omp.calls(), [ASKED, ASKED, ASKED]);
    assert_eq!(words_of(cx, &view), "Auto-accept edits");
}

#[gpui_kit::test]
fn a_thread_of_omp_that_comes_back_to_a_config_that_cannot_be_read_has_no_chip_and_has_one_again_when_it_comes_back_to_a_config_that_can(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, false);
    assert_eq!(words_of(cx, &view), "Supervised");
    // The mode is changed while the program is away, and what is left cannot be read: nothing says that the mode that the Thread had is still in force, and the chip does not say it.
    reconnects(cx, handle, &terminal, || {
        omp.changed_outside("yolo");
        omp.cannot_be_read();
    });
    assert_eq!(omp.calls(), [ASKED, ASKED], "it was asked when the Thread was up again");
    assert!(chip(cx, &view).is_none(), "nothing is made up for a mode that was not read, and the one from before the program went away is not one: {:?}", chip(cx, &view));
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&[native_settings()], cx); cx.notify(); }));
    cx.run_until_parked();
    assert_eq!(omp.calls(), [ASKED, ASKED], "asked once for the return and not at every word of omp's");
    // The config can be read when the program comes back once more: the chip is there again, with the mode that is in force.
    reconnects(cx, handle, &terminal, || {
        omp.can_be_read_again();
        omp.changed_outside("write");
    });
    assert_eq!(omp.calls(), [ASKED, ASKED, ASKED]);
    assert_eq!(words_of(cx, &view), "Auto-accept edits");
}

#[gpui_kit::test]
fn a_draft_that_waits_while_omp_comes_back_to_another_mode_is_not_sent_by_the_window_and_goes_by_the_press_on_send_now_alone(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("always-ask");
    let _in_place = crate::chat_ui::stand_in_for_omp(omp.clone());
    // A message that waits for the person's word, in a Thread of omp that is up (the program tells a message that it holds back as queued, with no turn at work).
    let mut told = omp_says();
    told.push(Event::User { text: "then do this".into(), queued: true, files: Vec::new() });
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.run_until_parked();
    assert_eq!(words_of(cx, &view), "Supervised");
    forget_told();
    reconnects(cx, handle, &terminal, || omp.changed_outside("yolo"));
    assert_eq!(words_of(cx, &view), "Full access", "the chip says the mode that the draft would go in");
    let waits = cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, chat::Item::User { queued: true, text, .. } if text == "then do this"))));
    assert!(waits, "the draft waits where it was: nothing took it up");
    let by_itself = said_so().into_iter().any(|input| match input {
        chat::Input::Say { .. } | chat::Input::SendNow { .. } | chat::Input::SendNowStopping { .. } => true,
        chat::Input::Set { id, .. } => id == "mode" || id == ID,
        _ => false,
    });
    assert!(!by_itself, "the window sends no word and picks no access of its own: {:?}", said_so());
    cx.update(|cx| {
        forget_told();
        view.update(cx, |view, cx| view.queue_send_now(0, "then do this".into(), cx));
    });
    let pressed = said_so();
    let said_once = pressed.iter().filter(|input| matches!(input, chat::Input::SendNowStopping { at: 0, text } if text == "then do this")).count();
    assert_eq!(said_once, 1, "the press says that one line: {pressed:?}");
    assert!(!pressed.iter().any(|input| matches!(input, chat::Input::Say { .. })), "and it is the only way that the line is sent: {pressed:?}");
}

/// A Thread of omp on its own protocol tells no access as an option of its session, so what the program keeps of its access is what the window tells it of omp's config (`Input::Approval`): the value that was read, and that
/// none was where a Thread that came back could not read one, and the person's pick that the config took. A pick that the config refused is no word of the Thread.
#[gpui_kit::test]
fn the_program_is_told_what_omps_config_holds_when_it_is_read_and_the_pick_that_it_took_and_that_none_was_read_where_the_thread_came_back_to_one_that_cannot_be_read(cx: &mut TestAppContext) {
    forget_told();
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, false);
    assert_eq!(approvals(), [told_approval("always-ask", false)], "the Thread was up when its window was made: the config is read, and the program is told what it holds");
    // The Thread comes back to a config that holds a wider mode: it is read again and told, and what it held before is not told again.
    forget_told();
    reconnects(cx, handle, &terminal, || omp.changed_outside("yolo"));
    assert_eq!(approvals(), [told_approval("yolo", false)], "the mode in force when the Thread is up again");
    // It comes back to a config that cannot be read: the program is told that no value was read, and is neither left to wait for one nor given the one from before.
    forget_told();
    reconnects(cx, handle, &terminal, || omp.cannot_be_read());
    assert_eq!(approvals(), [chat::Input::Approval { value: None, name: String::new(), picked: false }], "no value was read, and that is what the program is told");
    // What omp says after that does not read the config again, and tells the program nothing more.
    forget_told();
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&[native_settings()], cx); cx.notify(); }));
    cx.run_until_parked();
    assert_eq!(approvals(), Vec::<chat::Input>::new(), "asked once for the return, and so told once");
    // The config can be read again when the Thread comes back once more.
    omp.can_be_read_again();
    reconnects(cx, handle, &terminal, || omp.changed_outside("always-ask"));
    step(cx, handle, |window, cx| drawn_at(window, cx, 860.0));
    // A pick that the config took is the person's word for the Thread, told once.
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.approval_pick("write", cx), "the pick is taken")));
    cx.run_until_parked();
    assert_eq!(omp.held(), "write");
    assert_eq!(approvals(), [told_approval("write", true)], "told once, as the person's pick");
    // The mode that is on is picked again: nothing is written, and it is the person's word all the same.
    forget_told();
    let before = omp.calls();
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.approval_pick("write", cx), "the pick is taken")));
    cx.run_until_parked();
    assert_eq!(omp.calls(), before, "nothing is written for the value that is on");
    assert_eq!(approvals(), [told_approval("write", true)], "and it is told as the person's word");
    // A pick that the config refuses is no word of the Thread: nothing is told.
    forget_told();
    omp.refuse_next("Error: could not write config.yml");
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.approval_pick("yolo", cx), "the pick is taken")));
    cx.run_until_parked();
    assert_eq!(omp.held(), "write", "the config kept the mode that it had");
    assert_eq!(approvals(), Vec::<chat::Input>::new(), "a pick that was refused is told to nobody");
}

/// The chip of a Thread that came back says what it said before the Thread went away until the read that was asked for the return answers: a press on the value that it still says is no word of the person's on what omp
/// holds now (the config may have a wider one), and it is not told as one. The read tells what it finds, and a press after it is the person's.
#[gpui_kit::test]
fn a_press_on_the_value_that_the_chip_still_says_while_the_config_is_read_for_the_return_is_not_told_as_the_persons_word(cx: &mut TestAppContext) {
    let omp = ApprovalRunner::holding("always-ask");
    let (_in_place, _guard, handle, terminal, view) = omp_window(cx, &omp, false);
    // The program goes away, omp's config is made wider while it is gone, and the Thread is up again: the read is asked and has not answered.
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&[begins_again()], cx); cx.notify(); }));
    cx.run_until_parked();
    omp.changed_outside("yolo");
    step(cx, handle, |_, cx| terminal.update(cx, |terminal, cx| { terminal.hears(&omp_says(), cx); cx.notify(); }));
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.approval_pick("always-ask", cx), "the press is taken")));
    assert_eq!(approvals(), Vec::<chat::Input>::new(), "the value that the chip still says is no word on what omp holds now");
    cx.run_until_parked();
    assert_eq!(approvals(), [told_approval("yolo", false)], "the read tells what the config holds, and nothing else is told");
    assert_eq!(words_of(cx, &view), "Full access", "and the chip says it");
    // The press that comes after the read is the person's word, on the value that is on.
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.approval_pick("yolo", cx), "the press is taken")));
    cx.run_until_parked();
    assert_eq!(approvals(), [told_approval("yolo", true)], "told once, as the person's pick");
}
