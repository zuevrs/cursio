//! The line of the Agents page that says an agent's adapter is not the one this Cursio uses (`The adapter is 2.3.0, this Cursio uses 2.6.0`) has ONE button,
//! `Move now` (the owner's A741: the row said that the versions differ and nothing could be pressed; the `Update adapter` of the first answer typed a line into a
//! tab for the person to send, and it is gone). A press puts the pinned adapter in place at once, in the background, with no Thread needed: the line says
//! `Moving to 2.6.0` while npm works and `Version 2.6.0` when it is done, or what stopped it in ONE line under the row. The registry is a stand-in npm in the
//! home that the test made (`bin/npm`: no network, no real package); nothing else is run. The Details say in one sentence why the versions differ.

use super::agents_health::{fine, told};
use super::agents_update::the_page;
use super::*;
use crate::adapters::OnDisk;
use crate::agents_health::{AdapterFound, Found, adapter_of};
use crate::vendors::VendorId;

/// What the look found of an adapter that is on this computer at this version.
fn at(version: &str) -> Option<AdapterFound> {
    Some(AdapterFound { disk: OnDisk::Installed { version: Some(version.into()), trial: false }, cached: None })
}

/// The version that the card of Codex pins.
fn pin() -> String {
    adapter_of(VendorId::Codex.spec()).and_then(|adapter| adapter.pin).expect("the card of Codex pins its adapter")
}

