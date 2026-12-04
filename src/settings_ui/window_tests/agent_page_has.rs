//! The frames `What it has` and `Sessions` of the page of one agent (`agent_page`): a line for each kind that the agent HAS, with the names of what there is and how many, a line with
//! nothing in it that says what to do, a press on a line that asks the window for Customize on that kind and that agent, and under the lines what the project has of the agent's sessions
//! and where they are kept. The window has the files of the agents in a home of the test's own: nothing of this computer's agents is read, written or run.

use super::agent_page::{open_agent_more, pick_open, the_page};
use super::agent_list::scrolled_to;
use super::*;
use crate::agent_page::Source;
use crate::vendors::customize::Kind as Thing;
use crate::vendors::VendorId;
use std::path::Path;
use std::time::{Duration, SystemTime};

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

/// A file in the home of the test, with the folders above it.
fn write(home: &Path, relative: &str, text: &str) {
    let path = home.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The page of the picked agent, read again from the files that the home has now.
fn read_again(cx: &mut TestAppContext, view: &Entity<SettingsView>, home: &Path) {
    let project = home.join("project");
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_in(Source::under(home, &project), cx)));
}

/// The lines of the dump that are about what the agent has.
fn has_lines(seen: &str) -> Vec<&str> {
    seen.lines().filter(|line| line.starts_with("    has ")).collect()
}

/// How many lines of what it has are drawn: the boxes that are the line of a kind and not a part of one.
fn drawn_lines(boxes: &Drawn) -> usize {
    Thing::ALL.iter().filter(|kind| boxes.has(&format!("agent-page-has-{}", kind.slug()))).count()
}

#[gpui_kit::test]
fn a_line_of_what_it_has_says_the_names_and_how_many_and_what_cursio_put_in_is_one_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-has-names", &[]);
    write(&home, ".claude/skills/review/SKILL.md", "---\nname: review\ndescription: Look at a change\n---\nRead the diff.\n");
    write(&home, ".claude/skills/browser/SKILL.md", "---\nname: browser\ndescription: Open a page\n---\nOpen it.\n");
    write(&home, ".claude/commands/ship.md", "Ship it.\n");
    write(&home, ".claude.json", r#"{"mcpServers": {"files": {"command": "npx"}, "cursio": {"command": "/opt/cursio", "args": ["mcp"]}}}"#);
    read_again(cx, &view, &home);
    // The frame is behind the fold of the page (More), which is open.
    let boxes = open_agent_more(cx, handle, &view);
    let seen = said(cx, &view);
    // The names of what there is, by name, and how many; what Cursio put in is something the agent has and stands among the names.
    assert!(seen.contains("    has skills: 2 | browser, review\n"), "{seen}");
    assert!(seen.contains("    has servers: 2 | cursio, files\n"), "{seen}");
    assert!(seen.contains("    has commands: 1 | ship\n"), "{seen}");
    for line in has_lines(&seen) {
        assert!(!line.contains("None"), "no line says None: {line}");
    }
    // Each line is drawn: the kind, the names under it and the count at its right.
    for kind in ["skills", "servers", "commands"] {
        assert!(boxes.has(&format!("agent-page-has-{kind}-says")) && boxes.has(&format!("agent-page-has-{kind}-value")), "{kind}: {:?}", names(&boxes));
    }
    let line = boxes.at("agent-page-has-skills");
    let (count, says) = (boxes.at("agent-page-has-skills-value"), boxes.at("agent-page-has-skills-says"));
    assert!(count.right() <= line.right() + 0.5 && says.x < count.x, "the count is at the right of the names: {count:?} {says:?} in {line:?}");
    // The frame stands under the frame of Cursio in the agent, behind the fold. The pin that it is as wide as that frame is DELETED, a pin of look (rule 8): it is a section of the fold's card now.
    let (has, cursio) = (boxes.at("agent-page-frame-has"), boxes.at("agent-page-frame-cursio"));
    assert!(has.y >= cursio.bottom() - 0.5, "{cursio:?} {has:?}");
}

