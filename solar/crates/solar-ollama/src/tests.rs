use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::thread;

use solar_agents::{Decision, ModelClient, Prompt};

use crate::*;

fn serve(reply: &'static str) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(reply.as_bytes());
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut rest = Vec::new();
            let _ = stream.read_to_end(&mut rest);
        }
    });
    addr
}

fn client(addr: SocketAddr) -> OllamaClient {
    let mut config = OllamaConfig::local("m");
    config.addr = addr;
    OllamaClient::new(config)
}

fn prompt() -> Prompt {
    let mut p = Prompt::default();
    p.push_system("sys");
    p.push_user("ciao");
    p
}

#[test]
fn plain_answer_is_final() {
    let addr = serve(
        "HTTP/1.1 200 OK\r\n\r\n{\"message\":{\"role\":\"assistant\",\"content\":\"ciao a te\"}}",
    );
    assert_eq!(
        client(addr).decide(&prompt()).expect("decision"),
        Decision::Final("ciao a te".into())
    );
}

#[test]
fn json_tool_request_becomes_a_call() {
    let addr = serve(
        "HTTP/1.1 200 OK\r\n\r\n{\"message\":{\"content\":\"{\\\"tool\\\":\\\"fs.read\\\",\\\"args\\\":{\\\"path\\\":\\\"a\\\"}}\"}}",
    );
    match client(addr).decide(&prompt()).expect("decision") {
        Decision::Call(call) => assert_eq!(call.name, "fs.read"),
        Decision::Final(_) => panic!("expected call"),
    }
}

#[test]
fn errors_are_reported_not_swallowed() {
    let addr = serve("HTTP/1.1 500 Oops\r\n\r\n{}");
    assert!(client(addr).decide(&prompt()).is_err());
    let addr = serve("garbage");
    assert!(client(addr).decide(&prompt()).is_err());
}

#[test]
fn remote_hosts_are_refused_unless_allowed() {
    let mut config = OllamaConfig::local("m");
    config.addr = SocketAddr::from(([8, 8, 8, 8], 11434));
    let error = OllamaClient::new(config)
        .decide(&prompt())
        .expect_err("denied");
    assert_eq!(error.key(), "solar.error.ollama.host");
}

#[test]
fn fenced_json_is_accepted_and_empty_tool_is_text() {
    assert!(matches!(
        parse_decision("```json\n{\"tool\":\"x\"}\n```"),
        Decision::Call(_)
    ));
    assert!(matches!(
        parse_decision("{\"tool\":\"\"}"),
        Decision::Final(_)
    ));
}
