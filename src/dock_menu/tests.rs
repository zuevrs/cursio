//! The lines of the menu on the app's icon (`dock_menu`, b2579), without a window: what is listed and in what order, what is left out, how a line carries what it does and how it is read back, the
//! number that a task of the Jump List is started by, and that a menu that has not changed is not given again. What the shell makes of them is in `shell/dock_menu_tests.rs`.

use super::*;
use crate::rail::Agent;
use futures::channel::mpsc::unbounded;

fn agent_of(machine: Option<&str>, pane: u32, look: Look, place: Option<&str>) -> Agent {
    Agent {
        key: (machine.map(str::to_string), pane),
        name: "Claude Code".to_string(),
        seat: None,
        place: place.map(str::to_string),
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

/// The menu with each project called by its folder's name, as it is where the person gave it none: no window is round these tests to ask a label of.
fn lines(agents: &[Agent], projects: &[PathBuf], home: Option<&Path>) -> Vec<Line> {
    super::lines(agents, projects, home, &crate::projects::name_of)
}

fn entry(words: &str, act: Act) -> Line {
    Line::Entry { words: words.to_string(), act }
}

fn waiting(machine: Option<&str>, pane: u32) -> Act {
    Act::Agent { machine: machine.map(str::to_string), pane }
}

#[test]
fn the_menu_is_the_two_lines_that_make_a_tab_when_nothing_waits_or_works_and_no_project_was_worked_in() {
    // Mended to the NEW fact (b5153): an agent at work is listed now, so the agents here are the ones that neither wait nor work.
    let agents = [agent_of(None, 1, Look::Error, Some("api")), agent_of(None, 2, Look::Done, Some("api")), agent_of(None, 3, Look::Idle, None)];
    assert_eq!(lines(&agents, &[], None), vec![entry("New Thread", Act::NewThread), entry("New Terminal", Act::NewTerminal)]);
}

#[test]
fn an_agent_that_waits_is_listed_by_what_it_is_and_where_it_works_and_on_which_computer_and_one_at_work_below_it_and_nothing_else_is() {
    let mut outside = agent_of(None, 7, Look::Waiting, Some("api"));
    outside.outside = Some(rail::Outside { host: "ssh".into(), cwd: None, resume: None, quiet_secs: None });
    let mut away = agent_of(Some("devbox"), rail::UNREACHABLE, Look::Waiting, None);
    away.gone = Some(rail::Gone { last_seen_secs: None, agents: 2, waiting: 1, why: None, stuck: false });
    let mut seat = agent_of(None, 4, Look::Waiting, Some("web"));
    seat.seat = Some("reviewer".to_string());
    let agents = [
        agent_of(None, 1, Look::Working, Some("api")),
        agent_of(None, 2, Look::Waiting, Some("api")),
        agent_of(Some("devbox"), 3, Look::Waiting, Some("~")),
        seat,
        outside,
        away,
        agent_of(None, 5, Look::Error, Some("api")),
        agent_of(None, 6, Look::Waiting, None),
    ];
    let listed = lines(&agents, &[], None);
    assert_eq!(
        listed,
        vec![
            entry("New Thread", Act::NewThread),
            entry("New Terminal", Act::NewTerminal),
            Line::Separator,
            Line::Heading("Needs you".to_string()),
            entry("Claude Code in api", waiting(None, 2)),
            entry("Claude Code in Home on devbox", waiting(Some("devbox"), 3)),
            entry("reviewer in web", waiting(None, 4)),
            entry("Claude Code", waiting(None, 6)),
            // Mended to the NEW fact (b5153): the agent at work (pane 1) is listed too, in a group of its own below those that wait.
            Line::Separator,
            Line::Heading("Working".to_string()),
            entry("Claude Code in api", waiting(None, 1)),
        ]
    );
}

#[test]
fn the_agents_at_work_stand_below_those_that_wait_in_a_group_of_their_own_with_a_cap_of_their_own() {
    let mut outside = agent_of(None, 30, Look::Working, Some("api"));
    outside.outside = Some(rail::Outside { host: "ssh".into(), cwd: None, resume: None, quiet_secs: None });
    let mut away = agent_of(Some("devbox"), rail::UNREACHABLE, Look::Working, None);
    away.gone = Some(rail::Gone { last_seen_secs: None, agents: 2, waiting: 0, why: None, stuck: false });
    // Eight work, then one that is outside a window and one that is gone, and the one that waits comes last in the rail's order.
    let mut agents: Vec<Agent> = (1..=8).map(|pane| agent_of(None, pane, Look::Working, Some("api"))).collect();
    agents.extend([outside, away, agent_of(Some("devbox"), 20, Look::Waiting, Some("web"))]);
    let listed = lines(&agents, &[], None);
    let at = |look: Look| listed.iter().position(|line| *line == Line::Heading(look.word().to_string()));
    let (waits, works) = (at(Look::Waiting).expect("a heading for the agent that waits"), at(Look::Working).expect("a heading for the agents at work"));
    assert!(waits < works, "what needs the person stands before what works: {listed:?}");
    assert!(matches!(&listed[waits - 1], Line::Separator) && matches!(&listed[works - 1], Line::Separator), "a rule stands before each group: {listed:?}");
    let panes_from = |from: usize| -> Vec<u32> {
        listed[from..].iter().take_while(|line| !matches!(line, Line::Separator)).filter_map(|line| match line { Line::Entry { act: Act::Agent { pane, .. }, .. } => Some(*pane), _ => None }).collect()
    };
    assert_eq!(panes_from(waits), vec![20]);
    assert_eq!(panes_from(works), vec![1, 2, 3, 4, 5, 6], "six of the eight, in the order of the rail, and none that is outside or gone");
    assert_eq!(MOST_WORKING, 6);
    // The Jump List numbers what starts something in the order of the menu, so a task number says the same agent to the program that asks and to the one that answers.
    assert_eq!(tasks(&listed).len(), 2 + 1 + 6);
    assert_eq!(task_at(&listed, 2), Some(waiting(Some("devbox"), 20)));
    assert_eq!(task_at(&listed, 3), Some(waiting(None, 1)));
}

#[test]
fn at_most_six_agents_that_wait_and_eight_projects_are_listed_and_the_latest_come_first() {
    let agents: Vec<Agent> = (1..=9).map(|pane| agent_of(None, pane, Look::Waiting, Some("api"))).collect();
    let projects: Vec<PathBuf> = (1..=12).map(|number| PathBuf::from(format!("/w/p{number}"))).collect();
    let listed = lines(&agents, &projects, None);
    let panes: Vec<u32> = listed.iter().filter_map(|line| match line { Line::Entry { act: Act::Agent { pane, .. }, .. } => Some(*pane), _ => None }).collect();
    assert_eq!(panes, vec![1, 2, 3, 4, 5, 6]);
    let shown: Vec<&PathBuf> = listed.iter().filter_map(|line| match line { Line::Entry { act: Act::Project(path), .. } => Some(path), _ => None }).collect();
    assert_eq!(shown, projects.iter().take(8).collect::<Vec<_>>());
    // A heading names each group, with a separator before it: the two tasks stand first with none.
    assert_eq!(listed.iter().filter(|line| matches!(line, Line::Heading(_))).count(), 2);
    assert_eq!(listed.iter().filter(|line| matches!(line, Line::Separator)).count(), 2);
    assert!(matches!(&listed[2], Line::Separator));
}

#[test]
fn a_project_is_listed_by_its_name_and_two_that_have_one_name_are_told_apart_by_where_they_are() {
    let home = PathBuf::from("/Users/me");
    let projects = [PathBuf::from("/Users/me/work/app"), PathBuf::from("/Users/me/play/app"), PathBuf::from("/Users/me/api")];
    let listed = lines(&[], &projects, Some(&home));
    let words: Vec<&str> = listed.iter().filter_map(|line| match line { Line::Entry { words, act: Act::Project(_) } => Some(words.as_str()), _ => None }).collect();
    assert_eq!(words, vec!["~/work/app", "~/play/app", "api"]);
}

#[test]
fn a_project_is_listed_by_the_name_that_the_person_gave_it_and_not_by_its_folder() {
    let home = PathBuf::from("/Users/me");
    let projects = [PathBuf::from("/Users/me/notes"), PathBuf::from("/Users/me/api")];
    let given = |root: &Path| if root.ends_with("notes") { "Daily pages".to_string() } else { crate::projects::name_of(root) };
    let listed = super::lines(&[], &projects, Some(&home), &given);
    let words: Vec<&str> = listed.iter().filter_map(|line| match line { Line::Entry { words, act: Act::Project(_) } => Some(words.as_str()), _ => None }).collect();
    assert_eq!(words, vec!["Daily pages", "api"]);
    // Two folders that the person called alike are told apart by where each is, as two that are named alike by their folders are.
    let alike = |_: &Path| "Work".to_string();
    let listed = super::lines(&[], &projects, Some(&home), &alike);
    let words: Vec<&str> = listed.iter().filter_map(|line| match line { Line::Entry { words, act: Act::Project(_) } => Some(words.as_str()), _ => None }).collect();
    assert_eq!(words, vec!["~/notes", "~/api"]);
}

#[test]
fn a_line_of_a_very_long_name_is_cut_in_the_middle_on_whole_letters() {
    let long = format!("{}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}{}", "a".repeat(80), "z".repeat(80));
    let listed = lines(&[agent_of(None, 1, Look::Waiting, Some(&long))], &[PathBuf::from(format!("/w/{long}"))], None);
    for line in &listed {
        if let Line::Entry { words, .. } = line {
            assert!(words.chars().count() <= MOST_WORDS, "{words:?}");
        }
    }
    let cut = listed.iter().find_map(|line| match line { Line::Entry { words, act: Act::Agent { .. } } => Some(words.as_str()), _ => None }).expect("the agent is listed");
    assert!(cut.contains('\u{2026}') && cut.starts_with("Claude Code in aaa") && cut.ends_with('z'), "{cut:?}");
}

#[test]
fn what_a_line_does_is_read_back_as_it_was_written_whatever_the_path_or_the_computer_holds() {
    let acts = [
        Act::NewThread,
        Act::NewTerminal,
        Act::Project(PathBuf::from("/Users/me/My Project")),
        Act::Project(PathBuf::from("/w/100%/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}/a b\tc")),
        waiting(None, 12),
        waiting(Some("dev box"), 1 << 20),
        waiting(Some("a:b:c"), 3),
    ];
    for act in acts {
        let word = act.word();
        assert!(!word.contains('\n'), "{word:?}");
        assert_eq!(Act::read(&word), Some(act.clone()), "{word:?}");
    }
    for word in ["", "thread now", "project", "project %zz", "project ", "agent", "agent nothing", "agent cursio:x:y", "remove everything", "terminals"] {
        assert_eq!(Act::read(word), None, "{word:?}");
    }
}

#[test]
fn a_task_of_the_jump_list_is_told_by_its_place_among_the_lines_that_start_something_and_a_project_is_no_task() {
    let agents = [agent_of(None, 2, Look::Waiting, Some("api")), agent_of(Some("devbox"), 3, Look::Waiting, None)];
    let listed = lines(&agents, &[PathBuf::from("/w/p1")], None);
    let all = tasks(&listed);
    assert_eq!(all, vec![&Act::NewThread, &Act::NewTerminal, &waiting(None, 2), &waiting(Some("devbox"), 3)]);
    assert_eq!(task_at(&listed, 0), Some(Act::NewThread));
    assert_eq!(task_at(&listed, 3), Some(waiting(Some("devbox"), 3)));
    assert_eq!(task_at(&listed, 4), None, "the project is a place of the list, not a task");
    assert_eq!(task_at(&listed, usize::MAX), None);
    // Before this run has made a menu only the two that are always first are known: a number past them was an agent that is perhaps gone, or one that took its place.
    assert_eq!(task_at(&[], 0), Some(Act::NewThread));
    assert_eq!(task_at(&[], 1), Some(Act::NewTerminal));
    assert_eq!(task_at(&[], 2), None);
}

#[test]
fn the_number_after_the_flag_is_one_number_and_nothing_else() {
    let said = |words: &[&str]| task_number(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    assert_eq!(said(&["0"]), Some(0));
    assert_eq!(said(&["12"]), Some(12));
    for words in [&[][..], &["-1"], &["x"], &["1", "2"], &[""], &["1.5"]] {
        assert_eq!(said(words), None, "{words:?}");
    }
}

#[test]
fn the_dock_draws_a_line_as_an_action_that_carries_what_it_does_a_heading_as_one_that_nothing_hears_and_a_rule_as_a_rule() {
    let listed = vec![entry("New Thread", Act::NewThread), Line::Separator, Line::Heading("Needs you".to_string()), entry("api", Act::Project(PathBuf::from("/w/api")))];
    let items = dock_items(&listed);
    assert_eq!(items.len(), 4);
    match &items[0] {
        MenuItem::Action { name, action, .. } => {
            assert_eq!(name.as_ref(), "New Thread");
            assert!(action.partial_eq(&DockPick("thread".to_string())));
        }
        _ => panic!("not an action"),
    }
    assert!(matches!(&items[1], MenuItem::Separator));
    match &items[2] {
        MenuItem::Action { name, action, .. } => {
            assert_eq!(name.as_ref(), "Needs you");
            assert!(action.partial_eq(&DockHeading));
        }
        _ => panic!("not an action"),
    }
    match &items[3] {
        MenuItem::Action { action, .. } => assert!(action.partial_eq(&DockPick(Act::Project(PathBuf::from("/w/api")).word()))),
        _ => panic!("not an action"),
    }
}

#[test]
fn the_jump_list_has_the_tasks_in_order_and_the_projects_as_its_places_and_no_rule_or_heading() {
    let agents = [agent_of(None, 2, Look::Waiting, Some("api"))];
    let projects = [PathBuf::from("/w/p1"), PathBuf::from("/w/p2")];
    let (tasks, places) = jump_parts(&lines(&agents, &projects, None));
    let names: Vec<String> = tasks
        .iter()
        .map(|item| match item {
            MenuItem::Action { name, .. } => name.to_string(),
            _ => panic!("not an action"),
        })
        .collect();
    assert_eq!(names, vec!["New Thread", "New Terminal", "Claude Code in api"]);
    assert_eq!(places, projects.to_vec());
}

#[test]
fn a_menu_that_has_not_changed_is_not_given_again_and_one_that_has_is() {
    let mut kept = Kept::default();
    let menu = lines(&[], &[], None);
    assert!(kept.changed(menu.clone()), "the first menu is news");
    assert!(!kept.changed(menu.clone()));
    let more = lines(&[], &[PathBuf::from("/w/api")], None);
    assert!(kept.changed(more.clone()));
    assert_eq!(kept.lines(), more.as_slice());
    assert!(kept.changed(menu), "back to what it was is a change too");
}

#[test]
fn what_is_pressed_before_the_window_listens_is_given_when_it_does_and_in_order() {
    // The queue is one for the whole process, so the tests that use it are one test.
    pressed(Act::NewThread);
    pressed(waiting(None, 4));
    let (to_the_window, mut heard) = unbounded();
    listen(to_the_window);
    pressed(Act::NewTerminal);
    let mut acts = Vec::new();
    while let Ok(act) = heard.try_recv() {
        acts.push(act);
    }
    assert_eq!(acts, vec![Act::NewThread, waiting(None, 4), Act::NewTerminal]);
}

#[test]
fn a_task_of_the_jump_list_is_done_by_the_window_that_says_it_did_and_otherwise_kept_for_this_start() {
    use std::io::{BufRead as _, Write as _};
    let folder = crate::testkit::scratch::socket_folder("dock-task", "w.sock");
    let path = folder.join("w.sock");
    let args = |number: &str| vec![number.to_string()];
    // No window listens: the task is kept for the window of this start, which is New Thread or New Terminal and nothing past them.
    assert_eq!(asked_at(&path, &args("0")), Err(Some(Act::NewThread)));
    assert_eq!(asked_at(&path, &args("1")), Err(Some(Act::NewTerminal)));
    assert_eq!(asked_at(&path, &args("5")), Err(None));
    assert_eq!(asked_at(&path, &[]), Err(None));
    // A window answers with a word: only `opened` is a task done, and the question it was put is the one that the window reads (`open_door::parse`).
    for (word, done) in [("opened\n", true), ("cursio: no\n", false)] {
        let listener = crate::testkit::os_socket::Listener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            std::io::BufReader::new(&stream).read_line(&mut line).unwrap();
            (&stream).write_all(word.as_bytes()).unwrap();
            line
        });
        let kept = asked_at(&path, &args("2"));
        let line = server.join().unwrap();
        assert_eq!(crate::open_door::parse(&line), Some(crate::open_door::Asked::Dock(2)), "{line:?}");
        assert_eq!(kept.is_ok(), done, "{word:?}");
        let _ = std::fs::remove_file(&path);
    }
}
