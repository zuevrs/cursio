//! The list `more_mods.in`: a module declared there is a child of the window's module, as one declared in the long list of `workspace.rs` is, and it is the one line that a module needs.

#[test]
fn a_module_declared_in_the_added_list_is_a_child_of_the_window_module() {
    assert!(module_path!().ends_with("::workspace::more_mods_tests"), "the module is at {}, not under the window's module", module_path!());
}
