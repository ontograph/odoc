//! HTTP-2 listener contracts over a real loopback socket (port 0): folder
//! routing and isolation, stdio parity, Origin/Host/method/size refusals,
//! fail-fast admission and drain. No production listener is exposed.

use std::fs;
use std::net::SocketAddr;
use std::sync::Arc;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;
use ontodoc::cli::{App, MAX_RESPONSE_BYTES};
use ontodoc::http::{MAX_REQUEST_BYTES, Router, encode_segment, run};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

/// Upper bound for any single socket exchange in these tests.
const DEADLINE: std::time::Duration = std::time::Duration::from_secs(10);

fn share() -> tempfile::TempDir {
    let share = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("alpha", "# Guide\n\nalpha needle text\n"),
        ("beta", "# Guide\n\nbeta needle text\n"),
        ("has space", "# Guide\n\nspaced needle text\n"),
    ] {
        let root = share.path().join(name);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("guide.md"), body).unwrap();
        App::new(&root).index().unwrap();
    }
    fs::create_dir(share.path().join("empty")).unwrap();
    share
}

struct Server {
    addr: SocketAddr,
    shutdown: CancellationToken,
    task: tokio::task::JoinHandle<()>,
}

async fn start(share: &std::path::Path) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = Arc::new(Router::new(share, &addr.to_string()).unwrap());
    let shutdown = CancellationToken::new();
    let task = tokio::spawn(run(listener, router, shutdown.clone()));
    Server {
        addr,
        shutdown,
        task,
    }
}

/// One raw HTTP/1.1 request; returns status and body text.
async fn send(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Vec<u8>,
) -> (u16, String) {
    let stream = TcpStream::connect(addr).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let host = addr.to_string();
    let mut all = vec![
        ("host", host.as_str()),
        ("accept", "application/json, text/event-stream"),
        ("content-type", "application/json"),
    ];
    for (k, v) in headers {
        all.retain(|(name, _)| name != k);
        all.push((k, v));
    }
    let mut request = http::Request::builder().method(method).uri(path);
    for (k, v) in all {
        request = request.header(k, v);
    }
    let response = sender
        .send_request(request.body(Full::new(Bytes::from(body))).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn rpc(addr: SocketAddr, path: &str, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let (status, text) = send(addr, "POST", path, &[], body.to_string().into_bytes()).await;
    assert_eq!(status, 200, "{text}");
    serde_json::from_str(&text).unwrap()
}

async fn tool(addr: SocketAddr, path: &str, name: &str, args: Value) -> Value {
    let reply = rpc(
        addr,
        path,
        "tools/call",
        json!({ "name": name, "arguments": args }),
    )
    .await;
    tool_body(&reply)
}

/// The JSON text block every tool result carries; `structuredContent`, when
/// present, must equal it (ADR revision 21).
fn tool_body(frame: &Value) -> Value {
    let result = &frame["result"];
    let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    if let Some(structured) = result.get("structuredContent") {
        assert_eq!(structured, &text, "text/structured parity");
    }
    text
}

#[tokio::test]
async fn folders_are_isolated_endpoints_with_stdio_parity() {
    let share = share();
    let server = start(share.path()).await;
    let a = server.addr;

    let init = rpc(
        a,
        "/alpha/mcp",
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}),
    )
    .await;
    assert_eq!(init["result"]["serverInfo"]["name"], "ontodoc");
    let tools = rpc(a, "/alpha/mcp", "tools/list", json!({})).await;
    let mut names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["read", "related", "search", "status", "verify"]);

    // Same local id, different corpus text: no cross-folder fallback.
    for (path, word) in [
        ("/alpha/mcp", "alpha"),
        ("/beta/mcp", "beta"),
        (&format!("/{}/mcp", encode_segment("has space")), "spaced"),
    ] {
        let read = tool(a, path, "read", json!({ "id": "guide.md#guide~0" })).await;
        assert!(read["text"].as_str().unwrap().contains(word), "{read}");
    }
    assert_eq!(encode_segment("has space"), "has%20space");

    // Stdio parity: the same corpus answers identically through App.
    let root = share.path().join("beta");
    let app = App::new(&root);
    let index = app.load_index().unwrap();
    let request = serde_json::from_value(json!({ "query": "needle" })).unwrap();
    let local = serde_json::to_value(app.search(&index, &request).unwrap()).unwrap();
    let remote = tool(a, "/beta/mcp", "search", json!({ "query": "needle" })).await;
    assert_eq!(remote, local);

    // An empty folder has an endpoint and reports no index, never a sibling's.
    let empty = rpc(
        a,
        "/empty/mcp",
        "tools/call",
        json!({ "name": "status", "arguments": {} }),
    )
    .await;
    assert_eq!(empty["error"]["data"]["error"], "no_index", "{empty}");

    server.shutdown.cancel();
    server.task.await.unwrap();
}

