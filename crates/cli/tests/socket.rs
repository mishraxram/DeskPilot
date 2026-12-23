//! The daemon's socket: private, one daemon only, bounded requests.
#![cfg(unix)]

use std::io::{BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use cli::{Daemon, bind, read_request, serve};
use contract::{Action, AppScope, TaskId, WindowId};
use driver_mock::MockDriver;
use mcp::wire::{MAX_REQUEST_BYTES, Request};
use policy::{Approval, Approver, Mode, Policy};

#[test]
fn socket_is_private_and_not_shared() {
    let dir = std::env::temp_dir().join(format!("deskpilot-sock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("d.sock");

    let first = bind(&path).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(bind(&path).is_err(), "a second daemon must not take over");

    // The first daemon is gone but its file is left behind.
    drop(first);
    bind(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

fn send(bytes: Vec<u8>) -> Result<Request, String> {
    let (mut client, server) = UnixStream::pair().unwrap();
    let writer = std::thread::spawn(move || {
        // The reader may stop early on an oversized request.
        let _ = client.write_all(&bytes);
    });
    let request = read_request(BufReader::new(&server));
    drop(server);
    writer.join().unwrap();
    request
}

#[test]
fn requests_are_one_bounded_line_and_cannot_approve() {
    assert!(send(b"{\"op\":\"observe\",\"app\":\"a\"}\n".to_vec()).is_ok());
    assert!(send(b"{\"op\":\"approve\"}\n".to_vec()).is_err());
    assert!(send(vec![b' '; MAX_REQUEST_BYTES as usize + 10]).is_err());
}

struct No;

impl Approver for No {
    fn ask(&mut self, _: &Action) -> Approval {
        Approval::No
    }
    fn ask_switch(&mut self, _: &str, _: Duration) -> Approval {
        Approval::No
    }
}

#[test]
fn a_client_that_sends_nothing_gets_no_reply() {
    // `deskpilot doctor` connects and hangs up to see whether a daemon is there.
    let dir = std::env::temp_dir().join(format!("deskpilot-probe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("d.sock");
    let listener = bind(&path).unwrap();
    std::thread::spawn(move || {
        let window = WindowId {
            app: "mousepad".into(),
            pid: 1,
            handle: 2,
            title: "Untitled".into(),
        };
        let scope = AppScope { apps: vec![] };
        let timeout = Duration::from_secs(1);
        let policy = Policy::new(Mode::DryRun, scope, Box::new(No), TaskId(1), timeout);
        let driver = Box::new(MockDriver::new(window, vec![]));
        serve(listener, &mut Daemon::new(driver, policy, Vec::new()));
    });

    let mut client = UnixStream::connect(&path).unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    let mut reply = String::new();
    client.read_to_string(&mut reply).unwrap();
    assert_eq!(reply, "");
    std::fs::remove_dir_all(&dir).unwrap();
}
