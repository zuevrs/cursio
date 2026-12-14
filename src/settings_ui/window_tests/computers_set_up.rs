//! `Set up in a Terminal tab` on the Computers page: a Computer whose login ssh could not make without asking (a password, the passphrase of a key that no agent holds, a yes
//! to a host's key that was never trusted) has this one button in its strip, because Cursio's own ssh never asks (`BatchMode`) and a second try cannot help. It types the ssh
//! line of the Computer into a new Terminal tab and does not run it (the Return is the person's, as an install's is), and Try again is under the line, for after it. A key that
//! changed has none (a yes typed there would trust a key that someone may have put in the old one's place), and a place that ssh would read as an option has no line to type.

use super::*;
use crate::settings_ui::computers::Mend;

fn machine(name: &str, host: &str, ssh_args: &[&str]) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: ssh_args.iter().map(|arg| arg.to_string()).collect(), watch: false }
}

/// What a computer that is refused says, as the window gets it (`remote::explain`).
fn refused(said: &str, host: &str) -> Standing {
    Standing::Failed(remote::explain(said, host))
}

fn stand(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, standings: Vec<(&str, Standing)>) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            for (name, standing) in standings {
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

/// The lines of the tabs that the page asks the window for, each with whether it is run.
type Tabs = Rc<RefCell<Vec<(String, bool)>>>;

fn tabs_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Tabs, gpui_kit::Subscription) {
    let lines = Tabs::default();
    let heard = lines.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::StartChat(line) => heard.borrow_mut().push((line.clone(), true)),
            SettingsEvent::TypeInNewTab(line) => heard.borrow_mut().push((line.clone(), false)),
            // MENDED to the new fact: `Set up in a Terminal tab` asks for its tab as `SetUpComputer`, which says which Computer the line sets up so that the end of its command asks that
            // Computer again, where it was `TypeInNewTab(line)` and said nothing of whom the line was for. The line is still typed and not run.
            SettingsEvent::SetUpComputer { line, .. } => heard.borrow_mut().push((line.clone(), false)),
            _ => {}
        })
    });
    (lines, listening)
}

fn said_lines(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).describe_computer_lines().unwrap_or_default())
}

