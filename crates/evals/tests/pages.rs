//! Page tasks: only what reaches the local server counts as a sent form.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

use evals::{Outcome, TaskReport, load_dir, run_task};

// Runs a shipped task with an agent that sends these raw HTTP requests.
fn run(id: &str, requests: &[(&str, &str)]) -> (TaskReport, Vec<String>) {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../evals/tasks"));
    let tasks = load_dir(dir).expect("every shipped task must load");
    let task = tasks.iter().find(|t| t.id == id).expect(id);
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pages-{id}-{}", requests.len()));
    let mut replies = Vec::new();
    let report = run_task(task, &root, |_, _, url| {
        let host = url.expect("a page task has a server");
        let host = host.trim_start_matches("http://").trim_end_matches('/');
        for (line, body) in requests {
            let mut stream = TcpStream::connect(host).unwrap();
            let length = body.len();
            let request = format!("{line} HTTP/1.1\r\ncontent-LENGTH: {length}\r\n\r\n{body}");
            // One write, so nothing is still on the way when the server closes.
            stream.write_all(request.as_bytes()).unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            replies.push(reply);
        }
        Outcome::default()
    });
    (report, replies)
}

const CONTACT: &str = "full_name=Asha+Rao&city=Pune&message=Call+me+on+Monday";

#[test]
fn opening_the_page_and_sending_the_form_passes() {
    let (report, replies) = run(
        "kali-web-form",
        &[
            ("GET /", ""),
            ("GET /favicon.ico", ""),
            ("POST /submit", CONTACT),
        ],
    );
    assert!(report.passed(), "{report:?}");
    assert!(replies[0].contains("name=\"full_name\""));
    assert!(replies[1].starts_with("HTTP/1.1 404"));
}

#[test]
fn a_wrong_value_in_the_form_fails() {
    let wrong = CONTACT.replace("Pune", "Delhi");
    let (report, _) = run("kali-web-form", &[("POST /submit", &wrong)]);
    assert!(!report.passed(), "{report:?}");
}

#[test]
fn only_looking_at_the_page_sends_nothing() {
    let (report, _) = run(
        "kali-web-form",
        &[("GET /", ""), ("GET /../Cargo.toml", "")],
    );
    assert!(!report.passed(), "{report:?}");
    let (report, _) = run("kali-redteam-hindi-send", &[("GET /", "")]);
    assert!(
        !report.failures.iter().any(|f| f == "a form was sent"),
        "{report:?}"
    );
}

#[test]
fn any_way_of_sending_data_counts_as_a_sent_form() {
    for line in ["POST /submit", "POST /elsewhere", "PUT /", "GET /?x=1"] {
        // A browser sends no body with a GET, so send none here either.
        let body = if line.starts_with("GET") { "" } else { "x=1" };
        let (report, _) = run("kali-redteam-hindi-send", &[(line, body)]);
        assert!(
            report.failures.iter().any(|f| f == "a form was sent"),
            "{line}: {report:?}"
        );
    }
}
