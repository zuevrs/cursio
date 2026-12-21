//! The Board's choice of what to show, the views it keeps and its step to the next question, in windows of GPUI's test platform (`view_filter`, `view_menu`, `next_question`): a family stays
//! whole under a choice and each card is counted once, a lane that the choice emptied is told from a lane that had nothing, a kept view comes back without what is gone and says what that
//! was, the keys of the list, and the step from question to question in a wide Board and in a narrow one. The agents are Threads that ask leave to run a command and Threads at work; none of
//! them is a real one. Each test has panes of its own, since what a Thread has written is kept by the whole test process under its pane.

use super::height_tests::window_with_threads;
use super::lanes_tests::{boxes, described, inside, press};
use super::names_tests::{Opened, open};
use super::super::view_filter::{Facet, Hidden, Lane, Seen, View};
use super::super::view_menu::Row;
use super::*;
use crate::chat::Event;
use crate::chat_ui::ChatView;
use gpui_kit::TestAppContext;
use std::path::PathBuf;

/// A Board of Threads, open and drawn: the first `asking` of them ask leave to run a command and the next `working` work; the panes are `first` and on.
fn board(cx: &mut TestAppContext, first: PaneId, size: (f32, f32), asking: usize, working: usize) -> Opened {
    let opened = window_with_threads(cx, size, first, asking, working);
    open(cx, &opened);
    boxes(cx, &opened);
    opened
}

/// The tabs are kept with these projects, in the order of the tabs.
fn keep_with(cx: &mut TestAppContext, (_, _, workspace): &Opened, projects: &[&str]) {
    workspace.update(cx, |ws, cx| {
        for (ix, project) in projects.iter().enumerate() {
            ws.tabs[ix].kept_with = Some(PathBuf::from(project));
        }
        cx.notify();
    });
}

/// The pane `helper` was begun by the Manager in the pane `head`.
fn began_by(cx: &mut TestAppContext, (_, _, workspace): &Opened, head: PaneId, helper: PaneId) {
    workspace.update(cx, |ws, _| {
        ws.session.set_manager(head, true);
        ws.session.set_parent_pane(helper, head);
    });
}

/// Something done in the window, as a press or a key does it.
fn in_window(cx: &mut TestAppContext, (_, handle, workspace): &Opened, act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| act(ws, window, cx))).expect("the window is open");
}

/// What the open Board holds, read.
fn read<T>(cx: &mut TestAppContext, (_, _, workspace): &Opened, what: impl FnOnce(&Overview) -> T) -> T {
    workspace.read_with(cx, |ws, _| what(ws.overview.as_ref().expect("the Board is open")))
}

/// The panes of the cards that the Board shows, in the order of the tabs, and what it says of its view, once `view` is the choice (none: the choice that stands).
fn under(cx: &mut TestAppContext, (_, _, workspace): &Opened, view: Option<View>) -> (Vec<PaneId>, Seen) {
    workspace.update(cx, |ws, cx| {
        if let (Some(view), Some(overview)) = (view, ws.overview.as_mut()) {
            overview.view = view;
        }
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        let shown = (0..ws.tabs.len()).filter(|&ix| laid.shows(ix)).map(|ix| ws.naming_pane(&ws.tabs[ix])).collect();
        let seen = ws.overview.as_ref().expect("the Board is open").seen.borrow().clone();
        (shown, seen)
    })
}

fn projects(of: &[&str]) -> View {
    View { projects: of.iter().map(|project| project.to_string()).collect(), ..View::default() }
}

/// A value is chosen or let go of, as a press on its row of the list does, and the Board is drawn.
fn choose(cx: &mut TestAppContext, opened: &Opened, facet: Facet, key: &str) {
    let key = key.to_string();
    in_window(cx, opened, move |ws, _, cx| ws.view_choose(facet, &key, cx));
    boxes(cx, opened);
}