#[gpui_kit::test]
fn an_adapter_that_is_not_the_one_this_cursio_uses_has_the_button_move_now_and_the_details_say_why_they_differ(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-fix-adapter", &["Codex"], Vec::new());
    let pin = pin();
    told(cx, &view, vec![(VendorId::Codex, Found { adapter: at("2.3.0"), ..fine("/codex") })]);
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains(&format!("  health codex: adapter -- The adapter is 2.3.0, this Cursio uses {pin} [Move now] (details shut)\n")), "{seen}");
    assert!(boxes.has("agents-health-codex") && boxes.has("agent-move-now-codex") && boxes.has("agents-health-details-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agents-health-fix-codex"), "the one button of the line is named for what it does");

    // Details say why the two versions differ, in one sentence under the line's own words.
    click(cx, handle, "agents-health-details-codex");
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(boxes.has("agents-health-line-codex-adapter"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let why = format!("    health codex adapter: attention -- The adapter is 2.3.0, this Cursio uses {pin}: another release of Cursio put it here, and each release uses the adapter it was tried with\n");
    assert!(seen.contains(&why), "{seen}");
}

#[gpui_kit::test]
fn an_adapter_that_did_not_start_has_no_button_for_no_line_mends_it_and_one_that_is_the_pinned_one_has_no_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "agents-health-fix-adapter-none", &["Codex"], Vec::new());
    let pin = pin();
    let found = |adapter: AdapterFound| vec![(VendorId::Codex, Found { adapter: Some(adapter), ..fine("/codex") })];
    told(cx, &view, found(AdapterFound { disk: OnDisk::DidNotStart, cached: None }));
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health codex: adapter -- The adapter that was installed did not start [no button] (details shut)\n"), "{seen}");
    assert!(boxes.has("agents-health-codex") && !boxes.has("agent-move-now-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    told(cx, &view, found(at(&pin).unwrap()));
    let (boxes, seen) = (drawn(cx, handle), said(cx, &view));
    assert!(seen.contains("  health codex: nothing to say\n"), "{seen}");
    assert!(!boxes.has("agents-health-codex") && !boxes.has("agent-move-now-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

/// The press of `Move now` in a home that the test made: an older adapter of Codex is there, as an earlier Cursio left it, and a stand-in npm, node and npx.
#[cfg(unix)]
mod pressed {
    use super::super::agent_list::home_of;
    use super::super::agents_health_fix_buttons::the_row;
    use super::super::agents_update::tabs_asked;
    use super::*;
    use crate::adapters::Adapter;
    use crate::catalogue::State;
    use std::path::{Path, PathBuf};

    /// A stand-in npm: `install --prefix DIR PACKAGE@VERSION` writes the files that a real install leaves (the version it was asked for), every call is a line of
    /// `log`, and the words in a file `fail` make the install end with them, as npm does when the registry cannot be reached.
    const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
case "$1" in
  view) echo 9.9.9; exit 0 ;;
  install)
    if [ -f "$here/fail" ]; then cat "$here/fail" >&2; exit 1; fi
    shift
    prefix=""; spec=""
    while [ $# -gt 0 ]; do
      case "$1" in
        --prefix) prefix="$2"; shift 2 ;;
        --*) shift ;;
        *) spec="$1"; shift ;;
      esac
    done
    pkg="${spec%@*}"; ver="${spec##*@}"
    dir="$prefix/node_modules/$pkg"
    mkdir -p "$dir/dist" "$prefix/node_modules/.bin"
    printf '{"name":"%s","version":"%s","bin":{"%s":"dist/index.js"}}' "$pkg" "$ver" "${pkg##*/}" > "$dir/package.json"
    echo "// stand-in $ver" > "$dir/dist/index.js"
    exit 0 ;;
esac
exit 3
"#;

    /// The home of a computer that has an older adapter of Codex installed and started (its folder is the one that starts), and the stand-in npm with its node
    /// and npx in `bin`, which is where the page looks for programs in a test.
    fn a_computer_with_an_older_adapter(name: &str, had: &str) -> (PathBuf, Adapter) {
        use crate::testkit::stage;
        let home = home_of(name);
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        stage::executable(&bin.join("npx"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("node"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("npm"), NPM);
        let codex = adapter_of(VendorId::Codex.spec()).expect("Codex goes through an adapter");
        let folder = format!("codex-{had}");
        let package = codex.package.split('/').fold(home.join("adapters").join(&folder).join("node_modules"), |path, part| path.join(part));
        std::fs::create_dir_all(package.join("dist")).unwrap();
        std::fs::write(package.join("package.json"), format!(r#"{{"name":"{}","version":"{had}","bin":{{"codex-acp":"dist/index.js"}}}}"#, codex.package)).unwrap();
        std::fs::write(package.join("dist/index.js"), "// stand-in\n").unwrap();
        std::fs::write(home.join("adapters/codex.current"), format!("{folder}\n")).unwrap();
        (home, codex)
    }

    /// What a pointer of the adapters folder says.
    fn pointer(home: &Path, kind: &str) -> Option<String> {
        std::fs::read_to_string(home.join(format!("adapters/codex.{kind}"))).ok().map(|text| text.trim().to_string())
    }

    /// What the last failed try said under the row, as the dump for the scripts has it.
    fn failed_under(seen: &str, id: &str) -> Option<String> {
        let stem = format!("health {id} failed: ");
        seen.lines().find_map(|line| line.trim_start().strip_prefix(&stem)).map(str::to_string)
    }

    #[gpui_kit::test]
    fn move_now_puts_the_pinned_adapter_in_place_at_once_and_the_row_says_moving_and_then_the_version(cx: &mut TestAppContext) {
        let (home, codex) = a_computer_with_an_older_adapter("move-now", "2.3.0");
        let pin = codex.pin.clone().expect("the card of Codex pins its adapter");
        let (_guard, handle, view, id) = the_row(cx, &home, "Codex", State::Ready);
        let (tabs, _listening) = tabs_asked(cx, &view);
        let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
        assert!(seen.contains(&format!("  health {id}: adapter -- The adapter is 2.3.0, this Cursio uses {pin} [Move now] (details shut)\n")), "{seen}");
        assert!(boxes.has(&format!("agent-move-now-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());

        // npm is at work: the line says where it goes, and has no button to press twice.
        click(cx, handle, &format!("agent-move-now-{id}"));
        let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
        assert!(seen.contains(&format!("  health {id}: adapter -- Moving to {pin} [no button] (details shut)\n")), "{seen}");
        assert!(boxes.has(&format!("agents-health-{id}")) && !boxes.has(&format!("agent-move-now-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());

        // It is done: the pinned adapter is beside the old one, which starts until the pinned one has answered, and the line says the version.
        cx.run_until_parked();
        let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
        assert!(seen.contains(&format!("  health {id}: adapter -- Version {pin} [no button] (details shut)\n")), "{seen}");
        assert!(boxes.has(&format!("agents-health-{id}")) && !boxes.has(&format!("agent-move-now-{id}")) && !boxes.has(&format!("agents-health-failed-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        assert_eq!((pointer(&home, "next"), pointer(&home, "current")), (Some(format!("codex-{pin}")), Some("codex-2.3.0".to_string())));
        let log = std::fs::read_to_string(home.join("bin/log")).unwrap();
        assert_eq!(log.lines().count(), 1, "one install, and nothing asked of the registry about the newest: {log}");
        assert!(log.contains(&format!("@agentclientprotocol/codex-acp@{pin}")), "{log}");
        assert!(tabs.borrow().is_empty(), "nothing is typed into a tab any more: {:?}", tabs.borrow());

        // The page is opened again: the move is over, the facts say nothing is wrong, and the answer is still there (MENDED to the new fact, the owner's A741: a press
        // keeps its answer for ten minutes, where it used to be let go as the page was opened). When the ten minutes have passed the row has nothing to say.
        let open_again = |cx: &mut TestAppContext| {
            cx.update(|cx| {
                view.update(cx, |view, cx| {
                    view.setup_forget();
                    cx.notify();
                })
            })
        };
        open_again(cx);
        let seen = said(cx, &view);
        assert!(seen.contains(&format!("  health {id}: adapter -- Version {pin} [no button] (details shut)\n")), "{seen}");
        cx.update(|cx| view.update(cx, |view, _| view.setup_age(std::time::Duration::from_secs(11 * 60))));
        open_again(cx);
        let seen = said(cx, &view);
        assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    }

    /// The person goes to another page and comes back (`Page::Agents` is opened again as a hand opens it, and lists what this computer has, which the test says once more);
    /// `parked` lets the jobs that are at work end while the person is away.
    fn visit(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, home: &Path, away: Page, parked: bool) {
        use super::super::agent_list::put_in;
        let go = |cx: &mut TestAppContext, page: Page| {
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
        };
        go(cx, away);
        if parked {
            cx.run_until_parked();
        }
        go(cx, Page::Agents);
        put_in(cx, handle, view, vec![(super::super::agent_list::entries_named(&["Codex"]).remove(0), State::Ready)], home);
    }

    #[gpui_kit::test]
    fn move_now_keeps_its_answer_across_a_visit_to_another_page_for_ten_minutes_and_a_second_press_joins_the_first(cx: &mut TestAppContext) {
        use crate::agents_health::Fix;
        let (home, codex) = a_computer_with_an_older_adapter("move-now-keeps", "2.3.0");
        let pin = codex.pin.clone().expect("the card of Codex pins its adapter");
        let (_guard, handle, view, id) = the_row(cx, &home, "Codex", State::Ready);
        let (going, done) = (format!("  health {id}: adapter -- Moving to {pin} [no button] (details shut)\n"), format!("  health {id}: adapter -- Version {pin} [no button] (details shut)\n"));
        let started = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).setup_started());
        click(cx, handle, &format!("agent-move-now-{id}"));
        // The same control pressed again while npm works joins the press that is at work: one job.
        cx.update(|cx| view.update(cx, |view, cx| view.health_fix(&id, &Fix::MoveAdapter, cx)));
        assert_eq!(started(cx), 1);
        visit(cx, handle, &view, &home, Page::General, false);
        assert!(said(cx, &view).contains(&going), "it goes on, and the page says so after a visit: {}", said(cx, &view));
        // It ends while the person is on another page: the version is said when they come back, and after another visit.
        visit(cx, handle, &view, &home, Page::About, true);
        assert!(said(cx, &view).contains(&done), "{}", said(cx, &view));
        visit(cx, handle, &view, &home, Page::General, false);
        assert!(said(cx, &view).contains(&done), "{}", said(cx, &view));
        let log = std::fs::read_to_string(home.join("bin/log")).unwrap();
        assert_eq!(log.lines().count(), 1, "one install, whatever the number of presses and of visits: {log}");
        // Ten minutes after it ended it is let go, and the row has nothing to say.
        cx.update(|cx| view.update(cx, |view, _| view.setup_age(std::time::Duration::from_secs(9 * 60))));
        visit(cx, handle, &view, &home, Page::General, false);
        assert!(said(cx, &view).contains(&done), "nine minutes on, it is still said: {}", said(cx, &view));
        cx.update(|cx| view.update(cx, |view, _| view.setup_age(std::time::Duration::from_secs(2 * 60))));
        visit(cx, handle, &view, &home, Page::General, false);
        assert!(said(cx, &view).contains(&format!("  health {id}: nothing to say\n")), "{}", said(cx, &view));
    }

    #[gpui_kit::test]
    fn a_move_that_fails_says_why_in_one_line_under_the_row_and_a_press_that_works_takes_the_line_away(cx: &mut TestAppContext) {
        let (home, codex) = a_computer_with_an_older_adapter("move-now-fails", "2.3.0");
        let pin = codex.pin.clone().expect("the card of Codex pins its adapter");
        std::fs::write(home.join("bin/fail"), "npm ERR! 503 Service Unavailable\n").unwrap();
        let (_guard, handle, view, id) = the_row(cx, &home, "Codex", State::Ready);
        click(cx, handle, &format!("agent-move-now-{id}"));
        cx.run_until_parked();
        let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
        // The old adapter is where it was, the line is the same and has its button again, and what stopped npm is said under it in npm's own words.
        assert_eq!((pointer(&home, "current"), pointer(&home, "next")), (Some("codex-2.3.0".to_string()), None));
        assert!(seen.contains(&format!("  health {id}: adapter -- The adapter is 2.3.0, this Cursio uses {pin} [Move now] (details shut)\n")), "{seen}");
        let failed = failed_under(&seen, &id).unwrap_or_else(|| panic!("the page says what failed: {seen}"));
        assert_eq!(failed, "Codex: npm could not install @agentclientprotocol/codex-acp: npm ERR! 503 Service Unavailable");
        let (words, line) = (format!("agents-health-failed-{id}"), format!("agents-health-{id}"));
        assert!(boxes.has(&words) && boxes.has(&line) && boxes.has(&format!("agent-move-now-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(boxes.at(&words).y >= boxes.at(&line).bottom() - 0.5, "what failed stands under the line");

        // The registry is back: the same button, pressed again at once (a press never waits for the half hour that a start does), moves it, and the fault is gone.
        std::fs::remove_file(home.join("bin/fail")).unwrap();
        click(cx, handle, &format!("agent-move-now-{id}"));
        cx.run_until_parked();
        let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
        assert!(seen.contains(&format!("  health {id}: adapter -- Version {pin} [no button] (details shut)\n")), "{seen}");
        assert_eq!(failed_under(&seen, &id), None, "the try that works leaves nothing to say: {seen}");
        assert!(!boxes.has(&format!("agents-health-failed-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    }

    #[gpui_kit::test]
    fn a_pinned_adapter_that_did_not_start_before_is_not_put_in_again_and_the_row_does_not_say_a_version_that_is_not_so(cx: &mut TestAppContext) {
        let (home, codex) = a_computer_with_an_older_adapter("move-now-skipped", "2.3.0");
        let pin = codex.pin.clone().expect("the card of Codex pins its adapter");
        std::fs::write(home.join("adapters/codex.skip"), format!("codex-{pin}\n")).unwrap();
        let (_guard, handle, view, id) = the_row(cx, &home, "Codex", State::Ready);
        click(cx, handle, &format!("agent-move-now-{id}"));
        cx.run_until_parked();
        let seen = said(cx, &view);
        let failed = failed_under(&seen, &id).unwrap_or_else(|| panic!("the page says why nothing moved: {seen}"));
        assert_eq!(failed, format!("Codex: {pin} did not start on this computer before, so it is not put in again, and Codex stays at 2.3.0"));
        assert!(!seen.contains(&format!("Version {pin}")), "{seen}");
        assert!(!home.join("bin/log").exists(), "nothing was asked of npm");
    }
}
