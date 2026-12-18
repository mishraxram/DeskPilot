//! The named pipe the daemon listens on. Current user only, this machine only.

#![allow(unsafe_code)]

use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

use crate::sddl;

/// The one instance of the daemon's pipe, reused for every client.
pub struct Pipe(File);

impl Pipe {
    /// Create `name` (`\\.\pipe\...`) for the current user only. Fails if it
    /// already exists, which means a daemon is running or the name is taken.
    pub fn create(name: &str) -> io::Result<Pipe> {
        let rule = HSTRING::from(sddl::only(&user_sid()?));
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `rule` is a NUL-terminated string that outlives the call, and
        // `descriptor` is a valid place for Windows to write its pointer.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &rule,
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;
        }
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        // SAFETY: the name and `attributes` (with its descriptor) live until the
        // call returns, and Windows keeps its own copy of both.
        let handle = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(name),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                65536,
                65536,
                0,
                Some(&attributes),
            )
        };
        // Read before LocalFree can replace it.
        let error = io::Error::last_os_error();
        // SAFETY: Windows allocated the descriptor for us to free, once.
        unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
        if handle.is_invalid() {
            // FILE_FLAG_FIRST_PIPE_INSTANCE answers "access denied" for a taken name.
            return Err(match error.kind() {
                io::ErrorKind::PermissionDenied => {
                    io::Error::other("another daemon is already listening")
                }
                _ => error,
            });
        }
        // SAFETY: the handle is new and valid, and the File is its only owner.
        Ok(Pipe(unsafe { File::from_raw_handle(handle.0) }))
    }

    /// Hand each client to `answer`, one at a time. Returns only if the pipe
    /// itself fails.
    // shortcut: no timeout, so a client that sends or reads nothing holds up
    // the others until it closes; use overlapped I/O when that bites.
    pub fn serve(self, mut answer: impl FnMut(&File) -> io::Result<()>) -> io::Result<()> {
        let handle = HANDLE(self.0.as_raw_handle());
        loop {
            // SAFETY: `handle` is our pipe, open as long as `self.0` lives. No
            // OVERLAPPED means the call waits here.
            let gone = match unsafe { ConnectNamedPipe(handle, None) } {
                Ok(()) => false,
                // The client got in before we started to wait.
                Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => false,
                // It got in and left again.
                Err(e) if e.code() == ERROR_NO_DATA.to_hresult() => true,
                Err(e) => return Err(e.into()),
            };
            if !gone {
                // The flush waits until the client has read the reply.
                if let Err(e) = answer(&self.0).and_then(|()| self.0.sync_all()) {
                    eprintln!("client: {e}");
                }
            }
            // SAFETY: the same open pipe; this frees it for the next client.
            unsafe { DisconnectNamedPipe(handle)? };
        }
    }
}

/// The current user's SID as text (`S-1-5-...`).
fn user_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess gives a pseudo handle that needs no closing, and
    // `token` is a valid place to write.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)? };
    let sid = token_sid(token);
    // SAFETY: the token was opened above and is closed once.
    let _ = unsafe { CloseHandle(token) };
    sid
}

fn token_sid(token: HANDLE) -> io::Result<String> {
    let mut len = 0;
    // SAFETY: with no buffer this call only writes the size needed into `len`.
    // It reports that as an error, so the result is ignored.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut len) };
    // u64 items, so the buffer is aligned for TOKEN_USER.
    let mut buffer = vec![0u64; (len as usize).div_ceil(8)];
    let start = buffer.as_mut_ptr().cast();
    // SAFETY: the buffer has room for at least `len` bytes.
    unsafe { GetTokenInformation(token, TokenUser, Some(start), len, &mut len)? };
    // SAFETY: Windows filled the aligned buffer with a TOKEN_USER.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    // SAFETY: the SID pointer points into `buffer`, which is still alive.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text)? };
    // SAFETY: on success `text` is a NUL-terminated string.
    let sid = unsafe { text.to_string() };
    // SAFETY: Windows allocated `text` for us to free, once.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid.map_err(io::Error::other)
}