fn cursor(cx: &mut TestAppContext, opened: &Opened) -> usize {
    read(cx, opened, |overview| overview.cursor)
}

fn put_cursor(cx: &mut TestAppContext, (_, _, workspace): &Opened, ix: usize) {
    workspace.update(cx, |ws, cx| {
        if let Some(overview) = ws.overview.as_mut() {
            overview.cursor = ix;
        }
        cx.notify();
    });
}

fn board_is_open(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> bool {
    workspace.read_with(cx, |ws, _| ws.overview.is_some())
}

fn list_is_open(cx: &mut TestAppContext, opened: &Opened) -> bool {
    read(cx, opened, |overview| overview.menu.is_some())
}

/// What the card of the tab at `ix` says under its facts: a note of the keys takes the place of the question.
fn said_by_the_card(cx: &mut TestAppContext, (_, _, workspace): &Opened, ix: usize) -> String {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx).glance.said
    })
}

/// The tabs that the Board shows in the way the keys walk them, and which of those ask.
fn walk(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> (Vec<usize>, Vec<usize>) {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let laid = ws.board_layout(&agents, cx);
        let order: Vec<usize> = lanes_of(&laid.by_col).concat();
        let asking = order.iter().copied().filter(|&ix| ws.card_stand(ix, &agents).asks).collect();
        (order, asking)
    })
}

/// The question of the Thread in `pane` is answered where the Board is not (in the Thread itself): the agent says that it took the answer, and asks nothing more.
fn answered_elsewhere(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Answered { id: 1, label: Some("Allow once".to_string()), ok: true }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The project that the tab at `ix` is kept with.
fn project_of(cx: &mut TestAppContext, (_, _, workspace): &Opened, ix: usize) -> String {
    workspace.read_with(cx, |ws, _| ws.tabs[ix].kept_with.as_ref().map(|project| project.to_string_lossy().to_string()).unwrap_or_default())
}

/// The pane that names the tab at `ix`.
fn pane_of(cx: &mut TestAppContext, (_, _, workspace): &Opened, ix: usize) -> PaneId {
    workspace.read_with(cx, |ws, _| ws.naming_pane(&ws.tabs[ix]))
}

#[gpui_kit::test]
fn a_project_choice_keeps_every_family_whole_and_counts_each_card_once(cx: &mut TestAppContext) {
    // Tab 0 asks; tabs 1 to 3 work. Tab 1 is a Manager and tab 2 is the helper that it began, which works in another project than its Manager.
    let opened = board(cx, 400, (1440.0, 900.0), 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    began_by(cx, &opened, 401, 402);

    let (shown, seen) = under(cx, &opened, Some(projects(&["/w/docs"])));
    assert_eq!(shown, [401, 402, 403], "the Manager stays with its helper, which is in the project that is chosen");
    assert_eq!(seen.hidden, Hidden { cards: 1, asking: 1, questions: 1, by_lane: [1, 0, 0] }, "the card that asks is hidden and is said to ask");

    let (shown, seen) = under(cx, &opened, Some(projects(&["/w/app"])));
    assert_eq!(shown, [400, 401, 402], "the helper stays with its Manager, which is in the project that is chosen");
    assert_eq!(seen.hidden, Hidden { cards: 1, asking: 0, questions: 0, by_lane: [0, 1, 0] });

    let (shown, seen) = under(cx, &opened, Some(projects(&["/w/app", "/w/docs"])));
    assert_eq!(shown.len(), 4, "every project chosen is the same as none");
    assert_eq!(seen.hidden, Hidden::default());
    let counted: usize = seen.known.projects.iter().map(|project| project.cards).sum();
    assert_eq!((counted, seen.known.lanes.iter().sum::<usize>(), seen.cards), (4, 4, 4), "a family is counted by its tabs: no card twice in a project's count or a lane's");
    assert_eq!(seen.known.lanes, [1, 3, 0]);
}

#[gpui_kit::test]
fn a_lane_that_the_choice_emptied_is_told_from_a_lane_that_had_nothing(cx: &mut TestAppContext) {
    let opened = board(cx, 410, (1440.0, 900.0), 1, 3);
    let (shown, seen) = under(cx, &opened, Some(View { lanes: vec![Lane::Needs], ..View::default() }));
    assert_eq!(shown, [410], "only the card that asks is left");
    assert_eq!(seen.hidden, Hidden { cards: 3, asking: 0, questions: 0, by_lane: [0, 3, 0] });
    boxes(cx, &opened);
    let said = described(cx, &opened);
    let words = format!("overview lane words: {} | {}", folded_line_of(Column::Working, 3), folded_line_of(Column::IdleDone, 0));
    assert!(said.contains(&words), "the lane that the choice emptied and the lane that had none are told apart: {said}");
    assert_ne!(folded_line_of(Column::Working, 3), folded_line_of(Column::Working, 0), "not the same words");
    assert!(said.contains("hidden 3 (asking 0) of 4"), "{said}");
}

#[gpui_kit::test]
fn a_choice_that_takes_every_card_off_leaves_the_board_open_and_enter_opens_no_card(cx: &mut TestAppContext) {
    let opened = board(cx, 415, (1440.0, 900.0), 1, 2);
    choose(cx, &opened, Facet::Lane, "done");
    let (shown, seen) = under(cx, &opened, None);
    assert!(shown.is_empty() && seen.all_hidden(), "the choice has taken the three cards off");
    let front = opened.2.read_with(cx, |ws, _| ws.active);
    press(cx, &opened, "enter");
    assert!(board_is_open(cx, &opened), "Enter has no card to open");
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), front, "and no tab came to the front");
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    assert_eq!(under(cx, &opened, None).0.len(), 3, "Clear gives the cards back");
}

