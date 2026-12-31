//! A single frame from the window the person picked. Screen coordinates are
//! used to check the approval and never to locate pixels in a desktop image.

use super::backend::{Hwnd, Rect};
use super::geometry::{Geometry, believed_dpi};
use super::identity::{Identity, Live};

pub(super) const CAPTURE_MS: u64 = 3500;
const MAX_BYTES: usize = 128 * 1024 * 1024;
const TICKS_PER_MS: i64 = 10_000;

struct Source<'a> {
    identity: &'a Identity,
    bounds: Rect,
    dpi: u32,
}

impl<'a> Source<'a> {
    fn new(identity: &'a Identity, geometry: &Geometry) -> Option<Self> {
        let bounds = geometry.window;
        if identity.hwnd == 0 || identity.pid == 0 || identity.started == 0 || identity.thread == 0
            || !believed_dpi(geometry.dpi) || bounds.is_empty() || bounds.area() > (MAX_BYTES / 4) as i64 {
            return None;
        }
        Some(Self { identity, bounds, dpi: geometry.dpi })
    }

    fn size(&self) -> (i32, i32) { (self.bounds.w, self.bounds.h) }

    fn hwnd(&self, live: &Live) -> Option<Hwnd> {
        let window = &live.window;
        (window.rect == self.bounds && window.dpi == self.dpi
            && window.visible && window.enabled && !window.minimized && !window.cloaked && !window.capture_blocked
            && window.root == self.identity.hwnd && window.pid == self.identity.pid
            && Identity::of(window, &live.process) == *self.identity && !live.process.protected).then_some(self.identity.hwnd)
    }

    /// The frame pool can retain its original size while the content changes.
    /// No part of a clipped frame or an undefined margin can be sent.
    fn frame(self, content: (i32, i32), start: i64, captured: i64, now: i64) -> Option<Frame<'a>> {
        (content == self.size() && start > 0 && captured >= start && fresh(captured, now))
            .then_some(Frame { source: self, captured })
    }
}

struct Frame<'a> {
    source: Source<'a>,
    captured: i64,
}

impl Frame<'_> {
    fn handoff(&self, live: &Live, item: (i32, i32), closed: bool, now: i64) -> Option<()> {
        self.source.hwnd(live)?;
        (!closed && item == self.source.size() && fresh(self.captured, now)).then_some(())
    }
}

fn fresh(captured: i64, now: i64) -> bool {
    captured > 0 && now >= captured && now - captured < CAPTURE_MS as i64 * TICKS_PER_MS
}

/// Ask for only the initialized pixels of each mapped row, never its padding.
fn rgba(width: usize, height: usize, pitch: usize, mut copy: impl FnMut(usize, &mut [u8]) -> Option<()>) -> Option<Vec<u8>> {
    let row = width.checked_mul(4)?;
    let length = row.checked_mul(height)?;
    if length == 0 || length > MAX_BYTES || pitch < row || pitch.checked_mul(height)? > isize::MAX as usize {
        return None;
    }
    let mut pixels = vec![0; length];
    for (y, line) in pixels.chunks_exact_mut(row).enumerate() {
        copy(y * pitch, line)?;
        for pixel in line.chunks_exact_mut(4) { pixel.swap(0, 2); }
    }
    Some(pixels)
}

#[cfg(not(test))]
pub(super) use native::{Picture, capture_window};

