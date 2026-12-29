//! The calls of the token of this program, and of the start of a program with a reduced copy of it, written out by hand (`windows-sys` is not a dependency of Cursio, and this
//! takes none): functions of `advapi32` and `kernel32`. Where a function is declared in another file of Cursio too it is declared the same way (a different declaration is a
//! `clashing_extern_declarations` warning).

use super::{ADMINISTRATORS_SID, SYSTEM_SID, Way, acl_of, environment_of, lets_through, start_by, way};
use crate::os_conpty::{command_line, environment_block, wide};
use crate::os_process::DETACHED_FLAGS;
use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::process::Command;
use std::ptr::{null, null_mut};

type Handle = *mut c_void;

/// `TOKEN_ASSIGN_PRIMARY`, `TOKEN_DUPLICATE`, `TOKEN_QUERY` and `TOKEN_ADJUST_DEFAULT`: what `CreateRestrictedToken` asks of the token that it is given, and what is wanted of the copy,
/// which the system opens with the same rights (the owner, the access list and the level of a token are set with `TOKEN_ADJUST_DEFAULT`). `TOKEN_QUERY` alone asks what a token is.
const TOKEN_ASSIGN_PRIMARY: u32 = 0x0001;
const TOKEN_DUPLICATE: u32 = 0x0002;
pub(super) const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_ADJUST_DEFAULT: u32 = 0x0080;
/// What the token of this program is opened for to make a copy of it (`reduced_from`).
pub(super) const TO_COPY: u32 = TOKEN_ASSIGN_PRIMARY | TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ADJUST_DEFAULT;
/// `TOKEN_INFORMATION_CLASS`: who the token is of, its groups, its owner (what a program that has it makes is owned by), its privileges and its default access list (the one that what
/// a program makes has when its maker names none), whether it is elevated, and its level of integrity.
const TOKEN_USER: u32 = 1;
const TOKEN_GROUPS: u32 = 2;
const TOKEN_PRIVILEGES: u32 = 3;
const TOKEN_OWNER: u32 = 4;
const TOKEN_DEFAULT_DACL: u32 = 6;
const TOKEN_ELEVATION: u32 = 20;
const TOKEN_INTEGRITY_LEVEL: u32 = 25;
/// The number that is the first of the `LUID` of `SeChangeNotifyPrivilege`: the one privilege that every program has, and the one that a reduced token keeps.
const SE_CHANGE_NOTIFY: u32 = 23;
/// `CreateRestrictedToken`: all the privileges but `SeChangeNotifyPrivilege` are taken away, and the groups that make an administrator become ones that can only deny (what the
/// system does itself to make the ordinary token of an administrator at sign-in).
const DISABLE_MAX_PRIVILEGE: u32 = 0x1;
const LUA_TOKEN: u32 = 0x4;
/// The levels of integrity (`SECURITY_MANDATORY_*_RID`): the ordinary one of a program that a person starts, and the one above it that an elevated program has.
pub(super) const MEDIUM: u32 = 0x2000;
#[cfg(test)]
pub(super) const HIGH: u32 = 0x3000;
/// `SE_GROUP_INTEGRITY`: the attribute of the label that sets a level.
const SE_GROUP_INTEGRITY: u32 = 0x20;
/// `GENERIC_ALL`: every right to what a program of the person makes, which the person and the system are given in its default access list.
const GENERIC_ALL: u32 = 0x1000_0000;
/// `HANDLE_FLAG_INHERIT`: a handle that a program that is started with `bInheritHandles` may be given.
const HANDLE_FLAG_INHERIT: u32 = 1;
/// `STARTF_USESTDHANDLES`: the standard handles of the startup info are the program's own.
const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
/// `dwCreationFlags`: the process has a list of attributes (`STARTUPINFOEXW`), and its environment is given as 16-bit text.
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
/// The attribute of a start that lists the handles that the program inherits, and no others.
const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: usize = 0x0002_0002;

