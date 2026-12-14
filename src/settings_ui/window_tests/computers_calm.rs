//! The Computers page reads at a glance (the owner's point 10). A computer is one row of one line, its state is one word, a computer
//! that is not ready says why in one sentence under its line with one action, and what else there is to say (the meters, the menu,
//! what ssh said) sits behind a press on the line. These tests keep that promise: each names it. The Automations page is
//! `automations_calm.rs`, and that an answer moves nothing under it is in `computers.rs`.

use super::*;
use crate::settings_ui::computers::Mend;

/// A line of a list: the 44 points of a row (37 when the density is compact), and room for the rounding of a half point.
const LINE: f32 = 48.0;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// What a computer that is refused says, as the window gets it (`remote::explain`: what the far end said, and what to do about it).
fn refused(said: &str, host: &str) -> Standing {
    Standing::Failed(remote::explain(said, host))
}

/// The three computers of the owner's scene: one that is ready, one that is refused (no key), one that does not answer.
fn three_computers() -> Config {
    Config { machines: vec![machine("studio", "me@studio"), machine("denied", "me@denied"), machine("away", "me@away")], ..Config::default() }
}

fn stand(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, standings: Vec<(&str, Standing)>) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for (name, standing) in standings {
                if matches!(standing, Standing::Reached(_)) {
                    view.builds.insert(name.to_string(), remote::Build::Same);
                }
                view.standing.insert(name.to_string(), standing);
            }
            cx.notify();
        });
    })
    .expect("the window is open");
}

/// The page, drawn after the card has risen (it rises for 120 ms when a page opens: a row measured in the middle of it is off by a point).
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    drawn(cx, handle)
}

/// "A computer is one row of one line": its name, and where there is something to say of it a dot and one state word at the right (a computer that is ready says neither). What a ready
/// computer says of itself (the meters, its build) is behind a press on the line, and a ready one has no sentence under its line.
#[gpui_kit::test]
fn a_computer_is_one_row_of_one_line_with_one_word_for_its_state(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &three_computers());
    stand(
        cx,
        handle,
        &view,
        vec![
            ("studio", Standing::Reached(None)),
            ("denied", refused("me@denied: Permission denied (publickey).", "me@denied")),
            ("away", refused("ssh: connect to host away port 22: Operation timed out", "me@away")),
        ],
    );
    let boxes = settled(cx, handle);
    let words: Vec<String> = cx.update(|cx| {
        ["studio", "denied", "away"].map(|name| view.read(cx).standing_of(name).map(|(word, _, _)| word).unwrap_or_default()).to_vec()
    });
    assert_eq!(words, ["Ready", "Needs a login", "Offline"], "one state word for each");
    for (ix, word) in words.iter().enumerate() {
        let row = boxes.at(&format!("machine-row-{ix}"));
        assert!(row.h <= LINE, "computer {ix} is one line, and its row is {} points high", row.h);
        // MENDED to his decision (A1152g, «как у Rex: точка только когда нужно внимание или нет связи»): the word of a computer that is ready, like its dot, is no longer drawn on its line
        // (it is told in `describe` below, as it was); the word of every other state stands at the right of the line as it did, and this Mac's line has none either.
        if word == "Ready" {
            assert!(!boxes.has(&format!("machine-state-{ix}")), "a computer that is ready says nothing on its line");
            continue;
        }
        let state = boxes.at(&format!("machine-state-{ix}"));
        assert!(state.y >= row.y - 1.0 && state.bottom() <= row.bottom() + 1.0, "the word {word:?} is on the line {row:?}: {state:?}");
        assert!(state.h <= 20.0, "the word {word:?} is one line of words, not {} points high", state.h);
        assert!(word.split_whitespace().count() <= 3, "{word:?} is a word or two, not a sentence");
        assert!(state.x > row.x + row.w / 2.0, "the word stands at the right of the line, after the name: {state:?} {row:?}");
    }
    // A ready computer has nothing under its line: no strip, no meters, no buttons; the next row follows at once.
    for under in ["machine-told-0", "computer-meters-studio", "open-machine-0", "more-machine-0", "forget-machine-0"] {
        assert!(!boxes.has(under), "{under} is not under the line of a computer that is ready and shut");
    }
    let step = boxes.at("machine-row-1").y - boxes.at("machine-row-0").y;
    assert!(step <= LINE + 2.0, "the next computer is under the ready one with no more than its own line between: {step}");
    assert!(boxes.has("machine-row-this-mac") && !boxes.has("machine-state-this-mac"), "this Mac has its line and no word on it: it is always ready");
    // The words that said all this (the sentences, the notes, the build line) were moved, not dropped: the same ones are in `describe`.
    let told = said(cx, &view);
    assert!(told.contains("computer lines: studio: Ready;"), "{told}");
}

