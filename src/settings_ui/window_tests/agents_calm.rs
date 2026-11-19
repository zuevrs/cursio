//! The calm Agents page (`build6_settings_agents`, the owner's way A): one sentence, one card of one-line rows (the mark with its dot, the
//! name, one of five words, ONE button only where a step is left, a chevron), the panel under the row that is pressed, two quiet lines under
//! the card, and `More` for everything that is not about one agent. Each window has the files of the agents in a home of the test's own and
//! a list that the test says (`catalogue_stand_in`): nothing of this computer's agents is read, written or run.

use super::agent_list::{entries_named, found, home_of, open_again, put_in, scrolled_to, the_list};
use super::agents::NOT_PRESSED;
use super::agents_heard_row::row_is_one_line_or_holds_the_heard_word_under;
use super::rows_keyboard::{keyboard_is, tab_to, tap};
use super::*;
use crate::catalogue::State;
use agents_page::Places;

/// A press on a control whose name is made at run time, as `click` is for one that is written out.
pub(super) fn click_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                drawn(cx, handle);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    press(cx, handle, x, y);
}

/// `More` opened as a script presses `settings-advanced-agents`: the page is taken down to its line first, as a script would scroll (a
/// press on a line that is below the window falls on nothing). Nothing is done when it is open already.
pub(super) fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    if !cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)) {
        scrolled_to(cx, handle, view, "settings-advanced-agents");
        click(cx, handle, "settings-advanced-agents");
    }
    drawn(cx, handle)
}

/// The panel of this row opened by a press on the row, as a script does. Nothing is done when it is open already.
pub(super) fn open_panel(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) -> Drawn {
    if !said(cx, view).contains(&format!("catalogue open: {id}\n")) {
        scrolled_to(cx, handle, view, &format!("catalogue-row-{id}"));
        click_on(cx, handle, &format!("catalogue-row-{id}"));
    }
    drawn(cx, handle)
}

/// A computer in the config, so that the page says where the agents on it are set up.
fn with_a_computer() -> Config {
    Config::parse("[[machine]]\nname = \"DevBox\"\nhost = \"me@devbox\"\n").unwrap()
}

/// The words of the rows (`stand ID: WORD [BUTTON]`), in the order they are drawn.
fn stands(said: &str) -> Vec<&str> {
    said.lines().map(str::trim).filter(|line| line.starts_with("stand ")).collect()
}

/// The controls that a person can press on the page as it is drawn, by the way the design counted them: what is named and is not the
/// window's own (the pages, the search, the close button, and since build104 t3 the head's Back and Forward: the page's count is what it was, so the
/// two are added to the window's names and the numbers 15 and 11 are not loosened), a card or a heading (the cards `agent-list`, `agents-find` and `agents-profiles`),
/// or words (the word of a row, the two quiet sentences, the reason that a check failed). Since build122 the card `Find an agent` is on the page and
/// its one button at rest, `agents-find-open`, is a control the page did not have: the numbers are 16 and 12, each one more, and no other name is added.
/// Since build150 t2 the card `Profiles` is under the list and its one button at rest, `agents-profile-add`, is one more control: 17 and 13.
fn controls_of(boxes: &Drawn) -> Vec<&str> {
    // `agents-profiles-about` is the line under `Profiles` (build170, p2), named for the test that says it is one line: words, not a control.
    // MENDED to the new fact (design51, his A835): the head of every page names its title (`settings-title`) and its one sentence (`settings-lead`): words, as the other names here,
    // and no control. The numbers that the doc above counts are what they were; no control is added.
    const WORDS: [&str; 5] = ["agents-not-installed", "agents-other-computers", "agents-profiles-about", "settings-title", "settings-lead"];
    const WINDOW: [&str; 7] = ["search", "settings-search", "settings-close", "open-config", "settings-body", "settings-back", "settings-forward"];
    // MENDED to the new fact (build195, h4): `catalogue-heard-` is the quiet word `Heard 2m ago` / `Not heard yet` that every row that is here has, inside
    // the row that takes the press: words, as `catalogue-newer-` is. The numbers that the doc above counts are what they were; no control is added.
    // MENDED to the new fact (build242, item 2): `settings-group-` is the name that the list of pages draws over a group (`Personal`, `Work` ...): a word, named for
    // the tests that say it is no row and no control. The numbers that the doc above counts are what they were; no control is added.
    const PREFIXES: [&str; 10] = [
        "page-",
        "settings-group-",
        "settings-card-",
        "settings-header-",
        "settings-row-",
        "catalogue-state-",
        "catalogue-name-",
        "catalogue-newer-",
        "catalogue-heard-",
        "catalogue-why-",
    ];
    boxes
        .0
        .keys()
        .map(String::as_str)
        .filter(|name| *name != "agent-list" && *name != "agents-find" && *name != "agents-profiles" && !WORDS.contains(name) && !WINDOW.contains(name) && !PREFIXES.iter().any(|prefix| name.starts_with(prefix)))
        .collect()
}

