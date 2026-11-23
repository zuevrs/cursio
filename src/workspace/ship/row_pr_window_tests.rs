//! The pull request on the row of a tab in the vertical list, in windows of GPUI's test platform: a tab whose branch has one says its number and what its
//! checks come to after its name, from what the window heard of that branch (`ship::branch`); the folders of the tabs that are not in front are asked for it
//! on the slow clock, only while the tabs are in the sidebar, and a tab on the usual branch is not asked at all. A stand-in `gh` serves the pull request; the
//! real one is never run and GitHub is never reached.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::config::TabsLayout;
#[cfg(unix)]
use crate::facts::{Checks as Marks, PrFact, PrState as Standing};

#[cfg(unix)]
const OTHER: PaneId = 63;
#[cfg(unix)]
const THIRD: PaneId = 64;

/// A tab behind the first that holds a Thread in `folder`, with the name it is given.
#[cfg(unix)]
fn add_tab(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, name: &str, folder: &Path) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            tab_of(ws, &[pane], name, window, cx);
        })
    })
    .expect("the window is open");
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&pane].terminal.clone();
        let cwd = folder.to_path_buf();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&conversation(pane, &cwd), cx);
            terminal.cwd = Some(cwd);
        });
    });
    cx.run_until_parked();
}

/// The tabs are in the sidebar, or along the top.
#[cfg(unix)]
fn tabs_in(cx: &mut TestAppContext, scene: &Scene, layout: TabsLayout) {
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            ws.config.tabs = layout;
            cx.notify();
        })
    });
}

/// What the row of the tab at `place` says of its pull request.
#[cfg(unix)]
fn said_by_row(cx: &mut TestAppContext, scene: &Scene, place: usize) -> Option<PrFact> {
    cx.update(|cx| scene.workspace.read(cx).sidebar_rows(cx).iter().find(|row| row.place == place).and_then(|row| row.facts.pr))
}

/// The folders the window has asked about, by name of the project.
#[cfg(unix)]
fn asked(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    let mut names: Vec<String> = cx.update(|cx| {
        scene.workspace.read(cx).files.card.ship.folders.keys().map(|root| root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()).collect()
    });
    names.sort();
    names
}

