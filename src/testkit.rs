//! Desktop fixtures extend the shared test utilities and engine stand-ins.
pub(crate) use cursio_core::testkit::*;

/// Displays with the task bar along each edge in turn, the windows that the tests of the places of new windows start from, and where Windows puts a window that is asked for at a place (the window's tests only).
#[cfg(feature = "gui")]
pub mod bars;
#[cfg(feature = "gui")]
pub mod keys;
#[cfg(all(windows, feature = "gui"))]
pub mod recorder;
/// What a look is, as values that two windows and two moments are compared by: the Terminal, the code and the chrome of a window, and what the component library paints with (the window tests that follow a look from one window to another).
#[cfg(all(feature = "gui", feature = "offscreen"))]
pub mod look_surfaces;
/// A TIFF written by hand with as many directories as a test asks for (the sheets of a scan, the small copy and the picture of a camera's raw file).
#[cfg(feature = "gui")]
pub mod tiff_pages;
/// The steps of a window test that its files each wrote again for themselves: time passes and the window draws, the pointer moves, goes down and comes up, keys are pressed.
#[cfg(feature = "offscreen")]
pub mod steps;
/// The chord that a window test presses for a shortcut (`secondary`: Command on a Mac, Control elsewhere).
#[cfg(feature = "gui")]
pub mod chords;

#[cfg(unix)]
pub mod fake_update {
    pub use cursio_core::testkit::fake_update::*;
    use crate::agent_update_run::Way;
    use std::path::Path;
    use std::time::Duration;

    /// The way that a line is run in, with these folders on its PATH in their order and the time that it is given: a plain shell, so that no startup file of whoever runs the test is read.
    pub fn way(folders: &[&Path], within: Duration) -> Way {
        let path = std::env::join_paths(folders).expect("folders that make a PATH");
        Way::stand_in("/bin/sh", &["-c"], within).with_path(Path::new(&path))
    }
}

#[cfg(feature = "gui")]
pub(crate) mod browser {
    pub(crate) mod native {
        #[cfg(feature = "gui")]
        pub(crate) use crate::browser::native::seam;
    }
}

/// Match the services of the enclosing test binary. Standalone engine tests need only default hooks.
pub(crate) fn host_hooks() -> crate::host::Hooks {
    #[cfg(feature = "gui")]
    { crate::host_gui::hooks() }
    #[cfg(not(feature = "gui"))]
    { crate::host::Hooks::default() }
}
