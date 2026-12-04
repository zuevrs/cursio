//! A press in the first menu of the model and in its lists asks the agent for what the row says, in each of the eleven dialects of `chat_options::fixtures`: a row of
//! the models asks for its own model and no other, a stop of the track of the levels and a row of a list of levels ask for the level that is theirs (never one that the
//! agent did not list), and a press on the level in use is the level in use. No agent runs: what the window asked is what `said_so` has.

use super::effort_card::without_motion;
use super::menus_and_slash::{close_menu, menu_boxes, names_with, open_part};
use super::models_odd_menu::{asked, chip_at, click, dialects, first_menu, step};
use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;

/// What a script knows a row of the setting `id` by.
pub(super) fn row_name(id: &str, value: &str) -> String {
    format!("chat-setting-{id}-{}", crate::probe::slug(value, || "value".to_string()))
}

#[gpui_kit::test]
fn a_press_on_a_row_of_the_models_asks_for_the_model_of_that_row_and_no_other_in_every_dialect(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut pressed, mut misses) = (0, Vec::new());
    for (label, who, said) in dialects() {
        // omp's row of the models opens omp's own window of models, which is no list of the menu.
        if who == "omp" {
            continue;
        }
        let items = fixtures::learned(&said);
        let control = chat_options::footer(who, &items).model.unwrap_or_else(|| panic!("{label}: a chip of the model"));
        // Every row of a short list, and the first and the last of a long one. A row whose name another row shares is no row to find by name.
        let rows: Vec<&chat_options::ModelRow> = control.rows.iter().filter(|row| control.rows.iter().filter(|other| row_name(&control.id, &other.value) == row_name(&control.id, &row.value)).count() == 1).collect();
        let at = [0, rows.len() / 2, rows.len().saturating_sub(1)];
        for row in at.iter().filter_map(|at| rows.get(*at)) {
            let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_at(who, &items));
            let name = row_name(&control.id, &row.value);
            if !boxes.contains_key(&name) {
                misses.push(format!("{label}: the row of `{}` is not drawn: {:?}", row.value, names_with(&boxes, "chat-setting-")));
                continue;
            }
            forget_told();
            click(cx, handle, &name);
            assert_eq!(asked(), [(control.id.clone(), row.value.clone())], "{label}: the row of `{}` asks for its own model", row.title);
            pressed += 1;
        }
    }
    assert!(misses.is_empty(), "{misses:#?}");
    assert!(pressed >= 20, "rows were pressed ({pressed})");
}

#[gpui_kit::test]
fn a_press_on_a_level_asks_for_that_level_in_every_dialect_whether_it_is_a_stop_of_a_track_or_a_row_of_a_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut pressed, mut misses) = (0, Vec::new());
    without_motion(cx, |cx| {
        for (label, who, said) in dialects() {
            let items = fixtures::learned(&said);
            let control = chat_options::footer(who, &items).model.unwrap_or_else(|| panic!("{label}: a chip of the model"));
            let Some(levels_id) = control.levels_id.clone() else { continue };
            // The On and the Off of a switch are one row, which turns it the other way (`switch_row`): they are no levels to press by their values.
            if matches!(control.levels.as_slice(), [on, off] if on.value == "true" && off.value == "false") {
                continue;
            }
            // A level that two of the rows share is no level to find by name.
            let levels: Vec<&chat_options::LevelRow> =
                control.levels.iter().filter(|level| control.levels.iter().filter(|other| row_name(&levels_id, &other.value) == row_name(&levels_id, &level.value)).count() == 1).collect();
            for level in levels {
                let name = row_name(&levels_id, &level.value);
                // The first menu only, with no list beside it: the levels are the stops of a track in it, or the rows of the list that its row Effort opens.
                // The menu that is open is closed in an update of its own: a chip that is pressed while the old menu is still there is a press outside it.
                step(cx, handle, close_menu);
                let Some(mut boxes) = step(cx, handle, |window, cx| {
                    window.resize(gpui_kit::size(px(860.0), px(760.0)));
                    window.bounds_changed(cx);
                    first_menu(window, cx, &terminal, &view, who, &items)
                }) else {
                    misses.push(format!("{label}: the chip cannot be pressed"));
                    continue;
                };
                if !boxes.contains_key(&name) && boxes.contains_key("chat-model-row-effort") {
                    boxes = step(cx, handle, |window, cx| open_part(window, cx, "effort"));
                }
                if !boxes.contains_key(&name) {
                    misses.push(format!("{label}: the level `{}` is not drawn: {:?}", level.value, names_with(&boxes, "chat-setting-")));
                    continue;
                }
                forget_told();
                click(cx, handle, &name);
                let told = asked();
                // A press on the level in use asks for nothing, or for the level in use.
                if level.current {
                    assert!(told.iter().all(|(id, value)| *id == levels_id && *value == level.value), "{label}: a press on the level in use asks for another: {told:?}");
                } else {
                    assert_eq!(told, [(levels_id.clone(), level.value.clone())], "{label}: the level `{}` asks for its own value", level.label);
                }
                pressed += 1;
            }
        }
    });
    assert!(misses.is_empty(), "{misses:#?}");
    assert!(pressed >= 20, "levels were pressed ({pressed})");
}
