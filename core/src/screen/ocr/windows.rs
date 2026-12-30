//! Windows.Media.Ocr on one approved, in-memory PNG. All WinRT interfaces
//! stay in the worker's multithreaded apartment, including during cancellation.
use super::{OcrStatus, PackageIdentity, WindowsCapability, MAX_MS, TextHit, local::{self, Lines, MAX_LINE_BYTES, MAX_LINES}};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{OnceLock, atomic::AtomicBool};
use std::time::{Duration, Instant};

const UNAVAILABLE: &str = "Windows OCR unavailable";
const FAILED: &str = "Windows OCR failed";
const TIMEOUT: &str = "OCR timed out";

pub(super) fn probe() -> WindowsCapability {
    static PROBING: AtomicBool = AtomicBool::new(false);
    let deadline = Instant::now() + Duration::from_millis(MAX_MS);
    let mut length = 0;
    // SAFETY: ask only for the required size. Never allocate or read the name.
    let package = PackageIdentity::from_query(unsafe { GetCurrentPackageFullName(&mut length, null_mut()) });
    let result = local::run(&PROBING, deadline, || {
        let mut count = None;
        let status = match Apartment::open().and_then(|apartment| apartment.engine(Some(&mut count)).map(drop)) {
            Ok(_) => OcrStatus::Ready,
            Err(status) => status,
        };
        Ok((status, count))
    });
    let (status, language_count) = result.unwrap_or_else(|error| (match error.as_str() {
        "OCR busy" => OcrStatus::Busy,
        TIMEOUT => OcrStatus::Timeout,
        _ => OcrStatus::WorkerUnavailable,
    }, None));
    WindowsCapability { package, status, language_count }
}

pub(super) fn recognize(png: &[u8], timeout_ms: u64) -> Result<Vec<TextHit>, String> {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.min(MAX_MS));
    let size = super::super::png_size(png).filter(|&(w, h)| {
        (1..=4096).contains(&w) && (1..=4096).contains(&h) && png.len() <= 4 << 20
    }).ok_or("Invalid PNG")?;
    let png = png.to_vec();
    local::run(&BUSY, deadline, move || {
        let apartment = Apartment::open().map_err(|_| UNAVAILABLE)?;
        let engine = apartment.engine(None).map_err(|reason| match reason {
            OcrStatus::NoLanguage | OcrStatus::NoProfileLanguage => "OCR language unavailable",
            _ => UNAVAILABLE,
        })?;
        let bitmap = apartment.decode(&png, deadline)?;
        let mut width = 0;
        let mut height = 0;
        // SAFETY: ISoftwareBitmap reports the size of the actual decoded raster.
        unsafe {
            check((bitmap.table().width)(bitmap.raw(), &mut width))?;
            check((bitmap.table().height)(bitmap.raw(), &mut height))?;
        }
        if (width, height) != (size.0 as i32, size.1 as i32) { return Err("Invalid PNG".into()) }
        if Instant::now() >= deadline { return Err(TIMEOUT.into()) }
        // SAFETY: both the engine and its SoftwareBitmap live through GetResults.
        let operation = unsafe { Com::get(|out| (engine.table().recognize)(engine.raw(), bitmap.raw(), out))? };
        let result = operation.wait(deadline)?;
        apartment.lines(&result, size, deadline)
    })
}

type Raw = *mut c_void;
type Hr = i32;
type Out<T> = *mut *mut *const T;
type Getter<T> = unsafe extern "system" fn(Raw, Out<T>) -> Hr;

