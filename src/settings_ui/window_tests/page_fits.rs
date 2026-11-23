//! A page whose rows all fit in the window does not scroll: its first row stays under the head and the wheel has nothing to move
//! (P3-5 of the third audit: Rail, Computers, Automations, Notifications, Dictation, Projects and Plugins went 36 points down).

use super::welcome_settings::narrow;
use super::*;

/// How far the page can go down, in points, as the body that scrolls says.
fn can_go(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y))
}

/// What a row of a title and a sentence of two lines takes in the settings list: the room above and below it, the title's line, the 2 points
/// between the title and the sentence, and two lines of the sentence's 17.
fn two_line_row() -> f32 {
    2.0 * crate::scale::row_pad(crate::scale::Row::Setting) + super::super::TITLE_LINE + 2.0 + 2.0 * 17.0
}

/// What a row of a title and a sentence of one line takes: `two_line_row` with one line of the sentence.
fn one_line_row() -> f32 {
    2.0 * crate::scale::row_pad(crate::scale::Row::Setting) + super::super::TITLE_LINE + 2.0 + 17.0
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
const GOES_DOWN_AT_640: &[(Page, f32)] = &[(Page::Computers, 46.5), (Page::Dictation, 45.0)];

/// The points a page may go down at a window `width` wide: none, but for the pages of `GOES_DOWN_AT_640` at the narrowest.
fn may_go_down(page: Page, width: f32) -> f32 {
    GOES_DOWN_AT_640.iter().find(|(own, _)| *own == page && width < 700.0).map_or(0.0, |(_, points)| *points)
}

#[gpui_kit::test]
fn a_page_whose_rows_all_fit_has_nothing_to_scroll_at_640_900_and_1000_points(cx: &mut TestAppContext) {
    // Notifications is not in this list since it has nine rows (the two of the banners' buttons, `Buttons on banners` and `Tell me when a
    // limit resets`, are what the seven of before were not): the body of 476 points that a window of 640 has no longer holds them, so the
    // page is measured in the next test, which says by how much it goes down.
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
    // its page: it is longer than the window now, and is measured in the last test of this file, with the pages that are.
    for page in [Page::Computers, Page::Schedules, Page::Dictation, Page::Plugins] {
        for width in [640.0, 900.0, 1000.0] {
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
fn a_mac_that_ssh_names_computers_on_gives_the_computers_page_one_row_of_them_and_it_goes_down_by_no_more_than_that_row(cx: &mut TestAppContext) {
    // The row is the words `From your ssh config` or `Recent SSH hosts` and the chips of the names beside them: a line of 26 points and the gap
    // of 10 before it (a name too many for a line wraps to the next, and the lines say how long the page is). Before design51's lead the page was
    // 388.5 points long with no names, so a body of 476 at 640 had 87.5 to spare: one name made 424.5 and fitted, ten names in the config made
    // 552.5 and went 76.5 points down at 640. Now (mended to the NEW fact, his A835) the page is 402.5 long with no names in a body of 384, so it
    // goes down 18.5 bare, 54.5 with one name (the row's 36) and 182.5 with ten; at 900 and 1000 it fits with all of them. The 16.5 of the gate
    // of b877 is 104 points of names: made on the code before this fix with stand-in files (one name in the config and two long ones in
    // known_hosts, each of those two on a line of its own) and the tests of `page_fits` run in one process.
    // The lines `SSH ROW` say these numbers; a page that goes down by more than the rows it was given has something else on it.
    let host = |name: String, found| crate::machines::SshHost { name, host_name: None, user: None, port: None, proxy_jump: None, found };
    for (found, row, count) in [
        (crate::machines::Found::Config, "From your ssh config", 1),
        (crate::machines::Found::KnownHosts, "Recent SSH hosts", 1),
        (crate::machines::Found::Config, "From your ssh config", 10),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
        let boxes = narrow(cx, handle, 640.0, 900.0);
        let bare_goes = can_go(cx, &view);
        assert!(
            bare_goes < may_go_down(Page::Computers, 640.0) + 0.5,
            "with no ssh names the Computers page fits a body of {:?} at 640 but for the lead of its head, and yet it goes {bare_goes} points down",
            boxes.at("settings-body")
        );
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
        // How far the page with no names goes down at each width (mended to the NEW fact of design51, his A835: its head has a lead now, so the page goes down at 640 even bare, and the
        // row of names is measured on top of that and not against none).
        let bare_over: Vec<f32> = [640.0, 900.0, 1000.0]
            .into_iter()
            .map(|width| {
                narrow(cx, handle, width, 900.0);
                can_go(cx, &view)
            })
            .collect();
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
        for (at, width) in [640.0, 900.0, 1000.0].into_iter().enumerate() {
            let boxes = narrow(cx, handle, width, 900.0);
            assert!(boxes.has("ssh-host-stand-in-box-0"), "the {row} row has no chip for the first name that the test gave, at {width}");
            let over = can_go(cx, &view);
            eprintln!("SSH ROW {row} x {count} at {width}: the page goes {over:.1} points down, in a body of {} points", boxes.at("settings-body").h);
            if count == 1 {
                assert!(
                    over <= bare_over[at] + 36.5,
                    "the {row} row gives the page {} points to go down at {width} (it went {} without it), and it is one row of 26 and a gap of 10",
                    over - bare_over[at],
                    bare_over[at]
                );
            }
        }
    }
}

#[gpui_kit::test]
fn the_notifications_page_goes_down_by_its_grid_and_the_one_row_of_the_counts_and_no_more_and_its_first_row_stays_as_far_under_the_head_as_ever(cx: &mut TestAppContext) {
    // This test said "fits from 900 points" before the row `Dock badge counts` (build105, t3) and the grid of build106 (a heading, a line and a card
    // of a line of ways and four rows of states) were put under the nine rows: the body of these windows is 624 points tall at 900 and at 1,000
    // whatever height they are asked, the nine rows filled it, and the row and the grid are more, so the page goes down at every width now. The pin
    // is mended to that new fact and not loosened: it goes down by the grid and the one row (a row is under 64) and no more (the card, and a heading
    // and a line that are not 100 points between them), and its first row stands as far under the head as it did where the page fitted, so a stray
    // offset such as P3-5 was would still show.
    // Mended again to the NEW fact of build137 (t3): the row `Go on when a limit resets` stands last among the rows of the banners and its sentence
    // takes two lines at 900 (a row of 76 points: the red run said 426 points down at 900 against the old bound of 350, which is that row and nothing
    // else), so the bound is the old one with a row of two lines added, `two_line_row` below, and not a looser number.
    // Mended to the NEW fact (design51, his A835): the page goes down by more at every width, and by exactly what the new look put on it: the body is shorter by what
    // the head took for the page's lead (the gap under the title, the lead's lines, the room under it: read off the drawn `settings-lead`), the first card has its name over
    // it (a line of `LABEL_LINE` and `LABEL_TO_CARD` under it) and the grid's name has 10 points more room round it (36 over and 8 under, where it was 26 and 4). The bound is the
    // old one with those three added, `grown`, and not a looser number.
    // Mended to the NEW fact (b2336): the row `Stay quiet in a Focus` stands first under the grid, a title and a sentence of one line at 900, so the page goes down by that row more: the bound is the
    // old one with `one_line_row()` added, and not a looser number.
    // Mended to the NEW fact (b2025): the row `Sound volume` is the fourth row of the first card, a title and a sentence of a line or two, so the page goes down by one row more
    // at every width: the bound is the old one with a row of two lines added, `sound_volume_row`, and not a looser number.
    // Mended to the NEW fact (b2780): the row `Warn when a limit is near` stands with the rows of the banners, a title and a sentence of a line or two, so the page goes down by one
    // row more at every width: the bound is the old one with a row of two lines added, `limit_near_row`, and not a looser number.
    const FIRST_NAME: f32 = rhythm::LABEL_LINE + rhythm::LABEL_TO_CARD;
    const GRID_NAME_MORE: f32 = 10.0;
    let sound_volume_row = two_line_row();
    let limit_near_row = two_line_row();
    let grown = |boxes: &Drawn| rhythm::LEAD_GAP + boxes.at("settings-lead").h + rhythm::LEAD_FOOT + FIRST_NAME + GRID_NAME_MORE;
    let card = super::super::notify_grid::card_height();
    let mut head_gap = Vec::new();
    let mut by_the_grid = 0.0;
    let mut grown_at_1000 = 0.0;
    for width in [900.0, 1000.0] {
        let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
        let boxes = narrow(cx, handle, width, 900.0);
        let over = can_go(cx, &view);
        grown_at_1000 = grown(&boxes);
        assert!(
            over > card && over <= card + 100.0 + 64.0 + two_line_row() + one_line_row() + sound_volume_row + limit_near_row + grown_at_1000 + 0.5,
            "the Notifications page of a body of {:?} at {width} goes {over} points down, the grid's card is {card} tall, a row of two lines is {} and a row of one line is {}",
            boxes.at("settings-body"),
            two_line_row(),
            one_line_row()
        );
        head_gap.push(boxes.at("settings-row-banners").y - boxes.at("settings-body").y);
        by_the_grid = over;
    }
    // At 640 the row of the pages takes two lines and the body is 476 points: the page goes down by what does not fit, which is no more than
    // what it goes down by at 1,000 (the grid and the row of the Dock's counts are in that), the two rows that were added to the page before
    // them (116), and the lines that the narrower page wraps (build106's red run said 422 points, which is 274 of the grid and 148; the bound
    // leaves 44 for the wrapping and no more).
    // Mended to the NEW fact (build242, item 3): General is a fourteenth chip in that row, and at 640 the row takes THREE lines where it took two, 28 points more, so the
    // body is 448 points and the page goes down by 28 more than it did: the bound is the old one with a line of the row added, `ONE_MORE_LINE_OF_CHIPS`, and no looser.
    const ONE_MORE_LINE_OF_CHIPS: f32 = 28.0;
    // Mended to the NEW fact (b2703): the page `Places` is a nineteenth chip, and at 640 the row takes FOUR lines where it took three, 28 points more again (the body is 356 points and the
    // page goes down by 922 at 640), so the bound has the line of chips twice, and is no looser.
    const LINES_OF_CHIPS_MORE: f32 = 2.0 * ONE_MORE_LINE_OF_CHIPS;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let boxes = narrow(cx, handle, 640.0, 900.0);
    let (body, first) = (boxes.at("settings-body"), boxes.at("settings-row-banners"));
    let over = can_go(cx, &view);
    // The lead may take another line at 640 than it does at 1,000: the body is shorter by that line, and the page goes down by it.
    let more_lead = grown(&boxes) - grown_at_1000;
    assert!(
        over > by_the_grid && over <= by_the_grid + 116.0 + 44.0 + LINES_OF_CHIPS_MORE + more_lead,
        "the page of {body:?} goes {over} points down, and {by_the_grid} at 1000"
    );
    assert!(same(first.y - body.y, head_gap[0]), "the first row {first:?} is {} under the head of {body:?}, and {} at 900", first.y - body.y, head_gap[0]);
}

#[gpui_kit::test]
fn a_page_that_is_longer_than_the_window_still_scrolls_by_what_does_not_fit(cx: &mut TestAppContext) {
    // The measure is not blind: where the rows are more than the room, the page goes down by them, in a short window and in a tall one.
    for (page, width, height) in
        [(Page::Appearance, 900.0, 600.0), (Page::Terminal, 900.0, 600.0), (Page::Shortcuts, 640.0, 600.0), (Page::Rail, 640.0, 900.0), (Page::Projects, 900.0, 600.0)]
    {
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        let boxes = narrow(cx, handle, width, height);
        let body = boxes.at("settings-body");
        let over = can_go(cx, &view);
        assert!(over > 20.0, "the {page:?} page is longer than a body of {body:?}, and yet it goes only {over} points down");
        // And what is below the body is reached by the wheel: the page is as long as the body and the way down say.
        assert!(page_length(cx, &view, body) > body.h + 20.0);
    }
}
