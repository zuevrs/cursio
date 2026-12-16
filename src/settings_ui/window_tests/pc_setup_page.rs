//! The page `Set up this PC` in a window (`pc_setup_page.rs`, b2449): it is a page of a Windows PC and not of a Mac, it says that it is looking until the first look is in, it shows each of its four steps
//! by what the look found, and its `Copy` buttons put on the clipboard exactly what the model made and nothing else. The page never looks at the computer that the test runs on (`pc_setup_look` returns at
//! once under test): a test says what the look found (`pc_setup_found`), as the page's own look does in the background. The list of the pages is drawn as a Windows PC draws it (`PretendWindows`) only
//! where a test is about the list; the page itself is opened by name and reads no flag.

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::pc_setup::{self, Facts};
use gpui_kit::ClipboardItem;

/// A PC that is right in every step, as the look writes it.
pub(super) const RIGHT: &str = "pc=DESK-4F2K\nuser=alice\nsid=S-1-5-21-1-2-3-1001\naccount=administrator\nelevated=1\n\
    cursio=C:\\Users\\alice\\AppData\\Local\\Programs\\Cursio\\cursio.cmd\ncursio_launcher=1\n\
    sshd=4\nsshd_start=2\nport=ssh:SSH-2.0-OpenSSH_for_Windows_9.5\n\
    rule=present\nrule_enabled=1\nrule_profile=3\nnet=12|1|1|Home\nnets=done\naddr=192.168.1.20|12\n\
    key_path=C:\\ProgramData\\ssh\\administrators_authorized_keys\nkey_shared=1\nkey=readable\nkey_count=1\nacl=\n";

/// The same PC with the service stopped and no key file: two steps are to be done and the step of the Mac waits.
pub(super) fn stopped_and_keyless() -> String {
    RIGHT.replace("sshd=4\nsshd_start=2\nport=ssh:SSH-2.0-OpenSSH_for_Windows_9.5\n", "sshd=1\n").replace("key=readable\nkey_count=1\n", "key=missing\n")
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// The page is told what its look found.
pub(super) fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.pc_setup_found(Facts::parse(text), cx))).expect("the window is open");
}

pub(super) fn the_page(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::PcSetup, &Config::default());
    drawn(cx, handle);
    (guard, handle, view)
}

/// Presses the line of a step that is shut, so that what stands under it is drawn (the step that has something to do is open by itself, and one that was pressed open is not pressed shut again here).
pub(super) fn open_step(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, step: &str) {
    let open = drawn(cx, handle).has(&format!("pc-step-{step}-detail"));
    if !open {
        click(cx, handle, &format!("pc-step-{step}"));
    }
    drawn(cx, handle);
    let _ = view;
}

/// What the page's own commands for a step are, as the model makes them for those facts.
fn commands_of(text: &str, at: usize) -> String {
    pc_setup::steps(&Facts::parse(text))[at].commands.clone().expect("the step has commands")
}

#[gpui_kit::test]
fn the_page_is_in_the_list_of_a_windows_pc_behind_the_fold_and_a_mac_has_no_row_for_it(cx: &mut TestAppContext) {
    let (_guard, _handle, _view) = settings_window(cx, Page::General, &Config::default());
    assert!(!Page::PcSetup.listed(), "a window test draws the pages as a Mac does, whatever system it runs on, and a Mac does not list it: the page is about the PC that a Mac reaches");
    let _windows = PretendWindows::on();
    assert!(Page::PcSetup.listed());
    // MENDED to the NEW fact (the calm list): the page no longer stands right after the Computers in a group of its own; it is one of the pages behind the fold `Advanced`, which a Windows PC lists
    // as a Mac does, and is reached by the search, the palette and the fold.
    let listed = Page::listed_pages();
    assert!(listed.contains(&Page::PcSetup), "a Windows PC lists the page");
    assert_eq!(Page::PcSetup.cluster(), calm::Cluster::Advanced, "it is behind the fold");
    assert!(!calm::shown(false).contains(&Page::PcSetup) && calm::shown(true).contains(&Page::PcSetup));
    assert!(!Page::Permissions.listed(), "the page that Windows has instead of the macOS permissions: the list is as long as on a Mac");
    // Mended to the new fact: Usage and limits has no row in the list (its plans are on Accounts), so the list is one page shorter.
    // Mended to the new fact (the calm list, counted again): of the 21 pages, Customize is a sheet, the plans have no row (they are on Accounts) and Windows has no page of macOS permissions,
    // so the list is eighteen, as long as a Mac's, and not nineteen.
    // Mended to the new fact (one card for each agent): the Accounts page has no row either (its accounts are a part of the card of each agent), so the list is seventeen.
    assert_eq!(listed.len(), 17);
    assert!(!Page::PcSetup.title().is_empty() && !crate::settings_ui::page_leads::lead_of(Page::PcSetup).is_empty());
}