#[gpui_kit::test]
fn the_page_has_a_line_for_each_kind_that_the_agent_has_and_none_for_another(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-has-kinds", &[]);
    for (key, kinds) in [("claude", 7), ("opencode", 6), ("codex", 5)] {
        let boxes = pick_open(cx, handle, &view, key);
        assert_eq!(drawn_lines(&boxes), kinds, "{key}: {:?}", names(&boxes));
    }
    // A kind that the card says the agent has none of, or that Cursio does not read of it yet, is no line of what it HAS (no press, no count): a list that is not read must not look like
    // one that is empty. Mended to the new fact (2026-12-01): the page says what it is instead, in a line of its own (`agent-page-none-KIND`, `agent-page-unread-KIND`), which the next test pins.
    let boxes = pick_open(cx, handle, &view, "codex");
    assert!(!boxes.has("agent-page-has-subagents") && !boxes.has("agent-page-has-plugins"), "Cursio does not read these of Codex: {:?}", names(&boxes));
    let boxes = pick_open(cx, handle, &view, "gemini");
    assert!(!boxes.has("agent-page-has-skills"), "Cursio has not read where Gemini CLI keeps its skills, so it has none to name: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn every_kind_is_a_line_for_every_agent_as_its_card_stands_and_a_line_that_is_none_or_not_read_takes_no_press(cx: &mut TestAppContext) {
    use crate::vendors::customize::Cell;
    // Added with the reasons of the first screen (2026-12-01): the page says each of the seven kinds as the card stands for it, so that a kind that is left out is not taken for one that was
    // forgotten. A kind that the card says the agent HAS is the line that presses (`has`), one that it says the agent has none of is `none`, one that is not read yet is `unread`.
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-standings", &[]);
    let heard = Rc::new(RefCell::new(Vec::<(Thing, VendorId)>::new()));
    let log = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::OpenCustomizeFor(kind, vendor) = event {
                log.borrow_mut().push((*kind, *vendor));
            }
        })
    });
    let mut seen_of = std::collections::BTreeMap::new();
    for agent in crate::welcome::Agent::all() {
        let card = agent.spec();
        let boxes = pick_open(cx, handle, &view, card.key);
        let seen = said(cx, &view);
        for kind in Thing::ALL {
            let slug = kind.slug();
            let lines: Vec<&str> = ["has", "none", "unread"].into_iter().filter(|how| boxes.has(&format!("agent-page-{how}-{slug}"))).collect();
            let (want, line) = match card.customize.cell(kind) {
                Cell::Has(_) => ("has", format!("    has {slug}: ")),
                Cell::Not(why) => {
                    let mut letters = why.chars();
                    let reason = letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect::<String>());
                    ("none", format!("    none: {slug} | {reason}\n"))
                }
                Cell::Unknown => match card.customize.unread_reason(kind) {
                    // The card's reason, said under `Not read yet` with a capital, as the reason of `None` is.
                    Some(why) => {
                        let mut letters = why.chars();
                        let reason = letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect::<String>());
                        ("unread", format!("    not read: {slug} | {reason}\n"))
                    }
                    None => ("unread", format!("    not read: {slug}\n")),
                },
            };
            assert_eq!(lines, [want], "{}: {slug} is one line, of the kind its card stands for: {:?}", card.key, names(&boxes));
            assert!(seen.contains(&line), "{}: {slug}: {seen}", card.key);
            *seen_of.entry(want).or_insert(0usize) += 1;
        }
    }
    // The table of the thirteen cards adds up to what it is: ninety-one lines, in the three ways. (The number of each way is the cards' to change: a card that learns a place moves a line from
    // `unread` to `has`, and this pin says only that every kind of every agent is a line of one of the three.)
    assert_eq!(seen_of.values().sum::<usize>(), 13 * 7, "{seen_of:?}");
    // A line that is none or not read takes no press: it is no box that Customize is asked for, and a press on one asks for nothing.
    pick_open(cx, handle, &view, "codex");
    for line in ["agent-page-unread-subagents", "agent-page-unread-plugins"] {
        scrolled_to(cx, handle, &view, line);
        click(cx, handle, line);
    }
    pick_open(cx, handle, &view, "pi");
    scrolled_to(cx, handle, &view, "agent-page-none-subagents");
    click(cx, handle, "agent-page-none-subagents");
    assert!(heard.borrow().is_empty(), "a line that is none or not read presses nothing: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn a_line_not_read_yet_ends_in_the_link_to_the_agents_own_screen_where_its_card_has_a_word_for_the_kind_and_in_none_where_it_has_not(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-unread-manage", &[]);
    let typed = Rc::new(RefCell::new(Vec::<String>::new()));
    let log = typed.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::TypeInNewTab(line) = event {
                log.borrow_mut().push(line.clone());
            }
        })
    });
    // The card is the table: a line that Cursio does not read has the link exactly where the agent's own screen has a word for the kind, for every agent and every kind.
    let mut linked = 0usize;
    for agent in crate::welcome::Agent::all() {
        let card = agent.spec();
        let boxes = pick_open(cx, handle, &view, card.key);
        for kind in Thing::ALL {
            let line = format!("agent-page-unread-{}", kind.slug());
            if !boxes.has(&line) {
                continue;
            }
            let word = card.own_screen.manages(kind).on_screen();
            assert_eq!(boxes.has(&format!("{line}-manage")), word.is_some(), "{}: {line}: {:?}", card.key, names(&boxes));
            linked += usize::from(word.is_some());
        }
    }
    assert!(linked > 0, "the premise: some agent has a kind that Cursio does not read and its own screen manages");
    // The link stands inside its line, at the right of what the line says, and a press on it types the agent's program in a new tab and asks Customize for nothing.
    let boxes = pick_open(cx, handle, &view, "codex");
    let (line, link) = (boxes.at("agent-page-unread-plugins"), boxes.at("agent-page-unread-plugins-manage"));
    assert!(link.x > line.x && link.right() <= line.right() + 0.5, "{link:?} in {line:?}");
    // Beside the link the words `Not read yet` are the line under the title, as the line of the agent's own rules has them; a line with no link has them at the right, where the values are.
    assert!(boxes.has("agent-page-unread-plugins-says") && !boxes.has("agent-page-unread-plugins-value"), "{:?}", names(&boxes));
    assert!(boxes.has("agent-page-unread-subagents-value") && !boxes.has("agent-page-unread-subagents-says"), "{:?}", names(&boxes));
    scrolled_to(cx, handle, &view, "agent-page-unread-plugins-manage");
    click(cx, handle, "agent-page-unread-plugins-manage");
    assert_eq!(*typed.borrow(), [crate::vendors::VendorId::Codex.spec().tui_binary]);
}