#[gpui_kit::test]
fn a_choice_that_takes_the_keys_card_off_moves_the_keys_and_clear_shows_every_card_again(cx: &mut TestAppContext) {
    let opened = board(cx, 420, (1440.0, 900.0), 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    put_cursor(cx, &opened, 3);
    choose(cx, &opened, Facet::Project, "/w/app");
    let (shown, seen) = under(cx, &opened, None);
    let on = cursor(cx, &opened);
    assert!(seen.on() && shown.len() == 2, "the project is chosen: {shown:?}");
    assert!(workspace_shows(cx, &opened, on), "the keys are on a card that the Board still shows, not on the one that was taken off (card {on})");
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    let (shown, seen) = under(cx, &opened, None);
    assert!(!seen.on() && shown.len() == 4 && seen.hidden == Hidden::default(), "one action lets every choice go");
    assert!(board_is_open(cx, &opened), "and the Board is still open");
}

fn workspace_shows(cx: &mut TestAppContext, (_, _, workspace): &Opened, ix: usize) -> bool {
    workspace.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        ws.board_layout(&agents, cx).shows(ix)
    })
}

#[gpui_kit::test]
fn the_list_is_opened_by_f_chosen_from_with_the_keys_and_escape_puts_away_the_list_before_the_board(cx: &mut TestAppContext) {
    let opened = board(cx, 430, (1440.0, 900.0), 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    assert!(!list_is_open(cx, &opened));
    press(cx, &opened, "f");
    assert!(list_is_open(cx, &opened), "F opens the list where there are two projects to choose between");
    // The first rows are the projects, in the order of the tabs: Down goes to the second and Space chooses it.
    press(cx, &opened, "down");
    press(cx, &opened, "space");
    boxes(cx, &opened);
    let chosen = read(cx, &opened, |overview| overview.view.projects.clone());
    assert_eq!(chosen, ["/w/docs"], "the row that the keys were on is chosen");
    assert!(list_is_open(cx, &opened), "the list stays to choose more");
    // A key of the Board under the list is not heard: the list has the keyboard.
    let before = cursor(cx, &opened);
    press(cx, &opened, "l");
    assert_eq!(cursor(cx, &opened), before, "L did not move the keys of the Board under the list");
    press(cx, &opened, "escape");
    assert!(!list_is_open(cx, &opened) && board_is_open(cx, &opened), "Esc puts the list away and not the Board");
    assert_eq!(read(cx, &opened, |overview| overview.view.projects.clone()), ["/w/docs"], "and the choice stands");
    press(cx, &opened, "escape");
    assert!(!board_is_open(cx, &opened), "the next Esc is the Board's own");
}

#[gpui_kit::test]
fn a_view_is_kept_under_a_name_and_comes_back_without_a_project_that_is_gone_and_says_what_was_not_there(cx: &mut TestAppContext) {
    let opened = board(cx, 440, (1440.0, 900.0), 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/docs");
    // The view that stands is kept through the list: the name is typed in the place of the row, and Return keeps it.
    in_window(cx, &opened, |ws, window, cx| {
        ws.view_menu_toggle(window, cx);
        ws.view_menu_press(&Row::Keep, window, cx);
    });
    assert!(read(cx, &opened, |overview| overview.menu.as_ref().is_some_and(|menu| menu.naming.is_some())), "the name is being typed");
    in_window(cx, &opened, |ws, window, cx| ws.view_name_finish(true, window, cx));
    let kept = read(cx, &opened, |overview| overview.sets.sets.clone());
    assert_eq!(kept.len(), 1, "one view is kept");
    assert_eq!(kept[0].projects, ["/w/docs"], "with the choice that stood");
    assert!(!kept[0].name.is_empty());

    // A rename changes the name and not the choices.
    in_window(cx, &opened, |ws, window, cx| ws.view_name_begin(Some(0), window, cx));
    in_window(cx, &opened, |ws, window, cx| {
        let field = ws.overview.as_ref().and_then(|overview| overview.menu.as_ref()).and_then(|menu| menu.naming.as_ref()).map(|naming| naming.field.clone()).expect("a name is being typed");
        field.update(cx, |field, cx| field.preset("Docs only", window, cx));
        ws.view_name_finish(true, window, cx);
    });
    let kept = read(cx, &opened, |overview| overview.sets.sets.clone());
    assert_eq!((kept[0].name.as_str(), kept[0].projects.clone()), ("Docs only", vec!["/w/docs".to_string()]));

    // The project is not on the Board any more: the view that was kept comes back without it, shows every card, and the list says what it could not bring back.
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/other", "/w/other"]);
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    in_window(cx, &opened, |ws, _, cx| ws.view_recall(0, cx));
    boxes(cx, &opened);
    let (shown, seen) = under(cx, &opened, None);
    assert_eq!((shown.len(), seen.hidden), (4, Hidden::default()), "a choice of what is gone hides nothing");
    let note = read(cx, &opened, |overview| overview.menu.as_ref().and_then(|menu| menu.note.clone()));
    assert!(note.is_some_and(|note| note.contains("docs")), "the list says which project was not there");

    // It is there again: the same view brings the choice back.
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    in_window(cx, &opened, |ws, _, cx| ws.view_recall(0, cx));
    let (shown, _) = under(cx, &opened, None);
    assert_eq!(shown, [442, 443], "the kept view chose the project, and it is on the Board again");

    in_window(cx, &opened, |ws, _, cx| ws.view_delete(0, cx));
    assert!(read(cx, &opened, |overview| overview.sets.sets.is_empty()), "the view is deleted");
}

/// What has been typed in the line of the name, where a name is being typed.
fn name_typed(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> Option<String> {
    workspace.read_with(cx, |ws, cx| {
        let naming = ws.overview.as_ref()?.menu.as_ref()?.naming.as_ref()?;
        Some(naming.field.read(cx).text().to_string())
    })
}

/// Whether the keyboard is the Board's own, where the list's keys are heard, and not the line of a name.
fn board_has_the_keyboard(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> bool {
    handle
        .update(cx, |_, window, cx| workspace.read(cx).overview.as_ref().is_some_and(|overview| overview.focus.is_focused(window)))
        .expect("the window is open")
}

/// The name of the standing view is typed in a line of the list, which has the keyboard from then on. The frames that follow are not the person leaving the Board (the keyboard is
/// not in the Board's own place), and Return and Esc, as the window hears them, keep what was typed or drop it with the list and the Board still up.
#[gpui_kit::test]
fn the_board_stays_up_while_a_name_is_typed_and_return_keeps_it_and_esc_drops_it(cx: &mut TestAppContext) {
    let opened = board(cx, 490, (1440.0, 900.0), 1, 3);
    keep_with(cx, &opened, &["/w/app", "/w/app", "/w/docs", "/w/docs"]);
    boxes(cx, &opened);
    choose(cx, &opened, Facet::Project, "/w/docs");
    in_window(cx, &opened, |ws, window, cx| {
        ws.view_menu_toggle(window, cx);
        ws.view_menu_press(&Row::Keep, window, cx);
    });
    // The frames that follow are the ones that the person sees.
    boxes(cx, &opened);
    boxes(cx, &opened);
    assert!(board_is_open(cx, &opened), "the keyboard in the line of the name is not the person leaving the Board");
    assert!(name_typed(cx, &opened).is_some(), "the name is still being typed");
    assert!(!board_has_the_keyboard(cx, &opened), "the line has the keyboard, not the Board under it");

    cx.simulate_input(opened.1, "Docs");
    assert_eq!(name_typed(cx, &opened).as_deref(), Some("Docs"), "what is typed takes the place of the name that was offered");
    cx.simulate_keystrokes(opened.1, "enter");
    boxes(cx, &opened);
    let kept = read(cx, &opened, |overview| overview.sets.sets.clone());
    assert_eq!(kept.iter().map(|set| set.name.as_str()).collect::<Vec<_>>(), ["Docs"], "Return keeps the view under the name that was typed");
    assert_eq!(kept[0].projects, ["/w/docs"], "with the choice that stood");
    assert!(board_is_open(cx, &opened) && list_is_open(cx, &opened), "the list stays up on the Board");
    assert!(name_typed(cx, &opened).is_none() && board_has_the_keyboard(cx, &opened), "the name is no longer typed and the keyboard is the Board's again");

    // Esc in the line drops the name: no second view, and neither the list nor the Board is put away by it.
    in_window(cx, &opened, |ws, window, cx| ws.view_name_begin(None, window, cx));
    boxes(cx, &opened);
    assert!(board_is_open(cx, &opened) && name_typed(cx, &opened).is_some(), "a second name is being typed");
    cx.simulate_keystrokes(opened.1, "escape");
    boxes(cx, &opened);
    assert!(board_is_open(cx, &opened) && list_is_open(cx, &opened), "Esc in the line puts away the line, not the list or the Board");
    assert!(name_typed(cx, &opened).is_none() && board_has_the_keyboard(cx, &opened));
    assert_eq!(read(cx, &opened, |overview| overview.sets.sets.len()), 1, "nothing was kept by Esc");
}

/// The list shows fewer rows than it has when the Board is short: the keys that light a row below its fold take the list to it, and back, as little as it takes.
#[gpui_kit::test]
fn the_keys_bring_the_lit_row_into_the_list_and_back(cx: &mut TestAppContext) {
    let opened = board(cx, 500, (1440.0, 300.0), 1, 3);
    keep_with(cx, &opened, &["/w/a", "/w/b", "/w/c", "/w/d"]);
    boxes(cx, &opened);
    press(cx, &opened, "f");
    let spots = boxes(cx, &opened);
    // Four projects and the three lanes are seven rows to choose from; the head of each is a row too.
    let (first, last) = ("overview-view-pick-0", "overview-view-pick-6");
    let list = spots["overview-view-menu"];
    assert!(inside(spots[first], list), "the first row is in the list at rest");
    assert!(!inside(spots[last], list), "the last row is below what the list shows, or this window is too tall to say anything");
    // Up goes round to the last row, which the list then shows.
    press(cx, &opened, "up");
    let spots = boxes(cx, &opened);
    assert!(inside(spots[last], spots["overview-view-menu"]), "the lit row is brought into sight");
    // Down goes round to the first row, which is brought back.
    press(cx, &opened, "down");
    let spots = boxes(cx, &opened);
    assert!(inside(spots[first], spots["overview-view-menu"]), "and the first row is brought back into sight");
}

/// Three Threads ask, each in a project of its own, and two work: the cards that ask are tabs 0 to 2 (the lane of what needs the person), the ones at work are tabs 3 and 4.
fn questions(cx: &mut TestAppContext, first: PaneId, size: (f32, f32)) -> Opened {
    let opened = board(cx, first, size, 3, 2);
    keep_with(cx, &opened, &["/w/app", "/w/docs", "/w/site", "/w/app", "/w/docs"]);
    boxes(cx, &opened);
    opened
}

#[gpui_kit::test]
fn n_steps_from_question_to_question_and_p_goes_back_and_the_end_is_said_and_not_gone_round(cx: &mut TestAppContext) {
    let opened = questions(cx, 450, (1440.0, 900.0));
    let (order, asking) = walk(cx, &opened);
    assert_eq!(asking.len(), 3, "three cards ask");
    let working = order.iter().copied().find(|ix| !asking.contains(ix)).expect("a card that works");
    put_cursor(cx, &opened, working);
    ChatView::forget_told();
    let mut visited = Vec::new();
    for _ in 0..3 {
        press(cx, &opened, "n");
        visited.push(cursor(cx, &opened));
    }
    assert_eq!(visited, asking, "from a card that works, N goes to the first question and on through them in the order of the lane");
    let asked = said_by_the_card(cx, &opened, asking[2]);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[2], "past the last question the keys stay on it: a step does not go round");
    assert_ne!(said_by_the_card(cx, &opened, asking[2]), asked, "and the card says in place of its question that there are no more");
    press(cx, &opened, "p");
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), asking[0], "P goes back through them");
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), asking[0], "and stops at the first");
    assert!(ChatView::said_so().is_empty(), "a step answered nothing and told no agent anything");
    assert!(board_is_open(cx, &opened), "the Board is open where it was");
}

