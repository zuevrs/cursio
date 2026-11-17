//! The Classic look on Windows lays its own solid ground over the whole window and sees through nothing (`glass::sees_through`), so the system is asked to draw nothing behind it:
//! a material that is covered is a material that is paid for and never seen, and it shows only where the ground does not reach (the edge of a window that is being resized, the
//! frame while it opens). The Glass look keeps its blur.

use super::*;

/// The builds that the plan is read on: before acrylic, the first with it, the last of Windows 10, the first of Windows 11, the build before Mica and the first with it, the newest
/// that was looked at, one that is not made yet, and the end of what a number can be.
const BUILDS: [u32; 10] = [0, 16299, 17763, 19045, 22000, 22620, 22621, 26200, 30000, u32::MAX];

#[test]
fn a_classic_window_is_asked_for_no_material_on_any_build_and_a_glass_window_keeps_its_blur() {
    for build in BUILDS {
        assert_eq!(windows_backdrop(build, true, InterfaceStyle::Classic), Backdrop::Solid, "build {build}: Classic covers what is behind it, so nothing is asked of the system");
        let blur = if build >= ACRYLIC_FROM_BUILD { Backdrop::Acrylic } else { Backdrop::Solid };
        assert_eq!(windows_backdrop(build, true, InterfaceStyle::Glass), blur, "build {build}: Glass is the blur where the build has it");
    }
}