#[repr(C)]
struct StartupInfoW {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_count_chars: u32,
    y_count_chars: u32,
    fill_attribute: u32,
    flags: u32,
    show_window: u16,
    reserved2_size: u16,
    reserved2: *mut u8,
    std_input: Handle,
    std_output: Handle,
    std_error: Handle,
}

#[repr(C)]
struct StartupInfoExW {
    startup: StartupInfoW,
    attributes: *mut c_void,
}

#[repr(C)]
struct ProcessInformation {
    process: Handle,
    thread: Handle,
    process_id: u32,
    thread_id: u32,
}

// The sizes that the system's own headers give, on a 64-bit Windows: a struct of the wrong shape would be read as garbage by the call that takes it.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(std::mem::size_of::<StartupInfoW>() == 104);
    assert!(std::mem::size_of::<StartupInfoExW>() == 112);
    assert!(std::mem::size_of::<ProcessInformation>() == 24);
};

/// `SID_AND_ATTRIBUTES`, which is also `TOKEN_MANDATORY_LABEL`: a pointer to a SID and its attributes. It is the label of a level of integrity, and each group that a token has, or
/// that a copy of it is to have as one that can only deny.
#[repr(C)]
struct SidAndAttributes {
    sid: *const u8,
    attributes: u32,
}

/// `TOKEN_OWNER` and `TOKEN_DEFAULT_DACL`: each is a pointer, to the SID of the owner and to the access list.
#[repr(C)]
struct Pointer {
    to: *const c_void,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn SetHandleInformation(object: *mut c_void, mask: u32, flags: u32) -> i32;
    fn InitializeProcThreadAttributeList(list: *mut c_void, count: u32, flags: u32, size: *mut usize) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *const c_void,
        size: usize,
        previous: *mut c_void,
        return_size: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    #[cfg(test)]
    fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
    fn GetTokenInformation(token: *mut c_void, class: u32, information: *mut c_void, length: u32, returned: *mut u32) -> i32;
    fn SetTokenInformation(token: *mut c_void, class: u32, information: *const c_void, length: u32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateRestrictedToken(
        token: *mut c_void,
        flags: u32,
        disable_count: u32,
        disable: *const c_void,
        delete_count: u32,
        delete: *const c_void,
        restrict_count: u32,
        restrict: *const c_void,
        made: *mut *mut c_void,
    ) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateProcessAsUserW(
        token: *mut c_void,
        application: *const u16,
        command_line: *mut u16,
        process_attributes: *const c_void,
        thread_attributes: *const c_void,
        inherit_handles: i32,
        flags: u32,
        environment: *const c_void,
        current_directory: *const u16,
        startup: *const StartupInfoW,
        information: *mut ProcessInformation,
    ) -> i32;
}

/// Where in a buffer that the system filled in the pointer that it holds at `at` points: the structs that it makes (`TOKEN_USER`, `TOKEN_GROUPS`, `TOKEN_DEFAULT_DACL`, ...) hold
/// pointers to what follows them in the same buffer. A pointer that is not into the buffer is an error.
fn pointed_to(buffer: &[u8], at: usize) -> io::Result<usize> {
    let wrong = || io::Error::other("the system gave a pointer that is not into what it gave");
    let pointer = usize::from_ne_bytes(buffer.get(at..at + size_of::<usize>()).and_then(|word| word.try_into().ok()).ok_or_else(wrong)?);
    pointer.checked_sub(buffer.as_ptr() as usize).filter(|to| *to < buffer.len()).ok_or_else(wrong)
}

/// The SID that the pointer at `at` of a buffer that the system filled in points at. A SID is a revision, a count of numbers, six bytes of authority and the numbers.
fn sid_at(buffer: &[u8], at: usize) -> io::Result<Vec<u8>> {
    let wrong = || io::Error::other("the system gave a SID that is not one");
    let to = pointed_to(buffer, at)?;
    let count = usize::from(*buffer.get(to + 1).ok_or_else(wrong)?);
    buffer.get(to..to + 8 + 4 * count).map(<[u8]>::to_vec).ok_or_else(wrong)
}

/// The SID that a buffer that the system filled in begins with a pointer to: `TOKEN_USER`, `TOKEN_OWNER` and `TOKEN_MANDATORY_LABEL`.
fn sid_in(buffer: &[u8]) -> io::Result<Vec<u8>> {
    sid_at(buffer, 0)
}

/// The bytes as words, which is the memory that the system wants for a SID or an access list that it is given: it reads them as words, and a SID that lies at an address that is not a
/// multiple of four is refused as an invalid access to memory (a constant array of bytes lies wherever the compiler puts it). The bytes that do not fill the last word are zeros.
fn as_words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks(4)
        .map(|chunk| {
            let mut word = [0_u8; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            u32::from_ne_bytes(word)
        })
        .collect()
}

/// A token, closed when this is dropped.
pub(super) struct Token(OwnedHandle);

impl Token {
    /// The token of this program, opened for what `access` says.
    pub(super) fn of_this_program(access: u32) -> io::Result<Token> {
        // SAFETY: the handle that `GetCurrentProcess` gives is of this program and needs no closing.
        Token::of(unsafe { GetCurrentProcess() }, access)
    }

