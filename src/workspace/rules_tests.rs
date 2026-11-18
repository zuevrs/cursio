//! The rules that the window's controls, menus and empty states follow, one test for each promise (`fix2_controls_menus`): what the three
//! cuts left behind, the 24 points of a hit, the height of a row, the words of a menu. A window of GPUI's test platform holds a workspace
//! whose panes are stand-ins (`door_tests::quiet_workspace`); no agent runs and nothing is spawned.

mod cuts_tests;
mod ghost_tests;
mod hit_tests;
mod marks_tests;
mod menus_tests;
mod palette_tests;
mod rows_tests;
mod shadows_tests;
mod palette_words_tests;
mod palette_foot_tests;
mod palette_scroll_tests;
mod palette_fits_tests;
mod palette_text_tests;
