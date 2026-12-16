//! The switches of Windows that bear on listening, read from its registry: a read of settings, with no device touched and nobody asked. What is not there, or cannot be read, is no claim.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::PCWSTR;

/// Where Windows keeps what each app may do with the microphone: one value for the PC (an administrator's) and one for the person, each with a `NonPackaged` one for desktop apps.
const CONSENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

/// Where Windows keeps the switch of its online speech recognition.
const ONLINE: &str = r"SOFTWARE\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy";

/// Whether the Privacy settings of Windows say no to the microphone for desktop apps: the PC's, or the person's, in `Deny`. Where nothing is written, or it cannot be read, they do not say no:
/// opening the microphone is what says in the end.
pub fn microphone_refused() -> bool {
    let desktop = format!(r"{CONSENT}\NonPackaged");
    [(HKEY_LOCAL_MACHINE, CONSENT), (HKEY_CURRENT_USER, CONSENT), (HKEY_LOCAL_MACHINE, desktop.as_str()), (HKEY_CURRENT_USER, desktop.as_str())]
        .into_iter()
        .any(|(root, path)| text(root, path, "Value").is_some_and(|value| value.eq_ignore_ascii_case("Deny")))
}

/// The switch for the online speech recognition of Windows: whether the person has accepted its privacy statement. `None` where Windows does not say.
pub fn online_speech_accepted() -> Option<bool> {
    number(HKEY_CURRENT_USER, ONLINE, "HasAccepted").map(|value| value != 0)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// A text value of the registry.
fn text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let (path, name) = (wide(path), wide(name));
    let mut bytes = 0u32;
    // SAFETY: `path` and `name` end in a zero and outlive both calls. The first call only asks for the size; the second is given a buffer of at least that many bytes, and tells how many it wrote.
    unsafe {
        let asked = RegGetValueW(root, PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, None, Some(&mut bytes));
        if asked != ERROR_SUCCESS || bytes == 0 {
            return None;
        }
        let mut buffer = vec![0u16; usize::try_from(bytes).ok()?.div_ceil(2)];
        let read = RegGetValueW(root, PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut bytes));
        if read != ERROR_SUCCESS {
            return None;
        }
        let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }
}

/// A number value of the registry.
fn number(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (path, name) = (wide(path), wide(name));
    let mut value = 0u32;
    let mut bytes = 4u32;
    // SAFETY: `path` and `name` end in a zero and outlive the call; `value` has the four bytes that `bytes` says.
    let read = unsafe { RegGetValueW(root, PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_DWORD, None, Some((&raw mut value).cast()), Some(&mut bytes)) };
    (read == ERROR_SUCCESS).then_some(value)
}
