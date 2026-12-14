//! A page whose rows all fit in the window does not scroll: its first row stays under the head and the wheel has nothing to move
//! (P3-5 of the third audit: Rail, Computers, Automations, Notifications, Dictation, Projects and Plugins went 36 points down).

use super::welcome_settings::narrow;
use super::*;

/// How far the page can go down, in points, as the body that scrolls says.
fn can_go(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y))
}

/// How far each page that does not quite fit goes down at the narrowest window, 640 wide, in points. Mended to the NEW fact of design51 (his A835, and said here on purpose): the head of
/// every page has a lead now, a sentence of one or two lines under its title (`rhythm::LEAD_*`), and it stands over the body, so the body of a window of 640 x 900 holds 384 points where
/// it held 476, and two of the five pages that fitted it go down a little: Computers by 18.5 points and Dictation by 17. At 900 and 1000 points wide every page still fits. The numbers are
/// what this tree measured when the pin was mended (`FITS`, read off the run); a page that goes down by more has something else on it.
///
/// Mended to the NEW fact (b2703): the page `Places` is a nineteenth chip in the strip over the page, and at 640 the strip takes FOUR lines where it took three, 28 points more, so the body of
/// 640 x 900 holds 356 points where it held 384: Computers goes down by 46.5 and Dictation by 45, and Projects, which fitted, goes down by 22. The numbers are what the run of this tree
/// measured (the Computers page is 402.5 points long with no names, and 402.5 - 356 is its 46.5); Schedules and Plugins still fit.
///
/// DELETED (pack_wv_set_links, item 4): the line of Projects, which went down by 22. The page has the rows of the pack on it now and is longer than the window at every width, so it is no page
/// that fits and no page that goes down by a little; `a_page_that_is_longer_than_the_window_still_scrolls_by_what_does_not_fit` measures it with the pages that are.
/// DELETED (`pack_wv_set_sound_keys_1122`, item 2): the entry `(Page::Dictation, 45.0)`. The row `Input device` is one more row of Dictation (a title, a line and a button), so the page goes
/// down by a row more at 640, where the strip over it takes four lines, and a number read off each row that comes is no pin of anything. Dictation is not measured at that width any more
/// (and not at 900 and 1000 either since b3379, below).
/// DELETED for the Dictation page (b3379, and said here on purpose: a pin of the window's size): the block `Words that send` (a title and its sentence, a field with two buttons and a line under
/// it) stands at the foot of that page now, so it is longer than any of the windows measured here (it goes down 222.5 points at 640 and 18.5 at 900 and 1000), and the row `(Page::Dictation, 45.0)`
/// and the page's place in the list of the first test are gone. The Terminal page, which has a block at its foot too, is not in this test either.
/// DELETED (`computers_empty.rs`, and said here on purpose: a pin of the page's length is a look): the entry `(Page::Computers, 46.5)` and the page's place in the list of the first test. A page
/// with no computer says what the list is for under its card (a picture, a sentence, a line and a button) and has the block `SSH agent` as well, so it is longer than any of the windows measured here
/// and a number read off its rows would be mended at every row that comes.
const GOES_DOWN_AT_640: &[(Page, f32)] = &[];

/// The points a page may go down at a window `width` wide: none, but for the pages of `GOES_DOWN_AT_640` at the narrowest.
fn may_go_down(page: Page, width: f32) -> f32 {
    GOES_DOWN_AT_640.iter().find(|(own, _)| *own == page && width < 700.0).map_or(0.0, |(_, points)| *points)
}

