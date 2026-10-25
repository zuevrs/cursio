//! The one dim line under the Welcome's sentence that says Cursio looks once a day for a newer Cursio and for newer agents, of whom, and where
//! that is turned off (`plan::UPDATE_LINE`, `update_check.rs`, `update_check/agents.rs`). The Welcome has no switch for it: the look is on from
//! the start, and Settings, About has the switch. The line is the notice the owner asked for, so its words are pinned. It stands last in the
//! box of the switch; in a short window (under `SHORT`, where the body is full to the point) and where no agent is ready to have a box, it
//! stands in the foot beside Continue.

use super::*;

/// The sentence of the Welcome, word for word. It said "asks GitHub which version is newest" while the app's own version was the one thing
/// asked; with the agents' places asked too (build34, u7) it says where, in a few words, in the same commit as the first of them.
const THE_LINE: &str =
    "Once a day Cursio asks GitHub, npm and your agents' download pages which versions are newest. Settings, About turns that off.";

/// How wide `text` is on one line at `size` in the window's own font, in points (the way the settings tests measure a line).
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(text.len());
        f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
}

/// The words that stand on each line when `text` is set in a box `room` points wide at `size`: the break that a text with spaces gets, a word
/// that does not fit going to the next line.
fn lines_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32, room: f32) -> Vec<Vec<String>> {
    let mut lines: Vec<Vec<String>> = vec![Vec::new()];
    for word in text.split(' ') {
        let line = lines.last().unwrap();
        let tried = line.iter().map(String::as_str).chain([word]).collect::<Vec<_>>().join(" ");
        if !line.is_empty() && width_of(cx, handle, &tried, size) > room {
            lines.push(vec![word.to_string()]);
        } else {
            lines.last_mut().unwrap().push(word.to_string());
        }
    }
    lines
}

#[test]
fn the_line_is_the_sentence_that_was_drawn_and_says_how_often_whom_and_where_it_is_turned_off() {
    assert_eq!(plan::UPDATE_LINE, THE_LINE);
    // It says how often, of whom and what, and where to turn it off, in two sentences and nothing of the person or of any number.
    assert!(plan::UPDATE_LINE.starts_with("Once a day ") && plan::UPDATE_LINE.contains("GitHub") && plan::UPDATE_LINE.contains("Settings, About"));
    assert_eq!(plan::UPDATE_LINE.matches(". ").count() + usize::from(plan::UPDATE_LINE.ends_with('.')), 2);
    // It names the places that are asked, so that it is true of the agents' places as it was of the app's: each kind of feed of the cards is in it.
    for place in ["GitHub", "npm", "download pages"] {
        assert!(plan::UPDATE_LINE.contains(place), "{place}");
    }
    assert!(!plan::UPDATE_LINE.contains('\u{a0}'), "no word is held to the next by a hard space: the break is told by the length");
    assert!((100..=130).contains(&plan::UPDATE_LINE.chars().count()), "about 120 characters: two lines in the card, two beside Continue");
    // The sentence over it is untouched: it still says what Cursio does to the agents, in its words.
    assert!(plan::ONE_SENTENCE.starts_with("Cursio watches your agents") && !plan::ONE_SENTENCE.contains("GitHub"));
}

#[gpui_kit::test]
fn the_welcome_draws_the_line_last_in_the_box_of_the_switch_and_says_it_in_its_description(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let all = spots(cx, handle);
    let (words, line) = (all["welcome-switch-words"], all["welcome-update-line"]);
    assert!(line[1] > words[1] + words[3], "under the switch and its words: {line:?} {words:?}");
    assert!((line[0] - words[0]).abs() < 1.0, "from the same left edge as the switch's words: {line:?} {words:?}");
    assert!(line[3] > 30.0 && line[3] <= 40.0, "two lines of the sentence's size, and not one nor three: {line:?}");
    // It is in the box of the switch, over What exactly? and over Continue.
    assert!(line[1] + line[3] <= all["welcome-exactly"][1], "over What exactly?: {line:?} {:?}", all["welcome-exactly"]);
    assert!(line[1] + line[3] <= all["welcome-next"][1], "over Continue: {line:?} {:?}", all["welcome-next"]);
    let said = describe(cx, &view);
    assert!(said.contains(&format!("  update line: {THE_LINE}\n")), "{said}");
    // It is said after the sentence of the switch in the description, as it is drawn after it.
    let (sentence, update) = (said.find("  sentence: ").expect("the sentence"), said.find("  update line: ").expect("the line"));
    assert!(sentence < update, "{said}");
}