#[tokio::test]
async fn recovery_after_refusal() {
    let share = share();
    let root = share.path().join("alpha");
    let source = root.join("guide.md");
    let store = root.join(".ontodoc");
    let generations = store.join("generations");
    let app = App::new(&root);
    let cli = |command: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_ontodoc"))
            .arg("--root")
            .arg(&root)
            .arg(command)
            .output()
            .unwrap()
    };
    let artifacts = |dir: &std::path::Path| {
        ["index.json", "meta.json"].map(|name| fs::read(dir.join(name)).unwrap())
    };
    let pointers = || ["CURRENT", "HISTORY"].map(|name| fs::read(store.join(name)).unwrap());
    let original = fs::read(&source).unwrap();
    let first = app.current_id().unwrap();
    let older = generations.join(&first);
    let old_bytes = artifacts(&older);
    let sibling = share.path().join("beta");
    let peer = App::new(&sibling).current_id().unwrap();
    let other = sibling.join(".ontodoc/generations").join(&peer);
    let other_bytes = artifacts(&other);
    fs::write(&source, "# Guide\n\nreplacement\n").unwrap();
    assert!(cli("index").status.success());
    let second = app.current_id().unwrap();
    assert_ne!(first, second);
    let newer = generations.join(&second);
    let new_bytes = artifacts(&newer);
    let before = pointers();
    let path = "/alpha/mcp";
    let id = "guide.md#guide~0";
    let server = start(share.path()).await;
    let read = tool(server.addr, path, "read", json!({"id":id})).await;
    assert!(read["text"].as_str().unwrap().contains("replacement"));

    // Fault only this disposable store. Warm freshness does not test a cold load.
    let mut damaged = new_bytes.clone();
    damaged[0][0] = b'!';
    fs::write(newer.join("index.json"), &damaged[0]).unwrap();
    let warm = tool(server.addr, path, "status", json!({})).await;
    assert_eq!(warm["generation_id"], second);
    assert_eq!(warm["fresh"], true);
    let check = cli("status");
    assert!(!check.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&check.stderr).unwrap()["error"],
        "corrupt"
    );
    server.shutdown.cancel();
    server.task.await.unwrap();

    let server = start(share.path()).await;
    for (name, arguments) in [
        ("status", json!({})),
        ("search", json!({"query":"needle"})),
        ("read", json!({"id":id})),
        ("related", json!({"chunk_id":id})),
        ("verify", json!({"citations":[read["citation"]]})),
    ] {
        let params = json!({"name":name,"arguments":arguments});
        let error = rpc(server.addr, path, "tools/call", params).await;
        assert_eq!(error["error"]["data"]["error"], "corrupt", "{name}");
        assert!(error.get("result").is_none());
    }
    let beta = tool(server.addr, "/beta/mcp", "status", json!({})).await;
    assert_eq!(beta["generation_id"], peer);
    server.shutdown.cancel();
    server.task.await.unwrap();
    assert!(!cli("index").status.success());
    assert_eq!(artifacts(&newer), damaged);
    let quarantine = tempfile::tempdir().unwrap();
    let refused = quarantine.path().join(&second);
    fs::rename(&newer, &refused).unwrap();
    assert_eq!(pointers(), before);

    for (expected, text) in [(&second, "replacement"), (&first, "alpha needle")] {
        if expected == &first {
            fs::write(&source, &original).unwrap();
        }
        assert!(cli("index").status.success());
        let check = cli("status");
        assert!(check.status.success());
        let status: Value = serde_json::from_slice(&check.stdout).unwrap();
        assert_eq!(status["generation_id"], *expected);
        assert_eq!(status["fresh"], true);
        let server = start(share.path()).await;
        let current = tool(server.addr, path, "read", json!({"id":id})).await;
        assert!(current["text"].as_str().unwrap().contains(text));
        let args = json!({"citations":[current["citation"]]});
        let verified = tool(server.addr, path, "verify", args).await;
        assert_eq!(verified["results"][0]["state"], "valid");
        server.shutdown.cancel();
        server.task.await.unwrap();
        assert_eq!(artifacts(&older), old_bytes);
        assert_eq!(artifacts(&newer), new_bytes);
        assert_eq!(artifacts(&refused), damaged);
        assert_eq!(artifacts(&other), other_bytes);
        assert_eq!(App::new(&sibling).current_id().unwrap(), peer);
    }
}