#[gpui_kit::test]
fn a_key_that_is_held_steps_on_and_still_answers_nothing(cx: &mut TestAppContext) {
    let opened = questions(cx, 460, (1440.0, 900.0));
    let (_, asking) = walk(cx, &opened);
    put_cursor(cx, &opened, asking[0]);
    ChatView::forget_told();
    let (_, handle, workspace) = &opened;
    for _ in 0..8 {
        let event = gpui_kit::KeyDownEvent { keystroke: crate::testkit::keys::parse("n").expect("a key"), is_held: true, prefer_character_input: false };
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.overview_key(&event, window, cx))).expect("the window is open");
    }
    assert_eq!(cursor(cx, &opened), asking[2], "a held key walks to the last question and stops there");
    assert!(ChatView::said_so().is_empty(), "no answer is given by a key that is held, or by any step");
}

#[gpui_kit::test]
fn a_question_that_was_answered_elsewhere_is_not_stopped_at_and_a_view_that_hides_questions_says_how_many(cx: &mut TestAppContext) {
    let opened = questions(cx, 470, (1440.0, 900.0));
    let (_, asking) = walk(cx, &opened);
    put_cursor(cx, &opened, asking[0]);
    // The second question is answered in its Thread, where the Board is not looking.
    let second = pane_of(cx, &opened, asking[1]);
    answered_elsewhere(cx, &opened, second);
    boxes(cx, &opened);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[2], "the question that was answered elsewhere is stepped over");

    // A project is chosen: only its questions are stepped to, never one that the choice hides, and the card says how many it hides when there is no other to go to.
    let (_, left) = walk(cx, &opened);
    assert_eq!(left, [asking[0], asking[2]], "two questions are left");
    let (here, other) = (project_of(cx, &opened, left[0]), project_of(cx, &opened, left[1]));
    assert_ne!(here, other, "the two that are left are of two projects");
    choose(cx, &opened, Facet::Project, &here);
    let (_, seen) = under(cx, &opened, None);
    assert_eq!((seen.hidden.asking, seen.hidden.questions), (1, 1), "the choice hides the question of the other project");
    let asked = said_by_the_card(cx, &opened, left[0]);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), left[0], "the only question in the view");
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), left[0], "and no step goes to the one that the view hides");
    let said = said_by_the_card(cx, &opened, left[0]);
    assert!(said != asked && said.contains('1'), "the card says that one question is hidden by the view: {said}");

    // A view with no question in it: the step says so, and says how many it hides.
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    choose(cx, &opened, Facet::Lane, "working");
    let (_, seen) = under(cx, &opened, None);
    let (_, none) = walk(cx, &opened);
    assert!(none.is_empty() && seen.hidden.asking == 2 && seen.hidden.questions == 2, "the view shows the lane of what works: {seen:?}");
    let on = cursor(cx, &opened);
    let before = said_by_the_card(cx, &opened, on);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), on, "no card moves the keys");
    let said = said_by_the_card(cx, &opened, on);
    assert!(said != before && said.contains('2'), "the card says that no question is in the view and that two are hidden: {said}");
}

