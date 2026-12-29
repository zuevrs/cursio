//! The serials that the scheduler keeps of the panes it has seen (`Live.serials`) are kept for the panes that are listed, and no more
//! (`night_unbounded_growth`): a pane's number is never given again, so an entry for a pane that is gone is read by no one.

use super::*;
use crate::wire::pane_info_for_test;

#[test]
fn the_serial_of_a_pane_that_is_gone_is_forgotten_and_the_others_stay() {
    let mut serials: HashMap<u32, u64> = HashMap::from([(1, 10), (2, 20), (3, 30)]);
    let listed = [pane_info_for_test(1), pane_info_for_test(3)];
    forget_gone(&mut serials, &listed);
    assert_eq!(serials, HashMap::from([(1, 10), (3, 30)]), "pane 2 is gone, 1 and 3 keep what they said");
}

#[test]
fn a_manager_that_opens_and_closes_helpers_for_a_hundred_weeks_keeps_no_serial_of_them() {
    // 3,500 helpers a week at the heavy pace, a hundred weeks of it: one pane that stays and one new helper at each look.
    let mut serials: HashMap<u32, u64> = HashMap::new();
    let mut most = 0;
    for look in 0..350_000u32 {
        let listed = [pane_info_for_test(1), pane_info_for_test(look + 2)];
        for pane in &listed {
            serials.insert(pane.id, u64::from(look));
        }
        forget_gone(&mut serials, &listed);
        most = most.max(serials.len());
    }
    assert_eq!(most, 2, "{most} serials were kept at once, for two panes");
}
