//! A kept view of the Board when a project is not there any more, in windows of GPUI's test platform (`view_menu`, `view_sets`): the words that say what a recall could not bring back stay in sight
//! however many rows the list has, a press on a kept view while a name is typed leaves the Board up with the keyboard, a second window brings back the view that the first kept and has the keyboard
//! when its words are put away, what remains of a view is kept when a project is gone and the file holds the rest as it was, a folder that was renamed is not brought back as another one of the same name, and
//! keeping a view again changes that view and no other, and a window that read the file earlier keeps what another window kept and let go of. The agents are Threads at work; none of them is a real one. Each test has panes of its own, since what a Thread has written is kept by the
//! whole test process under its pane.

use super::*;
use crate::workspace::overview::view_sets::{Change, Views, change_file, kept_for_test::Kept};
use crate::workspace::popover_kit;
use std::collections::BTreeMap;

const SIZE: (f32, f32) = (1440.0, 900.0);

/// The view that stands is kept through the list, as a hand does it: the list is opened where it is not, `Save this view` is pressed, `name` is typed in the line that comes and Return keeps it.
fn keep_as(cx: &mut TestAppContext, opened: &Opened, name: &str) {
    let name = name.to_string();
    in_window(cx, opened, move |ws, window, cx| {
        if ws.overview.as_ref().is_some_and(|overview| overview.menu.is_none()) {
            ws.view_menu_toggle(window, cx);
        }
        ws.view_menu_press(&Row::Keep, window, cx);
        let field = ws.view_name_field().expect("a name is being typed");
        field.update(cx, |field, cx| field.preset(&name, window, cx));
        ws.view_name_finish(true, window, cx);
    });
    boxes(cx, opened);
}

/// The names of the rows of the kept views that the list draws, in the order of the list.
fn kept_rows(spots: &BTreeMap<String, [f32; 4]>) -> Vec<String> {
    let mut rows: Vec<(usize, String)> = spots.keys().filter_map(|name| Some((name.strip_prefix("overview-view-kept-")?.parse::<usize>().ok()?, name.clone()))).collect();
    rows.sort();
    rows.into_iter().map(|(_, name)| name).collect()
}

/// What the list says under its rows, when it says anything: what a recall could not bring back, or why a name was not kept.
fn the_words(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    read(cx, opened, |overview| overview.menu.as_ref().and_then(|menu| menu.note.clone()))
}

/// How far the list could be taken up, in points: more than nothing where it has more rows than it shows.
fn scrolls_by(cx: &mut TestAppContext, opened: &Opened) -> f32 {
    read(cx, opened, |overview| overview.menu.as_ref().map_or(0.0, |menu| f32::from(menu.scroll.max_offset().y).abs()))
}

#[gpui_kit::test]
fn the_words_of_a_recall_stay_in_sight_under_a_list_that_has_more_rows_than_it_shows(cx: &mut TestAppContext) {
    // Eight projects, a Thread in each: the list has its heads, the projects, the lanes and the kept view, more rows than it shows.
    let opened = board(cx, 520, SIZE, 1, 7);
    keep_with(cx, &opened, &["/w/p1", "/w/p2", "/w/p3", "/w/p4", "/w/p5", "/w/p6", "/w/p7", "/w/p8"]);
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/p8");
    keep_as(cx, &opened, "Last");
    // The folder of the eighth project is gone, and its Thread is with the seventh. The keys are on the view that was kept, and Return brings it back.
    keep_with(cx, &opened, &["/w/p1", "/w/p2", "/w/p3", "/w/p4", "/w/p5", "/w/p6", "/w/p7", "/w/p7"]);
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    assert!(scrolls_by(cx, &opened) > 0.5, "the list has more rows than it shows");
    press(cx, &opened, "enter");
    let at_rest = boxes(cx, &opened);
    let words = the_words(cx, &opened).expect("the list says what it could not bring back");
    assert!(words.contains("p8"), "the words name the project that is not there: {words}");
    let (note, card) = (at_rest.get("overview-view-note").copied().expect("the words are drawn"), at_rest["overview-view-menu"]);
    assert!(inside(note, card), "the words are in the card of the list, in sight, and not among the rows below its fold: {note:?} in {card:?}");
    // Esc puts the words away with the list, and the Board stays up with the keyboard.
    cx.simulate_keystrokes(opened.1, "escape");
    boxes(cx, &opened);
    assert!(board_is_open(cx, &opened) && !list_is_open(cx, &opened), "Esc puts away the list and not the Board");
    assert!(board_has_the_keyboard(cx, &opened), "the keyboard is the Board's");
}