/// "A computer that is not ready says why in one sentence with one action": under its line, in the words of `remote::row_state`, with the
/// one button that mends it beside the sentence; what ssh said as it came is behind Details, and the advice is under the press on the line.
#[gpui_kit::test]
fn a_computer_that_is_not_ready_says_why_in_one_sentence_with_one_action(cx: &mut TestAppContext) {
    let cases: [(&str, &str, &str); 6] = [
        // (what ssh said, the host, the probe of the one action)
        // A key that changed and another build there are not mended by a second try (P3-2): the shut line points to the advice under it. A login that only a person can
        // make (a password, a passphrase, a yes to a host's key that was never trusted) is not mended by a second try either: Cursio's ssh never asks, so the strip
        // offers a terminal where it can, and Try again is under the line.
        ("me@h0: Permission denied (publickey).", "me@h0", "setup-machine"),
        ("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", "me@h1", "howto-machine"),
        ("Host key verification failed.", "me@h2", "setup-machine"),
        ("sh: 1: exec: cursio: not found", "me@h3", "install-machine"),
        ("ssh: connect to host h4 port 22: Operation timed out", "me@h4", "try-machine"),
        ("handshake: the session server speaks version 9", "me@h5", "howto-machine"),
    ];
    let config = Config { machines: cases.iter().enumerate().map(|(ix, (_, host, ..))| machine(&format!("h{ix}"), host)).collect(), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    stand(cx, handle, &view, cases.iter().enumerate().map(|(ix, (said, host, ..))| (["h0", "h1", "h2", "h3", "h4", "h5"][ix], refused(said, host))).collect());
    let boxes = settled(cx, handle);
    for (ix, (said, host, action)) in cases.iter().enumerate() {
        let told = boxes.at(&format!("machine-told-{ix}"));
        assert!(told.h <= 34.5, "computer {ix}: the sentence is a line or two, and is {} points high", told.h);
        // The words are those of `row_state`: moved from the line they stood on, not written again.
        let (_, line, how) = remote::row_state(remote::needs_of(said), false, true, host);
        let machine = &config.machines[ix];
        let (sentence, mend, details, how_text) = cx.update(|cx| {
            let told = view.read(cx).computer_told(machine).expect("a computer that was refused says why");
            (told.sentence, told.mend, told.details, told.how)
        });
        assert_eq!(Some(sentence), line, "computer {ix}: the sentence is the one `row_state` gives");
        assert_eq!(how_text, how, "computer {ix}: the advice is the one `row_state` gives");
        // What ssh said is kept as it came, but for its own `ssh: ` in front of a line, which `remote::explain` takes off (fix129, c6): no sentence
        // that the person reads begins with the name of the program.
        let first = said.lines().next().unwrap().trim_start_matches("ssh: ");
        assert!(details.is_some_and(|raw| raw.contains(first)), "computer {ix}: what ssh said, as it came, is kept for Details");
        // One action, the one that mends it, beside the sentence and not on the line.
        let actions: Vec<&str> = ["try-machine", "setup-machine", "install-machine", "behind-machine", "machine-wake", "howto-machine"]
            .into_iter()
            .filter(|probe| boxes.has(&format!("{probe}-{ix}")) || (*probe == "machine-wake" && boxes.has("machine-wake")))
            .collect();
        assert_eq!(actions, [*action], "computer {ix}: one action, {action}");
        assert!(
            matches!(
                (action, &mend),
                (&"install-machine", Some(Mend::Install))
                    | (&"try-machine", Some(Mend::TryAgain))
                    | (&"howto-machine", Some(Mend::SeeHow))
                    | (&"setup-machine", Some(Mend::SetUp(_)))
            ),
            "computer {ix}"
        );
        let button = boxes.at(&format!("{action}-{ix}"));
        assert!(button.x >= told.right() - 0.5 && button.y >= boxes.at(&format!("machine-row-{ix}")).bottom() - 1.0, "computer {ix}: the button is beside the sentence, under the line");
        // The raw text and the advice are behind the press on the line, and the raw text behind a second one, Details.
        assert!(!boxes.has(&format!("machine-how-{ix}")) && !boxes.has(&format!("details-machine-{ix}")) && !boxes.has(&format!("machine-raw-{ix}")), "computer {ix}: shut");
    }
    click(cx, handle, "machine-row-0");
    let open = drawn(cx, handle);
    assert!(open.has("machine-how-0") && open.has("details-machine-0") && !open.has("machine-raw-0"), "the advice and Details are under the line: {:?}", open.0.keys().collect::<Vec<_>>());
    assert!(open.at("setup-machine-0").bottom() <= open.at("machine-how-0").y + 1.0, "Set up in a Terminal tab is the one in the strip, over the advice");
    assert!(open.at("try-machine-0").y >= open.at("machine-how-0").bottom() - 1.0, "and Try again, for after the terminal, is under the advice, not a second one over it");
    click(cx, handle, "details-machine-0");
    let raw = drawn(cx, handle);
    assert!(raw.has("machine-raw-0"), "what ssh said is under Details");
    // The first line is put away before the fourth is pressed: with its advice and what ssh said open, the fourth stands under the foot of the page where the text of a Windows PC (wider
    // than a Mac's: more lines of advice) is drawn, and a press at the middle of a line that is not in the page lands on nothing (b1930).
    click(cx, handle, "machine-row-0");
    let shut = drawn(cx, handle);
    assert!(!shut.has("machine-how-0") && !shut.has("machine-raw-0"), "a second press puts the first line away");
    // A computer that has no Cursio is the one whose advice is the sentence itself: it has Install Cursio, and under its line, Try again too.
    // The page is taken down to its line first, as a script would scroll: the first computer's advice and its raw text are open and push the lines under them down, and on a PC (whose
    // fonts make them taller than a Mac's) the line of the fourth is under the fold of the body, where a press lands on nothing.
    let (line, body) = (raw.at("machine-row-3"), raw.at("settings-body"));
    let bare = super::tools_calm::press_on(cx, handle, &view, "machine-row-3");
    assert!(
        bare.has("install-machine-3") && bare.has("try-machine-3") && !bare.has("machine-how-3"),
        "the line was at {line:?} in a body {body:?}, and the page is now at {:?}: {:?}",
        bare.at("machine-row-3"),
        bare.0.keys().collect::<Vec<_>>()
    );
    assert!(bare.at("try-machine-3").y > bare.at("machine-told-3").bottom() - 1.0, "Try again is under the sentence, with Remove, as the second thing to do");
}

/// P3-2 of the third audit: a computer whose key changed (and one that has another build) offered only Try again, which cannot help until
/// the person has dealt with the key; what to do was under the arrow and nothing on the shut line said so. The shut line has the button
/// that goes there, and the line that is open, which has the advice in front of it, has the try that comes after it.
#[gpui_kit::test]
fn a_computer_whose_key_changed_points_to_what_to_do_and_offers_the_try_after_it(cx: &mut TestAppContext) {
    let said = "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.";
    let config = Config { machines: vec![machine("changed", "me@changed"), machine("away", "me@away")], ..Config::default() };
    for width in [1000.0, 640.0] {
        let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
        stand(
            cx,
            handle,
            &view,
            vec![("changed", refused(said, "me@changed")), ("away", refused("ssh: connect to host away port 22: Operation timed out", "me@away"))],
        );
        super::welcome_settings::narrow(cx, handle, width, 900.0);
        let shut = settled(cx, handle);
        // The shut line says why in a sentence of a line or two, and the one button is the one that goes to the advice.
        assert!(shut.has("howto-machine-0") && !shut.has("try-machine-0"), "{width}: a key that changed has See what to do, and no Try again: {:?}", shut.0.keys().collect::<Vec<_>>());
        assert!(shut.at("machine-told-0").h <= 34.5, "{width}: the sentence is a line or two: {:?}", shut.at("machine-told-0"));
        let (told, button) = (shut.at("machine-told-0"), shut.at("howto-machine-0"));
        assert!(button.x >= told.right() - 0.5 && button.right() <= shut.at("settings-body").right() + 0.5, "{width}: the button is beside the sentence and in the card: {button:?}");
        assert!(!shut.has("machine-how-0"), "{width}: the advice is not drawn yet");
        assert!(said_lines(cx, &view).contains("changed: Host key changed | The key of changed is not the one on record. Someone may be between you and it. | See what to do;"), "{}", said_lines(cx, &view));
        // A computer that is only not answering keeps Try again: a second try can help it.
        assert!(shut.has("try-machine-1") && !shut.has("howto-machine-1"), "{width}: a computer that does not answer is asked again");
        // The press opens the line, the advice is under it, and the button of the strip is now the try that comes after it.
        click(cx, handle, "howto-machine-0");
        let open = settled(cx, handle);
        assert!(open.has("machine-how-0") && open.has("details-machine-0"), "{width}: the advice and Details are under the line: {:?}", open.0.keys().collect::<Vec<_>>());
        assert!(open.has("try-machine-0") && !open.has("howto-machine-0"), "{width}: the advice is in front, so the strip offers the try after it");
        assert!(open.at("try-machine-0").bottom() <= open.at("machine-how-0").y + 1.0, "{width}: Try again is over the advice and not a second one under it");
        assert!(said_lines(cx, &view).contains("| Try again | open"), "{width}: {}", said_lines(cx, &view));
        // Put away again, it points to the advice once more.
        click(cx, handle, "machine-row-0");
        assert!(drawn(cx, handle).has("howto-machine-0"), "{width}: the line that is shut points to the advice again");
    }
}

/// What the lines of the computers say, as a script reads it.
fn said_lines(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).describe_computer_lines().unwrap_or_default())
}

