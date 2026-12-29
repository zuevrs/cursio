//! The step that types into a field of the form of an Automation (b893): the scene `golden_automation_agents` could not draw the line under the agent field for a
//! word that no card names, because `type` goes to the focused pane and never into the form, and the harness had no step for its fields (r185 took the two pictures
//! out). The header names the step with each field that it takes, and the step is an arm of the match; what the step does to the form is pinned by
//! `settings_ui::window_tests::automation_field_step`.

#[test]
fn the_header_names_the_step_that_types_into_the_form_of_an_automation_with_each_field_it_takes() {
    let source = crate::testkit::tree::read("src/harness.rs");
    let line = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .find(|line| line.starts_with("//! settingsautomation "))
        .expect("the header of the harness has the step `settingsautomation`");
    for field in ["name", "when", "project", "agent", "prompt", "command"] {
        assert!(line.contains(&format!("`{field}`")), "the header's line for the step does not name the field `{field}`: {line}");
    }
    assert!(source.contains("\"settingsautomation\" => {"), "the step is an arm of the match, or a script that says it is told nothing");
}
