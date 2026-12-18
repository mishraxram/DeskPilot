//! Which account a process runs as, to know who holds each end of the pipe.

#![allow(unsafe_code)]

use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    EqualSid, GetTokenInformation, PSID, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::PWSTR;

/// Refuse a pipe whose server does not run as the current user, so that another
/// account that took the name first gets no request. Call before writing to it.
/// Anything Windows will not tell us counts as a refusal.
pub fn check_server(pipe: &File) -> io::Result<()> {
    same_user(pipe).map_err(|e| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("cannot trust the pipe's owner, so nothing was sent: {e}"),
        )
    })
}

fn same_user(pipe: &File) -> io::Result<()> {
    let mut pid = 0;
    // SAFETY: the handle stays open while `pipe` is borrowed, and `pid` is a
    // valid place to write.
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid)? };
    // SAFETY: the call takes no pointers.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)? };
    // SAFETY: the handle is new and valid, and this is its only owner.
    let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
    let server = token_user(HANDLE(process.as_raw_handle()))?;
    let own = own_user()?;
    // SAFETY: both SIDs point into buffers that are alive until this returns.
    unsafe { EqualSid(sid(&server), sid(&own)) }
        .map_err(|_| io::Error::other("it belongs to another user"))
}

/// The current user's SID as text (`S-1-5-...`).
pub(crate) fn user_sid() -> io::Result<String> {
    let user = own_user()?;
    let mut text = PWSTR::null();
    // SAFETY: the SID points into `user`, which is still alive.
    unsafe { ConvertSidToStringSidW(sid(&user), &mut text)? };
    // SAFETY: on success `text` is a NUL-terminated string.
    let name = unsafe { text.to_string() };
    // SAFETY: Windows allocated `text` for us to free, once.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    name.map_err(io::Error::other)
}

fn own_user() -> io::Result<Vec<u64>> {
    // SAFETY: GetCurrentProcess gives a pseudo handle that needs no closing.
    token_user(unsafe { GetCurrentProcess() })
}

/// The TOKEN_USER of the account `process` runs as, with the SID it points to.
fn token_user(process: HANDLE) -> io::Result<Vec<u64>> {
    let mut token = HANDLE::default();
    // SAFETY: `process` is an open process handle and `token` a valid place to write.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token)? };
    // SAFETY: the token is new and valid, and this is its only owner.
    let owned = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let token = HANDLE(owned.as_raw_handle());
    let mut len = 0;
    // SAFETY: with no buffer this call only writes the size needed into `len`.
    // It reports that as an error, so the result is ignored.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut len) };
    // u64 items, so the buffer is aligned for TOKEN_USER.
    let mut buffer = vec![0u64; (len as usize).div_ceil(8)];
    let start = buffer.as_mut_ptr().cast();
    // SAFETY: the buffer has room for at least `len` bytes.
    unsafe { GetTokenInformation(token, TokenUser, Some(start), len, &mut len)? };
    Ok(buffer)
}

/// The SID inside a buffer from `token_user`. Valid while the buffer lives.
fn sid(user: &[u64]) -> PSID {
    // SAFETY: Windows filled the aligned buffer with a TOKEN_USER.
    unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pipe;

    #[test]
    fn our_own_pipe_is_trusted_and_a_plain_file_is_not() {
        let name = format!(r"\\.\pipe\deskpilot-test-owner-{}", std::process::id());
        let _server = Pipe::create(&name).unwrap();
        let client = File::options().read(true).write(true).open(&name).unwrap();
        check_server(&client).unwrap();

        let file = File::open(std::env::current_exe().unwrap()).unwrap();
        assert!(check_server(&file).is_err());
    }
}
