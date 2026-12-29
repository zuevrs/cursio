//! The programs that an agent's card names as its own machinery (`VendorAcpQuirks::own_programs`): only what was seen to begin in a command's call and stay to the end of the session.

use super::VendorId;

#[test]
fn only_opencode_names_a_program_of_its_own_and_it_is_the_manager_of_its_terminals() {
    for vendor in VendorId::ALL.iter().copied() {
        let names = vendor.spec().acp_quirks.own_programs();
        if vendor == VendorId::OpenCode {
            assert_eq!(names, ["opencode-pty"]);
        } else {
            assert!(names.is_empty(), "{vendor:?}: {names:?}");
        }
    }
}