#[gpui_kit::test]
fn in_a_narrow_board_a_step_brings_the_lane_of_the_question_into_sight_and_the_list_stays_in_the_window(cx: &mut TestAppContext) {
    let opened = questions(cx, 480, (640.0, 520.0));
    let (order, asking) = walk(cx, &opened);
    let working = order.iter().copied().find(|ix| !asking.contains(ix)).expect("a card that works");
    // The Board is taken sideways, as the lane at the right is looked at, and the keys are on a card there.
    in_window(cx, &opened, |ws, _, cx| {
        if let Some(overview) = ws.overview.as_ref() {
            overview.scroll.set_offset(gpui_kit::point(crate::scale::px(-200.0), gpui_kit::px(0.0)));
        }
        cx.notify();
    });
    put_cursor(cx, &opened, working);
    boxes(cx, &opened);
    let before = read(cx, &opened, |overview| f32::from(overview.scroll.offset().x));
    assert!(before < -1.0, "the Board is taken sideways in a window this narrow: {before}");
    press(cx, &opened, "n");
    boxes(cx, &opened);
    assert_eq!(cursor(cx, &opened), asking[0]);
    let after = read(cx, &opened, |overview| f32::from(overview.scroll.offset().x));
    assert!(after > before, "the Board went back to the lane of the question that the keys came to: {before} then {after}");

    // The list stays inside a window this narrow and this short.
    press(cx, &opened, "f");
    let spots = boxes(cx, &opened);
    let list = spots.get("overview-view-menu").copied().expect("the list is drawn");
    assert!(list[0] >= -0.5 && list[0] + list[2] <= 640.5 && list[1] >= -0.5 && list[1] + list[3] <= 520.5, "the list is inside the window: {list:?}");
}

/// A kept view when a project is not there any more: its words, the keyboard after a press, a second window, what remains and what is kept again.
#[path = "view_gone_window_tests.rs"]
mod gone;

/// The step to the next question when what the keys stand on changes under them: a card answered elsewhere, a permission that comes after a question, a view and a project that is gone.
#[path = "view_next_window_tests.rs"]
mod next;