    /// The token of the program that `process` (a handle that is open) is of, opened for what `access` says.
    fn of(process: Handle, access: u32) -> io::Result<Token> {
        let mut token = null_mut();
        // SAFETY: the handle is open for as long as the call takes; `token` is written with a handle that is owned from here on.
        if unsafe { OpenProcessToken(process, access, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle was just opened and is nobody else's; it is closed once, by the `OwnedHandle`.
        Ok(Token(unsafe { OwnedHandle::from_raw_handle(token) }))
    }

    fn raw(&self) -> Handle {
        self.0.as_raw_handle()
    }

    /// What the system says of the token under `class`, as bytes: the size is asked first.
    fn information(&self, class: u32) -> io::Result<Vec<u8>> {
        let mut size = 0_u32;
        // SAFETY: with no buffer the call writes only the size that it needs (and fails for it).
        unsafe { GetTokenInformation(self.raw(), class, null_mut(), 0, &mut size) };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut bytes = vec![0_u8; size as usize];
        // SAFETY: the buffer has the `size` bytes that it says it has, and the call writes no more.
        if unsafe { GetTokenInformation(self.raw(), class, bytes.as_mut_ptr().cast(), size, &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        bytes.truncate(size as usize);
        Ok(bytes)
    }

    /// What the system is told of the token under `class`: a struct that is a pointer, to `to`, which the call reads at once.
    fn set_pointer(&self, class: u32, to: *const c_void) -> io::Result<()> {
        let pointer = Pointer { to };
        // SAFETY: the struct is one pointer, as long as the call is told, and what it points at is kept by the caller until the call is over.
        let set = unsafe { SetTokenInformation(self.raw(), class, (&raw const pointer).cast(), size_of::<Pointer>() as u32) };
        if set == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    /// Whether the token is elevated: the full token of an administrator, which the ordinary token that the system makes for one at sign-in is not.
    pub(super) fn elevated(&self) -> io::Result<bool> {
        let bytes = self.information(TOKEN_ELEVATION)?;
        let word: [u8; 4] = bytes.get(..4).and_then(|word| word.try_into().ok()).ok_or_else(|| io::Error::other("the system gave no answer"))?;
        Ok(u32::from_ne_bytes(word) != 0)
    }

    /// The level of integrity of the token: the last number of the SID of its label (`MEDIUM`, `HIGH`, ...).
    pub(super) fn integrity(&self) -> io::Result<u32> {
        let sid = sid_in(&self.information(TOKEN_INTEGRITY_LEVEL)?)?;
        let last = sid.len().checked_sub(4).filter(|at| *at >= 8).ok_or_else(|| io::Error::other("the system gave a label that is not one"))?;
        Ok(u32::from_le_bytes([sid[last], sid[last + 1], sid[last + 2], sid[last + 3]]))
    }

    /// The SID of the person that the token is of.
    pub(super) fn user(&self) -> io::Result<Vec<u8>> {
        sid_in(&self.information(TOKEN_USER)?)
    }

    /// The SID that what a program with the token makes is owned by.
    #[cfg(test)]
    pub(super) fn owner(&self) -> io::Result<Vec<u8>> {
        sid_in(&self.information(TOKEN_OWNER)?)
    }

    /// The access list that what a program with the token makes has when its maker names none, as the system keeps it: the bytes of the list, from its header.
    #[cfg(test)]
    pub(super) fn default_dacl(&self) -> io::Result<Vec<u8>> {
        let bytes = self.information(TOKEN_DEFAULT_DACL)?;
        let wrong = || io::Error::other("the system gave an access list that is not one");
        let at = pointed_to(&bytes, 0)?;
        let size = usize::from(u16::from_le_bytes(bytes.get(at + 2..at + 4).and_then(|word| word.try_into().ok()).ok_or_else(wrong)?));
        bytes.get(at..at + size).map(<[u8]>::to_vec).ok_or_else(wrong)
    }

    /// The groups of the token, each as its SID and its attributes (`lets_through` says whether a group counts for access or only against it).
    pub(super) fn groups(&self) -> io::Result<Vec<(Vec<u8>, u32)>> {
        let bytes = self.information(TOKEN_GROUPS)?;
        let wrong = || io::Error::other("the system gave a list of groups that is not one");
        let count = u32::from_ne_bytes(bytes.get(..4).and_then(|word| word.try_into().ok()).ok_or_else(wrong)?) as usize;
        // `TOKEN_GROUPS` is a count and then the groups, which begin where a pointer can: each is a pointer to a SID and its attributes.
        (0..count)
            .map(|ix| {
                let at = size_of::<usize>() + ix * size_of::<SidAndAttributes>();
                let attributes = bytes.get(at + size_of::<usize>()..at + size_of::<usize>() + 4).and_then(|word| word.try_into().ok()).map(u32::from_ne_bytes).ok_or_else(wrong)?;
                Ok((sid_at(&bytes, at)?, attributes))
            })
            .collect()
    }

    /// The first number of each privilege that the token has (the `LUID`s of `TOKEN_PRIVILEGES`: 23 is `SeChangeNotifyPrivilege`), whether it is enabled or not.
    pub(super) fn privileges(&self) -> io::Result<Vec<u32>> {
        let bytes = self.information(TOKEN_PRIVILEGES)?;
        let wrong = || io::Error::other("the system gave a list of privileges that is not one");
        let count = u32::from_ne_bytes(bytes.get(..4).and_then(|word| word.try_into().ok()).ok_or_else(wrong)?) as usize;
        // Each is a `LUID` (two numbers) and its attributes: twelve bytes.
        (0..count).map(|ix| bytes.get(4 + 12 * ix..8 + 12 * ix).and_then(|word| word.try_into().ok()).map(u32::from_ne_bytes).ok_or_else(wrong)).collect()
    }

    /// Sets the level of integrity of the token, which a program can only lower: a label of a level that is higher than the program's own is refused.
    pub(super) fn lower_integrity_to(&self, level: u32) -> io::Result<()> {
        // The SID of the label: `S-1-16-level`, which is revision 1, one number, the authority of labels (16) and the level.
        let mut bytes = [0_u8; 12];
        bytes[0] = 1;
        bytes[1] = 1;
        bytes[7] = 16;
        bytes[8..].copy_from_slice(&level.to_le_bytes());
        let sid = as_words(&bytes);
        let label = SidAndAttributes { sid: sid.as_ptr().cast(), attributes: SE_GROUP_INTEGRITY };
        // SAFETY: `label` and the SID that it points at outlive the call, and the length is that of the label and of the SID, as the call asks.
        let set = unsafe { SetTokenInformation(self.raw(), TOKEN_INTEGRITY_LEVEL, (&raw const label).cast(), (size_of::<SidAndAttributes>() + bytes.len()) as u32) };
        if set == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    /// Makes the person the owner of what a program with the token makes, and the person and the system the ones that may open it (its default access list). The token of an elevated
    /// program names the administrators for both, which a reduced token can only deny: left so, the server could not open the programs of its own panes by their numbers, and the
    /// person's other programs could not open the server.
    pub(super) fn belong_to_the_person(&self) -> io::Result<()> {
        let user = self.user()?;
        // The system reads the SID and the list as words, so they are kept in memory that is aligned as such.
        let acl = as_words(&acl_of(&[&user, &SYSTEM_SID], GENERIC_ALL));
        let owner = as_words(&user);
        self.set_pointer(TOKEN_OWNER, owner.as_ptr().cast())?;
        self.set_pointer(TOKEN_DEFAULT_DACL, acl.as_ptr().cast())
    }
}

/// Whether this program is elevated.
pub fn is_elevated() -> io::Result<bool> {
    Token::of_this_program(TOKEN_QUERY)?.elevated()
}

/// `PROCESS_QUERY_LIMITED_INFORMATION`: the least that a program is opened for to ask what its token is.
const QUERY_LIMITED: u32 = 0x0000_1000;

/// Whether the program with this number is elevated, from its token, which is opened for no more than a question and so are the program and the token. An answer that cannot be had (the
/// number is no program's, or the system does not let this program open the one that has it) is an error and not a no: a caller that is to act on a yes must not take it for one.
pub fn is_elevated_program(number: u32) -> io::Result<bool> {
    // SAFETY: a plain call that is given numbers and no memory of this program's.
    let handle = unsafe { OpenProcess(QUERY_LIMITED, 0, number) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened, is nobody else's, and is closed once, by the `OwnedHandle`.
    let process = unsafe { OwnedHandle::from_raw_handle(handle) };
    Token::of(process.as_raw_handle(), TOKEN_QUERY)?.elevated()
}

/// What another program of this computer is, next to this one, for the one question that a look at a window of it asks: is it the same person's, and has it more than this one has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compared {
    /// Its token is of the person that this program runs for.
    pub same_user: bool,
    /// It is elevated and this program is not, or its level of integrity is higher than this program's: what such a program shows is not for a program that has less to be given.
    pub stronger: bool,
}

/// How the program with this number compares with this one, from the two tokens, each opened for no more than a question (as `is_elevated_program` does). An answer that cannot be had is an
/// error and never a "no": the number is no program's, or the system does not let this program open the token of the one that has it, and a caller that is to look into a window of it must take
/// that for a refusal. A level of integrity that is not equal to this program's but is lower is not stronger.
pub fn compared_program(number: u32) -> io::Result<Compared> {
    // SAFETY: a plain call that is given numbers and no memory of this program's.
    let handle = unsafe { OpenProcess(QUERY_LIMITED, 0, number) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened, is nobody else's, and is closed once, by the `OwnedHandle`.
    let process = unsafe { OwnedHandle::from_raw_handle(handle) };
    let theirs = Token::of(process.as_raw_handle(), TOKEN_QUERY)?;
    let own = Token::of_this_program(TOKEN_QUERY)?;
    let (theirs_elevated, own_elevated) = (theirs.elevated()?, own.elevated()?);
    let stronger = (theirs_elevated && !own_elevated) || theirs.integrity()? > own.integrity()?;
    Ok(Compared { same_user: theirs.user()? == own.user()?, stronger })
}

/// A reduced copy of the token of this program, as primary a token as the original: its privileges are gone but one, its groups that make an administrator can only deny, its
/// level of integrity is the ordinary one, and what it makes is the person's and the system's (`belong_to_the_person`). The group of the administrators, where the token has it, is
/// named to be made one that can only deny besides what `LUA_TOKEN` does of its own, so that the copy does not depend on what that flag counts as an administrator's. The copy is looked
/// at before it is given: one that is still elevated, has a level above the ordinary one, has a privilege besides the one that every program has, or has the group of the
/// administrators enabled, is an error, and never a token that is used all the same. (`CreateRestrictedToken` needs no right of an administrator, and a token that is made from the
/// one that the program has may start a program, `CreateProcessAsUser` says, without `SeAssignPrimaryTokenPrivilege`.)
pub(super) fn reduced_token() -> io::Result<Token> {
    let own = during("opening the token of this program", Token::of_this_program(TO_COPY))?;
    let groups = during("reading the groups of this program", own.groups())?;
    let administrators: Vec<&[u8]> = groups.iter().map(|(sid, _)| sid.as_slice()).filter(|sid| *sid == ADMINISTRATORS_SID).collect();
    let reduced = reduced_from(&own, &administrators)?;
    // A level below the ordinary one stays as it is: a program can only lower its level, and one that is not elevated needs no reduced copy at all.
    if during("reading the level of the copy", reduced.integrity())? > MEDIUM {
        during("lowering the level of the copy", reduced.lower_integrity_to(MEDIUM))?;
    }
    during("giving the copy to the person", reduced.belong_to_the_person())?;
    if during("looking at the copy", reduced.elevated())? {
        return Err(io::Error::other("the copy of the token is elevated still"));
    }
    if during("looking at the copy", reduced.integrity())? > MEDIUM {
        return Err(io::Error::other("the copy of the token has a level of integrity above the ordinary one"));
    }
    if let Some(other) = during("looking at the copy", reduced.privileges())?.into_iter().find(|privilege| *privilege != SE_CHANGE_NOTIFY) {
        return Err(io::Error::other(format!("the copy of the token has the privilege {other} still")));
    }
    if during("looking at the copy", reduced.groups())?.iter().any(|(sid, attributes)| sid == &ADMINISTRATORS_SID && lets_through(*attributes)) {
        return Err(io::Error::other("the copy of the token has the group of the administrators enabled still"));
    }
    Ok(reduced)
}

/// The copy of `own` with its privileges taken away but one, with the groups that make an administrator made ones that can only deny (`LUA_TOKEN`), and with the groups of the SIDs in
/// `deny_only` made so too. A test makes a group that every token has one that can only deny, to see that the call does it and that the groups are read as they are.
pub(super) fn reduced_from(own: &Token, deny_only: &[&[u8]]) -> io::Result<Token> {
    let sids: Vec<Vec<u32>> = deny_only.iter().map(|sid| as_words(sid)).collect();
    let groups: Vec<SidAndAttributes> = sids.iter().map(|sid| SidAndAttributes { sid: sid.as_ptr().cast(), attributes: 0 }).collect();
    let mut made = null_mut();
    // SAFETY: the token is open with the rights that the call asks for; the groups are an array of the SIDs that `sids` holds, which outlive the call, and are counted (none is a null
    // pointer where there are none); no privilege or restricting SID is listed; `made` is written with a handle that is owned from here on.
    let said = unsafe {
        CreateRestrictedToken(own.raw(), DISABLE_MAX_PRIVILEGE | LUA_TOKEN, groups.len() as u32, if groups.is_empty() { null() } else { groups.as_ptr().cast() }, 0, null(), 0, null(), &mut made)
    };
    if said == 0 {
        return during("making the copy of the token", Err(io::Error::last_os_error()));
    }
    // SAFETY: as above, the handle was just made and is nobody else's.
    Ok(Token(unsafe { OwnedHandle::from_raw_handle(made) }))
}

/// The error of one step, with what the step was for in front of the system's words: where a start with a reduced token fails, the person sees which of its steps it was.
fn during<T>(what: &str, result: io::Result<T>) -> io::Result<T> {
    result.map_err(|error| io::Error::new(error.kind(), format!("{what}: {}", crate::io_words::why(&error))))
}

/// A handle that the program that is started inherits: a copy of the one that is given, which is not inheritable until it is made so, and is closed when this is dropped.
fn inheritable(file: &File) -> io::Result<OwnedHandle> {
    let copy = OwnedHandle::from(file.try_clone()?);
    // SAFETY: only the flag of a handle that this function owns is changed.
    if unsafe { SetHandleInformation(copy.as_raw_handle(), HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(copy)
}

/// The list of attributes of a start that has one: the handles that the program inherits. Every handle of this program that is inheritable would be given to a program that is
/// started with `bInheritHandles` (what a start of another thread that is made at the same moment may have made so, the log among them); with the list the program has these and no more.
struct AttributeList {
    /// The memory that the system keeps the list in, as words so that a pointer in it is aligned.
    memory: Vec<usize>,
    /// The handles that the list points at: it keeps no copy of them, so they stay until the list is done with.
    _handles: Vec<Handle>,
}

impl AttributeList {
    fn inheriting(handles: &[Handle]) -> io::Result<AttributeList> {
        let mut size = 0_usize;
        // SAFETY: with no list the call writes only the size that it needs (and fails for it).
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut memory = vec![0_usize; size.div_ceil(size_of::<usize>())];
        // SAFETY: the memory is as large as the call said, and is not moved while the list is in use.
        if unsafe { InitializeProcThreadAttributeList(memory.as_mut_ptr().cast(), 1, 0, &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let kept = handles.to_vec();
        // SAFETY: the list was made above; the array of handles is kept with it (the list holds a pointer to it, and the call that starts the program reads it).
        let set = unsafe {
            UpdateProcThreadAttribute(memory.as_mut_ptr().cast(), 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, kept.as_ptr().cast(), std::mem::size_of_val(kept.as_slice()), null_mut(), null_mut())
        };
        let list = AttributeList { memory, _handles: kept };
        if set == 0 {
            // `list` is dropped here, which deletes what `InitializeProcThreadAttributeList` made.
            return Err(io::Error::last_os_error());
        }
        Ok(list)
    }

    fn pointer(&mut self) -> *mut c_void {
        self.memory.as_mut_ptr().cast()
    }
}

impl Drop for AttributeList {
    fn drop(&mut self) {
        // SAFETY: the list was made by `inheriting`, and is deleted once.
        unsafe { DeleteProcThreadAttributeList(self.pointer()) };
    }
}

/// A program that was started with a reduced token. The handle of the program is held, so that its number is nobody else's for as long as this is; the server's start lets it go at
/// once, as the start of a `Command` does, and a test that waits for the program keeps it and asks for its number.
pub struct Spawned {
    #[cfg(test)]
    id: u32,
    _process: OwnedHandle,
}

#[cfg(test)]
impl Spawned {
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The code that the program ended with, and none while it runs (or when the system cannot say).
    pub fn exit_code(&self) -> Option<u32> {
        const STILL_ACTIVE: u32 = 259;
        let mut code = 0_u32;
        // SAFETY: the handle is the program's own, held by `self`, and `code` is a number that the call writes.
        let asked = unsafe { GetExitCodeProcess(self._process.as_raw_handle(), &mut code) };
        (asked != 0 && code != STILL_ACTIVE).then_some(code)
    }
}

/// Starts the program of `command` with a reduced copy of the token of this program (`reduced_token`), and the flags that `os_process::detached` gives a program that stays: no
/// console, and a group of its own. The program has nothing to read (the NUL device), and `log` for what it writes to its standard output and error output, which are the only
/// handles of this program that it is given. It has the environment of this program with what the command sets and without what it removes (`environment_of`), the folder that
/// the command names (this program's own where it names none), and the arguments as the command has them. What `Command` says of its standard handles is not looked at: they are the
/// two above.
pub fn spawn_reduced(command: &Command, log: &File) -> io::Result<Spawned> {
    spawn_with(&reduced_token()?, command, log)
}

/// The start of `spawn_reduced`, with the token that is given: the copy that `reduced_token` made, or one that a test made in another way.
pub(super) fn spawn_with(token: &Token, command: &Command, log: &File) -> io::Result<Spawned> {
    let nul_ended = |mut units: Vec<u16>| {
        units.push(0);
        units
    };
    let program = command.get_program();
    let arguments: Vec<String> = command.get_args().map(|argument| argument.to_string_lossy().into_owned()).collect();
    let application = nul_ended(wide(program));
    let mut line = nul_ended(command_line(&program.to_string_lossy(), &arguments).encode_utf16().collect());
    let folder = command.get_current_dir().map(|folder| nul_ended(wide(folder.as_os_str())));
    let environment = environment_block(&environment_of(command, std::env::vars_os()));

    let (nothing, said) = (inheritable(&File::open("NUL")?)?, inheritable(log)?);
    let handles = [nothing.as_raw_handle(), said.as_raw_handle()];
    let mut attributes = AttributeList::inheriting(&handles)?;
    // SAFETY: a start info is numbers and pointers, and null is a valid value for each of them.
    let mut startup: StartupInfoExW = unsafe { std::mem::zeroed() };
    startup.startup.cb = size_of::<StartupInfoExW>() as u32;
    startup.startup.flags = STARTF_USESTDHANDLES;
    (startup.startup.std_input, startup.startup.std_output, startup.startup.std_error) = (handles[0], handles[1], handles[1]);
    startup.attributes = attributes.pointer();
    // SAFETY: as above, a block of numbers and pointers that is made for the call to write.
    let mut made: ProcessInformation = unsafe { std::mem::zeroed() };
    let flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | DETACHED_FLAGS;
    // SAFETY: the token, the names, the line (which the call may write in, and is a copy), the environment block, the folder (null where none is named) and the start info with its list
    // of handles all outlive the call; the start info is passed whole (it is a `STARTUPINFOEXW`, as `cb` says); `made` is written with two handles that are owned from here on.
    let created = unsafe {
        CreateProcessAsUserW(
            token.raw(),
            application.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            1,
            flags,
            environment.as_ptr().cast(),
            folder.as_ref().map_or(null(), |folder| folder.as_ptr()),
            (&raw const startup).cast(),
            &mut made,
        )
    };
    if created == 0 {
        return during("starting the program with the copy of the token", Err(io::Error::last_os_error()));
    }
    // SAFETY: the two handles were just made and are nobody else's; the thread's is closed at once (nothing waits for it), and the program's is held.
    let (process, _) = unsafe { (OwnedHandle::from_raw_handle(made.process), OwnedHandle::from_raw_handle(made.thread)) };
    Ok(Spawned {
        #[cfg(test)]
        id: made.process_id,
        _process: process,
    })
}

/// Starts the program of `command` as the standalone server is started (`os_process::spawn_detached`: no console, a group of its own, nothing of this program's standard handles),
/// with the token that this program has when it is not elevated, and with a reduced copy of it when it is (`way`). A start that cannot be made with a reduced token is an error that
/// says what a person does, and not a start with the token that this program has. The standard handles of `command` are not looked at when the token is reduced: the program has nothing
/// to read and writes to `log`, as `start_daemon` makes the command say.
pub fn start_detached(command: &mut Command, log: &File) -> io::Result<()> {
    start_detached_as(way(is_elevated()), command, log)
}

/// `start_detached` for a way that is given: a test makes the start that an elevated program makes without being one.
pub fn start_detached_as(way: Way, command: &mut Command, log: &File) -> io::Result<()> {
    start_by(way, command, |command| crate::os_process::spawn_detached(command).map(drop), |command| spawn_reduced(command, log).map(drop))
}