#[gpui_kit::test]
fn a_line_with_nothing_in_it_says_what_to_do_never_none_and_a_press_opens_customize_on_that_kind_for_that_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-has-empty", &[]);
    let heard = Rc::new(RefCell::new(Vec::<(Thing, VendorId)>::new()));
    let log = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::OpenCustomizeFor(kind, vendor) = event {
                log.borrow_mut().push((*kind, *vendor));
            }
        })
    });
    let boxes = pick_open(cx, handle, &view, "codex");
    let seen = said(cx, &view);
    // Where the agent has a place for it the line says where to put one (the lines of Codex's page are the five kinds that it has), and nothing is a number that is 0 or the word None.
    assert!(seen.contains("    has skills: - | Add one in ~/.codex/skills\n"), "{seen}");
    assert!(boxes.has("agent-page-has-skills-says") && !boxes.has("agent-page-has-skills-value"), "{:?}", names(&boxes));
    let lines = has_lines(&seen);
    assert_eq!(lines.len(), 5, "{seen}");
    assert!(lines.iter().all(|line| !line.contains("None") && !line.contains(": 0 ")), "{lines:?}");
    // A press on a line asks for Customize on that kind and that agent, empty or not. The page is taken down to the line first, as a hand would: a press lands on the middle of the
    // box that was drawn last, and a line under the fold of the window is not under the hand.
    for line in ["agent-page-has-skills", "agent-page-has-hooks"] {
        scrolled_to(cx, handle, &view, line);
        click(cx, handle, line);
    }
    assert_eq!(*heard.borrow(), [(Thing::Skills, VendorId::Codex), (Thing::Hooks, VendorId::Codex)]);
    // Another agent's page asks for that agent.
    pick_open(cx, handle, &view, "claude");
    scrolled_to(cx, handle, &view, "agent-page-has-rules");
    click(cx, handle, "agent-page-has-rules");
    assert_eq!(heard.borrow().last(), Some(&(Thing::Rules, VendorId::Claude)));
}

