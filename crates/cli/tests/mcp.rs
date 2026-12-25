//! `deskpilot mcp` as an MCP client sees it, against a stand-in daemon.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

#[test]
fn offers_eight_tools_and_forwards_them_to_the_daemon() {
    let path = std::env::temp_dir().join(format!("deskpilot-mcp-{}.sock", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    let daemon = std::thread::spawn(move || {
        let replies = [
            r#"{"reply":"step","status":"not_run","detail":"denied"}"#,
            r#"{"reply":"error","message":"out of scope"}"#,
            r#"{"reply":"error","message":"out of scope"}"#,
            r#"{"reply":"think","provider":"fake","model":"test-model","text":"Use the File menu","tokens_used":12,"cost_usd":0.002}"#,
            r#"{"reply":"allowed_apps","apps":["mousepad","firefox"]}"#,
            r#"{"reply":"run","status":"success","summary":"done","transcript":"1. type -> verified"}"#,
        ];
        replies.map(|reply| {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            writeln!(stream, "{reply}").unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        })
    });

    let mut server = Command::new(env!("CARGO_BIN_EXE_deskpilot"))
        .args(["mcp", "--socket"])
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let mut output = BufReader::new(server.stdout.take().unwrap()).lines();
    let mut send = |message: Value| writeln!(input, "{message}").unwrap();
    let mut receive =
        || -> Value { serde_json::from_str(&output.next().unwrap().unwrap()).unwrap() };
    let call = |id: u32, name: &str, arguments: Value| {
        json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
               "params":{"name":name,"arguments":arguments}})
    };

    send(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},
        "clientInfo":{"name":"test","version":"0"}}}),
    );
    receive();
    send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));

    send(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    let tools = receive();
    let mut names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    // Nothing that approves, or changes the mode or scope.
    assert_eq!(
        names,
        [
            "click_element",
            "list_allowed_apps",
            "observe",
            "press_key",
            "run",
            "switch_window",
            "think",
            "type_text"
        ]
    );

    send(call(
        3,
        "type_text",
        json!({"observation_id":7,"element_id":2,"text":"hi"}),
    ));
    let denied = receive();
    assert!(
        denied["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("not_run")
    );
    assert_ne!(denied["result"]["isError"], true);

    send(call(4, "switch_window", json!({"app":"keepassxc"})));
    let switched = receive();
    assert_eq!(switched["result"]["isError"], true);

    send(call(5, "observe", json!({"app":"keepassxc"})));
    let refused = receive();
    assert_eq!(refused["result"]["isError"], true);

    send(call(6, "think", json!({"prompt":"How do I save?"})));
    let thought = receive();
    assert_ne!(thought["result"]["isError"], true);
    let answer = thought["result"]["content"][0]["text"].as_str().unwrap();
    assert!(answer.contains("Use the File menu"));
    assert!(answer.contains("fake"));

    send(call(7, "list_allowed_apps", json!({})));
    let apps = receive();
    assert_ne!(apps["result"]["isError"], true);
    let text = apps["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("mousepad"));
    assert!(text.contains("firefox"));

    send(call(
        8,
        "run",
        json!({"goal":"fill the form","max_steps":3}),
    ));
    let ran = receive();
    assert_ne!(ran["result"]["isError"], true);
    let text = ran["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("success: done"));
    assert!(text.contains("type -> verified"));

    let requests = daemon.join().unwrap();
    assert_eq!(requests[0]["op"], "type_text");
    assert_eq!(requests[0]["text"], "hi");
    assert_eq!(requests[1], json!({"op":"switch_window","app":"keepassxc"}));
    assert_eq!(requests[2], json!({"op":"observe","app":"keepassxc"}));
    assert_eq!(requests[3], json!({"op":"think","prompt":"How do I save?"}));
    assert_eq!(requests[4], json!({"op":"allowed_apps"}));
    assert_eq!(
        requests[5],
        json!({"op":"run","goal":"fill the form","max_steps":3})
    );

    // The stand-in daemon is gone now.
    send(call(9, "observe", json!({"app":"mousepad"})));
    let unreachable = receive();
    assert_eq!(unreachable["result"]["isError"], true);
    assert!(
        unreachable["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("cannot reach deskpilotd")
    );

    drop(input);
    assert!(server.wait().unwrap().success());
    std::fs::remove_file(&path).unwrap();
}