/// "The line of a computer opens what there is to say of it": the meters, the build and what can be done are behind a press on the line,
/// the same press puts them away, and what is beside the press (Check) is not a press on the line.
#[gpui_kit::test]
fn a_press_on_the_line_of_a_computer_opens_what_there_is_to_say_and_a_second_press_puts_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &three_computers());
    stand(cx, handle, &view, vec![("studio", Standing::Reached(None))]);
    let shut = settled(cx, handle);
    for under in ["computer-meters-studio", "open-machine-0", "more-machine-0", "forget-machine-0"] {
        assert!(!shut.has(under), "{under} is behind the press on the line");
    }
    // This Mac's meters are behind its line as well.
    assert!(!shut.has("computer-meters-this-mac"), "this Mac says nothing under its line until it is pressed");
    click(cx, handle, "machine-row-this-mac");
    assert!(drawn(cx, handle).has("computer-meters-this-mac"), "and are under it once it is pressed");
    click(cx, handle, "machine-row-this-mac");
    assert!(!drawn(cx, handle).has("computer-meters-this-mac"), "and gone when it is pressed again");
    click(cx, handle, "machine-row-0");
    let open = drawn(cx, handle);
    for under in ["computer-meters-studio", "open-machine-0", "more-machine-0", "forget-machine-0"] {
        assert!(open.has(under), "{under} is under the line once it is pressed; what is drawn: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    let (line, meters) = (open.at("machine-row-0"), open.at("computer-meters-studio"));
    assert!(meters.y >= line.bottom() - 1.0, "the meters are under the line: {meters:?} {line:?}");
    assert!(meters.x >= line.x + 20.0 - 1.0, "and under the name, past the dot");
    // MENDED to his decision (A1152g): a computer that is ready draws no word on its line (it had `machine-state-0`), so the row is what is held to its place here.
    let name = "machine-row-0";
    let (before, after) = (shut.at(name), open.at(name));
    assert!(same(before.x, after.x) && same(before.y, after.y) && same(before.w, after.w) && same(before.h, after.h), "{name} was {before:?} and is {after:?} with the line open: the line does not move");
    assert!(said(cx, &view).contains("studio: Ready | open"), "{}", said(cx, &view));
    click(cx, handle, "machine-row-0");
    assert!(!drawn(cx, handle).has("open-machine-0"), "the same press puts them away");
    // Check is beside the press: a computer that was never asked has it, and it asks, and does not open the line.
    assert!(shut.has("try-machine-1") && shut.has("try-machine-2"), "a computer that was never asked has Check");
}

/// "A new computer is one button, then one field": the page has the one button under the list and nothing of the form; the button opens the form, which asks where ssh
/// goes, with Add and Cancel, and the name is made from the address when it is left alone.
#[gpui_kit::test]
fn adding_a_computer_is_one_button_that_opens_one_field_and_the_name_is_asked_for_only_when_needed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let page = settled(cx, handle);
    // MENDED to the new fact: the form is not on the page until the button under the list is pressed, and the chip `Name it` and the small title over the form are gone.
    assert!(page.has("machine-add-open"), "{:?}", page.0.keys().collect::<Vec<_>>());
    for gone in ["machine-host", "add-machine", "machine-cancel", "machine-name", "machine-name-open"] {
        assert!(!page.has(gone), "{gone} is not on the page before the button is pressed");
    }
    click(cx, handle, "machine-add-open");
    let opened = settled(cx, handle);
    assert!(opened.has("machine-host") && opened.has("add-machine") && opened.has("machine-cancel"), "{:?}", opened.0.keys().collect::<Vec<_>>());
    assert!(!opened.has("machine-add-open") && !opened.has("machine-name-open"), "the form stands where the button was, and there is no press for a name");
    assert!(!opened.has("machine-name"), "the field for a name is not there until a name is typed or the made one is taken");
    let (host, connect) = (opened.at("machine-host"), opened.at("add-machine"));
    // MENDED to the new fact: `Add` is a word inside the field at its end and not a button beside it, so it is on the field's line and not after it.
    assert!(connect.x >= host.x && connect.right() <= host.right() + 1.0 && (host.middle() - connect.middle()).abs() <= 2.0, "the field and Add are on one line: {host:?} {connect:?}");
    assert!(host.w >= 300.0, "the one field has the room: {host:?}");
    // What is said of it while it is empty is the one sentence of the page, and it is the hint of the field.
    assert_eq!(page_words::MACHINE_HOST_HINT, "user@host, or a name from your ssh config");
    // Connect with nothing typed in the field adds nothing, and says what is missing.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_machine(false, "my box", window, cx);
            view.add_machine(window, cx);
        });
    })
    .expect("the window is open");
    assert!(said(cx, &view).contains("machine note: Say where ssh goes"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("machine-name"), "a name that was typed is shown");
    // Cancel puts the form away with what was typed in it, and the button is back.
    click(cx, handle, "machine-cancel");
    let shut = drawn(cx, handle);
    assert!(shut.has("machine-add-open") && !shut.has("machine-host") && !shut.has("machine-name"), "the form is put away: {:?}", shut.0.keys().collect::<Vec<_>>());
    assert!(cx.update(|cx| view.read(cx).machine_name.read(cx).text().is_empty()), "and what was typed in it is not kept");
}

