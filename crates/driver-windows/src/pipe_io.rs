//! Reads and writes on the daemon's pipe, each with a time limit.
//!
//! The pipe is opened for overlapped I/O, so every call on its handle has to
//! pass an OVERLAPPED. That is why this is not a `File`.

#![allow(unsafe_code)]

use std::io::{self, Read, Write};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, HANDLE,
};
use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows::Win32::System::Threading::CreateEventW;
use windows::core::PCWSTR;

/// The client now on the pipe. A read or write that makes no progress within
/// the time limit fails with `TimedOut`.
pub struct PipeClient {
    pub(crate) pipe: HANDLE,
    pub(crate) timeout_ms: u32,
}

impl Read for PipeClient {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let pipe = self.pipe;
        // SAFETY: `start` only begins a read on `pipe` into `buffer`, which is
        // borrowed for longer than this call.
        let read = unsafe {
            overlapped(pipe, self.timeout_ms, |state| {
                ReadFile(pipe, Some(buffer), None, Some(state))
            })
        };
        match read {
            Ok(n) => Ok(n as usize),
            // The client closed its end.
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            Err(e) => Err(io_error(e)),
        }
    }
}

impl Write for PipeClient {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let pipe = self.pipe;
        // SAFETY: `start` only begins a write on `pipe` from `buffer`, which is
        // borrowed for longer than this call.
        let written = unsafe {
            overlapped(pipe, self.timeout_ms, |state| {
                WriteFile(pipe, Some(buffer), None, Some(state))
            })
        };
        written.map(|n| n as usize).map_err(io_error)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A cancelled call is one that ran out of time: nothing else cancels them.
fn io_error(error: windows::core::Error) -> io::Error {
    if error.code() == ERROR_OPERATION_ABORTED.to_hresult() {
        io::ErrorKind::TimedOut.into()
    } else {
        error.into()
    }
}

/// Run one overlapped call, wait at most `timeout_ms` for it, and return the
/// number of bytes it moved.
///
/// # Safety
/// `start` must begin at most one operation, on `pipe`, with the OVERLAPPED it
/// is given, and any buffer it hands to Windows must outlive this call.
pub(crate) unsafe fn overlapped(
    pipe: HANDLE,
    timeout_ms: u32,
    start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
) -> windows::core::Result<u32> {
    // SAFETY: no attributes and no name. Manual reset, as overlapped I/O needs.
    let event = unsafe { CreateEventW(None, true, false, PCWSTR::null())? };
    let mut state = OVERLAPPED {
        hEvent: event,
        ..Default::default()
    };
    let state = &raw mut state;
    let mut moved = 0;
    let result = match start(state) {
        Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => Err(e),
        // SAFETY: `state` lives until this function returns.
        _ => match unsafe { GetOverlappedResultEx(pipe, state, &mut moved, timeout_ms, false) } {
            Ok(()) => Ok(moved),
            // Out of time, or failed. Windows may still be using `state` and
            // the buffer, so cancel and wait until it has let go of both.
            Err(_) => {
                // SAFETY: the same pipe and OVERLAPPED. It fails harmlessly
                // if the operation has already ended.
                let _ = unsafe { CancelIoEx(pipe, Some(state)) };
                // SAFETY: as above; this waits for the operation to end.
                unsafe { GetOverlappedResult(pipe, state, &mut moved, true) }.map(|()| moved)
            }
        },
    };
    // SAFETY: the event was created above, nothing uses it now, closed once.
    let _ = unsafe { CloseHandle(event) };
    result
}