#[cfg(not(test))]
mod native {
    use super::*;
    use super::super::{backend::Backend, identity, platform, system::System};
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc};
    use std::time::Duration;
    use windows::Foundation::TypedEventHandler;
    use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
    use windows::Graphics::DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat};
    use windows::Graphics::SizeInt32;
    use windows::Win32::Foundation::{E_NOINTERFACE, HMODULE, HWND};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice};
    use windows::Win32::System::WinRT::{
        Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
        Graphics::Capture::IGraphicsCaptureItemInterop, RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
    };
    use windows::core::{IInspectable, Interface, factory};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceCounter(value: *mut i64) -> i32;
        fn QueryPerformanceFrequency(value: *mut i64) -> i32;
    }

    /// WGC's SystemRelativeTime is QPC expressed in 100 ns units.
    fn ticks() -> Option<i64> {
        let (mut counter, mut hz) = (0, 0);
        // SAFETY: both outputs are writable LARGE_INTEGER values.
        unsafe {
            if QueryPerformanceFrequency(&mut hz) == 0 || hz <= 0 || QueryPerformanceCounter(&mut counter) == 0 {
                return None;
            }
        }
        i64::try_from(i128::from(counter) * 10_000_000 / i128::from(hz)).ok()
    }

    pub(in crate::screen::attended_win) struct Picture {
        pub width: u32,
        pub height: u32,
        pub data: String,
        captured: i64,
        until: u64,
        closed: Arc<AtomicBool>,
    }

    impl Picture {
        pub(in crate::screen::attended_win) fn current(&self) -> bool {
            System.now() < self.until && ticks().is_some_and(|now| fresh(self.captured, now))
                && !self.closed.load(Ordering::Acquire)
        }
    }

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: balances this worker's successful RoInitialize after all proxies drop.
            unsafe { RoUninitialize() }
        }
    }

    fn size(value: SizeInt32) -> (i32, i32) { (value.Width, value.Height) }

    pub(in crate::screen::attended_win) fn capture_window(
        identity: &Identity, geometry: &Geometry, until: u64, verify: impl Fn() -> Option<Live>,
        encode: impl FnOnce(&[u8]) -> Option<(u32, u32, String)>,
    ) -> Option<Picture> {
        let source = Source::new(identity, geometry)?;
        // SAFETY: the provider runs on its own thread. UIA also uses the MTA.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).ok()? };
        let _apartment = Apartment;
        if !GraphicsCaptureSession::IsSupported().ok()? { return None }
        let device = device()?;
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().ok()?;
        let before = verify()?;
        let hwnd = HWND(usize::try_from(source.hwnd(&before)?).ok()? as *mut _);
        // SAFETY: only the verified top-level HWND enters this factory.
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd).ok()? };
        let closed = Arc::new(AtomicBool::new(false));
        let signal = closed.clone();
        let token = item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
            signal.store(true, Ordering::Release);
            Ok(())
        })).ok()?;
        let result = (|| {
            // Recheck the process after binding the item and subscribing to
            // closure, before starting capture on a possibly recycled HWND.
            let bound = identity::verify(&System, identity, Some(&before.window.class)).ok()?;
            source.hwnd(&bound)?;
            let initial = item.Size().ok()?;
            if size(initial) != source.size() || closed.load(Ordering::Acquire) { return None }
            let (frame, pixels) = one_frame(source, &item, initial, &device, until, &closed)?;
            let (width, height, data) = encode(&pixels)?;
            drop(pixels);
            let after = verify()?;
            frame.handoff(&after, size(item.Size().ok()?), closed.load(Ordering::Acquire), ticks()?)?;
            Some(Picture { width, height, data, captured: frame.captured, until, closed })
        })();
        item.RemoveClosed(token).ok()?;
        result.filter(Picture::current)
    }

    fn device() -> Option<IDirect3DDevice> {
        let mut device = None;
        // SAFETY: the default hardware adapter and a single owned device output.
        unsafe {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None, D3D11_SDK_VERSION, Some(&mut device), None, None).ok()?;
            let dxgi: IDXGIDevice = device?.cast().ok()?;
            CreateDirect3D11DeviceFromDXGIDevice(&dxgi).ok()?.cast().ok()
        }
    }

    struct Stream {
        pool: Direct3D11CaptureFramePool,
        session: Option<GraphicsCaptureSession>,
        arrived: Option<i64>,
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            if let Some(token) = self.arrived { let _ = self.pool.RemoveFrameArrived(token); }
            if let Some(session) = &self.session { let _ = session.Close(); }
            let _ = self.pool.Close();
        }
    }

    fn one_frame<'a>(
        source: Source<'a>, item: &GraphicsCaptureItem, initial: SizeInt32, device: &IDirect3DDevice, until: u64, closed: &AtomicBool,
    ) -> Option<(Frame<'a>, Vec<u8>)> {
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, initial).ok()?;
        let mut stream = Stream { pool, session: None, arrived: None };
        stream.session = Some(stream.pool.CreateCaptureSession(item).ok()?);
        let session = stream.session.as_ref()?;
        session.SetIsCursorCaptureEnabled(false).ok()?;
        // Older versions have no secondary-window feature at all.
        if let Err(error) = session.SetIncludeSecondaryWindows(false)
            && error.code() != E_NOINTERFACE { return None }
        let (send, receive) = mpsc::sync_channel(1);
        let ready = TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
            let _ = send.try_send(());
            Ok(())
        });
        stream.arrived = Some(stream.pool.FrameArrived(&ready).ok()?);
        let active = || System.now() < until && !platform::interrupted() && !closed.load(Ordering::Acquire);
        if !active() { return None }
        let start = ticks()?;
        session.StartCapture().ok()?;
        loop {
            if !active() { return None }
            let remaining = until.checked_sub(System.now())?.min(25);
            match receive.recv_timeout(Duration::from_millis(remaining)) {
                Ok(()) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
            }
        }
        let next = stream.pool.TryGetNextFrame().ok()?;
        let result = (|| {
            let frame = source.frame(size(next.ContentSize().ok()?), start, next.SystemRelativeTime().ok()?.Duration, ticks()?)?;
            if !active() || size(item.Size().ok()?) != frame.source.size() { return None }
            let access: IDirect3DDxgiInterfaceAccess = next.Surface().ok()?.cast().ok()?;
            // SAFETY: the frame is held open until the staging copy finishes.
            let texture: ID3D11Texture2D = unsafe { access.GetInterface().ok()? };
            let pixels = read_texture(&texture, frame.source.size())?;
            Some((frame, pixels))
        })();
        next.Close().ok()?;
        result
    }

    fn read_texture(texture: &ID3D11Texture2D, expected: (i32, i32)) -> Option<Vec<u8>> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: the source frame owns this texture and the descriptor output is writable.
        unsafe { texture.GetDesc(&mut desc) };
        if (desc.Width, desc.Height) != (expected.0 as u32, expected.1 as u32)
            || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM || desc.SampleDesc.Count != 1
            || desc.ArraySize != 1 || desc.MipLevels != 1 { return None }
        desc.Usage = D3D11_USAGE_STAGING;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.BindFlags = 0;
        desc.MiscFlags = 0;
        // SAFETY: staging and source have identical shape, format and device.
        // Map waits for the copy. Read exactly Width * 4 bytes in each of
        // Height rows and release the mapping before dropping the texture.
        unsafe {
            let device = texture.GetDevice().ok()?;
            let context = device.GetImmediateContext().ok()?;
            let mut staging = None;
            device.CreateTexture2D(&desc, None, Some(&mut staging)).ok()?;
            let staging = staging?;
            context.CopyResource(&staging, texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).ok()?;
            let pixels = rgba(desc.Width as usize, desc.Height as usize, mapped.RowPitch as usize, |offset, row| {
                if mapped.pData.is_null() { return None }
                std::ptr::copy_nonoverlapping(mapped.pData.cast::<u8>().add(offset), row.as_mut_ptr(), row.len());
                Some(())
            });
            context.Unmap(&staging, 0);
            device.GetDeviceRemovedReason().ok()?;
            pixels
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{backend::Monitor, fake_tests::{WINDOW, OTHER, program, window_facts}};

    fn target(dpi: u32) -> (Identity, Live, Geometry) {
        let bounds = Rect::new(-1500, 80, 800 * dpi as i32 / 96, 600 * dpi as i32 / 96);
        let mut window = window_facts(WINDOW, 42, 17, "Editor", "Document", bounds);
        window.dpi = dpi;
        let process = program(window.pid, 1000, "editor.exe");
        let geometry = Geometry::of(&window, vec![
            Monitor { id: 1, rect: Rect::new(-1920, 0, 1920, 1080), dpi },
            Monitor { id: 2, rect: Rect::new(0, 0, 1920, 1080), dpi: if dpi == 120 { 144 } else { 120 } },
        ]).unwrap();
        (Identity::of(&window, &process), Live { window, process }, geometry)
    }

    #[test]
    fn only_the_approved_window_can_supply_the_frame_even_during_an_overlap() {
        let (identity, live, geometry) = target(120);
        let source = Source::new(&identity, &geometry).unwrap();
        // Simulate a patterned foreground surface at the same coordinates.
        let surfaces = [(OTHER, [0xaa, 0x55, 0xaa, 255]), (WINDOW, [9, 8, 7, 255])];
        let bound = source.hwnd(&live).unwrap();
        let (_, pixel) = surfaces.iter().find(|(hwnd, _)| *hwnd == bound).unwrap();
        let frame = source.frame((1000, 750), 100, 105, 110).unwrap();
        let pixels = rgba(1, 1, 4, |_, row| { row.copy_from_slice(pixel); Some(()) }).unwrap();
        assert_eq!(frame.handoff(&live, (1000, 750), false, 120), Some(()));
        assert_eq!(pixels, [7, 8, 9, 255]);
    }

    #[test]
    fn missing_process_facts_and_invalid_extents_refuse_binding() {
        let (mut identity, _, mut geometry) = target(120);
        let original = geometry.window;
        for rect in [Rect::default(), Rect::new(0, 0, i32::MAX, i32::MAX)] {
            geometry.window = rect;
            assert!(Source::new(&identity, &geometry).is_none());
        }
        geometry.window = original;
        identity.started = 0;
        assert!(Source::new(&identity, &geometry).is_none());
    }

    #[test]
    fn closure_or_loss_of_visibility_during_readback_discards_the_frame() {
        let (identity, live, geometry) = target(144);
        let frame = Source::new(&identity, &geometry).unwrap().frame((1200, 900), 10, 11, 12).unwrap();
        assert!(frame.handoff(&live, (1200, 900), true, 13).is_none());
        let changes: [fn(&mut Live); 6] = [
            |l| l.window.minimized = true,
            |l| l.window.visible = false,
            |l| l.window.cloaked = true,
            |l| l.window.enabled = false,
            |l| l.window.capture_blocked = true,
            |l| l.process.protected = true,
        ];
        for change in changes {
            let mut lost = live.clone();
            change(&mut lost);
            assert!(frame.handoff(&lost, (1200, 900), false, 13).is_none());
        }
    }

    #[test]
    fn a_reused_handle_or_process_number_cannot_receive_the_old_approval() {
        let (identity, live, geometry) = target(120);
        let frame = Source::new(&identity, &geometry).unwrap().frame((1000, 750), 10, 11, 12).unwrap();
        let changes: [fn(&mut Live); 6] = [
            |l| l.window.hwnd = OTHER,
            |l| l.window.root = OTHER,
            |l| l.window.thread += 1,
            |l| l.window.pid += 1,
            |l| l.process.pid += 1,
            |l| l.process.started += 1,
        ];
        for change in changes {
            let mut replacement = live.clone();
            change(&mut replacement);
            assert!(frame.source.hwnd(&replacement).is_none());
            assert!(frame.handoff(&replacement, (1000, 750), false, 13).is_none());
        }
    }

    #[test]
    fn only_a_current_frame_from_this_start_can_be_handed_off() {
        let (identity, live, geometry) = target(120);
        let read = |stamp| Source::new(&identity, &geometry).unwrap().frame((1000, 750), 100, stamp, 120);
        for stamp in [i64::MIN, 0, 99, 121] { assert!(read(stamp).is_none()); }
        let frame = read(101).unwrap();
        let expiry = 101 + CAPTURE_MS as i64 * TICKS_PER_MS;
        assert!(frame.handoff(&live, (1000, 750), false, expiry - 1).is_some());
        assert!(frame.handoff(&live, (1000, 750), false, expiry).is_none());
    }

    #[test]
    fn mixed_dpi_uses_physical_bounds_once_and_rejects_movement_or_a_scale_change() {
        for (dpi, size) in [(120, (1000, 750)), (144, (1200, 900))] {
            let (identity, live, geometry) = target(dpi);
            let source = || Source::new(&identity, &geometry).unwrap();
            assert_eq!(geometry.points(geometry.window), [0.0, 0.0, 800.0, 600.0]);
            assert!(source().frame((800, 600), 10, 11, 12).is_none());
            assert!(source().frame((size.0 + 1, size.1), 10, 11, 12).is_none());
            let frame = source().frame(size, 10, 11, 12).unwrap();
            assert!(frame.handoff(&live, size, false, 13).is_some());
            assert!(frame.handoff(&live, (size.0, size.1 - 1), false, 13).is_none());
            let mut moved = live.clone();
            moved.window.rect.x += 1;
            assert!(frame.handoff(&moved, size, false, 13).is_none());
            moved.window.rect = live.window.rect;
            moved.window.dpi = if dpi == 120 { 144 } else { 120 };
            assert!(frame.handoff(&moved, size, false, 13).is_none());
        }
    }

    #[test]
    fn mapped_rows_skip_padding_and_swap_blue_and_red_without_touching_alpha() {
        let bytes = [1, 2, 3, 4, 5, 6, 7, 8, 99, 99, 99, 99, 9, 10, 11, 12, 13, 14, 15, 16];
        let copy = |offset: usize, row: &mut [u8]| {
            row.copy_from_slice(bytes.get(offset..offset + row.len())?);
            Some(())
        };
        assert_eq!(rgba(2, 2, 12, copy).unwrap(), [3, 2, 1, 4, 7, 6, 5, 8, 11, 10, 9, 12, 15, 14, 13, 16]);
        assert!(rgba(2, 2, 7, copy).is_none());
        assert!(rgba(2, 2, 13, copy).is_none());
        assert!(rgba(2, 2, usize::MAX, copy).is_none());
        assert!(rgba(usize::MAX, 1, 4, copy).is_none());
        assert!(rgba(0, 1, 4, copy).is_none());
    }
}