#[tokio::test]
async fn published_id_at_limit_round_trips_over_http() {
    let share = share();
    let root = share.path().join("empty");
    let heading = "x".repeat(16 * 1024 - "a.md#~0".len());
    fs::write(root.join("a.md"), format!("# {heading}\n\nneedle\n")).unwrap();
    App::new(&root).index().unwrap();
    let server = start(share.path()).await;
    let path = "/empty/mcp";
    let a = server.addr;
    let section = format!("a.md#{heading}");
    let chunk = format!("{section}~0");
    for id in [&section, &chunk] {
        let read = tool(a, path, "read", json!({"id": id})).await;
        assert_eq!(read["id"], *id);
        let args = json!({"citations": [read["citation"]]});
        let verify = tool(a, path, "verify", args).await;
        assert_eq!(verify["results"][0]["state"], "valid");
    }
    let related = tool(a, path, "related", json!({"chunk_id": chunk})).await;
    assert_eq!(related["chunk_id"], chunk);
    server.shutdown.cancel();
    server.task.await.unwrap();
}

#[tokio::test]
async fn complete_http_responses_match_stdio_for_large_and_escaped_ids() {
    let share = share();
    let root = share.path().join("empty");
    fs::write(
        root.join("large.md"),
        format!("# Large\n\n```text\n{}\n```\n", "needle ".repeat(12000)),
    )
    .unwrap();
    fs::write(root.join("small.md"), "# Small\n\nneedle supporting text\n").unwrap();
    fs::write(
        root.join("a.md"),
        "# A\n\nunique é \"quoted\" \\ [other](small.md)\n",
    )
    .unwrap();
    fs::write(
        root.join("c.md"),
        format!("# Starter\n\n{}\n", "x".repeat(65_000)),
    )
    .unwrap();
    App::new(&root).index().unwrap();
    let server = start(share.path()).await;
    let cap = json!({"jsonrpc":"2.0","id":"","error":{
        "code":-32603,"message":"Response exceeds the byte limit",
        "data":{"error":"cap_exceeded"}}});
    let room = MAX_RESPONSE_BYTES - 1 - cap.to_string().len();
    let escaped = format!("{}{}", "\u{1}".repeat(room / 6), "a".repeat(room % 6));
    let mut requests = vec![
        json!({"jsonrpc":"2.0","id":7,"method":"ping"}),
        json!({"jsonrpc":"2.0","id":"ordinary","method":"tools/call",
            "params":{"name":"status","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":"a".repeat(room),"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":escaped,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":escaped,"method":"tools/call",
            "params":{"name":"status","arguments":{}}}),
        json!({"jsonrpc":"2.0","id":"search","method":"tools/call",
            "params":{"name":"search","arguments":{"query":"needle"}}}),
        json!({"jsonrpc":"2.0","id":escaped,"method":"tools/call",
            "params":{"name":"search","arguments":{"query":"needle"}}}),
    ];
    // The original non-monotone read: the result fits without its envelope.
    let starter = requests.len();
    requests.push(json!({"jsonrpc":"2.0","id":9,"method":"tools/call",
        "params":{"name":"read","arguments":{"id":"c.md#starter"}}}));
    let path = "/empty/mcp";
    let read = tool(server.addr, path, "read", json!({"id":"a.md#a"})).await;
    let mut cases = Vec::new();
    for (name, args) in [
        ("status", json!({})),
        ("read", json!({"id":"a.md#a"})),
        ("related", json!({"chunk_id":"a.md#a~0"})),
        ("search", json!({"query":"unique"})),
        ("verify", json!({"citations":[read["citation"]]})),
    ] {
        let params = json!({"name":name,"arguments":args});
        let mut frame = rpc(server.addr, path, "tools/call", params.clone()).await;
        assert!(frame["result"]["structuredContent"].is_object());
        let value = tool_body(&frame);
        let prefix = "é\"\\\u{1}";
        frame["id"] = json!(prefix);
        // Duplicated response including LF: one below, at and one above cap.
        let room = MAX_RESPONSE_BYTES - 1 - frame.to_string().len();
        for n in [room - 1, room, room + 1] {
            let id = format!("{prefix}{}", "x".repeat(n));
            requests.push(json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":params}));
            cases.push((name, value.clone(), n <= room));
        }
    }
    // Exercise the actual stdio boundary, including its reserved newline.
    let native = stdio_replies(root, requests.clone(), false).await;
    for (index, (request, expected)) in requests.iter().zip(native).enumerate() {
        let body = request.to_string().into_bytes();
        assert!(body.len() <= MAX_REQUEST_BYTES);
        let (status, text) = send(server.addr, "POST", "/empty/mcp", &[], body).await;
        assert_eq!(status, 200);
        assert!(text.len() < MAX_RESPONSE_BYTES);
        let response: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(response, expected);
        assert_eq!(response["id"], request["id"]);
        if index == starter {
            assert!(
                response["result"].is_object(),
                "unexpected refusal for 65000 bytes"
            );
            let body = tool_body(&response);
            assert_eq!(body["text"], format!("# Starter\n\n{}", "x".repeat(65_000)));
            assert_eq!(body["truncated"], false);
            assert!(response["result"].get("structuredContent").is_none());
        } else if index > starter {
            let (name, value, both) = &cases[index - starter - 1];
            assert!(
                response["result"].is_object(),
                "unexpected refusal for {name}"
            );
            assert_eq!(&tool_body(&response), value, "{name}");
            assert_eq!(
                response["result"].get("structuredContent").is_some(),
                *both,
                "{name}"
            );
        }
        if (2..=4).contains(&index) || index == 6 {
            let mut expected_cap = cap.clone();
            expected_cap["id"] = request["id"].clone();
            assert_eq!(response, expected_cap);
            assert_eq!(text.len() + 1, MAX_RESPONSE_BYTES);
        }
        if index == 5 {
            let search = &tool_body(&response);
            assert_eq!(search["truncated"], false);
            let hits = search["results"].as_array().unwrap();
            assert_eq!(hits.len(), 2);
            assert_eq!(hits[0]["tier"], Value::Null);
            assert_eq!(hits[1]["tier"], "l2");
        }
    }
    server.shutdown.cancel();
    server.task.await.unwrap();
}

async fn stdio_replies(
    root: std::path::PathBuf,
    native_requests: Vec<Value>,
    auto: bool,
) -> Vec<Value> {
    tokio::task::spawn_blocking(move || {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};
        let mut child = Command::new(env!("CARGO_BIN_EXE_ontodoc"))
            .arg("--root")
            .arg(root)
            .arg("serve")
            .args(auto.then_some("--auto-index"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2025-06-18","capabilities":{},
            "clientInfo":{"name":"http-parity","version":"0"}}});
        writeln!(input, "{init}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        assert!(output.read_line(&mut line).unwrap() > 0);
        assert!(serde_json::from_str::<Value>(&line).unwrap()["result"].is_object());
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )
        .unwrap();
        let mut replies = Vec::new();
        for request in native_requests {
            assert!(request.to_string().len() < MAX_REQUEST_BYTES);
            writeln!(input, "{request}").unwrap();
            input.flush().unwrap();
            let mut line = String::new();
            assert!(output.read_line(&mut line).unwrap() > 0);
            assert!(line.len() <= MAX_RESPONSE_BYTES);
            assert!(line.ends_with('\n'));
            replies.push(serde_json::from_str::<Value>(&line).unwrap());
        }
        drop(input);
        assert!(child.wait().unwrap().success());
        replies
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn citation_freshness_is_independent_of_admission_and_snapshot_skips() {
    let share = share();
    let root = share.path().join("alpha");
    let server = start(share.path()).await;
    let path = "/alpha/mcp";
    let read = || tool(server.addr, path, "read", json!({"id":"guide.md#guide"}));
    let original = read().await["citation"].clone();
    let check = |citation: Value, state: &'static str, fresh: bool, skipped: usize| {
        let root = root.clone();
        let addr = server.addr;
        async move {
            let args = json!({"citations":[citation]});
            let calls = vec![
                json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"verify","arguments":args}}),
                json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"status","arguments":{}}}),
            ];
            let plain = stdio_replies(root.clone(), calls.clone(), false).await;
            let cli = |args: &[&str]| {
                std::process::Command::new(env!("CARGO_BIN_EXE_ontodoc"))
                    .arg("--root")
                    .arg(&root)
                    .args(args)
                    .output()
                    .unwrap()
            };
            let status = cli(&["status"]);
            assert!(status.status.success());
            let status: Value = serde_json::from_slice(&status.stdout).unwrap();
            assert_eq!(status["fresh"], fresh);
            assert_eq!(status["skipped_count"], skipped);
            assert_eq!(status, tool_body(&plain[1]));
            assert_eq!(status, tool(addr, path, "status", json!({})).await);
            let verify = cli(&["verify", &citation.to_string()]);
            let http = rpc(addr, path, "tools/call", calls[0]["params"].clone()).await;
            if state == "generation_unavailable" {
                assert_eq!(verify.status.code(), Some(1));
                let error: Value = serde_json::from_slice(&verify.stderr).unwrap();
                assert_eq!(error["error"], state);
                for frame in [&plain[0], &http] {
                    assert_eq!(frame["error"]["data"]["error"], state);
                }
            } else {
                assert!(verify.status.success());
                let result: Value = serde_json::from_slice(&verify.stdout).unwrap();
                assert_eq!(result["results"][0]["state"], state);
                assert!(result.get("fresh").is_none());
                assert_eq!(result, tool_body(&plain[0]));
                assert_eq!(result, tool_body(&http));
            }
            (status, calls)
        }
    };

    let other = root.join("other.md");
    fs::write(&other, [0xff]).unwrap();
    let (unchanged, calls) = check(original.clone(), "valid", true, 0).await;
    let auto = stdio_replies(root.clone(), calls, true).await;
    assert_eq!(tool_body(&auto[0])["results"][0]["state"], "valid");
    assert_eq!(tool_body(&auto[1]), unchanged);
    App::new(&root).index().unwrap();
    let (updated, _) = check(original, "generation_unavailable", true, 1).await;
    assert_eq!(updated["skipped"][0]["reason"], "not_utf8");
    assert_ne!(unchanged["generation_id"], updated["generation_id"]);

    let current = read().await["citation"].clone();
    fs::write(&other, "# Admitted\n").unwrap();
    let (added, _) = check(current.clone(), "valid", false, 1).await;
    assert_eq!(added["added"], json!(["other.md"]));
    fs::write(root.join("guide.md"), "# Guide\n\nomega needle text\n").unwrap();
    let (changed, calls) = check(current.clone(), "stale", false, 1).await;
    assert_eq!(changed["modified"], json!(["guide.md"]));
    // The first auto call is verify, not status. It must see the new generation.
    let auto = stdio_replies(root.clone(), calls, true).await;
    assert_eq!(auto[0]["error"]["data"]["error"], "generation_unavailable");
    let (after, _) = check(current, "generation_unavailable", true, 0).await;
    assert_eq!(tool_body(&auto[1]), after);
    check(read().await["citation"].clone(), "valid", true, 0).await;
    server.shutdown.cancel();
    server.task.await.unwrap();
}