#[gpui_kit::test]
fn a_login_that_needs_a_person_has_set_up_in_a_terminal_tab_which_types_the_ssh_line_and_leaves_the_return_to_the_person(cx: &mut TestAppContext) {
    let config = Config {
        machines: vec![
            machine("denied", "me@denied", &["-p", "2222"]),
            machine("new", "me@new", &[]),
            machine("changed", "me@changed", &[]),
            machine("away", "me@away", &[]),
            machine("odd", "-oProxyCommand=x", &[]),
        ],
        ..Config::default()
    };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let (tabs, _listening) = tabs_asked(cx, &view);
    stand(
        cx,
        handle,
        &view,
        vec![
            // A password, or the passphrase of a key that no agent holds.
            ("denied", refused("me@denied: Permission denied (publickey).", "me@denied")),
            // A host's key that was never trusted.
            ("new", refused("Host key verification failed.", "me@new")),
            ("changed", refused("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", "me@changed")),
            ("away", refused("ssh: connect to host away port 22: Operation timed out", "me@away")),
            ("odd", refused("me@odd: Permission denied (publickey).", "me@odd")),
        ],
    );
    let boxes = settled(cx, handle);
    for ix in [0, 1] {
        assert!(boxes.has(&format!("setup-machine-{ix}")), "computer {ix} needs a person at a terminal: {:?}", boxes.0.keys().filter(|name| name.contains("machine-")).collect::<Vec<_>>());
        assert!(!boxes.has(&format!("try-machine-{ix}")), "computer {ix}: a second try cannot help before it is done, so Try again is not the one button of its strip");
        let (told, button) = (boxes.at(&format!("machine-told-{ix}")), boxes.at(&format!("setup-machine-{ix}")));
        assert!(
            button.x >= told.right() - 0.5 && button.y >= boxes.at(&format!("machine-row-{ix}")).bottom() - 1.0 && button.right() <= boxes.at("settings-body").right() + 0.5,
            "computer {ix}: the button is beside the sentence, under the line, in the card: {button:?}"
        );
    }
    assert!(boxes.has("howto-machine-2") && !boxes.has("setup-machine-2") && !boxes.has("try-machine-2"), "a key that changed points to the advice first and has no Set up: a yes typed there would trust the new key");
    assert!(boxes.has("try-machine-3") && !boxes.has("setup-machine-3"), "a computer that does not answer is asked again, there is nothing to set up");
    assert!(boxes.has("try-machine-4") && !boxes.has("setup-machine-4"), "a place that ssh would read as an option has no line to type");
    let told = said_lines(cx, &view);
    for line in [
        "denied: Needs a login | Add your key to me@denied | Set up in a Terminal tab",
        "new: Unknown host key | Connect to me@new in a terminal once to trust its key. | Set up in a Terminal tab",
        "changed: Host key changed | The key of changed is not the one on record. Someone may be between you and it. | See what to do",
        "away: Offline | me@away cannot be reached. Is it on, and is the network up? | Try again",
    ] {
        assert!(told.contains(line), "{line}\n{told}");
    }

    // The press types the line of the computer, with its own options, into a new tab and runs nothing: the Return is the person's.
    click(cx, handle, "setup-machine-0");
    assert_eq!(*tabs.borrow(), [("ssh -p 2222 me@denied".to_string(), false)], "typed and not run");
    click(cx, handle, "setup-machine-1");
    assert_eq!(tabs.borrow().last(), Some(&("ssh me@new".to_string(), false)));
    assert_eq!(tabs.borrow().len(), 2, "one tab for each press and nothing else asked for");
    assert!(said_lines(cx, &view).contains("denied: Needs a login"), "nothing was asked of the computer by the press: it stands as it did");

    // Try again is under the line, for after the person has been in the terminal; the button of the strip stays over the advice.
    click(cx, handle, "machine-row-0");
    let open = settled(cx, handle);
    assert!(open.has("machine-how-0") && open.has("try-machine-0"), "the advice and Try again are under the line: {:?}", open.0.keys().filter(|name| name.contains("machine-")).collect::<Vec<_>>());
    assert!(open.at("setup-machine-0").bottom() <= open.at("machine-how-0").y + 1.0, "Set up is the one in the strip, over the advice");
    assert!(open.at("try-machine-0").y >= open.at("machine-how-0").bottom() - 1.0, "Try again is under the advice, with Details and Remove");
}

#[gpui_kit::test]
fn what_the_strip_offers_is_a_set_up_with_the_line_for_the_login_and_the_unknown_key_and_a_try_for_the_rest(cx: &mut TestAppContext) {
    let config = Config {
        machines: vec![machine("denied", "me@denied", &["-J", "my jump"]), machine("away", "me@away", &[]), machine("changed", "me@changed", &[])],
        ..Config::default()
    };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    stand(
        cx,
        handle,
        &view,
        vec![
            ("denied", refused("me@denied: Permission denied (publickey).", "me@denied")),
            ("away", refused("ssh: connect to host away port 22: Operation timed out", "me@away")),
            ("changed", refused("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", "me@changed")),
        ],
    );
    let offered: Vec<&str> = cx.update(|cx| {
        let view = view.read(cx);
        config
            .machines
            .iter()
            .map(|machine| match view.computer_told(machine).and_then(|told| told.mend) {
                Some(Mend::SetUp(line)) => Box::leak(format!("set up: {line}").into_boxed_str()) as &str,
                Some(Mend::TryAgain) => "try again",
                Some(Mend::SeeHow) => "see how",
                _ => "something else",
            })
            .collect()
    });
    assert_eq!(offered, ["set up: ssh -J 'my jump' me@denied", "try again", "see how"], "a word of the line that a shell would split is quoted, so that what is typed is what is meant");
}