fn check(hr: Hr) -> Result<(), String> {
    if hr < 0 { Err(FAILED.into()) } else { Ok(()) }
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

impl Guid {
    const fn new(id: u128) -> Self {
        Self((id >> 96) as u32, (id >> 80) as u16, (id >> 64) as u16, (id as u64).to_be_bytes())
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentPackageFullName(length: *mut u32, name: *mut u16) -> u32;
    fn LoadLibraryExW(name: *const u16, file: Raw, flags: u32) -> Raw;
    fn GetProcAddress(module: Raw, name: *const u8) -> Raw;
}
#[link(name = "shlwapi")]
unsafe extern "system" {
    fn SHCreateMemStream(bytes: *const u8, len: u32) -> *mut *const Unknown;
}
#[link(name = "shcore")]
unsafe extern "system" {
    fn CreateRandomAccessStreamOverStream(stream: Raw, options: u32, iid: *const Guid, out: Out<Unknown>) -> Hr;
}

struct Api {
    initialize: unsafe extern "system" fn(u32) -> Hr,
    uninitialize: unsafe extern "system" fn(),
    reference: unsafe extern "system" fn(*const u16, u32, *mut StringHeader, *mut Raw) -> Hr,
    factory: unsafe extern "system" fn(Raw, *const Guid, *mut Raw) -> Hr,
    buffer: unsafe extern "system" fn(Raw, *mut u32) -> *const u16,
    delete: unsafe extern "system" fn(Raw) -> Hr,
}

#[repr(C)]
#[derive(Default)]
struct StringHeader([u32; 4], usize);

impl Api {
    fn load() -> Option<Self> {
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
        let name: Vec<_> = "combase.dll\0".encode_utf16().collect();
        // SAFETY: only the system DLL is searched. Keep its one reference for
        // the process lifetime so the cached entry points cannot be unloaded.
        unsafe {
            let lib = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if lib.is_null() { return None }
            macro_rules! symbol {
                ($name:literal) => {{
                    let address = GetProcAddress(lib, $name.as_ptr().cast());
                    if address.is_null() { return None }
                    std::mem::transmute::<Raw, _>(address)
                }};
            }
            Some(Self {
                initialize: symbol!(c"RoInitialize"),
                uninitialize: symbol!(c"RoUninitialize"),
                reference: symbol!(c"WindowsCreateStringReference"),
                factory: symbol!(c"RoGetActivationFactory"),
                buffer: symbol!(c"WindowsGetStringRawBuffer"),
                delete: symbol!(c"WindowsDeleteString"),
            })
        }
    }
}

struct Apartment(&'static Api);

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: paired with a successful RoInitialize on this same worker.
        unsafe { (self.0.uninitialize)() }
    }
}

impl Apartment {
    fn open() -> Result<Self, OcrStatus> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        let api = API.get_or_init(Api::load).as_ref().ok_or(OcrStatus::WinRtUnavailable)?;
        // SAFETY: a fresh worker thread, RO_INIT_MULTITHREADED.
        let hr = unsafe { (api.initialize)(1) };
        if hr < 0 { return Err(OcrStatus::ComInit(hr)) }
        Ok(Self(api))
    }

    unsafe fn factory<T>(&self, class: &str, iid: Guid) -> Result<Com<T>, OcrStatus> {
        let name: Vec<u16> = class.encode_utf16().chain([0]).collect();
        let mut header = StringHeader::default();
        let mut string = null_mut();
        // SAFETY: the name and header outlive this borrowed HSTRING. The caller
        // supplies the IID for exactly the requested factory vtable.
        unsafe {
            let hr = (self.0.reference)(name.as_ptr(), (name.len() - 1) as u32, &mut header, &mut string);
            if hr < 0 { return Err(OcrStatus::Factory(hr)) }
            let mut out = null_mut();
            let hr = (self.0.factory)(string, &iid, &mut out);
            if hr < 0 || out.is_null() { return Err(OcrStatus::Factory(hr)) }
            Ok(Com(out.cast()))
        }
    }

    fn engine(&self, mut count: Option<&mut Option<u32>>) -> Result<Com<Engine>, OcrStatus> {
        const STATICS: Guid = Guid::new(0x5bffa85a_3384_3540_9940_699120d428a8);
        // SAFETY: IOcrEngineStatics::TryCreateFromUserProfileLanguages can
        // succeed with a null result if no installed recognizer matches.
        unsafe {
            let factory = self.factory::<EngineStatics>("Windows.Media.Ocr.OcrEngine", STATICS)?;
            if let Some(total) = count.as_deref_mut() {
                *total = Com::get(|out| (factory.table().languages)(factory.raw(), out)).and_then(|v| v.len()).ok();
            }
            let mut engine = null_mut();
            let hr = (factory.table().from_profile)(factory.raw(), &mut engine);
            let status = OcrStatus::engine(hr, !engine.is_null(), count.and_then(|total| *total));
            if status != OcrStatus::Ready { return Err(status) }
            Ok(Com(engine))
        }
    }

    fn decode(&self, png: &[u8], deadline: Instant) -> Result<Com<Bitmap>, String> {
        const STREAM: Guid = Guid::new(0x905a0fe1_bc53_11df_8c49_001e4fc686da);
        const STATICS: Guid = Guid::new(0x438ccb26_bcef_4e95_bad6_23a822e58d01);
        const FRAME: Guid = Guid::new(0xfe287c9a_420c_4963_87ad_691436e08383);
        if Instant::now() >= deadline { return Err(TIMEOUT.into()) }
        // SAFETY: SHCreateMemStream copies the bounded slice. Request a PNG
        // decoder explicitly, then query IBitmapFrameWithSoftwareBitmap and
        // convert to BGRA8 with ignored alpha. No paths or external codecs.
        unsafe {
            let memory = Com::owned(SHCreateMemStream(png.as_ptr(), png.len() as u32))?;
            let stream = Com::get(|out| CreateRandomAccessStreamOverStream(memory.raw(), 0, &STREAM, out))?;
            let factory = self.factory::<DecoderStatics>("Windows.Graphics.Imaging.BitmapDecoder", STATICS).map_err(|_| FAILED)?;
            let mut id = Guid::new(0);
            check((factory.table().png_id)(factory.raw(), &mut id))?;
            let open = Com::get(|out| (factory.table().create)(factory.raw(), id, stream.raw(), out))?;
            let decoder = open.wait(deadline)?;
            let frame = decoder.query::<Frame>(&FRAME)?;
            let decode = Com::get(|out| (frame.table().converted)(frame.raw(), 87, 2, out))?;
            decode.wait(deadline)
        }
    }

    fn lines(&self, result: &Com<OcrResult>, size: (u32, u32), deadline: Instant) -> Result<Vec<TextHit>, String> {
        let mut hits = Lines::default();
        // SAFETY: IOcrResult and IOcrLine own read-only vectors of lines
        // and words. BoundingRect is a Windows.Foundation.Rect (four floats).
        unsafe {
            let lines = Com::get(|out| (result.table().lines)(result.raw(), out))?;
            for i in 0..lines.len()?.min(MAX_LINES) {
                if Instant::now() >= deadline { return Err(TIMEOUT.into()) }
                let line = lines.at(i)?;
                let words = Com::get(|out| (line.table().words)(line.raw(), out))?;
                let count = words.len()?;
                if count == 0 || count > MAX_LINE_BYTES as u32 { continue }
                let mut boxes = Vec::with_capacity(count as usize);
                for j in 0..count {
                    let word = words.at(j)?;
                    let mut rect = [0.; 4];
                    check((word.table().bounds)(word.raw(), &mut rect))?;
                    boxes.push(rect);
                }
                let mut text = null_mut();
                check((line.table().text)(line.raw(), &mut text))?;
                let mut length = 0;
                let data = (self.0.buffer)(text, &mut length);
                if !data.is_null() && length <= MAX_LINE_BYTES as u32 {
                    let units = std::slice::from_raw_parts(data, length as usize);
                    if let Ok(value) = String::from_utf16(units) { hits.push(&value, &boxes, size); }
                }
                (self.0.delete)(text);
            }
        }
        Ok(hits.finish())
    }
}