/// "A computer that was just added tells what went wrong once": its sentence and its one action stay in its strip while the steps of
/// reaching it are under the form, and the steps are a line of marks, with no second telling of what ssh said.
#[gpui_kit::test]
fn a_computer_that_was_just_added_keeps_its_strip_and_the_steps_under_the_form_say_no_sentence(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("bare", "me@bare")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    stand(cx, handle, &view, vec![("bare", refused("sh: 1: exec: cursio: not found", "me@bare"))]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.connecting = Some("bare".into());
            cx.notify();
        });
    })
    .expect("the window is open");
    let page = settled(cx, handle);
    assert!(page.has("machine-told-0") && page.has("install-machine-0"), "its sentence and Install Cursio stay: {:?}", page.0.keys().collect::<Vec<_>>());
    assert!(page.has("machine-steps") && page.at("machine-steps").h <= 26.0, "the steps are one line of marks: {:?}", page.0.get("machine-steps"));
    assert!(said(cx, &view).contains("connecting: bare, steps done missing todo"), "{}", said(cx, &view));
    // The one button that mends it is the one of the strip, beside the sentence: there is no second Install Cursio under the form.
    let (told, install) = (page.at("machine-told-0"), page.at("install-machine-0"));
    assert!(install.x >= told.right() - 0.5 && install.y >= page.at("machine-row-0").bottom() - 1.0, "{told:?} {install:?}");
    assert!(page.at("machine-steps").y > install.bottom(), "the steps are under the list, with the form: {:?}", page.0.get("machine-steps"));
}