#[tokio::test]
async fn cited_related_overflow_truncates_identically_over_stdio_and_http() {
    let share = share();
    let root = share.path().join("empty");
    let mut links = String::from("# Source\n\n");
    // Punctuation keeps anchors short while citations retain the full heading.
    // All 49 neighbours fit the item cap; their citations exceed the byte cap.
    for i in 0..48 {
        let path = format!("t{i:02}.md");
        fs::write(
            root.join(&path),
            format!("# Target{i}{}\n\nbody\n", "!".repeat(3000)),
        )
        .unwrap();
        links.push_str(&format!("[t]({path}) "));
    }
    fs::write(root.join("source.md"), links).unwrap();
    App::new(&root).index().unwrap();
    let generation = ontodoc::store::Store::new(root.join(".ontodoc"))
        .load()
        .unwrap();
    let citations: Vec<_> = generation
        .chunks
        .iter()
        .enumerate()
        .filter(|(_, chunk)| chunk.path != "source.md" && chunk.ordinal == 0)
        .map(|(index, _)| ontodoc::cite::Citation::for_chunk(&generation, index).unwrap())
        .collect();
    assert_eq!(citations.len(), 48);
    assert!(serde_json::to_vec(&citations).unwrap().len() > MAX_RESPONSE_BYTES);
    let server = start(share.path()).await;
    let request = json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
        "params":{"name":"related","arguments":{"chunk_id":"source.md#source~0"}}});
    let native_request = request.clone();
    let native = tokio::task::spawn_blocking(move || {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};
        let mut child = Command::new(env!("CARGO_BIN_EXE_ontodoc"))
            .arg("--root")
            .arg(root)
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2025-06-18","capabilities":{},
            "clientInfo":{"name":"related-parity","version":"0"}}});
        writeln!(input, "{init}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        assert!(output.read_line(&mut line).unwrap() > 0);
        assert!(serde_json::from_str::<Value>(&line).unwrap()["result"].is_object());
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )
        .unwrap();
        writeln!(input, "{native_request}").unwrap();
        input.flush().unwrap();
        line.clear();
        assert!(output.read_line(&mut line).unwrap() > 0);
        assert!(line.ends_with('\n'));
        assert!(line.len() <= MAX_RESPONSE_BYTES);
        let reply: Value = serde_json::from_str(&line).unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
        reply
    })
    .await
    .unwrap();
    let body = request.to_string().into_bytes();
    assert!(body.len() <= MAX_REQUEST_BYTES);
    let (status, text) = send(server.addr, "POST", "/empty/mcp", &[], body).await;
    assert_eq!(status, 200);
    assert!(text.len() < MAX_RESPONSE_BYTES);
    let remote: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(remote, native);
    assert_eq!(remote["id"], request["id"]);
    assert_ne!(remote["result"]["isError"], true);
    let related = &tool_body(&remote);
    assert_eq!(related["truncated"], true);
    let neighbours = related["neighbours"].as_array().unwrap();
    assert!(!neighbours.is_empty());
    assert!(neighbours.len() < 49);
    assert_eq!(
        neighbours.len() + related["omitted"].as_u64().unwrap() as usize,
        49
    );
    for neighbour in neighbours {
        let citation = neighbour.get("citation").unwrap();
        let verified = tool(
            server.addr,
            "/empty/mcp",
            "verify",
            json!({"citations":[citation]}),
        )
        .await;
        assert_eq!(verified["results"][0]["state"], "valid");
    }
    server.shutdown.cancel();
    server.task.await.unwrap();
}