/// The five agents of the mixed page: one part way set up (its skill is linked, its hooks are not), one that needs to sign in, three
/// that are ready (omp, and Aider and Crush, which have nothing of Cursio's to be set up), and one more that is not installed and is
/// hidden. Its files are in `home`.
fn mixed(cx: &mut TestAppContext, config: &Config, home: &std::path::Path) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let places = Places::under(home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let skills = places.folders.skills_dir(crate::library::Agent::Claude).unwrap();
    std::fs::create_dir_all(&skills).unwrap();
    crate::library_skills::install(&places.library, crate::library::Agent::Claude, &places.folders, &["cursio".to_string()]);
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    // The three that are ready are set up whole: nothing is left for them.
    for agent in [welcome::Agent::Codex, welcome::Agent::Omp] {
        assert!(agents_page::change(&places, agent, false).is_empty(), "{}", agent.title());
    }
    let agents = entries_named(&["Claude Code", "Codex", "omp", "Aider", "Crush", "Goose"]);
    let states = [State::Ready, State::NeedsSignIn, State::Ready, State::Found, State::Found, State::NotFound];
    the_list(cx, config, agents.into_iter().zip(states).collect(), home)
}

#[gpui_kit::test]
fn each_of_the_five_words_is_on_a_row_with_the_one_button_that_goes_with_it_and_a_row_that_is_ready_has_none(cx: &mut TestAppContext) {
    let home = home_of("five");
    let agents = entries_named(&["Claude Code", "Codex", "Gemini CLI", "OpenCode", "Aider"]);
    // fix125: the check says it in plain words now (it said `initialize`); the row shows the words as they come.
    let why = "it did not answer in 15 s";
    let states = [State::Ready, State::NeedsSignIn, State::NotFound, State::Failed(why.to_string()), State::Found];
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().zip(states).collect(), &home);
    // What is not installed is listed when it is asked for.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    })
    .unwrap();
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    // In the order of the first screen, what is not installed last: each row says one of the five words, and the button that goes with it.
    assert_eq!(
        stands(&seen),
        [
            "stand claude-code: Needs one step [Set up]",
            "stand codex: Needs sign-in [Sign in]",
            "stand opencode: Check failed [Check]",
            "stand aider: Ready [no button]",
            "stand gemini-cli: Not installed [Install\u{2026}]",
        ],
        "{seen}"
    );
    for (name, shown) in [
        ("setup-claude-code", true),
        ("catalogue-signin-codex", true),
        ("catalogue-check-opencode", true),
        ("catalogue-install-gemini-cli", true),
        ("setup-aider", false),
        ("catalogue-signin-aider", false),
        ("catalogue-check-aider", false),
        ("catalogue-install-aider", false),
        ("catalogue-start-aider", false),
    ] {
        assert_eq!(boxes.has(name), shown, "{name}");
    }
    // Never two buttons on a row at rest.
    for id in ["claude-code", "codex", "gemini-cli", "opencode", "aider"] {
        let on_row = ["setup", "catalogue-signin", "catalogue-install", "catalogue-check", "catalogue-start"].iter().filter(|stem| boxes.has(&format!("{stem}-{id}"))).count();
        assert!(on_row <= 1, "{id}: {on_row} buttons on the row at rest");
    }
    // A check that failed says so in the panel of its row, in the words the agent gave: the row has the fifth word and Check again.
    assert!(!boxes.has("catalogue-why-opencode"), "the reason is in the panel, not on the row");
    let boxes = open_panel(cx, handle, &view, "opencode");
    let (row, reason) = (boxes.at("catalogue-row-opencode"), boxes.at("catalogue-why-opencode"));
    assert!(reason.y >= row.bottom() - 1.0 && reason.x >= row.x - 1.0, "the reason is under the row: {row:?} {reason:?}");
    assert!(said(cx, &view).contains(&format!("    why: {why}\n")), "{}", said(cx, &view));
    assert!(boxes.has("catalogue-check-opencode") && !boxes.has("catalogue-start-claude-code"), "Check is the row's one button, and is not said twice");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn needs_sign_in_is_its_own_word_and_a_thread_less_agent_that_needs_it_opens_in_a_tab_to_ask(cx: &mut TestAppContext) {
    let home = home_of("sign");
    let agents = entries_named(&["Codex", "Aider"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::NeedsSignIn)).collect(), &home);
    let seen = said(cx, &view);
    assert!(seen.contains("  stand codex: Needs sign-in [Sign in]\n"), "{seen}");
    // Aider has no Thread: there is nothing to sign in to from here, so the one button opens it in a tab, where it asks.
    let kind = cx.update(|cx| view.read(cx).catalogue.entry("aider").map(|entry| entry.kind));
    let boxes = drawn(cx, handle);
    if kind == Some(crate::catalogue::Kind::TerminalOnly) {
        assert!(seen.contains("  stand aider: Needs sign-in [Open in a tab]\n"), "{seen}");
        assert!(boxes.has("catalogue-start-aider"), "its panel does not say Start again: a name is one control");
    } else {
        assert!(seen.contains("  stand aider: Needs sign-in [Sign in]\n"), "{seen}");
    }
    // The word is the first screen's: not `Needs one step`, which is for a step of Cursio's own.
    assert!(!seen.contains("Needs one step"), "{seen}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_ready_row_has_no_start_thread_and_its_panel_has_start_thread_check_how_it_opens_the_account_and_take_out(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("ready");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    assert!(agents_page::change(&places, welcome::Agent::Claude, false).is_empty());
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    drawn(cx, handle);
    assert!(said(cx, &view).contains("  stand claude-code: Ready [no button]\n"), "{}", said(cx, &view));
    // The page has one line more at its head since build172 (C6), so the row is far enough down for `open_panel` to take the page down to it; the page is
    // taken down first, so that the boxes below are read in the one frame that the panel is compared in.
    let boxes = scrolled_to(cx, handle, &view, "catalogue-row-claude-code");
    let panel = [
        "catalogue-start-claude-code",
        "catalogue-check-claude-code",
        "opens-claude-code-thread",
        "opens-claude-code-terminal",
        "setup-out-claude-code",
        "catalogue-default-claude-code",
    ];
    for name in panel.iter().copied().chain(["setup-claude-code", "catalogue-signin-claude-code"]) {
        assert!(!boxes.has(name), "{name}: a ready row has no button at rest");
    }
    assert!(!boxes.0.keys().any(|name| name.starts_with("account-switch-")), "the account chip is in the panel");
    let before = boxes.at("catalogue-row-codex");
    // A press on the row opens its panel under it, in place: the row under it is moved down, the row itself is not.
    let row = boxes.at("catalogue-row-claude-code");
    let after = open_panel(cx, handle, &view, "claude-code");
    assert!(said(cx, &view).contains("  catalogue open: claude-code\n"), "{}", said(cx, &view));
    for name in panel {
        assert!(after.has(name), "{name} is in the panel");
    }
    assert!(after.0.keys().any(|name| name.starts_with("account-switch-")), "the account chip is in the panel");
    let start = after.at("catalogue-start-claude-code");
    assert!(start.y >= row.bottom() - 1.0 && same(after.at("catalogue-row-claude-code").y, row.y), "the panel is under its row: {row:?} {start:?}");
    assert!(after.at("catalogue-row-codex").y > before.y + 40.0, "the row under it is moved down: {before:?} {:?}", after.at("catalogue-row-codex"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_press_on_a_row_or_its_chevron_opens_its_panel_and_the_next_press_shuts_it_and_another_row_takes_its_place(cx: &mut TestAppContext) {
    let home = home_of("toggle");
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let is_open = |cx: &mut TestAppContext, id: &str| said(cx, &view).contains(&format!("  catalogue open: {id}\n"));
    drawn(cx, handle);
    assert!(!is_open(cx, "claude-code") && !is_open(cx, "codex"));
    // The row opens it, and the row shuts it.
    click(cx, handle, "catalogue-row-claude-code");
    assert!(is_open(cx, "claude-code"));
    click(cx, handle, "catalogue-row-claude-code");
    assert!(!is_open(cx, "claude-code"));
    // So does the chevron at its end, and a press on another row puts the one that was open away.
    click_on(cx, handle, "agent-more-claude-code");
    assert!(is_open(cx, "claude-code"));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("opens-claude-code-thread") && !boxes.has("opens-codex-thread"));
    click_on(cx, handle, "agent-more-codex");
    assert!(is_open(cx, "codex") && !is_open(cx, "claude-code"), "{}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("opens-codex-thread") && !boxes.has("opens-claude-code-thread"));
    click_on(cx, handle, "agent-more-codex");
    assert!(!is_open(cx, "codex"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn take_cursio_out_of_it_is_in_the_panel_of_a_row_that_cursio_is_in_and_only_there(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("takeout");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    // Claude has Cursio in it; Codex has not.
    assert!(agents_page::change(&places, welcome::Agent::Claude, false).is_empty());
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let boxes = open_panel(cx, handle, &view, "claude-code");
    assert!(boxes.has("setup-out-claude-code"));
    let boxes = open_panel(cx, handle, &view, "codex");
    assert!(!boxes.has("setup-out-codex") && !boxes.has("setup-out-claude-code"), "nothing of Cursio's is in Codex to take out");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn dsh_that_is_not_installed_has_a_word_and_no_button(cx: &mut TestAppContext) {
    // Mended to a deliberate change (2026-11-19): Grok stood here beside dsh because its card knew no line and no homepage; it has the npm line of its registry entry and the page
    // `docs.x.ai/build` now (`vendors::grok_tune_tests`), so dsh is the one agent that cannot be got from here.
    let home = home_of("nobutton");
    let agents = entries_named(&["dsh"]);
    for entry in &agents {
        assert!(entry.how_to_install.is_empty() && entry.homepage.is_empty(), "{} has no install line and no homepage in the catalogue", entry.name);
    }
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::NotFound)).collect(), &home);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    })
    .unwrap();
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert_eq!(stands(&seen), ["stand dsh: Not installed [no button]"], "{seen}");
    for id in ["dsh"] {
        assert!(boxes.has(&format!("catalogue-row-{id}")) && boxes.has(&format!("catalogue-state-{id}")), "{id}");
        for stem in ["setup", "catalogue-signin", "catalogue-install", "catalogue-check", "catalogue-start"] {
            assert!(!boxes.has(&format!("{stem}-{id}")), "{stem}-{id}: no button for an agent that cannot be got from here");
        }
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn under_the_card_are_two_quiet_lines_one_for_the_agents_that_are_not_installed_and_one_for_other_computers(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("foot");
    let (_guard, handle, view) = mixed(cx, &Config::default(), &home);
    let boxes = drawn(cx, handle);
    // The hidden agents have a sentence and one button; no computer is named, so the other line is not drawn.
    let (card, line, button) = (boxes.at("agent-list"), boxes.at("agents-not-installed"), boxes.at("catalogue-all"));
    assert!(line.y >= card.bottom() && button.x >= line.x && same(line.middle(), button.middle()), "{card:?} {line:?} {button:?}");
    assert!(!boxes.has("agents-other-computers") && !boxes.has("agents-open-computers"), "no computer, no line about one");
    assert!(said(cx, &view).contains("only what is here"), "{}", said(cx, &view));
    assert!(!said(cx, &view).contains("  stand goose:"), "Goose is not installed: hidden");
    // Show lists them, and the button then says Hide.
    click(cx, handle, "catalogue-all");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("all listed") && said(cx, &view).contains("  stand goose: Not installed"), "{}", said(cx, &view));
    click(cx, handle, "catalogue-all");
    assert!(!said(cx, &view).contains("  stand goose:"), "Hide puts them away again");

    // With a computer in the config, the second line is there, and its button goes to Computers.
    open_again(cx, handle, &view, &with_a_computer());
    put_in(cx, handle, &view, entries_named(&["Claude Code", "Goose"]).into_iter().zip([State::Ready, State::NotFound]).collect(), &home);
    let boxes = drawn(cx, handle);
    let (first, second) = (boxes.at("agents-not-installed"), boxes.at("agents-other-computers"));
    assert!(second.y > first.bottom() - 1.0, "the line about computers is under the other: {first:?} {second:?}");
    assert!(same(second.middle(), boxes.at("agents-open-computers").middle()));
    click(cx, handle, "agents-open-computers");
    assert!(said(cx, &view).contains("page: computers\n"), "{}", said(cx, &view));
    let _ = std::fs::remove_dir_all(&home);
}

/// The two numbers of the design (`design6_settings_calm/work/counts.md`): the mixed page was 66 controls and is 15, the page with
/// everything ready was 65 and is 11. Mended to the NEW fact by build122 (the card `Find an agent` has one button, Open, at rest): 16 and 12, and by
/// build150 t2 (the card `Profiles` has one button, Add, at rest): 17 and 13, and by build172 C6 (the line `Customize` under the page's first line has one
/// button, `agents-customize`): 18 and 14.
#[gpui_kit::test]
fn the_mixed_page_has_eighteen_controls_at_rest_and_the_page_with_everything_ready_fourteen(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("counts");
    {
        let (_guard, handle, view) = mixed(cx, &with_a_computer(), &home);
        let boxes = drawn(cx, handle);
        let controls = controls_of(&boxes);
        // Five rows, five chevrons, the two buttons (Set up, Sign in), Show, Computers, the line of More and, since build122, Open of `Find an agent`, since build150, Add of `Profiles`
        // and, since build172, the button of the line `Customize`.
        let seen = said(cx, &view);
        assert_eq!(controls.len(), 18, "{controls:?}\n{}", seen.lines().filter(|line| line.contains("stand ") || line.contains("agent pi")).collect::<Vec<_>>().join("\n"));
        for name in ["setup-claude-code", "catalogue-signin-codex", "catalogue-all", "agents-open-computers", "settings-advanced-agents", "agents-find-open", "agents-profile-add", "agents-customize"] {
            assert!(controls.contains(&name), "{name}: {controls:?}");
        }
    }
    {
        let (_guard, handle, view) = mixed(cx, &with_a_computer(), &home);
        // Everything ready: the agent that needed a step is set up, the one that needed to sign in has signed in, and Crush is gone.
        let places = Places::under(&home);
        assert!(agents_page::change(&places, welcome::Agent::Claude, false).is_empty());
        let agents = entries_named(&["Claude Code", "Codex", "omp", "Aider", "Goose"]);
        put_in(cx, handle, &view, agents.into_iter().zip([State::Ready, State::Ready, State::Ready, State::Found, State::NotFound]).collect(), &home);
        let boxes = drawn(cx, handle);
        let controls = controls_of(&boxes);
        assert_eq!(controls.len(), 14, "{controls:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// What is behind `More`, by the name each control has: the note, the caps, Undo's checkpoints, the thoughts, the restart, an agent of your
/// own, the programs that are followed and the ones the palette starts.
const IN_MORE: [&str; 14] = [
    "tell-agents",
    "agents-may-start",
    "agent-levels-up",
    "agent-each-up",
    "agents-may-focus",
    "keep-checkpoints",
    "settings-show-thoughts",
    "resume-agents",
    "catalogue-add",
    "program-field",
    "add-program",
    "agent-name",
    "agent-command",
    "add-agent",
];

#[gpui_kit::test]
fn more_is_shut_at_rest_holds_everything_that_is_not_about_one_agent_and_shuts_again(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("more");
    let (_guard, handle, view) = mixed(cx, &Config::default(), &home);
    let boxes = drawn(cx, handle);
    // One line, named for the scripts `settings-advanced-agents` (the fold's probe was this before the page was calmed, and still is).
    let line = boxes.at("settings-advanced-agents");
    assert!(line.y > boxes.at("catalogue-all").y, "More is at the end of the page: {line:?}");
    assert!(!said(cx, &view).contains("advanced open"), "{}", said(cx, &view));
    for name in IN_MORE {
        assert!(!boxes.has(name), "{name} is behind More");
    }
    let boxes = open_more(cx, handle, &view);
    assert!(said(cx, &view).contains("  advanced open: agents\n"), "{}", said(cx, &view));
    for name in IN_MORE {
        assert!(boxes.has(name), "{name} is in More: {:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(boxes.at(name).y > boxes.at("settings-advanced-agents").y, "{name} is under the line of More");
    }
    // A second press shuts it.
    click(cx, handle, "settings-advanced-agents");
    let boxes = drawn(cx, handle);
    for name in IN_MORE {
        assert!(!boxes.has(name), "{name} is behind More again");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// His A1013d (`pack_cards_text_walls_1119`): the words under `When I switch agent, carry` were a wall that said again the three choices that stand beside them (Everything, Summary, Plan) and the title:
/// FIVE lines in this platform's column of 280 points, which holds about 38 characters where the app's holds about 52 (every character is 0.6 of its size wide here, 7.2 points at 12, about 1.4 times the app's
/// face), so three or four in the app. They are two lines of the app at most, which is three here, and keep the two facts the choices do not say.
#[gpui_kit::test]
fn the_words_under_the_carry_row_are_two_lines_at_most(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let boxes = open_more(cx, handle, &view);
    let words = boxes.at("settings-words-switch-carries");
    assert!(words.h <= 3.0 * DETAIL_LINE + 1.0, "the words are {} lines of {DETAIL_LINE} points, three at most here (two in the app): {words:?}", (words.h / DETAIL_LINE).round());
}

/// Each row that moved behind `More`, by what a person types and the title it is listed under.
const SEARCHED: [(&str, &str, &str); 11] = [
    ("note at the start", "Note at the start of a session", "tell-agents"),
    ("subagents", "Agents may start agents", "agents-may-start"),
    ("levels", "Levels down", "agent-levels-up"),
    ("at once", "Agents each", "agent-each-up"),
    ("bring a tab", "Let agents bring a tab to the front", "agents-may-focus"),
    ("checkpoint", "Keep a checkpoint at each turn", "keep-checkpoints"),
    ("thinking", "Show thinking", "settings-show-thoughts"),
    ("carry on", "Carry on agents after a restart", "resume-agents"),
    ("own agent", "Add a Thread agent", "catalogue-add"),
    ("programs agents follow", "Programs to follow", "program-field"),
    ("palette", "Agents in the palette", "agent-command"),
];

#[gpui_kit::test]
fn a_search_finds_each_row_behind_more_and_opens_the_fold_on_the_hit(cx: &mut TestAppContext) {
    for (typed, title, probe) in SEARCHED {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let rows = found(cx, handle, &view, typed);
        let wanted = format!("agents/{title}");
        let at = rows.iter().position(|row| *row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("page: agents\n") && said(cx, &view).contains("  advanced open: agents\n"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has(probe), "{typed:?}: {probe} is drawn after the hit opened More");
    }
}

#[gpui_kit::test]
fn more_is_open_when_the_page_is_opened_with_an_agent_of_your_own_or_a_program_set(cx: &mut TestAppContext) {
    // What a person set is never behind a line they have to find (`advanced_set`).
    for config in [Config::parse("agent_programs = [\"aider\"]\n").unwrap(), Config::parse("[[agents]]\nname = \"mine\"\ncommand = \"mine --acp\"\n").unwrap()] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("  advanced open: agents\n"), "{}", said(cx, &view));
        assert!(boxes.has("program-field") && boxes.has("catalogue-add"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_door_that_adds_an_agent_and_the_door_that_teaches_agents_open_more(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    // The palette's Add A Thread Agent: the form is in More, so More is open and the form is there.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_chat_agents(window, cx))).unwrap();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("  advanced open: agents\n") && said(cx, &view).contains("catalogue form:"), "{}", said(cx, &view));
    assert!(boxes.has("catalogue-add-name"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // A start that an agent was refused points at the caps, which are in More too.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Rail, window, cx))).unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.expanded_advanced.clear())).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_teach(window, cx))).unwrap();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("page: agents\n") && boxes.has("agents-may-start"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn every_control_of_the_calm_page_is_a_hit_high_or_named_as_not_pressed(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("hit");
    let (_guard, handle, view) = mixed(cx, &with_a_computer(), &home);
    // The page as full as it gets: the hidden agents listed, a panel open (Claude's: every button of a row), More open.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    })
    .unwrap();
    open_panel(cx, handle, &view, "claude-code");
    open_more(cx, handle, &view);
    let boxes = drawn(cx, handle);
    let named: usize = controls_of(&boxes).len();
    assert!(named > 30, "the page is drawn whole before it is measured: {named}");
    let misses = crate::controls::under_hit(NOT_PRESSED);
    assert!(misses.is_empty(), "controls of the calm Agents page that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn at_560_wide_every_row_is_whole_with_its_word_its_button_and_its_chevron_inside_the_window(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("narrow");
    let (_guard, handle, view) = mixed(cx, &with_a_computer(), &home);
    let boxes = super::welcome_settings::narrow(cx, handle, 560.0, 900.0);
    let body = boxes.at("settings-body");
    assert!(body.right() <= 560.0 + 1.0, "the page is inside the window: {body:?}");
    for (id, button) in [("claude-code", Some("setup-claude-code")), ("codex", Some("catalogue-signin-codex")), ("omp", None), ("aider", None), ("crush", None)] {
        let (row, word, chevron) = (boxes.at(&format!("catalogue-row-{id}")), boxes.at(&format!("catalogue-state-{id}")), boxes.at(&format!("agent-more-{id}")));
        // One line: not wrapped into two, and not taller than a row of the list. MENDED to the new fact (build195, h4): where the heard word that ends the
        // name's line has no room beside the name (the longer words of how a row stands, with its button, at 560 points), it is under the name and the row
        // holds that line too: two lines, and no more.
        row_is_one_line_or_holds_the_heard_word_under("at 560 points", &boxes, id, 44.0, 4.0);
        assert!(row.x >= body.x - 1.0 && chevron.right() <= body.right() + 1.0, "{id}: inside the page: {row:?} {chevron:?} {body:?}");
        assert!(word.x >= row.x && word.right() <= row.right() + 1.0, "{id}: the word is inside the row's own box: {row:?} {word:?}");
        assert!(chevron.x >= row.right() - 1.0 && same(chevron.middle(), row.middle()), "{id}: the chevron ends the line: {row:?} {chevron:?}");
        if let Some(name) = button {
            let button = boxes.at(name);
            assert!(button.x >= row.right() - 1.0 && button.right() <= chevron.x + 1.0 && same(button.middle(), row.middle()), "{id}: {row:?} {button:?} {chevron:?}");
        }
    }
    // The two quiet lines wrap, and their buttons stay inside the page.
    for (line, button) in [("agents-not-installed", "catalogue-all"), ("agents-other-computers", "agents-open-computers")] {
        let (line, button) = (boxes.at(line), boxes.at(button));
        assert!(line.right() <= button.x + 1.0 && button.right() <= body.right() + 1.0, "{line:?} {button:?} {body:?}");
    }
    // The panel of a row is whole too: its buttons wrap inside the page.
    let boxes = open_panel(cx, handle, &view, "claude-code");
    let names: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("catalogue-start-") || name.starts_with("catalogue-check-") || name.starts_with("setup-out-") || name.starts_with("account-switch-")).collect();
    assert!(names.len() >= 3, "{names:?}");
    for name in names {
        let at = boxes.at(name);
        assert!(at.x >= body.x - 1.0 && at.right() <= body.right() + 1.0, "{name} is inside the page: {at:?} {body:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// The stops that Tab comes to, one press after the other, as far as `most` presses or until it is round again.
fn stops_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, most: usize) -> Vec<(String, bool)> {
    let mut stops = Vec::new();
    for _ in 0..most {
        tap(cx, handle, "tab");
        let now = keyboard_is(cx, view);
        if stops.len() > 3 && now.0 == "search" {
            break;
        }
        stops.push(now);
    }
    stops
}

#[gpui_kit::test]
fn tab_comes_to_each_rows_button_and_chevron_and_enter_and_space_open_and_shut_the_panel_and_escape_puts_it_away(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("keys");
    // omp is set up whole, so that nothing is left for it: no button on its row.
    assert!(agents_page::change(&Places::under(&home), welcome::Agent::Omp, false).is_empty());
    let agents = entries_named(&["Claude Code", "Codex", "omp"]);
    let states = [State::Ready, State::NeedsSignIn, State::Ready];
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().zip(states).collect(), &home);
    let closes = Rc::new(RefCell::new(0usize));
    let heard = closes.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    drawn(cx, handle);
    let stops = stops_of(cx, handle, &view, 60);
    let at = |name: &str| stops.iter().position(|(stop, _)| stop == name).unwrap_or_else(|| panic!("Tab never came to {name}: {stops:?}"));
    let chevrons = ["claude-code", "codex", "omp"].map(|id| at(&format!("agent-more-{id}")));
    // Each chevron is a stop with the ring. The row's button is a stop of its own just before it: Set up before the first chevron, Sign in
    // between the first two; omp is ready and has none, so its chevron comes right after the one before it.
    for id in ["claude-code", "codex", "omp"] {
        assert!(stops.iter().any(|(stop, ring)| *stop == format!("agent-more-{id}") && *ring), "the ring is drawn on the chevron of {id}: {stops:?}");
    }
    assert_eq!(stops[chevrons[0] - 1].0, "other", "Set up is a stop just before its row's chevron: {stops:?}");
    assert_eq!(chevrons[1] - chevrons[0], 2, "Sign in is a stop between the chevrons of the first two rows: {stops:?}");
    assert_eq!(chevrons[2] - chevrons[1], 1, "a ready row has no button, its chevron is the next stop: {stops:?}");

    // Enter on a chevron opens the panel and Space puts it away; the keyboard stays on the chevron.
    assert!(tab_to(cx, handle, &view, "agent-more-claude-code", 60), "Tab comes to the chevron of the first row");
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("  catalogue open: claude-code\n"), "Enter opens the panel: {}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view), ("agent-more-claude-code".to_string(), true));
    tap(cx, handle, "space");
    assert!(!said(cx, &view).contains("catalogue open"), "Space puts it away: {}", said(cx, &view));
    assert_eq!(keyboard_is(cx, &view), ("agent-more-claude-code".to_string(), true));
    // Escape puts the panel away, and the settings stay; with no panel open, Escape is for the settings as it was.
    tap(cx, handle, "enter");
    assert!(said(cx, &view).contains("  catalogue open: claude-code\n"));
    tap(cx, handle, "escape");
    assert!(!said(cx, &view).contains("catalogue open"), "Escape puts the open panel away: {}", said(cx, &view));
    assert_eq!(*closes.borrow(), 0, "and does not close the settings");
    assert_eq!(keyboard_is(cx, &view), ("agent-more-claude-code".to_string(), true), "the keyboard stays where it was");
    tap(cx, handle, "escape");
    assert_eq!(*closes.borrow(), 1, "with nothing open, Escape closes the settings");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn add_an_agent_in_the_threads_list_takes_the_page_to_every_agent_with_the_ones_that_are_not_installed_and_the_button_that_gets_each(cx: &mut TestAppContext) {
    // `build162_agent_list_plain` item 3 (the owner's A610): the Thread's list of agents has only the agents that are here, and its last line, `Add an agent…`, goes
    // to the place where the whole catalogue lives, this page. The door lists every agent Cursio knows (`catalogue.all`, the page's own `Show`), each that is not
    // installed with its Install button: nothing is installed or run by the door.
    let home = home_of("add-an-agent");
    let agents = entries_named(&["Claude Code", "Gemini CLI"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().zip([State::Ready, State::NotFound]).collect(), &home);
    assert!(!drawn(cx, handle).has("catalogue-install-gemini-cli"), "the page at rest hides the agents that are not installed");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_agent_catalogue(window, cx))).unwrap();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("catalogue-install-gemini-cli"), "the door lists the agent that is not installed, with the button that gets it");
    assert!(cx.update(|cx| view.read(cx).catalogue.all), "every agent that Cursio knows is listed, as the page's own Show lists them");
    let _ = std::fs::remove_dir_all(&home);
}