#[cfg(unix)]
fn both_heard(ws: &Workspace) -> bool {
    ws.files.card.ship.folders.len() == 2 && ws.files.card.ship.folders.values().all(|folder| matches!(&folder.pr, Some(Ok(Some(_)))))
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_row_of_a_tab_whose_branch_has_a_pull_request_says_its_number_and_its_checks_after_the_name_and_a_tab_behind_the_first_is_asked_for_it(cx: &mut TestAppContext) {
    let (gh, front, back) = (StandIn::new("row-pr"), project("row-pr-front", false), project("row-pr-back", false));
    gh.view(&view_of(7, "feature", "MERGEABLE", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &front, &[PANE], true);
    add_tab(cx, &scene, OTHER, "other", &back);
    tabs_in(cx, &scene, TabsLayout::Vertical);
    until(cx, &scene, "the folder of the tab behind was never asked", both_heard);
    let said = PrFact { number: 7, state: Standing::Open, checks: Marks::Passing };
    assert_eq!(said_by_row(cx, &scene, 0), Some(said), "the tab in front has it");
    assert_eq!(said_by_row(cx, &scene, 1), Some(said), "and the tab behind, which nobody has looked at, has it as well");
    let found = show(cx, &scene, "side-", "side-pr-1");
    assert!(found.contains_key("side-pr-0"), "{:?}", found.keys().collect::<Vec<_>>());
    // After the name of its tab, on the line of the name, and inside its row.
    let (chip, name) = (found["side-pr-1"], found["side-title-name-1"]);
    assert!(chip[0] >= name[0] + name[2] - 0.5, "the chip is after the name: {chip:?} {name:?}");
    assert!(((chip[1] + chip[3] / 2.0) - (name[1] + name[3] / 2.0)).abs() < 6.0, "on the line of the name: {chip:?} {name:?}");
    assert_eq!(gh.looks(), 2, "one ask of GitHub for each folder and no more: {:?}", gh.calls());
    let _ = (fs::remove_dir_all(&front), fs::remove_dir_all(&back));
}

#[cfg(unix)]
#[gpui_kit::test]
fn what_the_checks_come_to_is_the_mark_after_the_number_and_a_merged_or_a_draft_pull_request_says_so_and_the_checks_of_a_finished_one_are_not_said(cx: &mut TestAppContext) {
    let (gh, front, back) = (StandIn::new("row-pr-marks"), project("row-pr-marks-front", false), project("row-pr-marks-back", false));
    let scene = scene(cx, (1280.0, 800.0), &front, &[PANE], false);
    add_tab(cx, &scene, OTHER, "other", &back);
    tabs_in(cx, &scene, TabsLayout::Vertical);
    until(cx, &scene, "the folder of the tab behind was never found", |ws| ws.branch_folder_of(OTHER).is_some());
    let two = cx.update(|cx| scene.workspace.read(cx).branch_folder_of(OTHER)).expect("the folder of the tab behind is found");
    let hear = |cx: &mut TestAppContext, root: &Path, found: Pr| {
        cx.update(|cx| {
            scene.workspace.update(cx, |ws, cx| {
                let mut folder = Folder::new(Some("feature".to_string()));
                folder.pr = Some(Ok(Some(found)));
                folder.at = Some(Instant::now());
                ws.files.card.ship.folders.insert(root.to_path_buf(), folder);
                cx.notify();
            })
        });
    };
    let failing = pr(7, "feature", vec![check("build", CheckState::Failed), check("test", CheckState::Passed)]);
    let running = pr(7, "feature", vec![check("build", CheckState::Pending)]);
    let bare = pr(7, "feature", Vec::new());
    let merged = Pr { state: PrState::Merged, ..pr(7, "feature", green()) };
    let draft = Pr { draft: true, ..pr(7, "feature", green()) };
    let closed = Pr { state: PrState::Closed, ..pr(7, "feature", green()) };
    for (found, state, marks) in [
        (failing, Standing::Open, Marks::Failing),
        (running, Standing::Open, Marks::Pending),
        (bare, Standing::Open, Marks::Absent),
        (merged, Standing::Merged, Marks::Absent),
        (draft, Standing::Draft, Marks::Passing),
        (closed, Standing::Closed, Marks::Absent),
    ] {
        hear(cx, &two, found);
        assert_eq!(said_by_row(cx, &scene, 1), Some(PrFact { number: 7, state, checks: marks }), "{state:?} {marks:?}");
    }
    // A branch that has no pull request says nothing, and so does one that GitHub could not be asked about.
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let folder = ws.files.card.ship.folders.get_mut(&two).unwrap();
            folder.pr = Some(Ok(None));
        })
    });
    assert_eq!(said_by_row(cx, &scene, 1), None, "no pull request, no mark");
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let folder = ws.files.card.ship.folders.get_mut(&two).unwrap();
            folder.pr = Some(Err(gitops::Error::GhNotSignedIn));
        })
    });
    assert_eq!(said_by_row(cx, &scene, 1), None, "a failure of GitHub is no pull request");
    // What was heard of another branch is not this branch's, and what was heard long ago does not say what the checks come to now.
    hear(cx, &two, pr(7, "feature", green()));
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let folder = ws.files.card.ship.folders.get_mut(&two).unwrap();
            folder.branch = Some("another".to_string());
        })
    });
    assert_eq!(said_by_row(cx, &scene, 1), None, "the folder was asked about another branch");
    hear(cx, &two, pr(7, "feature", green()));
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let folder = ws.files.card.ship.folders.get_mut(&two).unwrap();
            folder.at = Instant::now().checked_sub(gitops::watcher::LONGEST + std::time::Duration::from_secs(60));
        })
    });
    assert_eq!(said_by_row(cx, &scene, 1), None, "a reading older than the longest wait is not told");
    let _ = (gh, fs::remove_dir_all(&front), fs::remove_dir_all(&back));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_tabs_behind_are_asked_only_while_the_tabs_are_in_the_sidebar_and_a_tab_on_the_usual_branch_is_not_asked_at_all(cx: &mut TestAppContext) {
    let (gh, front, back, usual) = (StandIn::new("row-pr-asks"), project("row-pr-asks-front", false), project("row-pr-asks-back", false), project("row-pr-asks-usual", false));
    git(&usual, &["switch", "-q", "main"]);
    gh.view(&view_of(7, "feature", "MERGEABLE", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &front, &[PANE], true);
    add_tab(cx, &scene, OTHER, "other", &back);
    add_tab(cx, &scene, THIRD, "usual", &usual);
    // Along the top there is no row to say it on: only the tab in front is asked, as it always was.
    tabs_in(cx, &scene, TabsLayout::Horizontal);
    until(cx, &scene, "the tab in front was never asked", |ws| ws.files.card.ship.folders.values().any(|folder| matches!(&folder.pr, Some(Ok(Some(_))))));
    for _ in 0..4 {
        frame(cx, &scene);
    }
    assert_eq!(asked(cx, &scene), [format!("cursio-branch-view-row-pr-asks-front-{}", std::process::id())], "{:?}", gh.calls());
    assert_eq!(gh.looks(), 1, "{:?}", gh.calls());
    // In the sidebar the tab behind is asked too, and the one that is on `main` is not: the usual branch has no pull request of its own to say.
    tabs_in(cx, &scene, TabsLayout::Vertical);
    until(cx, &scene, "the tab behind was never asked", |ws| ws.files.card.ship.folders.len() == 2);
    for _ in 0..4 {
        frame(cx, &scene);
    }
    let names = asked(cx, &scene);
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(!names.iter().any(|name| name.contains("usual")), "{names:?}");
    assert_eq!(gh.looks(), 2, "{:?}", gh.calls());
    let _ = (fs::remove_dir_all(&front), fs::remove_dir_all(&back), fs::remove_dir_all(&usual));
}

#[test]
fn the_line_under_a_name_never_says_the_pull_request_because_the_row_says_it_after_the_name() {
    use crate::config::Config;
    let named = Config::parse("tab_facts = [\"branch\", \"pr\", \"last\"]").expect("a list of facts");
    assert!(named.tab_facts.pr, "the file's own word is kept: the card and the captions of the overview read it");
    let listed = named.list_facts();
    assert!(!listed.pr && listed.branch && listed.last, "{listed:?}");
    assert_eq!(Config::parse("").expect("an empty file").list_facts(), crate::facts::Shown::none());
}
