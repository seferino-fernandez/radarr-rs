//! A loopback server that answers with raw bytes, for replies a mock server
//! cannot give.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

/// Starts a server that passes each connection to `answer` once its request
/// head has been read, and returns its base URL.
#[expect(
    clippy::expect_used,
    reason = "a loopback listener binds and accepts the client's connections"
)]
pub(crate) fn raw_server(mut answer: impl FnMut(TcpStream) + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a local port");
    let address = listener.local_addr().expect("a bound address");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("accept a connection");
            let mut head = Vec::new();
            let mut byte = [0_u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).expect("read the request head");
                head.extend_from_slice(&byte);
            }
            answer(stream);
        }
    });
    format!("http://{address}")
}

/// Sends `reply`, then nothing more until the client hangs up.
pub(crate) fn stall_after(mut stream: TcpStream, reply: &str) {
    if stream.write_all(reply.as_bytes()).is_err() {
        return;
    }
    let mut rest = [0_u8; 1024];
    while stream.read(&mut rest).is_ok_and(|read| read > 0) {}
}
