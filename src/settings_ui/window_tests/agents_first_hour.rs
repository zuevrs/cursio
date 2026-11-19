//! The Agents page in the first hour of a person with agents (`fix164`): the install card of a row that is not here (`t8`, his word `Install in a
//! terminal`: the card's own line TYPED into a new terminal tab, with Return left to the person, so that the install is seen and not run behind
//! his back) and the one dim line of a row whose version the card knows to be bad (`A3`: `VendorSpec::known_bad`). What a row is told is set on
//! the page by the test as the About tests set theirs: nothing is read from the machine, nothing is run, and a tab that is asked for is only heard.

use super::agent_list::{entries_named, home_of, the_list};
use super::*;
use crate::catalogue::State;

/// The lines of the tabs that the page asks the window for, each with whether it is run.
type Tabs = Rc<RefCell<Vec<(String, bool)>>>;

fn tabs_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Tabs, gpui_kit::Subscription) {
    let lines = Tabs::default();
    let heard = lines.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::StartChat(line) => heard.borrow_mut().push((line.clone(), true)),
            SettingsEvent::TypeInNewTab(line) => heard.borrow_mut().push((line.clone(), false)),
            _ => {}
        })
    });
    (lines, listening)
}

/// The page with these agents in its list, each in the state given, and the ones that are not here listed too.
fn the_page(cx: &mut TestAppContext, name: &str, agents: &[(&str, State)]) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of(name);
    let names: Vec<&str> = agents.iter().map(|(name, _)| *name).collect();
    let list = entries_named(&names).into_iter().zip(agents).map(|(entry, (_, state))| (entry, state.clone())).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), list, &home);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_install_card_types_each_line_of_the_agents_card_into_a_new_tab_with_the_words_install_in_a_terminal_and_never_runs_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "first-hour-install", &[("Claude Code", State::NotFound), ("Codex", State::NotFound), ("dsh", State::NotFound)]);
    let (tabs, _listening) = tabs_asked(cx, &view);
    // The card is shut until the row's Install opens it; dsh's card has no line, so its row has no Install (mended to a deliberate change, 2026-11-19: Grok stood here, and its
    // card has the npm line of its registry entry now). Codex's card has one, on Windows too (it has a
    // native build there: `vendors::windows`, `build228` t1b).
    let boxes = drawn(cx, handle);
    for id in ["claude-code", "codex"] {
        assert!(boxes.has(&format!("catalogue-install-{id}")), "{id}: the row has Install where its card has a line");
        assert!(!boxes.has(&format!("agent-install-terminal-{id}")), "{id}: nothing is typed before the card is open");
    }
    assert!(!boxes.has("catalogue-install-dsh"), "dsh has no line to install it by: no button");

    // Codex has ONE line: its button is named after the agent, and it types the card's line and nothing else.
    click(cx, handle, "catalogue-install-codex");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-install-terminal-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("catalogue-run-codex-1"), "the old name of the button is gone");
    let seen = said(cx, &view);
    assert!(seen.contains("  catalogue install: codex: npm install -g @openai/codex\n"), "{seen}");
    click(cx, handle, "agent-install-terminal-codex");
    assert_eq!(*tabs.borrow(), [("npm install -g @openai/codex".to_string(), false)], "typed in a new tab, and not run");

    // Claude Code has two lines, as its card has, where a Unix shell runs both: the first one's button is named after the agent, the second one's has a 2 after it, and each
    // types its own line, the card's first line first. On Windows the page shows the one line that its shells run (`install_with`: the npm line), and it is the first button.
    click(cx, handle, "catalogue-install-claude-code");
    let boxes = drawn(cx, handle);
    let card = crate::vendors::windows::install_here(crate::vendors::VendorId::Claude.spec());
    assert_eq!(card.len(), if cfg!(windows) { 1 } else { 2 }, "the lines that the card shows on this system");
    let buttons: Vec<String> = (1..=card.len()).map(|at| if at == 1 { "agent-install-terminal-claude-code".to_string() } else { format!("agent-install-terminal-claude-code-{at}") }).collect();
    assert!(buttons.iter().all(|button| boxes.has(button)), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has(&format!("agent-install-terminal-claude-code-{}", card.len() + 1)), "a line that this system does not show has no button");
    tabs.borrow_mut().clear();
    for button in &buttons {
        click(cx, handle, button);
    }
    assert_eq!(
        *tabs.borrow(),
        card.iter().map(|way| (way.line.to_string(), false)).collect::<Vec<_>>(),
        "each line of the card that this system shows, in the card's order, typed and not run"
    );
    assert!(tabs.borrow().iter().all(|(line, run)| !run && !line.ends_with('\n') && !line.contains('\r')), "no Return in a line");
}

#[gpui_kit::test]
fn a_known_bad_version_has_one_dim_line_under_its_row_and_no_other_row_has_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "first-hour-bad", &[("pi", State::Ready), ("Codex", State::Ready)]);
    // Before the page has been told, no row says anything of a version.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("catalogue-bad-pi") && !boxes.has("catalogue-bad-codex"));
    let words = crate::vendors::VendorId::Pi.spec().known_bad[0].words;
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_bad(vec![("pi".to_string(), words)]);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(boxes.has("catalogue-bad-pi") && !boxes.has("catalogue-bad-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(seen.contains(&format!("  bad pi: {words}\n")) && !seen.contains("  bad codex:"), "{seen}");
    // The line is under the row's head, in the room that the name has, and it is inside the card.
    let (name, line) = (boxes.at("catalogue-name-pi"), boxes.at("catalogue-bad-pi"));
    assert!(line.y >= name.bottom() && line.x <= name.x + 0.5, "{name:?} {line:?}");
}