#[gpui_kit::test]
fn a_press_on_a_kept_view_while_a_name_is_typed_drops_the_name_and_leaves_the_board_up_with_the_keyboard(cx: &mut TestAppContext) {
    let opened = board(cx, 530, SIZE, 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/docs");
    keep_as(cx, &opened, "Docs");
    // Another choice is made and the name of a second view is begun: the line has the keyboard.
    choose(cx, &opened, Facet::Project, "/w/app");
    in_window(cx, &opened, |ws, window, cx| ws.view_name_begin(None, window, cx));
    boxes(cx, &opened);
    boxes(cx, &opened);
    assert!(name_typed(cx, &opened).is_some() && !board_has_the_keyboard(cx, &opened), "the line of the name has the keyboard");
    // The kept view is pressed with the pointer, which does not move the keyboard.
    popover_kit::arrived(cx, opened.1, "overview-");
    let kept = kept_rows(&boxes(cx, &opened));
    assert_eq!(kept.len(), 1, "one view is kept: {kept:?}");
    popover_kit::click(cx, opened.1, "overview-", &kept[0]);
    boxes(cx, &opened);
    boxes(cx, &opened);
    assert!(board_is_open(cx, &opened), "the Board is up: the line that had the keyboard went with the list, and the keyboard did not go with it");
    assert_eq!(read(cx, &opened, |overview| overview.view.projects.clone()), ["/w/docs"], "the view that was pressed stands");
    assert!(name_typed(cx, &opened).is_none() && !list_is_open(cx, &opened), "the name that was typed is dropped, and this view had nothing to say, so the list is put away");
    assert_eq!(read(cx, &opened, |overview| overview.sets.sets.len()), 1, "nothing was kept by the press");
    assert!(board_has_the_keyboard(cx, &opened), "the keyboard is the Board's");
    cx.simulate_keystrokes(opened.1, "escape");
    boxes(cx, &opened);
    assert!(!board_is_open(cx, &opened), "the keys reach the Board: Esc is its own");
}

/// The name of the view that stands begins to be typed through the list, as a press on `Save this view` does it: the line has the keyboard, and the frames that follow are the ones that the person sees.
fn name_the_standing_view(cx: &mut TestAppContext, opened: &Opened) {
    in_window(cx, opened, |ws, window, cx| {
        if ws.overview.as_ref().is_some_and(|overview| overview.menu.is_none()) {
            ws.view_menu_toggle(window, cx);
        }
        ws.view_menu_press(&Row::Keep, window, cx);
    });
    boxes(cx, opened);
    boxes(cx, opened);
    assert!(name_typed(cx, opened).is_some() && !board_has_the_keyboard(cx, opened), "the line of the name has the keyboard");
}

/// What the Board is after the last choice went while a name was typed: nothing chosen, no name, the list and the Board up, and the keyboard the Board's.
fn name_is_dropped_and_the_board_has_the_keyboard(cx: &mut TestAppContext, opened: &Opened, how: &str) {
    boxes(cx, opened);
    boxes(cx, opened);
    assert!(read(cx, opened, |overview| overview.seen.borrow().now.is_empty()), "{how}: no choice stands");
    assert!(name_typed(cx, opened).is_none(), "{how}: the name for a view that is not there is dropped");
    assert!(board_is_open(cx, opened) && list_is_open(cx, opened), "{how}: the Board and its list stay up");
    assert!(board_has_the_keyboard(cx, opened), "{how}: the keyboard is the Board's, and not in a line that no row draws");
}

/// The name of the standing view is being typed when the last choice that makes it goes: by a press on the row of that choice, by `Clear`, or because its project is not on the Board any more. A
/// Board with nothing chosen has no row that keeps a view, so the line that has the keyboard would be drawn nowhere; the name is dropped and the Board has the keyboard, with the list and the Board
/// up. The name of a view that is kept, which a rename types in the row of that view, goes on.
#[gpui_kit::test]
fn a_name_for_the_standing_view_is_dropped_when_no_choice_stands_any_more_and_a_rename_goes_on(cx: &mut TestAppContext) {
    let opened = board(cx, 2490, SIZE, 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/docs");
    keep_as(cx, &opened, "Docs");

    // The row of the one choice that stands is pressed again.
    name_the_standing_view(cx, &opened);
    let row = Row::Pick { facet: Facet::Project, key: "/w/docs".to_string(), name: "docs".to_string(), cards: 2, on: true };
    in_window(cx, &opened, move |ws, window, cx| ws.view_menu_press(&row, window, cx));
    name_is_dropped_and_the_board_has_the_keyboard(cx, &opened, "a press on the row");

    // The choice is made again, and `Clear` of the list lets it go.
    choose(cx, &opened, Facet::Project, "/w/docs");
    name_the_standing_view(cx, &opened);
    in_window(cx, &opened, |ws, window, cx| ws.view_menu_press(&Row::Clear, window, cx));
    name_is_dropped_and_the_board_has_the_keyboard(cx, &opened, "Clear");

    // The choice is made again, and the folder of its project goes.
    choose(cx, &opened, Facet::Project, "/w/docs");
    name_the_standing_view(cx, &opened);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/other", "/w/other"]);
    name_is_dropped_and_the_board_has_the_keyboard(cx, &opened, "a project that is gone");
    assert_eq!(read(cx, &opened, |overview| overview.sets.sets.len()), 1, "no name was kept by any of it");

    // A rename has its line in the row of its own view, and goes on with nothing chosen.
    in_window(cx, &opened, |ws, window, cx| ws.view_name_begin(Some(0), window, cx));
    boxes(cx, &opened);
    boxes(cx, &opened);
    assert!(name_typed(cx, &opened).is_some() && !board_has_the_keyboard(cx, &opened), "the rename is still typed, and its line has the keyboard");
    in_window(cx, &opened, |ws, window, cx| ws.view_name_finish(false, window, cx));
    boxes(cx, &opened);
    assert!(name_typed(cx, &opened).is_none() && board_has_the_keyboard(cx, &opened) && board_is_open(cx, &opened), "and Esc drops it as it always did");
}

#[gpui_kit::test]
fn a_view_kept_in_one_window_comes_back_in_a_second_with_what_is_gone_said_and_the_keyboard_the_boards(cx: &mut TestAppContext) {
    let file = crate::testkit::scratch::fresh("board-views-second-window").join("board_views.json");
    let _kept = Kept::at(file.clone());
    // The first window keeps a view of the docs and a view of the app.
    let first = board(cx, 540, SIZE, 1, 3);
    keep_with(cx, &first, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &first);
    choose(cx, &first, Facet::Project, "/w/docs");
    keep_as(cx, &first, "Docs only");
    choose(cx, &first, Facet::Project, "/w/docs");
    choose(cx, &first, Facet::Project, "/w/app");
    keep_as(cx, &first, "App only");
    let written = Views::load(&file);
    assert_eq!(written.sets.iter().map(|set| set.name.as_str()).collect::<Vec<_>>(), ["Docs only", "App only"], "the first window wrote both of them");
    // It stays open, and its lock of the test's windows is let go so that a second one opens.
    let (guard, handle, view) = first;
    drop(guard);
    let _first_window = (handle, view);

    // The second window has no Thread in the docs.
    let second = board(cx, 560, SIZE, 1, 3);
    keep_with(cx, &second, &["/w/app", "/w/app", "/w/other", "/w/other"]);
    boxes(cx, &second);
    assert_eq!(read(cx, &second, |overview| overview.sets.sets.len()), 2, "it has the views that the first one kept");
    popover_kit::click(cx, second.1, "overview-", "overview-view");
    popover_kit::arrived(cx, second.1, "overview-");
    let kept = kept_rows(&boxes(cx, &second));
    assert_eq!(kept.len(), 2, "both views are in its list: {kept:?}");
    popover_kit::click(cx, second.1, "overview-", &kept[0]);
    boxes(cx, &second);
    let words = the_words(cx, &second).expect("the list says what it could not bring back");
    assert!(words.contains("docs"), "the words name the project that is not on this Board: {words}");
    assert_eq!(under(cx, &second, None).0.len(), 4, "a choice of what is gone hides no card");
    // The words are put away with the pointer, pressed on the Board beside the list: the Board is still up, no card was opened by it, and the keyboard is its own.
    let front = second.2.read_with(cx, |ws, _| ws.active);
    popover_kit::click_at(cx, second.1, 1300.0, 800.0);
    boxes(cx, &second);
    assert!(board_is_open(cx, &second) && !list_is_open(cx, &second), "a press beside the list puts away the list with its words and does not open a card");
    assert_eq!(second.2.read_with(cx, |ws, _| ws.active), front, "and no tab came to the front");
    assert!(board_has_the_keyboard(cx, &second), "the keyboard is the Board's after the words go");
    // The words come again with the list, and Esc puts them away.
    popover_kit::click(cx, second.1, "overview-", "overview-view");
    popover_kit::arrived(cx, second.1, "overview-");
    let kept = kept_rows(&boxes(cx, &second));
    popover_kit::click(cx, second.1, "overview-", &kept[0]);
    boxes(cx, &second);
    assert!(the_words(cx, &second).is_some_and(|words| words.contains("docs")), "the same view says the same again");
    cx.simulate_keystrokes(second.1, "escape");
    boxes(cx, &second);
    assert!(board_is_open(cx, &second) && !list_is_open(cx, &second), "Esc puts away the list with its words and not the Board");
    assert!(board_has_the_keyboard(cx, &second), "the keyboard is the Board's after the words go");
    // The other view of the file brings back its project, which is here, and nothing that was kept is changed by a recall.
    in_window(cx, &second, |ws, _, cx| ws.view_recall(1, cx));
    boxes(cx, &second);
    assert_eq!(under(cx, &second, None).0, [560, 561], "the view of the app shows the app");
    assert_eq!(Views::load(&file), written, "a recall writes nothing");
    cx.simulate_keystrokes(second.1, "escape");
    boxes(cx, &second);
    assert!(!board_is_open(cx, &second), "the next Esc is the Board's own");
}

#[gpui_kit::test]
fn a_recall_keeps_the_choices_that_remain_when_a_project_is_gone_and_keeping_again_changes_that_view_only(cx: &mut TestAppContext) {
    let file = crate::testkit::scratch::fresh("board-views-remain").join("board_views.json");
    let _kept = Kept::at(file.clone());
    let opened = board(cx, 570, SIZE, 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    let agent = read(cx, &opened, |overview| overview.seen.borrow().known.agents.first().map(|agent| agent.key.clone())).expect("the Board knows its agent");
    // `Mixed` is the docs and the app, the agent, and the lane of what works; `Site` is the app alone.
    for (facet, key) in [(Facet::Project, "/w/docs"), (Facet::Project, "/w/app"), (Facet::Agent, agent.as_str()), (Facet::Lane, Lane::Working.key())] {
        choose(cx, &opened, facet, key);
    }
    keep_as(cx, &opened, "Mixed");
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/app");
    keep_as(cx, &opened, "Site");
    let kept = read(cx, &opened, |overview| overview.sets.sets.clone());
    assert_eq!(kept.iter().map(|set| set.name.as_str()).collect::<Vec<_>>(), ["Mixed", "Site"]);
    assert_eq!(Views::load(&file).sets, kept, "the file has what the window kept");

    // The Board is put away, the folder of the docs is gone, and the Board is opened again: the views come from the file.
    in_window(cx, &opened, |ws, window, cx| ws.close_overview(window, cx));
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/other", "/w/other"]);
    open(cx, &opened);
    boxes(cx, &opened);
    assert_eq!(read(cx, &opened, |overview| overview.sets.sets.clone()), kept, "the views are as they were kept");
    popover_kit::click(cx, opened.1, "overview-", "overview-view");
    popover_kit::arrived(cx, opened.1, "overview-");
    let rows = kept_rows(&boxes(cx, &opened));
    assert_eq!(rows.len(), 2, "both views are in the list: {rows:?}");
    popover_kit::click(cx, opened.1, "overview-", &rows[0]);
    boxes(cx, &opened);
    let words = the_words(cx, &opened).expect("the list says what it could not bring back");
    assert!(words.contains("docs") && !words.contains("app"), "the words name the folder that is gone and no other: {words}");
    let now = read(cx, &opened, |overview| overview.view.clone());
    assert_eq!((now.projects, now.agents, now.lanes), (vec!["/w/app".to_string()], vec![agent.clone()], vec![Lane::Working]), "the project, the agent and the lane that remain are chosen");
    assert_eq!(under(cx, &opened, None).0, [571], "and the Board shows the card of the app that works");

    // The words are put away and every choice is let go of with `Clear`: the Board shows every card, and the file is as it was.
    cx.simulate_keystrokes(opened.1, "escape");
    boxes(cx, &opened);
    assert!(board_is_open(cx, &opened) && board_has_the_keyboard(cx, &opened));
    popover_kit::click(cx, opened.1, "overview-", "overview-view-clear");
    boxes(cx, &opened);
    assert_eq!(under(cx, &opened, None).0.len(), 4, "Clear gives every card back");
    assert_eq!(Views::load(&file).sets, kept, "and neither the recall nor Clear wrote the file: the views are as they were kept");
    // The app is chosen and kept as `Mixed` again: the view of that name is the one that changes, with no folder that is gone, and `Site` is as it was.
    choose(cx, &opened, Facet::Project, "/w/app");
    keep_as(cx, &opened, "Mixed");
    let after = read(cx, &opened, |overview| overview.sets.sets.clone());
    assert_eq!(after.len(), 2, "the same name is the same view");
    assert_eq!((after[0].name.as_str(), after[0].projects.clone(), after[0].agents.is_empty(), after[0].lanes.is_empty()), ("Mixed", vec!["/w/app".to_string()], true, true));
    assert_eq!(after[1], kept[1], "the other view is as it was");
    assert_eq!(Views::load(&file).sets, after, "and the file says the same");
}

#[gpui_kit::test]
fn a_view_taken_away_while_another_is_being_renamed_drops_the_name_and_renames_no_other_view(cx: &mut TestAppContext) {
    let opened = board(cx, 590, SIZE, 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    // Three views are kept: the docs, the app, and what works.
    choose(cx, &opened, Facet::Project, "/w/docs");
    keep_as(cx, &opened, "Docs");
    choose(cx, &opened, Facet::Project, "/w/docs");
    choose(cx, &opened, Facet::Project, "/w/app");
    keep_as(cx, &opened, "App");
    choose(cx, &opened, Facet::Project, "/w/app");
    choose(cx, &opened, Facet::Lane, Lane::Working.key());
    keep_as(cx, &opened, "Working");
    // The name of the second is being typed, and the first is taken away with the pointer: the places of the views move, and a name for a place would be for another view.
    in_window(cx, &opened, |ws, window, cx| ws.view_name_begin(Some(1), window, cx));
    boxes(cx, &opened);
    boxes(cx, &opened);
    assert!(name_typed(cx, &opened).is_some() && !board_has_the_keyboard(cx, &opened), "the line of the name has the keyboard");
    popover_kit::arrived(cx, opened.1, "overview-");
    popover_kit::click(cx, opened.1, "overview-", "overview-view-delete-0");
    boxes(cx, &opened);
    boxes(cx, &opened);
    let names: Vec<String> = read(cx, &opened, |overview| overview.sets.sets.iter().map(|set| set.name.clone()).collect());
    assert_eq!(names, ["App", "Working"], "the first view is gone and no other was changed");
    assert!(board_is_open(cx, &opened) && list_is_open(cx, &opened), "the Board and its list are up");
    assert!(name_typed(cx, &opened).is_none(), "the name that was typed is dropped, with the place that it was for");
    assert!(board_has_the_keyboard(cx, &opened), "the keyboard is the Board's");
}

#[gpui_kit::test]
fn a_folder_that_was_renamed_is_not_brought_back_as_another_folder_of_the_same_name(cx: &mut TestAppContext) {
    let opened = board(cx, 580, SIZE, 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/app");
    keep_as(cx, &opened, "App");
    // `/w/app` was renamed, and the Threads of `/old/app`, another folder that ends the same, are on the Board.
    keep_with(cx, &opened, &["/old/app", "/old/app", "/w/docs", "/w/docs"]);
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    in_window(cx, &opened, |ws, _, cx| ws.view_recall(0, cx));
    boxes(cx, &opened);
    let (shown, seen) = under(cx, &opened, None);
    assert_eq!((shown.len(), seen.hidden), (4, Hidden::default()), "the view is not narrowed to the folder of the same name: it is another project");
    let words = the_words(cx, &opened).expect("the list says what it could not bring back");
    assert!(words.contains("w/app") && !words.contains("old"), "the words say which folder is not there, and it is not told as the one that is: {words}");
    // The folder is where it was: the same view chooses it again.
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    in_window(cx, &opened, |ws, _, cx| ws.view_recall(0, cx));
    assert_eq!(under(cx, &opened, None).0, [580, 581], "and the view shows its two cards");
}

#[gpui_kit::test]
fn a_window_that_read_the_file_earlier_keeps_what_another_window_kept_and_let_go_of_and_lets_go_of_the_view_that_it_names(cx: &mut TestAppContext) {
    let file = crate::testkit::scratch::fresh("board-views-earlier-window").join("board_views.json");
    let _kept = Kept::at(file.clone());
    // Two views are kept, and this window reads them when its Board opens.
    let mut start = Views::default();
    start.save("Docs", &projects(&["/w/docs"]));
    start.save("Old", &projects(&["/w/old"]));
    assert!(start.save_to(&file));
    let opened = board(cx, 810, SIZE, 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    let listed = |cx: &mut TestAppContext| read(cx, &opened, |overview| overview.sets.sets.iter().map(|set| set.name.clone()).collect::<Vec<_>>());
    assert_eq!(listed(cx), ["Docs", "Old"], "the window has what the file had when the Board opened");

    // Another window keeps `Theirs`, calls `Docs` `Manuals` and lets `Old` go. This window has not heard of it.
    for change in [
        Change::Keep { name: "Theirs".to_string(), view: projects(&["/w/theirs"]) },
        Change::Rename { from: "Docs".to_string(), to: "Manuals".to_string() },
        Change::Delete { name: "Old".to_string() },
    ] {
        change_file(&file, &change).expect("the other window changes the file");
    }
    assert_eq!(listed(cx), ["Docs", "Old"], "nothing told this window");

    // This window keeps a view of its own, and writes the file: what the other window did is not undone.
    choose(cx, &opened, Facet::Project, "/w/app");
    keep_as(cx, &opened, "Mine");
    let on_disk: Vec<String> = Views::load(&file).sets.iter().map(|set| set.name.clone()).collect();
    assert_eq!(on_disk, ["Manuals", "Theirs", "Mine"], "the view of the other window and its new name are there, and the view that it let go of is not brought back");
    assert_eq!(listed(cx), on_disk, "and the list of this window is what the file has");

    // The other window lets `Manuals` go. This window lists it first, and presses the delete of the second row, which is `Theirs` for it: that view goes, and no other.
    change_file(&file, &Change::Delete { name: "Manuals".to_string() }).expect("the other window changes the file");
    in_window(cx, &opened, |ws, _, cx| ws.view_delete(1, cx));
    let on_disk: Vec<String> = Views::load(&file).sets.iter().map(|set| set.name.clone()).collect();
    assert_eq!(on_disk, ["Mine"], "the view that was named is let go of, `Manuals` stays gone, and the view that stood at that place of the file is not taken for it");
    assert_eq!(listed(cx), on_disk);
}
