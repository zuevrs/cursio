//! A read-only ISpStreamFormat over the running watch. SAPI pulls PCM on its
//! own thread. The COM object owns only the queue, never a WASAPI interface.
use super::Pcm;
use super::super::system::wasapi;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use windows::Win32::Foundation::{E_NOINTERFACE, E_NOTIMPL, E_OUTOFMEMORY, E_POINTER, S_FALSE, S_OK, STG_E_INVALIDFUNCTION};
use windows::Win32::Media::Audio::WAVEFORMATEX;
use windows::Win32::Media::Speech::{ISpStreamFormat, ISpStreamFormat_Vtbl};
use windows::Win32::System::Com::{
    CoTaskMemAlloc, ISequentialStream, ISequentialStream_Vtbl, IStream, IStream_Vtbl, STREAM_SEEK, STREAM_SEEK_CUR, STREAM_SEEK_SET,
};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface};

// SPDFID_WaveFormatEx from the Windows Speech SDK.
const WAVE: GUID = GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);

#[repr(C)]
struct Stream {
    methods: &'static ISpStreamFormat_Vtbl,
    refs: AtomicU32,
    position: AtomicU64,
    pcm: Arc<Pcm>,
}

pub(super) fn new(pcm: Arc<Pcm>) -> ISpStreamFormat {
    let stream = Box::new(Stream { methods: &METHODS, refs: AtomicU32::new(1), position: AtomicU64::new(0), pcm });
    // SAFETY: the first field points to the exact interface table. The returned
    // interface owns the initial reference, freed by the last Release.
    unsafe { ISpStreamFormat::from_raw(Box::into_raw(stream).cast()) }
}

type This = *mut c_void;

unsafe extern "system" fn query(this: This, iid: *const GUID, result: *mut This) -> HRESULT {
    if iid.is_null() || result.is_null() { return E_POINTER }
    // SAFETY: COM supplies a live interface and valid IID and result pointers.
    // These are all prefixes of the same single-inheritance interface.
    unsafe {
        if ![IUnknown::IID, ISequentialStream::IID, IStream::IID, ISpStreamFormat::IID].contains(&*iid) {
            *result = std::ptr::null_mut();
            return E_NOINTERFACE;
        }
        retain(this);
        *result = this;
    }
    S_OK
}

unsafe extern "system" fn retain(this: This) -> u32 {
    // SAFETY: the caller holds a reference throughout AddRef.
    unsafe { (*this.cast::<Stream>()).refs.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn release(this: This) -> u32 {
    // SAFETY: only the last COM reference reclaims the original allocation.
    unsafe {
        let left = (*this.cast::<Stream>()).refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 { drop(Box::from_raw(this.cast::<Stream>())); }
        left
    }
}

unsafe extern "system" fn format(_: This, id: *const GUID, output: *mut *mut WAVEFORMATEX) -> HRESULT {
    if id.is_null() || output.is_null() { return E_POINTER }
    // SAFETY: both are output parameters in ISpStreamFormat::GetFormat despite
    // the binding's const GUID pointer. SAPI frees the returned COM allocation.
    unsafe {
        let wave = CoTaskMemAlloc(size_of::<WAVEFORMATEX>()).cast::<WAVEFORMATEX>();
        *output = wave;
        if wave.is_null() { return E_OUTOFMEMORY }
        id.cast_mut().write(WAVE);
        wave.write(wasapi::format());
    }
    S_OK
}

unsafe extern "system" fn read(this: This, data: This, count: u32, actual: *mut u32) -> HRESULT {
    if !actual.is_null() {
        // SAFETY: the optional count belongs to the caller.
        unsafe { *actual = 0 };
    }
    if count == 0 { return S_OK }
    if data.is_null() { return E_POINTER }
    // SAFETY: the caller supplies count writable bytes and holds a reference
    // until Read returns. Initialize the destination before borrowing it.
    unsafe {
        let input = &*this.cast::<Stream>();
        let bytes = data.cast::<u8>();
        bytes.write_bytes(0, count as usize);
        let n = input.pcm.read(std::slice::from_raw_parts_mut(bytes, count as usize));
        input.position.fetch_add(n as u64, Ordering::Relaxed);
        if !actual.is_null() { *actual = n as u32; }
        if n == count as usize { S_OK } else { S_FALSE }
    }
}

unsafe extern "system" fn seek(this: This, offset: i64, origin: STREAM_SEEK, result: *mut u64) -> HRESULT {
    // SAFETY: SAPI may query the current byte position. No consumed sound is retained.
    unsafe {
        let position = (*this.cast::<Stream>()).position.load(Ordering::Relaxed);
        if !(origin == STREAM_SEEK_CUR && offset == 0 || origin == STREAM_SEEK_SET && offset >= 0 && offset as u64 == position) {
            return STG_E_INVALIDFUNCTION;
        }
        if !result.is_null() { *result = position; }
    }
    S_OK
}

unsafe extern "system" fn write(_: This, _: *const c_void, _: u32, _: *mut u32) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn resize(_: This, _: u64) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn copy(_: This, _: This, _: u64, _: *mut u64, _: *mut u64) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn commit(_: This, _: u32) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn revert(_: This) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn region(_: This, _: u64, _: u64, _: u32) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn stat(_: This, _: *mut windows::Win32::System::Com::STATSTG, _: u32) -> HRESULT { E_NOTIMPL }
unsafe extern "system" fn duplicate(_: This, _: *mut This) -> HRESULT { E_NOTIMPL }

static METHODS: ISpStreamFormat_Vtbl = ISpStreamFormat_Vtbl {
    base__: IStream_Vtbl {
        base__: ISequentialStream_Vtbl {
            base__: IUnknown_Vtbl { QueryInterface: query, AddRef: retain, Release: release },
            Read: read, Write: write,
        },
        Seek: seek, SetSize: resize, CopyTo: copy, Commit: commit, Revert: revert,
        LockRegion: region, UnlockRegion: region, Stat: stat, Clone: duplicate,
    },
    GetFormat: format,
};

#[cfg(test)]
#[test]
fn the_sapi_interface_pulls_history_then_live_bytes_and_signals_end() {
    use windows::Win32::System::Com::CoTaskMemFree;
    let input = Arc::new(Pcm::default());
    input.push(&[123]);
    input.adopt(std::time::Duration::from_secs(1)).unwrap();
    let stream = new(input.clone());
    let reader = stream.cast::<IStream>().unwrap();
    let mut id = GUID::zeroed();
    // SAFETY: the format is returned in a COM allocation. Read receives a
    // writable buffer and byte count. Neither call accesses a real device.
    unsafe {
        let wave = stream.GetFormat(&raw mut id).unwrap();
        assert_eq!(id, WAVE);
        let rate = (*wave).nSamplesPerSec;
        CoTaskMemFree(Some(wave.cast()));
        assert_eq!(rate, crate::speech::local::audio::RATE);
        drop(stream);
        input.push(&[-1]);
        input.close();
        let mut bytes = [0u8; 6];
        let mut count = 0;
        assert_eq!(reader.Read(bytes.as_mut_ptr().cast(), 6, Some(&mut count)), S_FALSE);
        assert_eq!(count, 4);
        assert_eq!(&bytes[..4], &[123, 0, 255, 255]);
    }
    drop(reader);
    assert_eq!(Arc::strong_count(&input), 1);
}