#[tokio::test]
async fn malformed_native_ids_keep_rmcp_handling() {
    let share = share();
    let server = start(share.path()).await;
    for body in [
        r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":1,"id":2,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":{},"method":{}}"#,
        "{broken",
    ] {
        // rmcp may classify an invalid request as a custom notification.
        // Preserve that native classification instead of inventing ID rules.
        let expected = match serde_json::from_reader::<_, rmcp::model::ClientJsonRpcMessage>(
            body.as_bytes(),
        ) {
            Ok(rmcp::model::ClientJsonRpcMessage::Request(_)) => {
                panic!("invalid ID became a native request")
            }
            Ok(_) => 202,
            Err(_) => 415,
        };
        let (status, text) = send(
            server.addr,
            "POST",
            "/empty/mcp",
            &[],
            body.as_bytes().to_vec(),
        )
        .await;
        assert_eq!(status, expected);
        assert_eq!(
            text,
            if expected == 415 {
                "request refused"
            } else {
                ""
            }
        );
    }
    server.shutdown.cancel();
    server.task.await.unwrap();
}

#[tokio::test]
async fn refusals_precede_routing_and_body_reads() {
    let share = share();
    let server = start(share.path()).await;
    let a = server.addr;
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })
        .to_string()
        .into_bytes();

    // Unknown, aliased or traversal paths: 404, no default corpus.
    for path in [
        "/Alpha/mcp",
        "/has space/mcp".replace(' ', "+").as_str(),
        "/../alpha/mcp",
        "/alpha%2Fbeta/mcp",
        "/mcp",
        "/alpha/mcp/extra",
    ] {
        let (status, _) = send(a, "POST", path, &[], list.clone()).await;
        assert_eq!(status, 404, "{path}");
    }
    // Browser Origin refused before routing.
    let (status, _) = send(
        a,
        "POST",
        "/alpha/mcp",
        &[("origin", "http://evil.example")],
        list.clone(),
    )
    .await;
    assert_eq!(status, 403);
    // DNS-rebinding Host refused by rmcp's allowlist.
    let (status, _) = send(
        a,
        "POST",
        "/alpha/mcp",
        &[("host", "evil.example")],
        list.clone(),
    )
    .await;
    assert_eq!(status, 403);
    // No sessions or streams: GET and DELETE are not served.
    for method in ["GET", "DELETE"] {
        let (status, _) = send(a, method, "/alpha/mcp", &[], Vec::new()).await;
        assert_eq!(status, 405, "{method}");
    }
    // Request body: exactly the limit is decoded (and rejected as JSON);
    // one byte more is 413 before decoding.
    let pad = |n: usize| {
        let mut body = b"{\"x\":\"".to_vec();
        body.resize(n - 2, b'a');
        body.extend_from_slice(b"\"}");
        body
    };
    let (status, text) = send(a, "POST", "/alpha/mcp", &[], pad(MAX_REQUEST_BYTES)).await;
    assert_ne!(status, 413);
    // rmcp parser and header errors keep their status but not their details.
    assert_eq!(text, "request refused");
    let (status, text) = send(
        a,
        "POST",
        "/alpha/mcp",
        &[("mcp-protocol-version", "secret-probe-text")],
        list.clone(),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(text, "request refused");
    let (status, _) = send(a, "POST", "/alpha/mcp", &[], pad(MAX_REQUEST_BYTES + 1)).await;
    assert_eq!(status, 413);

    server.shutdown.cancel();
    server.task.await.unwrap();
}