#[gpui_kit::test]
fn the_line_breaks_into_two_lines_in_the_box_and_the_second_is_several_words_and_never_one_alone(cx: &mut TestAppContext) {
    // Backlog b200: the line of build33 left `off.` alone on its second line. Where it breaks is measured, in the font of the window and the
    // width that the line has, and not guessed from its length.
    let (_guard, handle, _view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let line = spots(cx, handle)["welcome-update-line"];
    let lines = lines_of(cx, handle, plan::UPDATE_LINE, 12.5, line[2]);
    assert_eq!(lines.len(), 2, "two lines in {} points: {lines:?}", line[2]);
    assert!(lines[1].len() >= 4, "the second line has several words and not one alone: {lines:?}");
    assert!(lines[1].len() >= 4 && width_of(cx, handle, &lines[1].join(" "), 12.5) >= 0.25 * line[2], "and a fourth of the line at least: {lines:?}");
    // Dark and light have the same words; the box is high for two lines and the whole text is in it.
    assert!(line[3] > 30.0 && line[3] <= 40.0, "{line:?}");
    assert_eq!(lines.concat().join(" "), plan::UPDATE_LINE, "every word is on a line");
}

#[gpui_kit::test]
fn a_short_window_has_the_line_in_the_foot_beside_continue_and_the_body_keeps_what_it_had(cx: &mut TestAppContext) {
    // The body of the least window is full to the point (the pins of fix14_welcome_small): the line takes nothing from it.
    let (_guard, handle, view) = welcome_window(cx, signed_out_beside_one_that_is_ready(2), None, LOW);
    let all = spots(cx, handle);
    let (line, next) = (all["welcome-update-line"], all["welcome-next"]);
    let (_, bottom) = seen_through(cx, &view);
    assert!(line[1] >= bottom - 1.0, "under the body, in the foot: {line:?} and a body to {bottom}");
    assert!(line[0] + line[2] <= next[0], "left of Continue: {line:?} {next:?}");
    assert!(line[1] >= 0.0 && line[1] + line[3] <= LOW.1, "inside the window: {line:?}");
    assert!(line[3] > 26.0 && line[3] <= 44.0, "two or three lines of the foot's leading, inside the height that a short foot has anyway: {line:?}");
    assert!(line[1] + line[3] <= next[1] + next[3] + 8.0 && line[1] >= next[1] - 12.0, "in the foot, level with Continue: {line:?} {next:?}");
    let said = describe(cx, &view);
    assert!(said.contains(&format!("  update line: {THE_LINE}\n")), "{said}");
    assert!(!said.contains("  scroll:"), "nothing is under the fold: {said}");
}

#[gpui_kit::test]
fn the_line_moves_from_the_box_to_the_foot_where_the_window_gets_short_and_is_one_place_at_a_time(cx: &mut TestAppContext) {
    let rows = signed_out_beside_one_that_is_ready(2);
    for (height, in_the_box) in [(SHORT - 1.0, false), (SHORT, true)] {
        let (_guard, handle, view) = welcome_window(cx, rows.clone(), None, (700.0, height));
        let all = spots(cx, handle);
        let line = all["welcome-update-line"];
        let (next, exactly) = (all["welcome-next"], all["welcome-exactly"]);
        assert_eq!(line[1] + line[3] <= exactly[1], in_the_box, "{height}: line {line:?}, What exactly? {exactly:?}, Continue {next:?}");
        assert_eq!(describe(cx, &view).matches("  update line:").count(), 1, "{height}: said once");
        // Wherever it stands, what is pressed in the body is in the first view and nothing says there is more.
        let (top, bottom) = seen_through(cx, &view);
        let mut pressed = vec!["welcome-switch-words".to_string(), "welcome-exactly".to_string()];
        pressed.extend(sign_in_names(&rows));
        for name in &pressed {
            let [_, y, _, h] = all[name.as_str()];
            assert!(y >= top - 1.0 && y + h <= bottom + 1.0, "{height}: {name} at {y} high {h} in a body {top}..{bottom}");
        }
        assert!(!describe(cx, &view).contains("  scroll:"), "{height}: {}", describe(cx, &view));
    }
}

#[gpui_kit::test]
fn the_line_is_drawn_and_said_while_no_agent_is_ready_too_in_the_foot(cx: &mut TestAppContext) {
    // The look is on whatever the agents are: a person who has none here is told as well, and there is no box of a switch for the line to go in.
    let (_guard, handle, view) = welcome_window(cx, vec![away(Agent::Claude), away(Agent::Codex)], None, WIDE);
    let all = spots(cx, handle);
    let (line, next) = (all["welcome-update-line"], all["welcome-next"]);
    assert!(line[0] + line[2] <= next[0], "left of Continue: {line:?} {next:?}");
    assert!(line[1] >= next[1] - 12.0 && line[1] + line[3] <= next[1] + next[3] + 12.0, "level with Continue: {line:?} {next:?}");
    assert!(describe(cx, &view).contains(&format!("  update line: {THE_LINE}\n")), "{}", describe(cx, &view));
}
