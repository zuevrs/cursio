//! What a notice does in the window (`notice_card.rs`, `notice.rs`, `plugins.rs`, the note of a pane): an error stays until it is put away and a refusal goes by itself; whatever goes by itself is
//! held while the pointer is on it and while its message is open; a message that is longer than its line has the words that open it, opens to be read and closes again; and what the window says
//! stands in one column at the place the person chose, none over another. What is read is what happens (what is drawn, what stays, what goes) and where cards stand against one another, never a
//! size or a colour.

use super::float_window_tests::{open as open_panes, run};
use super::plugins::Level;
use super::popover_kit::{click, drawn, spots};
use super::sidebar_hide_tests::{edit, open_with, settle};
use super::strip_bottom_tests::{frames, spot};
use super::*;
use crate::notices::Notice;
use crate::testkit::steps::{point_at, wait};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Whether two boxes (left, top, width, height) share any area.
fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// What a program said of why a push failed: forty lines.
fn forty_lines() -> String {
    let lines: Vec<String> = (1..=40).map(|n| format!("remote: rule {n} of the repository refused the push")).collect();
    format!("Push failed:\n{}", lines.join("\n"))
}

/// What a sentence of one line says that is longer than the line of a card.
fn a_long_sentence() -> String {
    format!("The note could not be saved: {}", "the folder is read only, ask the person who owns it to change that. ".repeat(3))
}

fn has(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> bool {
    spots(cx, handle, prefix).contains_key(name)
}

#[gpui_kit::test]
fn an_error_stays_past_the_time_that_ends_other_words_until_its_cross_puts_it_away(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_error("Push failed: the remote rejected main", cx));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice"), "the error is drawn");
    wait(cx, std::time::Duration::from_secs(60));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "window-notice").into_keys().collect();
    assert!(names.contains(&"window-notice".to_string()) && names.contains(&"window-notice-away".to_string()), "a minute on it is up and has its cross: {names:?}");
    click(cx, handle, "window-notice", "window-notice-away");
    frames(cx, handle);
    assert!(spots(cx, handle, "window-notice").is_empty(), "the cross puts it away");
}

#[gpui_kit::test]
fn a_refusal_goes_by_itself_and_has_no_cross(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice("There is no tab to close", true, cx));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "window-notice").into_keys().collect();
    assert!(names.contains(&"window-notice".to_string()) && !names.contains(&"window-notice-away".to_string()), "a refusal is drawn and has no cross: {names:?}");
    wait(cx, std::time::Duration::from_secs(10));
    frames(cx, handle);
    assert!(spots(cx, handle, "window-notice").is_empty(), "it went by itself");
}

#[gpui_kit::test]
fn words_that_come_after_an_error_stand_beside_it_and_the_error_is_what_stays(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_error("The remote refused the key", cx));
    edit(cx, &ws, |ws, cx| ws.notice_at("Worktree removed", Level::Ok, cx));
    frames(cx, handle);
    let names = spots(cx, handle, "window-notice");
    let (kept, shown) = (names["window-notice-kept"], names["window-notice"]);
    assert!(!overlap(kept, shown), "the error and the words do not stand over each other: {kept:?} {shown:?}");
    assert!(shown[1] > kept[1], "the newest words are nearest the foot: {shown:?} under {kept:?}");
    wait(cx, std::time::Duration::from_secs(10));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "window-notice").into_keys().collect();
    assert!(names.contains(&"window-notice-kept".to_string()) && !names.contains(&"window-notice".to_string()), "the words went and the error stayed: {names:?}");
}

#[gpui_kit::test]
fn plain_words_are_held_while_the_pointer_is_on_them_and_go_two_seconds_after_it_leaves(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_at("Worktree removed", Level::Ok, cx));
    let line = spot(cx, handle, "window-notice");
    point_at(cx, handle, (line[0] + line[2] / 2.0, line[1] + line[3] / 2.0));
    wait(cx, std::time::Duration::from_secs(20));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice"), "the pointer is on it: it stays past its time");
    point_at(cx, handle, (5.0, 5.0));
    wait(cx, std::time::Duration::from_millis(900));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice"), "a moment after the pointer left it is still there, to go back to");
    wait(cx, std::time::Duration::from_secs(3));
    frames(cx, handle);
    assert!(spots(cx, handle, "window-notice").is_empty(), "and then it goes");
}