#[gpui_kit::test]
fn where_the_card_names_no_place_the_empty_line_says_the_door_that_has_it_and_a_plugin_is_the_agents_own(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-has-doors", &[]);
    pick_open(cx, handle, &view, "claude");
    let seen = said(cx, &view);
    // Claude Code's plugins are installed by the agent itself and its servers are in its own file.
    assert!(seen.contains("    has plugins: - | Install one with Claude Code\n"), "{seen}");
    assert!(seen.contains("    has servers: - | Add one in ~/.claude.json\n"), "{seen}");
}

/// A session of Claude Code in the project of the page, last written to `ago` seconds before now. The folder it was put in is given back.
fn claude_session(home: &Path, id: &str, said: &str, ago: u64) -> std::path::PathBuf {
    let project = home.join("project");
    let text = project.to_string_lossy().into_owned();
    let slug: String = text.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let line = serde_json::json!({"type": "user", "cwd": text, "message": {"role": "user", "content": said}});
    let folder = home.join(".claude").join("projects").join(slug);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{id}.jsonl"));
    std::fs::write(&path, format!("{line}\n")).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
    folder
}

#[gpui_kit::test]
fn the_sessions_block_says_how_many_the_project_has_the_newest_and_where_they_are_kept_and_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-has-sessions", &[]);
    claude_session(&home, "s1", "Fix the loader", 7200);
    let folder = claude_session(&home, "s2", "Write the tests", 90_000);
    read_again(cx, &view, &home);
    let boxes = open_agent_more(cx, handle, &view);
    let seen = said(cx, &view);
    assert!(seen.contains("    sessions: 2 (newest Some(7"), "{seen}");
    assert!(seen.contains(") s ago) | ~/.claude/projects\n"), "{seen}");
    for name in ["agent-page-frame-sessions", "agent-page-sessions", "agent-page-sessions-says", "agent-page-sessions-value", "agent-page-sessions-in"] {
        assert!(boxes.has(name), "{name}: {:?}", names(&boxes));
    }
    // It stands under the lines of what it has, in the same column, and the earlier sessions are no longer a line of how it starts.
    let (has, sessions, starts) = (boxes.at("agent-page-frame-has"), boxes.at("agent-page-frame-sessions"), boxes.at("agent-page-frame-starts"));
    assert!(sessions.y >= has.bottom() - 0.5 && same(sessions.w, has.w) && same(sessions.x, has.x), "{has:?} {sessions:?}");
    assert!(!boxes.has("agent-page-earlier") && starts.bottom() <= has.y + 0.5, "{starts:?} {has:?}");
    // The block only reads: both files are where they were.
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "both sessions are still there");
}

#[gpui_kit::test]
fn a_project_with_no_session_says_none_yet_and_an_agent_that_keeps_none_in_files_has_no_block(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-has-sessions-none", &[]);
    let boxes = pick_open(cx, handle, &view, "claude");
    let seen = said(cx, &view);
    assert!(seen.contains("    sessions: 0 (newest None s ago) | ~/.claude/projects\n"), "{seen}");
    assert!(boxes.has("agent-page-sessions-says") && !boxes.has("agent-page-sessions-value"), "no number is drawn for none: {:?}", names(&boxes));
    // OpenCode's sessions are what it says it has, asked of it: there is no folder to name and no count that is read.
    let boxes = pick_open(cx, handle, &view, "opencode");
    let seen = said(cx, &view);
    assert!(seen.contains("    sessions: none kept in files\n") && !boxes.has("agent-page-frame-sessions"), "{seen} {:?}", names(&boxes));
}