#[gpui_kit::test]
fn a_word_of_the_lead_finds_the_page_on_a_windows_pc(cx: &mut TestAppContext) {
    let (_guard, _handle, _view) = settings_window(cx, Page::General, &Config::default());
    let _windows = PretendWindows::on();
    // MENDED to the words of the shorter lead (`Check this PC step by step.`): a word of it finds the page.
    for word in ["step", "check"] {
        let hits = crate::settings_ui::page_leads::found_by_lead(word, |_| false);
        assert!(hits.iter().any(|hit| hit.page == Page::PcSetup), "{word:?} should find the page: {:?}", hits.iter().map(|hit| hit.page.name()).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn until_the_first_look_is_in_the_four_steps_say_they_are_looking_and_nothing_is_offered_to_copy(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    let seen = said(cx, &view);
    assert!(seen.contains("  pc-setup: cursio looking; openssh looking; key looking; mac looking\n"), "{seen}");
    let boxes = drawn(cx, handle);
    for step in ["cursio", "openssh", "key", "mac"] {
        assert!(boxes.has(&format!("pc-step-{step}")), "step {step} is not drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("pc-")).collect::<Vec<_>>());
    }
    assert!(boxes.has("pc-setup-check-again"));
    assert!(boxes.0.keys().all(|name| !name.starts_with("pc-setup-copy-")), "nothing to copy before a look has found something");
}

#[gpui_kit::test]
fn the_four_steps_are_drawn_one_under_the_other_and_a_pc_that_is_right_has_only_the_things_to_type_to_copy(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, RIGHT);
    let seen = said(cx, &view);
    assert!(seen.contains("  pc-setup: cursio ready; openssh ready; key ready; mac ready\n"), "{seen}");
    // MENDED to the new fact (the calm list): a step that is right is a line with its state word, and what it found stands under it once it is pressed open.
    assert!(!drawn(cx, handle).has("pc-line-sshd-runs"), "no step is open by itself where all are right");
    for step in ["cursio", "openssh", "key", "mac"] {
        open_step(cx, handle, &view, step);
    }
    let boxes = drawn(cx, handle);
    let tops: Vec<f32> = ["cursio", "openssh", "key", "mac"].iter().map(|step| boxes.at(&format!("pc-step-{step}")).y).collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "the steps stand in their order: {tops:?}");
    for gone in ["pc-setup-copy-cursio", "pc-setup-copy-openssh", "pc-setup-copy-key"] {
        assert!(!boxes.has(gone), "{gone}: a step that is right has no commands");
    }
    for kept in ["pc-setup-copy-host", "pc-setup-copy-address", "pc-setup-copy-command"] {
        assert!(boxes.has(kept), "{kept} is not drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("pc-")).collect::<Vec<_>>());
    }
    for line in ["pc-line-cursio-launcher", "pc-line-sshd-runs", "pc-line-network-private", "pc-line-rule-open", "pc-line-key-place-shared", "pc-line-access-closed"] {
        assert!(boxes.has(line), "{line} is not drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("pc-line-")).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_step_that_is_not_right_offers_its_commands_and_the_step_of_the_mac_waits_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, &stopped_and_keyless());
    let seen = said(cx, &view);
    assert!(seen.contains("  pc-setup: cursio ready; openssh todo; key todo; mac waits\n"), "{seen}");
    assert!(seen.contains("  pc-setup openssh command: Start-Service -Name sshd\n"), "{seen}");
    assert!(seen.contains("  pc-setup key command: Add-Content -Path 'C:\\ProgramData\\ssh\\administrators_authorized_keys'"), "{seen}");
    // MENDED to the new fact: the first step that has something to do is open by itself, and the others are pressed open.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("pc-setup-copy-openssh") && !boxes.has("pc-setup-copy-key"), "only the first step to do is open until another is pressed");
    for step in ["key", "mac"] {
        open_step(cx, handle, &view, step);
    }
    let boxes = drawn(cx, handle);
    assert!(boxes.has("pc-setup-copy-openssh") && boxes.has("pc-setup-copy-key"));
    assert!(!boxes.has("pc-setup-copy-cursio"));
    assert!(boxes.has("pc-setup-copy-host") && boxes.has("pc-setup-copy-command"), "what is to be typed on the Mac is shown while the step waits, so that it can be read first");
}

#[gpui_kit::test]
fn copy_puts_exactly_the_commands_of_the_step_on_the_clipboard_and_says_copied_until_the_page_is_left(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    let broken = stopped_and_keyless();
    found(cx, handle, &view, &broken);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    drawn(cx, handle);
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "a page that is only drawn copies nothing");

    open_step(cx, handle, &view, "key");
    super::cursor_rows::into_view(cx, handle, &view, "pc-setup-copy-openssh");
    click(cx, handle, "pc-setup-copy-openssh");
    assert_eq!(clipboard(cx), Some(commands_of(&broken, 1)), "the commands of step 2, as they are shown");
    assert!(said(cx, &view).contains("  pc-setup copied: pc-setup-copy-openssh\n"));

    super::cursor_rows::into_view(cx, handle, &view, "pc-setup-copy-key");
    click(cx, handle, "pc-setup-copy-key");
    let key = clipboard(cx).expect("the commands of step 3 were copied");
    assert_eq!(key, commands_of(&broken, 2));
    assert!(key.contains(pc_setup::KEY_PLACEHOLDER), "the Mac's key is never made up: the line says where the person puts it");
    assert!(said(cx, &view).contains("  pc-setup copied: pc-setup-copy-key\n"));

    // The page left and entered again says `Copy` again.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Tools, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::PcSetup, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!said(cx, &view).contains("  pc-setup copied:"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_two_things_to_type_on_the_mac_copy_as_the_name_the_address_and_the_line_of_the_settings_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, RIGHT);
    open_step(cx, handle, &view, "mac");
    for (button, text) in [
        ("pc-setup-copy-host", "alice@DESK-4F2K"),
        ("pc-setup-copy-address", "alice@192.168.1.20"),
        ("pc-setup-copy-command", r"command = 'C:\Users\alice\AppData\Local\Programs\Cursio\cursio.cmd'"),
    ] {
        super::cursor_rows::into_view(cx, handle, &view, button);
        click(cx, handle, button);
        assert_eq!(clipboard(cx).as_deref(), Some(text), "{button}");
    }
}

#[gpui_kit::test]
fn a_look_that_found_nothing_says_not_sure_for_every_step_and_offers_only_the_commands_that_are_safe_to_run(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, "");
    let seen = said(cx, &view);
    assert!(seen.contains("  pc-setup: cursio unsure; openssh unsure; key unsure; mac unsure\n"), "{seen}");
    open_step(cx, handle, &view, "openssh");
    open_step(cx, handle, &view, "mac");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("pc-setup-copy-openssh"), "the commands of a step that could not be read are those that change nothing that is already right");
    assert!(!boxes.has("pc-setup-copy-host") && !boxes.has("pc-setup-copy-command"), "no name and no place are known, so nothing is offered to be typed");
}

#[gpui_kit::test]
fn what_the_search_is_given_of_the_page_is_what_its_items_make_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, RIGHT);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::PcSetup, window, cx);
            let mut made = Vec::new();
            crate::settings_ui::searchable(&items, None, &mut made);
            assert_eq!(view.searchable_of(Page::PcSetup), made);
            assert_eq!(made.len(), 5, "the summary row and the four steps");
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_page_is_said_in_russian_when_the_window_speaks_it_and_its_controls_are_the_same(cx: &mut TestAppContext) {
    use crate::i18n::Lang;
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, &stopped_and_keyless());
    open_step(cx, handle, &view, "key");
    let boxes = drawn(cx, handle);
    for name in ["pc-step-cursio", "pc-step-openssh", "pc-step-key", "pc-step-mac", "pc-setup-copy-openssh", "pc-setup-copy-key", "pc-setup-check-again"] {
        assert!(boxes.has(name), "{name} is not drawn in Russian: {:?}", boxes.0.keys().filter(|name| name.starts_with("pc-")).collect::<Vec<_>>());
    }
    let cyrillic = |text: &str| text.chars().any(|letter| ('\u{430}'..='\u{44f}').contains(&letter));
    for (title, detail, ..) in cx.update(|cx| view.read(cx).searchable_of(Page::PcSetup)) {
        assert!(cyrillic(title), "{title:?} has no Russian row");
        assert!(detail.is_empty() || cyrillic(&detail), "{detail:?} has no Russian row");
    }
    assert!(cyrillic(Page::PcSetup.title()) && cyrillic(crate::settings_ui::page_leads::lead_of(Page::PcSetup)));
}