#[gpui_kit::test]
fn a_long_error_has_the_words_that_open_it_and_opens_to_its_whole_and_shuts_again(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_error(forty_lines(), cx));
    frames(cx, handle);
    let shut = spots(cx, handle, "window-notice");
    assert!(shut.contains_key("window-notice-disclosure") && !shut.contains_key("window-notice-full"), "it has the words that open it, and is shut: {:?}", shut.keys().collect::<Vec<_>>());
    let line = shut["window-notice"];
    assert!(line[3] < 60.0, "shut it is a line and not forty: {line:?}");
    click(cx, handle, "window-notice", "window-notice-disclosure");
    let open = spots(cx, handle, "window-notice");
    let full = open["window-notice-full"];
    assert!(full[3] <= notice_card::OPEN_MOST + 1.0, "it is read in a room of at most {} points and scrolls beyond: {full:?}", notice_card::OPEN_MOST);
    assert!(full[3] > 100.0, "forty lines take more room than a few: {full:?}");
    assert!(open["window-notice"][3] > line[3] + 100.0, "the card grew to hold it: {:?} against {line:?}", open["window-notice"]);
    click(cx, handle, "window-notice", "window-notice-disclosure");
    assert!(!has(cx, handle, "window-notice", "window-notice-full"), "closed again");
}

#[gpui_kit::test]
fn an_error_that_fits_its_line_has_no_words_that_open_it(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_error("Push failed: the remote rejected main", cx));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "window-notice").into_keys().collect();
    assert!(names.contains(&"window-notice-away".to_string()), "it stays, so it has its cross: {names:?}");
    assert!(!names.contains(&"window-notice-disclosure".to_string()), "words that are all on their line have no words that open them, which would open nothing: {names:?}");
}

#[gpui_kit::test]
fn the_same_error_in_a_narrow_window_is_cut_by_its_line_and_has_the_words_that_open_it(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 360.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_error("Push failed: the remote rejected main", cx));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice-disclosure"), "a line that cannot hold the words cuts them, and they are offered whole");
    click(cx, handle, "window-notice", "window-notice-disclosure");
    assert!(has(cx, handle, "window-notice", "window-notice-full"), "opened, the card says all of it");
}

#[gpui_kit::test]
fn a_message_of_a_plugin_is_offered_to_be_opened_where_the_line_cuts_it_and_not_where_it_fits(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.plugin_say(("stand", "Stand"), Level::Ok, "Stand is ready", None, None, cx));
    frames(cx, handle);
    assert!(!has(cx, handle, "plugin-toast", "plugin-toast-disclosure"), "a short title fits its line");
    // Eighty letters are under the count at which the message is cut short for good (`TITLE_SHOWN`), and are more than the line has room for beside the name of the plugin.
    edit(cx, &ws, |ws, cx| ws.plugin_say(("other", "Other"), Level::Ok, &"word ".repeat(16), None, None, cx));
    frames(cx, handle);
    assert!(has(cx, handle, "plugin-toast", "plugin-toast-disclosure"), "a title that its line cuts has the words that open it");
}

#[gpui_kit::test]
fn a_refusal_that_is_open_stays_past_its_time_and_goes_two_seconds_after_it_is_closed_and_left(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice(a_long_sentence(), true, cx));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice-disclosure"), "a sentence longer than the line has the words that open it");
    click(cx, handle, "window-notice", "window-notice-disclosure");
    point_at(cx, handle, (5.0, 5.0));
    wait(cx, std::time::Duration::from_secs(20));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice-full"), "open, it is still there long after its seven seconds");
    click(cx, handle, "window-notice", "window-notice-disclosure");
    point_at(cx, handle, (5.0, 5.0));
    wait(cx, std::time::Duration::from_millis(900));
    frames(cx, handle);
    assert!(has(cx, handle, "window-notice", "window-notice"), "closed a moment ago, it is still there");
    wait(cx, std::time::Duration::from_secs(3));
    frames(cx, handle);
    assert!(spots(cx, handle, "window-notice").is_empty(), "and goes once its two seconds are out");
}

#[gpui_kit::test]
fn the_note_of_a_pane_that_says_what_failed_stays_until_its_cross_puts_it_away(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.say_here_error("Not sent: the agent is not running. Your words: hello".to_string(), cx));
    frames(cx, handle);
    assert!(has(cx, handle, "pane-note", "pane-note"), "the note is drawn");
    wait(cx, std::time::Duration::from_secs(60));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "pane-note").into_keys().collect();
    assert!(names.contains(&"pane-note".to_string()) && names.contains(&"pane-note-away".to_string()), "a minute on it is up and has its cross: {names:?}");
    click(cx, handle, "pane-note", "pane-note-away");
    frames(cx, handle);
    assert!(spots(cx, handle, "pane-note").is_empty(), "the cross puts it away");
}

