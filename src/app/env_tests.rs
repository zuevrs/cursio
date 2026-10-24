//! What the environment says of the window and of the text (`CURSIO_SIZE`, `CURSIO_POS`, `CURSIO_FONT_SIZE`): it is applied over the config
//! file, after the file was put right, so what the file's own check refuses must not come back through it (b146). `nan` and `inf` parse as
//! numbers. These tests give the functions the text: none of them sets a variable of the whole process.

use super::*;

#[test]
fn a_font_size_that_is_not_a_number_is_none_and_one_out_of_its_range_is_held_in_it() {
    // `clamp` hands a NaN on as it is, and a NaN size makes every cell one pixel wide: the file's own check refuses it (`FontConfig::settle`).
    for text in ["nan", "NaN", "+nan", "-nan"] {
        assert_eq!(font_size_of(text), None, "CURSIO_FONT_SIZE={text}");
    }
    for text in ["", " ", "abc", "13px", "1,5", "--3"] {
        assert_eq!(font_size_of(text), None, "CURSIO_FONT_SIZE={text:?}");
    }
    // The ends are the config's own: `inf` is the biggest size and `-inf` the smallest, as `font.size = inf` is in the file.
    assert_eq!(font_size_of("inf"), Some(72.0));
    assert_eq!(font_size_of("-inf"), Some(6.0));
    assert_eq!(font_size_of("1e30"), Some(72.0));
    assert_eq!(font_size_of("0"), Some(6.0));
    assert_eq!(font_size_of("13"), Some(13.0));
    assert_eq!(font_size_of("13.5"), Some(13.5));
}

#[test]
fn a_pair_with_a_number_that_is_not_finite_is_none_and_a_pair_of_numbers_is_kept_as_it_is() {
    for text in ["nan,5", "5,nan", "nan,nan", "inf,5", "5,inf", "-inf,5", "5,-inf", "inf,inf", "+inf, 5", "NaN , 5"] {
        assert_eq!(pair_of(text), None, "{text}");
    }
    // What is not two numbers was never a pair.
    for text in ["", ",", "5", "5,", ",5", "a,b", "5;5", "5 5"] {
        assert_eq!(pair_of(text), None, "{text:?}");
    }
    assert_eq!(pair_of("1180,760"), Some((1180.0, 760.0)));
    assert_eq!(pair_of(" 410 , 500 "), Some((410.0, 500.0)));
    // A place may be off to the left or above (a second screen), and a fraction is a fraction.
    assert_eq!(pair_of("-1200,-30.5"), Some((-1200.0, -30.5)));
    assert_eq!(pair_of("1e3,0"), Some((1000.0, 0.0)));
}

#[test]
fn a_window_size_that_the_environment_says_is_two_finite_numbers_no_bigger_than_the_biggest_screen_and_no_smaller_than_it_is_told() {
    for text in ["nan,500", "500,nan", "inf,500", "500,inf", "nan,nan"] {
        assert_eq!(window_size_of(text), None, "CURSIO_SIZE={text}");
    }
    let most = config::WINDOW_MOST;
    assert_eq!(window_size_of("1e30,1e30"), Some(most));
    assert_eq!(window_size_of("1e30,500"), Some((most.0, 500.0)));
    assert_eq!(window_size_of("500,100000"), Some((500.0, most.1)));
    // The scripts run windows far under the file's floor of 560 by 360 (`410,500`, `200,300`): the environment has no floor.
    assert_eq!(window_size_of("410,500"), Some((410.0, 500.0)));
    assert_eq!(window_size_of("200,300"), Some((200.0, 300.0)));
    assert_eq!(window_size_of("1180,760"), Some((1180.0, 760.0)));
}
