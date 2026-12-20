//! Which of the pictures held go (`which_go`): the same as the count of them (`how_many_go`) where the list grows older one way, and past a picture that may not go where it does not.

use super::*;

/// A room of four pictures or a hundred bytes, of which the last two are never let go of and a picture drawn within two seconds does not go.
const TIGHT: Room = Room { most: 4, safe: 2, most_bytes: 100, recent: Duration::from_secs(2) };
const LONG_AGO: Duration = Duration::from_secs(60);
const NOW: Duration = Duration::from_secs(0);

#[test]
fn a_list_that_grows_older_one_way_lets_go_of_the_pictures_that_the_count_of_them_says() {
    let lists = [
        vec![(10, LONG_AGO); 7],
        vec![(40, LONG_AGO); 4],
        vec![(90, LONG_AGO); 3],
        vec![(10, LONG_AGO), (10, LONG_AGO), (10, NOW), (10, NOW), (10, NOW), (10, NOW)],
    ];
    for held in lists {
        let gone = how_many_go(&held, TIGHT);
        assert_eq!(which_go(&held, TIGHT), (0..gone).collect::<Vec<_>>(), "{held:?}");
    }
}

#[test]
fn a_picture_that_may_not_go_does_not_keep_the_ones_drawn_after_it_from_going() {
    // The third was drawn a moment ago (a Thread that has stopped drawing), the others long ago: seven are held and four stay.
    let held = vec![(10, LONG_AGO), (10, LONG_AGO), (10, NOW), (10, LONG_AGO), (10, LONG_AGO), (10, LONG_AGO), (10, LONG_AGO)];
    assert_eq!(which_go(&held, TIGHT), vec![0, 1, 3], "the oldest of those that may go, and the one that may not stays");
    assert_eq!(how_many_go(&held, TIGHT), 2, "the count stops at the first that may not go");
}

#[test]
fn what_is_drawn_lately_and_the_last_few_are_never_let_go_of() {
    assert_eq!(which_go(&[(10, NOW); 9], TIGHT), Vec::<usize>::new(), "all of it is in view");
    assert_eq!(which_go(&[(60, LONG_AGO); 2], TIGHT), Vec::<usize>::new(), "the last two stay whatever they weigh");
    assert_eq!(which_go(&[], TIGHT), Vec::<usize>::new());
}