#[gpui_kit::test]
fn a_note_of_a_pane_that_goes_by_itself_has_no_cross_and_a_long_one_opens_and_shuts(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.say_here("Copied".to_string(), false, cx));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "pane-note").into_keys().collect();
    assert!(names.contains(&"pane-note".to_string()) && !names.contains(&"pane-note-away".to_string()) && !names.contains(&"pane-note-disclosure".to_string()), "{names:?}");
    edit(cx, &ws, |ws, cx| ws.say_here(a_long_sentence(), true, cx));
    frames(cx, handle);
    assert!(has(cx, handle, "pane-note", "pane-note-disclosure"), "a sentence longer than its line has the words that open it");
    click(cx, handle, "pane-note", "pane-note-disclosure");
    assert!(has(cx, handle, "pane-note", "pane-note-full"), "opened");
    click(cx, handle, "pane-note", "pane-note-disclosure");
    assert!(!has(cx, handle, "pane-note", "pane-note-full"), "shut again");
}

#[gpui_kit::test]
fn the_message_of_a_plugin_that_failed_stays_and_opens_to_its_whole(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    let why = "exit code 1: the token it needs is not set in its settings\nopen Settings, Plugins, Stand, and put one in";
    edit(cx, &ws, |ws, cx| ws.plugin_say(("stand", "Stand"), Level::Error, "Stand could not start", Some(why), None, cx));
    frames(cx, handle);
    let names: Vec<String> = spots(cx, handle, "plugin-toast").into_keys().collect();
    assert!(names.contains(&"plugin-toast-0".to_string()) && names.contains(&"plugin-toast-away".to_string()) && names.contains(&"plugin-toast-disclosure".to_string()), "{names:?}");
    click(cx, handle, "plugin-toast", "plugin-toast-disclosure");
    assert!(has(cx, handle, "plugin-toast", "plugin-toast-full"), "opened to the message as it was said");
    click(cx, handle, "plugin-toast", "plugin-toast-disclosure");
    assert!(!has(cx, handle, "plugin-toast", "plugin-toast-full"), "shut again");
    click(cx, handle, "plugin-toast", "plugin-toast-away");
    assert!(spots(cx, handle, "plugin-toast").is_empty(), "the cross puts it away");
}

#[gpui_kit::test]
fn the_error_the_words_the_note_of_a_pane_and_a_message_of_a_plugin_stand_in_one_column_at_the_place_chosen_and_none_over_another(cx: &mut TestAppContext) {
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    let say = |cx: &mut TestAppContext| {
        edit(cx, &ws, |ws, cx| ws.notice_error("The remote refused the key", cx));
        edit(cx, &ws, |ws, cx| ws.notice_at("Worktree removed", Level::Ok, cx));
        edit(cx, &ws, |ws, cx| ws.say_here_error("The note could not be saved: the folder is read only".to_string(), cx));
        edit(cx, &ws, |ws, cx| ws.plugin_say(("stand", "Stand"), Level::Ok, "Stand is ready", None, None, cx));
        frames(cx, handle);
    };
    let column = |cx: &mut TestAppContext| {
        let all = spots(cx, handle, "");
        [all["window-notice"], all["window-notice-kept"], all["pane-note"], all["plugin-toast-0"]]
    };
    say(cx);
    let cards = column(cx);
    for (at, one) in cards.iter().enumerate() {
        for other in &cards[at + 1..] {
            assert!(!overlap(*one, *other), "none stands over another: {cards:?}");
        }
    }
    let middles: Vec<f32> = cards.iter().map(|card| card[0] + card[2] / 2.0).collect();
    assert!(middles.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 1.5), "one column, in the middle of the panes where nothing else is said: {cards:?}");
    // At the top and on the right the same cards lean on the right edge, the first of them nearest the top.
    let said = Config::parse("[notifications]\nposition = \"top_right\"\n").expect("the file is well made");
    edit(cx, &ws, |ws, cx| {
        let config = Config { notifications: said.notifications.clone(), ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
    say(cx);
    let cards = column(cx);
    let rights: Vec<f32> = cards.iter().map(|card| card[0] + card[2]).collect();
    assert!(rights.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 1.5), "one column on the right: {cards:?}");
    assert!(cards.windows(2).all(|pair| pair[0][1] < pair[1][1]), "the first card of the column is nearest the top and the rest follow it down: {cards:?}");
}

#[gpui_kit::test]
fn a_sentence_longer_than_the_two_lines_of_its_row_opens_in_the_list_and_shuts_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_panes(cx, &[&[1, 2]]);
    let short = run(cx, handle, &view, |ws, _, cx| ws.tell_notice(Notice::fact("Worktree removed"), cx));
    let long = run(cx, handle, &view, |ws, _, cx| ws.tell_notice(Notice::problem(a_long_sentence()), cx));
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    let all = spots(cx, handle, "notices-");
    assert!(
        all.contains_key(&format!("notices-details-{long}")) && !all.contains_key(&format!("notices-details-{short}")),
        "only the sentence that is longer than its lines has the words that open it: {:?}",
        all.keys().collect::<Vec<_>>()
    );
    let shut = all[&format!("notices-row-{long}")];
    click(cx, handle, "notices-", &format!("notices-details-{long}"));
    let open = spots(cx, handle, "notices-")[&format!("notices-row-{long}")];
    assert!(open[3] > shut[3] + 10.0, "open, the row holds the whole sentence: {shut:?} against {open:?}");
    assert!(drawn(cx, handle, "notices-details-lines-").is_empty(), "a sentence has no lines of its own to show");
    click(cx, handle, "notices-", &format!("notices-details-{long}"));
    let closed = spots(cx, handle, "notices-")[&format!("notices-row-{long}")];
    assert!((closed[3] - shut[3]).abs() <= 1.0, "shut again, the row is as it was: {shut:?} and {closed:?}");
}

