//! The named pipe the daemon listens on. Current user only, this machine only.

#![allow(unsafe_code)]

use std::io::{self, Read};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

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
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{GetCurrentProcess, INFINITE, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

use crate::pipe_io::{PipeClient, overlapped};
use crate::sddl;

/// How long a client may take to send or read, as on the Linux socket.
const TIMEOUT_MS: u32 = 5000;

/// The one instance of the daemon's pipe, reused for every client.
pub struct Pipe {
    handle: OwnedHandle,
    timeout_ms: u32,
}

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
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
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
        // SAFETY: the handle is new and valid, and `Pipe` is its only owner.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok(Pipe {
            handle,
            timeout_ms: TIMEOUT_MS,
        })
    }

    /// Hand each client to `answer`, one at a time. Returns only if the pipe
    /// itself fails.
    pub fn serve(
        self,
        mut answer: impl FnMut(&mut PipeClient) -> io::Result<()>,
    ) -> io::Result<()> {
        let handle = HANDLE(self.handle.as_raw_handle());
        loop {
            // SAFETY: `handle` is our pipe, open as long as `self` lives, and
            // the call takes no buffer.
            let connected = unsafe {
                overlapped(handle, INFINITE, |state| {
                    ConnectNamedPipe(handle, Some(state))
                })
            };
            let gone = match connected {
                Ok(_) => false,
                // The client got in before we started to wait.
                Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => false,
                // It got in and left again.
                Err(e) if e.code() == ERROR_NO_DATA.to_hresult() => true,
                Err(e) => return Err(e.into()),
            };
            if !gone {
                let mut client = PipeClient {
                    pipe: handle,
                    timeout_ms: self.timeout_ms,
                };
                // Disconnecting throws away a reply not yet read, so first
                // wait, within the time limit, for the client to hang up.
                let served = answer(&mut client)
                    .and_then(|()| client.read(&mut [0]))
                    .map(drop);
                if let Err(e) = served {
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

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// Connect as a client, waiting while the one instance is busy.
    fn open(name: &str) -> File {
        for _ in 0..500 {
            match File::options().read(true).write(true).open(name) {
                Ok(file) => return file,
                // ERROR_PIPE_BUSY
                Err(e) if e.raw_os_error() == Some(231) => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(e) => panic!("open {name}: {e}"),
            }
        }
        panic!("{name} stayed busy");
    }

    #[test]
    fn a_silent_client_is_dropped_and_the_next_one_is_served() {
        let name = format!(r"\\.\pipe\deskpilot-test-silent-{}", std::process::id());
        let mut pipe = Pipe::create(&name).unwrap();
        pipe.timeout_ms = 500;
        // `serve` only returns on failure; the thread ends with the tests.
        thread::spawn(move || {
            pipe.serve(|client| {
                let mut byte = [0];
                client.read_exact(&mut byte)?;
                client.write_all(&byte)
            })
        });

        let mut silent = open(&name);
        let mut next = open(&name);
        next.write_all(b"x").unwrap();
        let mut reply = [0];
        next.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"x");
        // The silent client was cut off, not answered.
        assert!(matches!(silent.read(&mut [0]), Ok(0) | Err(_)));
    }
}
