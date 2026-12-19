//! The first screen over the window says which agents are here by the programs that the config names for them (`[agent_program]`): the card opens with the lines that stand, and a change of the lines,
//! from Settings or from the file (`Shell::apply_config`, which every change of the config goes through), is told to the card that is open, which looks at the Mac again at once; the same lines tell it
//! nothing. The shell is GPUI's test platform over a session that is closed, and the agents are those of the test (`welcome_ui::stand_in_agents`), so nothing of this Mac is asked. These run in the
//! offscreen shape, which has the kit's test context.

use super::*;
use crate::config::{Config, State};
use crate::firstrun::{Probe, Row};
use crate::session::Session;
use crate::theme::Appearance;
use crate::welcome::{Agent, Standing};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, with this config.
fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// Codex as a look at the Mac finds it: here by a file, or not here.
fn codex(here: bool, probe: Probe) -> Row {
    Row { agent: Agent::Codex, here, program: here.then(|| std::path::PathBuf::from("/stand-in/codex")), probe, hooks: if here { Standing::Open } else { Standing::Absent } }
}

/// A config that says where the program of Codex is, or says nothing of it.
fn says(line: Option<&str>) -> Config {
    let mut config = Config::default();
    config.agent_program.extend(line.map(|line| (Agent::Codex.spec().key.to_string(), line.to_string())));
    config
}

fn open_card(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_welcome(window, cx))).expect("the window is open");
}

/// The config is changed, in Settings or in the file, and the shell takes it up.
fn applied(cx: &mut TestAppContext, o: &Opened, config: Config) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.apply_config(config, window, cx))).expect("the window is open");
}

/// What the card says of Codex, as the card's description tells it (`looking` while the Mac is looked at).
fn card_says(cx: &mut TestAppContext, o: &Opened) -> String {
    let text = o.shell.read_with(cx, |shell, cx| shell.welcome.as_ref().expect("the card is open").read(cx).describe());
    let own = format!("{}:", Agent::Codex.title());
    text.lines().find(|line| line.trim_start().starts_with(&own)).map(|line| line.trim().to_string()).expect("the card has a line for Codex")
}

#[gpui_kit::test]
fn the_card_that_is_open_looks_again_at_once_when_a_line_of_a_program_changes_and_not_when_the_lines_are_the_same(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    crate::welcome_ui::stand_in_agents(vec![codex(true, Probe::Pending)]);
    open_card(cx, &o);
    let here = card_says(cx, &o);
    assert!(!here.contains("looking"), "{here}");

    // Settings names a file that is not there, and the Mac says that Codex is not here by it: the card looks at once and then says so.
    crate::welcome_ui::stand_in_agents(vec![codex(false, Probe::NotAsked)]);
    applied(cx, &o, says(Some("/said/codex")));
    assert_eq!(card_says(cx, &o), format!("{}: looking", Agent::Codex.title()), "the change of a line is looked at at once");
    cx.run_until_parked();
    let gone = card_says(cx, &o);
    assert!(gone != here && !gone.contains("looking"), "Codex is not here by the file of its line: {gone} (it was: {here})");

    // The same line again is no change: nothing is looked at.
    applied(cx, &o, says(Some("/said/codex")));
    assert_eq!(card_says(cx, &o), gone, "the same line looks at nothing");

    // The line is changed to another file, which is there: the card follows it and says what it said when Codex was here.
    crate::welcome_ui::stand_in_agents(vec![codex(true, Probe::NotAsked)]);
    applied(cx, &o, says(Some("/other/codex")));
    cx.run_until_parked();
    assert_eq!(card_says(cx, &o), here, "the card follows the line to the file that is there");
}

#[gpui_kit::test]
fn the_card_opens_with_the_lines_that_the_config_has_and_is_told_the_line_that_is_taken_out(cx: &mut TestAppContext) {
    let o = opened(cx, says(Some("/said/codex")));
    crate::welcome_ui::stand_in_agents(vec![codex(false, Probe::NotAsked)]);
    open_card(cx, &o);
    let gone = card_says(cx, &o);
    assert!(!gone.contains("looking"), "{gone}");

    // The line is taken out: the card knew it, so it is a change, and the card looks at once. If it had opened with no lines it would have taken the change for nothing.
    crate::welcome_ui::stand_in_agents(vec![codex(true, Probe::Pending)]);
    applied(cx, &o, says(None));
    assert_eq!(card_says(cx, &o), format!("{}: looking", Agent::Codex.title()), "the card had the line that the config had when it opened");
    cx.run_until_parked();
    let here = card_says(cx, &o);
    assert!(here != gone && !here.contains("looking"), "Codex is here by the file that the Mac has: {here} (it was: {gone})");
}