/// "What is asked of a computer from outside opens its line": a palette item (Forward a port) puts the keyboard in a field that is under
/// the line, and Update Cursio shows how it goes under it. Neither may leave the line shut with what it asked for not drawn (the Files
/// card's Download goes the same way as Forward: `computers3_gui.sh` fetches through it).
#[gpui_kit::test]
fn what_is_asked_of_a_computer_from_outside_opens_its_line(cx: &mut TestAppContext) {
    let mut config = three_computers();
    // `away` runs a program of its own, so that asking it to update says why not at once, with no ssh started.
    config.machines[2].command = Some("/opt/cursio/bin/cursio".into());
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let shut = settled(cx, handle);
    assert!(!shut.has("add-forward-1") && !shut.has("forget-machine-1") && !shut.has("forget-machine-2"), "the lines are shut");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_computer("denied", Computing::Forward, window, cx))).expect("the window is open");
    let forwarding = settled(cx, handle);
    assert!(forwarding.has("add-forward-1"), "Forward opens its block under the line of that computer: {:?}", forwarding.0.keys().collect::<Vec<_>>());
    assert!(forwarding.has("forget-machine-1") && !forwarding.has("forget-machine-2"), "the line of that computer is open, and no other");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.update_machine("away", false, cx))).expect("the window is open");
    let updating = settled(cx, handle);
    assert!(updating.has("forget-machine-2"), "Update Cursio opens the line that it goes on under");
    assert!(said(cx, &view).contains("update away: failed: away runs Cursio from"), "{}", said(cx, &view));
}
