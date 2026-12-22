#[path = "../src/extensions/engine.rs"]
mod engine;
use engine::{Grant, Listener, Operation, Package, Policy};
use serde_json::json;
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

const SAMPLE: &str = include_str!("../../../examples/extensions/timeline.json");

#[test]
fn examples_and_changed_metadata() {
    let p = Package::inspect(SAMPLE.as_bytes()).unwrap();
    assert_eq!(p.run((60_000, 240_000, 1500)), Ok(2));
    let info = Package::inspect(include_bytes!(
        "../../../examples/extensions/video_info.json"
    ))
    .unwrap();
    assert_eq!(info.run((1920, 1080, 24000)), Ok(2073));
    let sub = Package::inspect(include_bytes!(
        "../../../examples/extensions/subtitle_timing.json"
    ))
    .unwrap();
    assert_eq!(sub.run((2315, 2000, 0)), Ok(315));
    let name = format!("wasm:{}", p.identity());
    let mut policy = Policy::default();
    policy.grant(&name, Some(Grant::Session)).unwrap();
    assert!(policy.consume(&name).is_ok());
    let changed = Package::inspect(SAMPLE.replace("1.0.0", "1.0.1").as_bytes()).unwrap();
    assert!(
        policy
            .consume(&format!("wasm:{}", changed.identity()))
            .is_err()
    );
    assert!(Package::inspect(SAMPLE.replace("f40b", "ffff").as_bytes()).is_err());
    assert!(Package::inspect(&[0; 24577]).is_err());
}

#[test]
fn loop_trap_memory_import() {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    for module in [
        "AGFzbQEAAAABCAFgA39/fwF/AwIBAAcHAQNydW4AAAoKAQgAA0AMAAsACw==",
        "AGFzbQEAAAABCAFgA39/fwF/AwIBAAcHAQNydW4AAAoFAQMAAAs=",
        "AGFzbQEAAAABCAFgA39/fwF/AwIBAAUDAQACBwcBA3J1bgAACgYBBABBAQs=",
        "AGFzbQEAAAABCwJgAABgA39/fwF/AiMBFndhc2lfc25hcHNob3RfcHJldmlldzEIZmRfd3JpdGUAAAMCAQEHBwEDcnVuAAEKBgEEAEEBCw==",
    ] {
        let mut p: serde_json::Value = serde_json::from_str(SAMPLE).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(module)
            .unwrap();
        p["module"] = json!(module);
        let hash: String = Sha256::digest(&bytes)
            .into_iter()
            .map(|v| format!("{v:02x}"))
            .collect();
        p["sha256"] = json!(hash);
        let result =
            Package::inspect(&serde_json::to_vec(&p).unwrap()).and_then(|p| p.run((1, 2, 3)));
        assert!(result.is_err());
        assert_eq!(
            Package::inspect(SAMPLE.as_bytes())
                .unwrap()
                .run((0, 60000, 1000)),
            Ok(1)
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn authenticated_mcp_revocation_and_shutdown() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let policy = Arc::new(Mutex::new(Policy::default()));
    let service = Listener::start(
        policy.clone(),
        Arc::new(move |op| {
            assert_eq!(op, Operation::Pause(true));
            seen.fetch_add(1, Ordering::SeqCst);
            Ok(json!({"accepted":true}))
        }),
    )
    .unwrap();
    let port = service.port;
    assert!(service.live());
    let send = |auth: &str, extra: &str, body: &str| {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let wire = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra}Authorization: Bearer {auth}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(wire.as_bytes()).unwrap();
        let mut data = String::new();
        let _ = stream.read_to_string(&mut data);
        data
    };
    let body = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"pause","arguments":{}}}"#;
    let token = &service.secret;
    let ping = br#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#;
    let response = engine::forward(port, token, ping).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&response).unwrap()["id"],
        5
    );
    assert!(engine::forward(port, "bad-token", ping).await.is_err());
    assert!(send("wrong", "", body).starts_with("HTTP/1.1 401"));
    assert!(send(token, "Content-Type: text/plain\r\n", body).starts_with("HTTP/1.1 415"));
    assert!(send(token, "Content-Encoding: gzip\r\n", body).starts_with("HTTP/1.1 415"));
    assert!(send(token, "Authorization: Bearer extra\r\n", body).starts_with("HTTP/1.1 401"));
    assert!(send(token, "Origin: null\r\n", body).starts_with("HTTP/1.1 403"));
    assert!(!send(token, "Host: localhost\r\n", body).starts_with("HTTP/1.1 200"));
    assert!(send(token, "", &" ".repeat(8200)).starts_with("HTTP/1.1 413"));
    assert!(send(token,"",r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"test","version":"0.1"},"capabilities":{},"protocolVersion":"2025-11-25"}}"#).contains("OpenPlayer"));
    assert!(
        send(
            token,
            "",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#
        )
        .contains("seek")
    );
    assert!(send(token, "", body).contains("Permission denied"));
    policy
        .lock()
        .unwrap()
        .grant("pause", Some(Grant::Once))
        .unwrap();
    for invalid in [
        r#""name":"pause","arguments":{"path":"out"}"#,
        r#""name":"select_subtitle","arguments":{"file":"test"}"#,
        r#""name":"set_speed","arguments":{"rate":11}"#,
    ] {
        assert!(
            send(
                token,
                "",
                &body.replace(r#""name":"pause","arguments":{}"#, invalid)
            )
            .contains("Invalid tool")
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(send(token, "", body).contains("accepted"));
    assert!(send(token, "", body).contains("Permission denied"));
    policy
        .lock()
        .unwrap()
        .grant("pause", Some(Grant::Session))
        .unwrap();
    assert!(send(token, "", body).contains("accepted"));
    policy.lock().unwrap().grant("pause", None).unwrap();
    assert!(send(token, "", body).contains("Permission denied"));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    policy.lock().unwrap().reset();
    assert!(send(token, "", body).starts_with("HTTP/1.1 401"));
    drop(service);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}