#[tokio::test]
async fn only_loopback_binds_and_shutdown_drains_then_stops_accepting() {
    let share = share();
    let public: SocketAddr = "0.0.0.0:0".parse().unwrap();
    let err = ontodoc::http::serve(share.path(), public, CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(err, ontodoc::http::HttpError::NotLoopback));
    // Missing docs_share is an explicit configuration error.
    let missing = share.path().join("missing");
    assert!(Router::new(&missing, "127.0.0.1:1").is_err());

    let server = start(share.path()).await;
    let a = server.addr;
    let before = tool(a, "/alpha/mcp", "status", json!({})).await;
    assert!(before["generation_id"].is_string(), "{before}");
    server.shutdown.cancel();
    server.task.await.unwrap();
    // After the drain the listener is gone.
    assert!(TcpStream::connect(a).await.is_err());
}

#[tokio::test]
async fn idle_connections_count_against_admission() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let share = share();
    let server = start(share.path()).await;
    let a = server.addr;
    let mut idle = Vec::new();
    for _ in 0..ontodoc::http::MAX_IN_FLIGHT {
        idle.push(TcpStream::connect(a).await.unwrap());
    }
    // A probe with the same request on each side of the cap.
    let probe = format!("POST /zzz/mcp HTTP/1.1\r\nhost: {a}\r\ncontent-length: 0\r\n\r\n");
    let mut over = TcpStream::connect(a).await.unwrap();
    let _ = over.write_all(probe.as_bytes()).await;
    let mut buf = Vec::new();
    let read = tokio::time::timeout(DEADLINE, over.read_to_end(&mut buf))
        .await
        .expect("excess connection neither closed nor reset");
    assert!(read.is_err() || buf.is_empty(), "excess connection served");
    // Releasing one idle socket admits a new connection again (the server
    // notices the close asynchronously, so retry a bounded number of times).
    drop(idle.pop());
    let mut served = String::new();
    for _ in 0..100 {
        let mut retry = TcpStream::connect(a).await.unwrap();
        let _ = retry.write_all(probe.as_bytes()).await;
        // Accumulate until the header terminator; a status line may arrive
        // split across reads.
        let mut buf = Vec::new();
        let _ = tokio::time::timeout(DEADLINE, async {
            let mut chunk = [0u8; 256];
            while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 8192 {
                match retry.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                }
            }
        })
        .await;
        served = String::from_utf8_lossy(&buf).into_owned();
        if !served.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(served.starts_with("HTTP/1.1 404"), "{served}");
    drop(idle);
    server.shutdown.cancel();
    server.task.await.unwrap();
}