// Each owned interface carries its actual ABI vtable type. IUnknown is
// the common prefix even for the stream and decoder we only query or pass on.
struct Com<T>(*mut *const T);

impl<T> Com<T> {
    fn owned(ptr: *mut *const T) -> Result<Self, String> {
        if ptr.is_null() { Err(UNAVAILABLE.into()) } else { Ok(Self(ptr)) }
    }

    fn get(call: impl FnOnce(Out<T>) -> Hr) -> Result<Self, String> {
        let mut ptr = null_mut();
        check(call(&mut ptr))?;
        Self::owned(ptr)
    }

    fn raw(&self) -> Raw { self.0.cast() }

    fn table(&self) -> &T {
        // SAFETY: this live interface owns one reference to the object.
        unsafe { &**self.0 }
    }

    fn unknown(&self) -> &Unknown {
        // SAFETY: every COM vtable begins with IUnknown.
        unsafe { &*(*self.0).cast::<Unknown>() }
    }

    unsafe fn query<U>(&self, iid: &Guid) -> Result<Com<U>, String> {
        // SAFETY: the caller supplies U's IID. Success transfers one reference.
        unsafe { Com::get(|out: Out<U>| (self.unknown().query)(self.raw(), iid, out.cast())) }
    }
}

impl<T> Drop for Com<T> {
    fn drop(&mut self) {
        // SAFETY: exactly one Release for this owned reference.
        unsafe { (self.unknown().release)(self.raw()); }
    }
}

