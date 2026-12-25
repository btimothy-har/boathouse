//! One request to the server on this machine. That needs so little of HTTP that a library would be the larger part.

use boathouse_protocol::ErrorResponse;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);
/// For what changes something. Restarting an agent waits for its program to end.
const LONG_PATIENCE: Duration = Duration::from_secs(90);

/// Answers with the body of a request that worked, and otherwise with what the server said.
pub fn request(
    address: &str,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &str,
) -> Result<Vec<u8>, String> {
    let host = address
        .strip_prefix("http://")
        .ok_or("the server's address file does not hold an address: restart the server")?;
    let raw = send(host, method, path, key, body)
        .map_err(|e| format!("reach the server at {address}: {e}. Is it running?"))?;
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n");
    let (head, body) = raw.split_at(split.ok_or("the server's answer was cut short")?);
    let body = &body[4..];
    let status = String::from_utf8_lossy(head);
    let status = status.split_whitespace().nth(1).unwrap_or_default();
    if status.starts_with('2') {
        return Ok(body.to_vec());
    }
    Err(match serde_json::from_slice::<ErrorResponse>(body) {
        Ok(refused) => refused.message,
        Err(_) => format!("the server answered {status}"),
    })
}

fn send(
    host: &str,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &str,
) -> std::io::Result<Vec<u8>> {
    let mut stream = TcpStream::connect(host)?;
    let patience = if method == "GET" {
        PATIENCE
    } else {
        LONG_PATIENCE
    };
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let key = key.map_or(String::new(), |key| {
        format!("Authorization: Bearer {key}\r\n")
    });
    let kind = if body.is_empty() {
        ""
    } else {
        "Content-Type: application/json\r\n"
    };
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{key}{kind}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes())?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw)?;
    Ok(raw)
}
