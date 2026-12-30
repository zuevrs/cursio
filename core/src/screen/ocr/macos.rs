use super::TextHit;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;
use std::sync::{OnceLock, atomic::{AtomicBool, Ordering}, mpsc};
use std::time::{Duration, Instant};

// Model preparation can outlive a turn. Keep the slot occupied until Vision
// actually returns so repeated previews cannot pile up workers or pictures.
static BUSY: AtomicBool = AtomicBool::new(false);
struct Slot;
impl Drop for Slot {
    fn drop(&mut self) { BUSY.store(false, Ordering::Release); }
}

pub(super) fn recognize(png: &[u8], timeout_ms: u64) -> Result<Vec<TextHit>, String> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    if timeout_ms == 0 { return Err("OCR timed out".into()); }
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") { return Err("Invalid PNG".into()); }
    if BUSY.swap(true, Ordering::AcqRel) { return Err("OCR busy".into()); }
    let slot = Slot;
    let bytes = png.to_vec();
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new().name("window-ocr".into()).spawn(move || {
        let result = read(&bytes);
        drop(slot);
        let _ = send.send(result);
    }).map_err(|_| "OCR worker unavailable")?;
    receive.recv_timeout(deadline.saturating_duration_since(Instant::now())).map_err(|_| "OCR timed out")?
}

type Id = *mut c_void;
#[repr(C)]
#[derive(Default)]
struct Rect { x: f64, y: f64, w: f64, h: f64 }

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
    fn objc_autoreleasePoolPush() -> Id;
    fn objc_autoreleasePoolPop(pool: Id);
}

// Each call supplies the method's exact ABI, including scalar return types.
macro_rules! send {
    ($obj:expr, $selector:literal $(, $ty:ty => $arg:expr)* ; $ret:ty) => {{
        let method: unsafe extern "C" fn(Id, Id $(, $ty)*) -> $ret =
            std::mem::transmute(objc_msgSend as *const ());
        method($obj, sel_registerName($selector.as_ptr()) $(, $arg)*)
    }};
}

fn bounds(line: Id) -> Rect {
    // SAFETY: VNRecognizedTextObservation inherits boundingBox (CGRect).
    // Intel returns this large struct through an explicit output pointer.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        {
            let mut rect = Rect::default();
            let get: unsafe extern "C" fn(*mut Rect, Id, Id) = std::mem::transmute(objc_msgSend_stret as *const ());
            get(&mut rect, line, sel_registerName(c"boundingBox".as_ptr()));
            rect
        }
        #[cfg(not(target_arch = "x86_64"))]
        { send!(line, c"boundingBox"; Rect) }
    }
}

fn hit(text: &str, rect: Rect, confidence: f32) -> Option<TextHit> {
    let text = text.trim();
    let x = rect.x.clamp(0., 1.);
    let y = (1. - rect.y - rect.h).clamp(0., 1.);
    let width = (rect.x + rect.w).clamp(0., 1.) - x;
    let height = (1. - rect.y).clamp(0., 1.) - y;
    if text.is_empty() || !(width > 0. && height > 0. && confidence.is_finite()) { return None; }
    Some(TextHit { text: text.into(), x, y, width, height, confidence: confidence.clamp(0., 1.) })
}

fn read(png: &[u8]) -> Result<Vec<TextHit>, String> {
    static LOADED: OnceLock<bool> = OnceLock::new();
    // SAFETY: Keep the framework loaded for the life of its registered classes.
    if !LOADED.get_or_init(|| unsafe {
        !libc::dlopen(c"/System/Library/Frameworks/Vision.framework/Vision".as_ptr(), libc::RTLD_LAZY).is_null()
    }) { return Err("Vision unavailable".into()); }
    // SAFETY: All Objective-C objects stay on this worker. Both owned objects
    // are autoreleased into its pool and strings are copied before it drains.
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let result = recognize_lines(png);
        objc_autoreleasePoolPop(pool);
        result
    }
}

unsafe fn recognize_lines(png: &[u8]) -> Result<Vec<TextHit>, String> {
    // SAFETY: The caller holds a pool. NSData copies the slice. The synchronous
    // handler keeps the request and its observations alive during enumeration.
    unsafe {
        let class = |name: &CStr| objc_getClass(name.as_ptr());
        let data = send!(class(c"NSData"), c"dataWithBytes:length:", *const u8 => png.as_ptr(), usize => png.len(); Id);
        let options = send!(class(c"NSDictionary"), c"dictionary"; Id);
        let request = send!(class(c"VNRecognizeTextRequest"), c"new"; Id);
        if request.is_null() || data.is_null() || options.is_null() { return Err("Vision unavailable".into()); }
        send!(request, c"autorelease"; Id);
        send!(request, c"setRecognitionLevel:", isize => 1; ()); // VNRequestTextRecognitionLevelFast
        send!(request, c"setUsesLanguageCorrection:", i8 => 0; ());
        let languages = send!(request, c"recognitionLanguages"; Id);
        if !languages.is_null() && send!(languages, c"count"; usize) == 0 {
            return Err("OCR language unavailable".into());
        }
        let allocated = send!(class(c"VNImageRequestHandler"), c"alloc"; Id);
        let handler = send!(allocated, c"initWithData:options:", Id => data, Id => options; Id);
        if handler.is_null() { return Err("Invalid OCR image".into()); }
        send!(handler, c"autorelease"; Id);
        let requests = send!(class(c"NSArray"), c"arrayWithObject:", Id => request; Id);
        if send!(handler, c"performRequests:error:", Id => requests, *mut Id => null_mut(); i8) == 0 {
            return Err("Vision recognition failed".into());
        }
        let lines = send!(request, c"results"; Id);
        let count = send!(lines, c"count"; usize);
        let mut hits = Vec::new();
        for index in 0..count {
            let line = send!(lines, c"objectAtIndex:", usize => index; Id);
            let candidates = send!(line, c"topCandidates:", usize => 1; Id);
            let candidate = send!(candidates, c"firstObject"; Id);
            let string = send!(candidate, c"string"; Id);
            let chars = send!(string, c"UTF8String"; *const c_char);
            if chars.is_null() { continue; }
            let text = CStr::from_ptr(chars).to_string_lossy();
            if let Some(found) = hit(&text, bounds(line), send!(candidate, c"confidence"; f32)) {
                hits.push(found);
            }
        }
        Ok(hits)
    }
}

#[cfg(any(test, test_support))]
#[test]
fn vision_boxes_flip_and_clip_at_the_window_edges() {
    let found = hit("Open", Rect { x: -0.125, y: 0.25, w: 0.5, h: 0.125 }, 0.9).unwrap();
    assert_eq!((found.x, found.y, found.width, found.height), (0., 0.625, 0.375, 0.125));
    assert!(hit("Open", Rect::default(), 0.9).is_none());
}