impl<T> Com<Operation<T>> {
    fn wait(&self, deadline: Instant) -> Result<Com<T>, String> {
        const INFO: Guid = Guid::new(0x00000036_0000_0000_c000_000000000046);
        // SAFETY: every IAsyncOperation implements IAsyncInfo. Never read a
        // partial result, including when cancellation races with completion.
        unsafe {
            let info = self.query::<AsyncInfo>(&INFO)?;
            loop {
                let mut status = 0;
                check((info.table().status)(info.raw(), &mut status))?;
                if Instant::now() >= deadline {
                    if status == 0 { (info.table().cancel)(info.raw()); }
                    return Err(TIMEOUT.into())
                }
                match status {
                    0 => std::thread::sleep(Duration::from_millis(1)),
                    1 => return Com::get(|out| (self.table().results)(self.raw(), out)),
                    _ => return Err(FAILED.into()),
                }
            }
        }
    }
}

impl<T> Com<View<T>> {
    fn len(&self) -> Result<u32, String> {
        let mut len = 0;
        // SAFETY: IVectorView<T>::Size writes a single unsigned integer.
        check(unsafe { (self.table().size)(self.raw(), &mut len) })?;
        Ok(len)
    }

    fn at(&self, index: u32) -> Result<Com<T>, String> {
        // SAFETY: both vector types contain interface references.
        unsafe { Com::get(|out| (self.table().at)(self.raw(), index, out)) }
    }
}

// ABI prefixes from Windows metadata (windows 0.62.2, Graphics/Imaging,
// Media/Ocr, IVectorView and IAsyncOperation). Unused slots are pointer-sized.
#[repr(C)]
struct Unknown {
    query: unsafe extern "system" fn(Raw, *const Guid, *mut Raw) -> Hr,
    add_ref: usize,
    release: unsafe extern "system" fn(Raw) -> u32,
}
#[repr(C)]
struct Inspectable(Unknown, [usize; 3]);
#[repr(C)]
struct AsyncInfo {
    base: Inspectable, id: usize,
    status: unsafe extern "system" fn(Raw, *mut i32) -> Hr,
    error: usize,
    cancel: unsafe extern "system" fn(Raw) -> Hr,
}
#[repr(C)]
struct Operation<T> { base: Inspectable, completed: [usize; 2], results: Getter<T> }
#[repr(C)]
struct DecoderStatics {
    base: Inspectable, bmp_jpeg: [usize; 2],
    png_id: unsafe extern "system" fn(Raw, *mut Guid) -> Hr,
    other_codecs_and_create: [usize; 6],
    create: unsafe extern "system" fn(Raw, Guid, Raw, Out<Operation<Unknown>>) -> Hr,
}
#[repr(C)]
struct Frame {
    base: Inspectable, get_bitmap: usize,
    converted: unsafe extern "system" fn(Raw, i32, i32, Out<Operation<Bitmap>>) -> Hr,
}
#[repr(C)]
struct Bitmap {
    base: Inspectable, format_alpha: [usize; 2],
    width: unsafe extern "system" fn(Raw, *mut i32) -> Hr,
    height: unsafe extern "system" fn(Raw, *mut i32) -> Hr,
}
#[repr(C)]
struct EngineStatics {
    base: Inspectable, max_dimension: usize, languages: Getter<View<Unknown>>,
    language_methods: [usize; 2], from_profile: Getter<Engine>,
}
#[repr(C)]
struct Engine { base: Inspectable, recognize: unsafe extern "system" fn(Raw, Raw, Out<Operation<OcrResult>>) -> Hr }
#[repr(C)]
struct OcrResult { base: Inspectable, lines: Getter<View<Line>> }
#[repr(C)]
struct View<T> {
    base: Inspectable,
    at: unsafe extern "system" fn(Raw, u32, Out<T>) -> Hr,
    size: unsafe extern "system" fn(Raw, *mut u32) -> Hr,
}
#[repr(C)]
struct Line { base: Inspectable, words: Getter<View<Word>>, text: unsafe extern "system" fn(Raw, *mut Raw) -> Hr }
#[repr(C)]
struct Word { base: Inspectable, bounds: unsafe extern "system" fn(Raw, *mut [f32; 4]) -> Hr }
