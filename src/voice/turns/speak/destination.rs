//! Bind delayed synthesis to the output selected when the text was submitted.
//! Device class alone cannot distinguish two headsets.
#[cfg(target_os = "macos")]
type Device = (u32, Option<u32>);
#[cfg(not(target_os = "macos"))]
type Device = String;

pub(super) struct Destination {
    original: Option<Device>,
    read: Box<dyn Fn() -> Option<Device>>,
}

impl Destination {
    pub(super) fn capture() -> Self {
        #[cfg(target_os = "macos")]
        let read = super::super::route::playback_device;
        #[cfg(windows)]
        let read = super::windows::watch_output();
        #[cfg(not(any(windows, target_os = "macos")))]
        let read = || None;
        Self { original: read(), read: Box::new(read) }
    }

    pub(super) fn changed(&self) -> bool {
        self.original != (self.read)()
    }

    #[cfg(test)]
    pub(super) fn stable() -> Self {
        Self { original: None, read: Box::new(|| None) }
    }

    #[cfg(test)]
    pub(super) fn switched() -> Self {
        Self { original: Some(Device::default()), read: Box::new(|| None) }
    }
}
