use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

use bezotcorp_site_communication::{Error, HttpClient};
use reqwest::header::HeaderMap;
use serde_json::{Value, json};

fn server(response: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();

        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();

        let mut request = Vec::new();
        let mut byte = [0_u8; 1];

        while !request.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }

        stream.write_all(response).unwrap();
    });

    format!("http://{address}")
}

fn client(limit: usize) -> HttpClient {
    HttpClient::new(
        "communication-tests",
        Duration::from_secs(2),
        Duration::from_secs(5),
        limit,
    )
    .unwrap()
}

#[tokio::test]
async fn receives_json_response() {
    let url = server(
        b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
    );

    let response = client(1024)
        .get(&url, HeaderMap::new())
        .await
        .unwrap()
        .require_success()
        .unwrap();

    assert_eq!(
        response.into_json::<Value>().unwrap(),
        json!({"ok": true}),
    );
}

#[tokio::test]
async fn rejects_oversized_response() {
    let url = server(
        b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123456789",
    );

    assert!(matches!(
        client(4).get(&url, HeaderMap::new()).await,
        Err(Error::MessageTooLarge(4)),
    ));
}

#[tokio::test]
async fn rejects_oversized_chunked_response() {
    let url = server(
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\n12345\r\n5\r\n67890\r\n0\r\n\r\n",
    );

    assert!(matches!(
        client(8).get(&url, HeaderMap::new()).await,
        Err(Error::MessageTooLarge(8)),
    ));
}

#[tokio::test]
async fn preserves_http_error_status() {
    let url = server(
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );

    let response = client(1024)
        .get(&url, HeaderMap::new())
        .await
        .unwrap();

    assert_eq!(response.status(), 404);

    assert!(matches!(
        response.require_success(),
        Err(Error::HttpStatus(404)),
    ));
}

#[tokio::test]
async fn does_not_follow_redirects_implicitly() {
    let url = server(
        b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );

    let response = client(1024)
        .get(&url, HeaderMap::new())
        .await
        .unwrap();

    assert_eq!(response.status(), 302);
}
