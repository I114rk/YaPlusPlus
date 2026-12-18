use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

#[test]
fn editor_session_with_utf16_diagnostics_and_live_edits() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_yaplusplus"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut send = |mut message: Value| {
        message["jsonrpc"] = json!("2.0");
        let body = message.to_string();
        write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        stdin.flush().unwrap();
    };
    let mut read = || -> Value {
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let length: usize = line
            .trim()
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse()
            .unwrap();
        let mut body = vec![0; length];
        line.clear();
        stdout.read_line(&mut line).unwrap();
        stdout.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    };
    let doc = json!({"uri":"file:///test.ya"});
    send(json!({"id":1,"method":"initialize","params":{}}));
    assert_eq!(
        read()["result"]["capabilities"]["textDocumentSync"]["change"],
        1
    );
    send(json!({"method":"initialized","params":{}}));
    send(
        json!({"method":"textDocument/didOpen","params":{"textDocument":{
            "uri":doc["uri"], "text":"print(\"🙂\", ошибка)", "version":1
        }}}),
    );
    let response = read();
    assert_eq!(response["method"], "textDocument/publishDiagnostics");
    assert_eq!(
        response["params"]["diagnostics"][0]["range"]["start"]["character"],
        12
    );
    send(json!({"method":"textDocument/didChange","params":{
        "textDocument":doc,
        "contentChanges":[{"text":"using System;\nfn сумма(x) { return x + 1 }\nConsole.WriteLine(сумма(3))"}]
    }}));
    assert_eq!(read()["params"]["diagnostics"], json!([]));
    let request = |id, method, character| {
        json!({"id":id,"method":method,
        "params":{"textDocument":doc,"position":{"line":2,"character":character}}})
    };
    send(request(2, "textDocument/completion", 8));
    let response = read();
    let completions = response["result"].as_array().unwrap();
    assert!(completions.iter().any(|c| c["label"] == "WriteLine"));
    assert!(!completions.iter().any(|c| c["label"] == "Sqrt"));
    send(request(3, "textDocument/hover", 9));
    assert!(
        read()["result"]["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("using System;")
    );
    send(request(4, "textDocument/definition", 20));
    assert_eq!(
        read()["result"]["range"]["start"],
        json!({"line":1, "character":3})
    );
    send(json!({"method":"textDocument/didClose","params":{"textDocument":doc}}));
    assert_eq!(read()["params"]["diagnostics"], json!([]));
    send(json!({"id":5,"method":"shutdown"}));
    assert_eq!(read()["id"], 5);
    send(json!({"method":"exit"}));
    assert!(child.wait().unwrap().success());
}
