//! The size of the window that the config file asks for at a first start (a size that was saved wins afterwards, and is fitted to the screens
//! by `WindowState::fitted`). TOML has `inf` and numbers as big as `1e30`, and the floor (`.max`) let them through to `Bounds::centered` and
//! the system's window, which cannot make one (b146). A NaN was always put at the floor by `f32::max`, and still is.

use super::*;

fn size_of(width: &str, height: &str) -> (f32, f32) {
    let config = Config::parse(&format!("[window]\nwidth = {width}\nheight = {height}")).unwrap();
    (config.window.width, config.window.height)
}

#[test]
fn a_window_that_is_asked_to_be_bigger_than_any_screen_is_as_big_as_the_biggest_one() {
    let most = WINDOW_MOST;
    assert!(most.0.is_finite() && most.1.is_finite() && most.0 >= 7680.0 && most.1 >= 4320.0, "an 8K screen is not cut: {most:?}");
    for text in ["inf", "+inf", "1e30", "3.5e38", "1e10", "100000"] {
        assert_eq!(size_of(text, "700"), (most.0, 700.0), "width = {text}");
        assert_eq!(size_of("900", text), (900.0, most.1), "height = {text}");
        assert_eq!(size_of(text, text), most, "both = {text}");
    }
}

#[test]
fn a_window_that_is_asked_for_a_size_that_is_not_a_size_is_at_the_floor_and_a_size_is_kept() {
    // The floor is what it was: the smallest the window works at, and a NaN is put there by `max`.
    for text in ["nan", "+nan", "-nan", "-inf", "-5", "0", "1"] {
        assert_eq!(size_of(text, text), (560.0, 360.0), "both = {text}");
    }
    // What is a size is kept, up to the biggest screen.
    assert_eq!(size_of("900", "700"), (900.0, 700.0));
    assert_eq!(size_of("1180.5", "760.25"), (1180.5, 760.25));
    assert_eq!(size_of("7680", "4320"), (7680.0, 4320.0));
    assert_eq!(Config::parse("").unwrap().window, WindowConfig::default());
}