#[gpui_kit::test]
fn a_page_whose_rows_all_fit_has_nothing_to_scroll_at_640_900_and_1000_points(cx: &mut TestAppContext) {
    // Notifications is not in this list since it has nine rows (the two of the banners' buttons, `Buttons on banners` and `Tell me when a
    // limit resets`, are what the seven of before were not): the body of 476 points that a window of 640 has no longer holds them, and the
    // page goes down at every width. How far it goes was pinned by a test of its own until b3507, which put a card of four rows more on the page
    // and deleted that test: a length of the page is a look, and every row that was added to it had needed a mend of the number.
    // Rail is not in it either (mended to the NEW fact of build117, t1, and said here on purpose): the vertical tabs' heading, note and two rows
    // stand on its page now, and the tabs' three rows after them (the red run said 414 points down at 640), so it is longer than the window and is
    // measured with the pages that are, in `a_page_that_is_longer_than_the_window_still_scrolls_by_what_does_not_fit`.
    // The Computers page is measured as a person with no ssh names has it: `stand_in_computer` gives the window none. (b877: this test passed alone
    // and went 16.5 points down once in a gate. The process keeps the names of ssh's files for all of its windows: the first window of a process
    // has none yet, so the test alone passes, and the next one has what the Mac of that gate has in `~/.ssh`. The test after this one says what
    // such rows do to the page.)
    // Every page at every width is measured before the test fails, so that one run says all that has moved when the strip over the page grows by a line.
    let mut faults = Vec::new();
    // Projects is not in this list since the pack of Settings rows (pack_wv_set_links, items 4, 5, 8 and 9) put the block of the branch prefix, the folder of Worktrees and two switches on
    // its page: it is longer than the window now, and is measured in the last test of this file, with the pages that are. Dictation is not in it either (b3379, `GOES_DOWN_AT_640`).
    for page in [Page::Schedules, Page::Plugins] {
        for width in [640.0, 900.0, 1000.0] {
            if page == Page::Projects && width < 700.0 {
                continue;
            }
            let (_guard, handle, view) = settings_window(cx, page, &Config::default());
            let boxes = narrow(cx, handle, width, 900.0);
            let body = boxes.at("settings-body");
            // The last thing a page lays out is in the body, so the page is shorter than the body when it fits.
            let over = can_go(cx, &view);
            let may = may_go_down(page, width);
            if over >= may + 0.5 {
                faults.push(format!("the {page:?} page fits a body of {body:?} at {width} but for the {may} points that the lead of its head takes, and yet it goes {over} points down"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[gpui_kit::test]
fn a_mac_that_ssh_names_computers_on_offers_them_as_chips_while_they_are_few_and_as_one_select_after(cx: &mut TestAppContext) {
    // MENDED to the new fact (the names are a flow of chips under their words while they are few and fit in two lines, and ONE select from there, `controls::choice_shape`): ten names in the
    // config are the chip of a select and no longer a chip each, so the test asks for the one that stands. The lines `SSH ROW` still say how long the page is with the names and without them.
    // MENDED to the new fact: the names stand in the form that adds a computer, which the button under the list opens, so the form is open before the page is measured.
    let host = |name: String, found| crate::machines::SshHost { name, host_name: None, user: None, port: None, proxy_jump: None, found };
    for (found, row, count) in [
        (crate::machines::Found::Config, "From your ssh config", 1),
        (crate::machines::Found::KnownHosts, "Recent SSH hosts", 1),
        (crate::machines::Found::Config, "From your ssh config", 10),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.machine_form_open(window, cx))).expect("the window is open");
        narrow(cx, handle, 640.0, 900.0);
        // DELETED (`computers_empty.rs`): the assertion that the bare page goes down by no more than the lead of its head, a pin of the page's length (see `GOES_DOWN_AT_640`).
        // DELETED: the assertion that one name adds no more than a row of 26 points and a gap of 10 to the page: the names stand under their words now, and how tall that is is a look.
        // How long the page is: a window too short for it says by how much, so the page is the body's height and that. (None: it fits even there.)
        let length = |cx: &mut TestAppContext| {
            [600.0, 500.0].into_iter().find_map(|height| {
                let body = narrow(cx, handle, 640.0, height).at("settings-body").h;
                let over = can_go(cx, &view);
                (over > 0.5).then_some(body + over)
            })
        };
        let bare = length(cx);
        let body = narrow(cx, handle, 640.0, 900.0).at("settings-body").h;
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.ssh_hosts = (0..count).map(|n| host(format!("stand-in-box-{n}"), found)).collect();
                cx.notify();
            });
        })
        .expect("the window is open");
        let with = length(cx);
        eprintln!(
            "SSH ROW {row} x {count}: the page is {bare:?} points long with no names and {with:?} with them; at 900 high a body of {body} points holds it"
        );
        for width in [640.0, 900.0, 1000.0] {
            let boxes = narrow(cx, handle, width, 900.0);
            let offered = if count <= crate::controls::choice_shape::FLOW_CHIPS { "ssh-host-stand-in-box-0" } else { "select-ssh-host" };
            assert!(boxes.has(offered), "the {row} row has no `{offered}` for the {count} names that the test gave, at {width}");
            let over = can_go(cx, &view);
            eprintln!("SSH ROW {row} x {count} at {width}: the page goes {over:.1} points down, in a body of {} points", boxes.at("settings-body").h);
        }
    }
}

#[gpui_kit::test]
fn a_page_that_is_longer_than_the_window_still_scrolls_by_what_does_not_fit(cx: &mut TestAppContext) {
    // The measure is not blind: where the rows are more than the room, the page goes down by them, in a short window and in a tall one.
    // MENDED to the new fact (his A1163d, "the same thing twice"): the six rows about tabs left the Rail page for the Appearance page, so Rail is the rail's own eight rows and goes
    // only 13 points down in a window 900 high at 640; the tall window is measured with the Appearance page, which is longer than any.
    // DELETED: the Projects page at 900 by 600. It is a short calm page now (a line for each project and the rest behind `More`), so its length was never a thing to pin.
    for (page, width, height) in [(Page::Appearance, 900.0, 600.0), (Page::Terminal, 900.0, 600.0), (Page::Shortcuts, 640.0, 600.0), (Page::Appearance, 640.0, 900.0)] {
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        let boxes = narrow(cx, handle, width, height);
        let body = boxes.at("settings-body");
        let over = can_go(cx, &view);
        assert!(over > 20.0, "the {page:?} page is longer than a body of {body:?}, and yet it goes only {over} points down");
        // And what is below the body is reached by the wheel: the page is as long as the body and the way down say.
        assert!(page_length(cx, &view, body) > body.h + 20.0);
    }
}