#[gpui_kit::test]
fn what_a_program_said_in_many_lines_is_its_first_line_in_the_list_and_the_rest_is_behind_the_words_that_open_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_panes(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, _, cx| ws.notice_error(forty_lines(), cx));
    let id = cx.update(|cx| view.read(cx).notices_list.list.newest_first().next().map(|notice| notice.id)).expect("the error is in the list");
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    assert!(drawn(cx, handle, "notices-details-").contains(&format!("notices-details-{id}")), "its lines are behind the words that open them");
    let shut = spots(cx, handle, "notices-")[&format!("notices-row-{id}")];
    click(cx, handle, "notices-", &format!("notices-details-{id}"));
    assert!(drawn(cx, handle, "notices-details-lines-").contains(&format!("notices-details-lines-{id}")), "opened, the lines are drawn");
    let open = spots(cx, handle, "notices-")[&format!("notices-row-{id}")];
    // The first line is the headline and the lines that follow it stand under it: were the whole sentence drawn too, the row would hold the forty lines twice, the second time run together.
    let lines = spots(cx, handle, "notices-")[&format!("notices-details-lines-{id}")];
    assert!(open[3] < shut[3] + lines[3] + 40.0, "the row holds the lines once, under its headline: {shut:?}, {lines:?} and {open:?}");
    let kept = cx.update(|cx| view.read(cx).notices_list.list.get(id).and_then(|notice| notice.details.clone())).expect("it has its lines");
    assert_eq!(kept.lines().count(), 41, "every line that the program said is kept as it was said");
}

#[gpui_kit::test]
fn a_notice_that_warns_or_says_what_failed_keeps_its_colours_for_the_sheet_that_edits_a_look_and_plain_words_do_not(cx: &mut TestAppContext) {
    use crate::theme::custom::spots::Owner;
    let _watch = crate::window_spots::Watch::begin();
    let (_held, handle, ws) = open_with(cx, 1000.0, 1, |_| {});
    edit(cx, &ws, |ws, cx| ws.notice_error("The remote refused the key", cx));
    edit(cx, &ws, |ws, cx| ws.notice_at("Worktree removed", Level::Ok, cx));
    frames(cx, handle);
    let names = spots(cx, handle, "window-notice");
    let (failed, said) = (names["window-notice-kept"], names["window-notice"]);
    // What the frames before this one recorded is of the layout as it was moving.
    crate::window_spots::take();
    frames(cx, handle);
    let seen = crate::window_spots::take();
    let kept_at = |at: [f32; 4]| {
        let (x, y) = (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0);
        seen.iter().any(|seen| seen.spot.owner == Owner::Kept && seen.spot.contains(x, y))
    };
    assert!(kept_at(failed), "a press on what failed is a press on a part that keeps its colours: {failed:?}");
    assert!(!kept_at(said), "plain words are drawn with the colours of the look: {said:?}");
}
