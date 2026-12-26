//! A blocking HTTP/1.1 server for Cascabel, on `std::net` and one thread per
//! connection.
//!
//! It reads requests with `cascabel_http`, hands each to a handler and writes
//! the handler's response. It supports keep-alive and pipelining, and it bounds
//! what a client can cost: sizes, idle time, requests per connection and the
//! number of open connections.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use cascabel_http::{parse_request, Limits, Method, Parse, Request, Response};

/// The server's limits.
#[derive(Clone, Copy, Debug)]
pub struct ServerConfig {
    pub limits: Limits,
    /// How long a read may wait for bytes. `None` waits forever.
    pub read_timeout: Option<Duration>,
    pub write_timeout: Option<Duration>,
    /// After this many requests, the connection is closed.
    pub max_requests_per_connection: usize,
    /// Connections past this number get `503 Service Unavailable`.
    pub max_connections: usize,
}

impl ServerConfig {
    /// 30 second timeouts, 100 requests per connection and 256 connections.
    pub fn new() -> ServerConfig {
        ServerConfig {
            limits: Limits::new(),
            read_timeout: Some(Duration::from_secs(30)),
            write_timeout: Some(Duration::from_secs(30)),
            max_requests_per_connection: 100,
            max_connections: 256,
        }
    }
}

impl Default for ServerConfig {
    fn default() -> ServerConfig {
        ServerConfig::new()
    }
}

/// A bound socket that isn't serving yet.
pub struct Server {
    listener: TcpListener,
    config: ServerConfig,
}

/// Counts one open connection until it is dropped.
struct Slot {
    open: Arc<AtomicUsize>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.open.fetch_sub(1, Ordering::SeqCst);
    }
}

fn write_response(
    stream: &mut TcpStream,
    response: &Response,
    head_only: bool,
    keep_alive: bool,
) -> io::Result<()> {
    let mut bytes = Vec::new();
    response.write_to(&mut bytes, head_only, keep_alive);
    stream.write_all(bytes.as_slice())?;
    stream.flush()
}

fn handle_connection<H>(mut stream: TcpStream, config: &ServerConfig, handler: &H) -> io::Result<()>
where
    H: Fn(Request) -> Response,
{
    stream.set_read_timeout(config.read_timeout)?;
    stream.set_write_timeout(config.write_timeout)?;
    // Small responses shouldn't wait for more data to fill a packet.
    stream.set_nodelay(true)?;

    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut served = 0;

    loop {
        let parsed = match parse_request(buffer.as_slice(), &config.limits) {
            Ok(parsed) => parsed,
            Err(error) => {
                let response = Response::text(error.status(), error.message());
                return write_response(&mut stream, &response, false, false);
            }
        };
        match parsed {
            Parse::Partial => {
                let count = match stream.read(&mut chunk) {
                    Ok(count) => count,
                    Err(error) => {
                        // A timeout in the middle of a request is the client's fault.
                        // On an idle connection it is only the end of keep-alive.
                        let is_timeout = error.kind() == io::ErrorKind::WouldBlock
                            || error.kind() == io::ErrorKind::TimedOut;
                        if is_timeout && !buffer.is_empty() {
                            let response = Response::text(408, "request timed out");
                            return write_response(&mut stream, &response, false, false);
                        }
                        if is_timeout {
                            return Ok(());
                        }
                        return Err(error);
                    }
                };
                if count == 0 {
                    return Ok(());
                }
                buffer.extend_from_slice(&chunk[..count]);
            }
            Parse::Complete { request, consumed } => {
                served += 1;
                let head_only = request.method == Method::Head;
                let keep_alive =
                    request.keep_alive() && served < config.max_requests_per_connection;
                let response = handler(request);
                write_response(&mut stream, &response, head_only, keep_alive)?;
                if !keep_alive {
                    return Ok(());
                }
                buffer = buffer[consumed..].to_vec();
            }
        }
    }
}

impl Server {
    /// Binds an address such as `127.0.0.1:3000`. Port 0 picks a free port.
    pub fn bind(address: &str, config: ServerConfig) -> io::Result<Server> {
        let listener = TcpListener::bind(address)?;
        Ok(Server { listener, config })
    }

    /// The address that the server is bound to.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Accepts connections forever, and calls `handler` for each request on a
    /// thread of its connection. It returns only if accepting fails for a
    /// reason other than one bad connection.
    pub fn serve<H>(self, handler: H) -> io::Result<()>
    where
        H: Fn(Request) -> Response + Send + Sync + 'static,
    {
        let handler = Arc::new(handler);
        let open = Arc::new(AtomicUsize::new(0));
        let config = self.config;
        loop {
            let (mut stream, _) = match self.listener.accept() {
                Ok(accepted) => accepted,
                Err(error) => {
                    let is_passing = error.kind() == io::ErrorKind::ConnectionAborted
                        || error.kind() == io::ErrorKind::ConnectionReset
                        || error.kind() == io::ErrorKind::Interrupted;
                    if is_passing {
                        continue;
                    }
                    return Err(error);
                }
            };
            if open.fetch_add(1, Ordering::SeqCst) >= config.max_connections {
                open.fetch_sub(1, Ordering::SeqCst);
                let response = Response::text(503, "server is busy");
                let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                let _ = write_response(&mut stream, &response, false, false);
                continue;
            }
            let slot = Slot { open: open.clone() };
            let handler = handler.clone();
            thread::spawn(move || {
                let slot = slot;
                // An error here is one connection's, such as a reset, so the server goes on.
                let _ = handle_connection(stream, &config, &*handler);
                drop(slot);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Shutdown;

    fn start(config: ServerConfig) -> SocketAddr {
        let server = Server::bind("127.0.0.1:0", config).unwrap();
        let address = server.local_addr().unwrap();
        thread::spawn(move || {
            let _ = server.serve(|request: Request| {
                let mut response = Response::new();
                let body = format!("{} {} {}", request.method.as_str(), request.path, request.body.len());
                response.send(body.as_str());
                response
            });
        });
        address
    }

    fn exchange(address: SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        stream.shutdown(Shutdown::Write).unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn answers_a_request() {
        let address = start(ServerConfig::new());
        let text = exchange(address, "GET /hi HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
        assert!(text.starts_with("HTTP/1.1 200 OK\r\n"), "{}", text);
        assert!(text.ends_with("\r\n\r\nGET /hi 0"), "{}", text);
        assert!(text.contains("Connection: close\r\n"));
    }

    #[test]
    fn serves_pipelined_requests_in_order() {
        let address = start(ServerConfig::new());
        let text = exchange(
            address,
            "POST /a HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\n\r\nabcGET /b HTTP/1.1\r\nHost: x\r\n\r\n",
        );
        let first = text.find("POST /a 3").unwrap();
        let second = text.find("GET /b 0").unwrap();
        assert!(first < second, "{}", text);
        assert_eq!(text.matches("HTTP/1.1 200 OK").count(), 2);
    }

    #[test]
    fn reads_a_request_that_arrives_in_pieces() {
        let address = start(ServerConfig::new());
        let mut stream = TcpStream::connect(address).unwrap();
        let pieces = ["POST /slow HT", "TP/1.1\r\nHost: x\r\nContent-Le", "ngth: 4\r\nConnection: close\r\n\r\nab", "cd"];
        let mut i = 0;
        while i < pieces.len() {
            stream.write_all(pieces[i].as_bytes()).unwrap();
            stream.flush().unwrap();
            thread::sleep(Duration::from_millis(20));
            i += 1;
        }
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        assert!(text.ends_with("POST /slow 4"), "{}", text);
    }

    #[test]
    fn head_has_no_body() {
        let address = start(ServerConfig::new());
        let text = exchange(address, "HEAD /hi HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
        assert!(text.contains("Content-Length: 10\r\n"), "{}", text);
        assert!(text.ends_with("\r\n\r\n"), "{}", text);
    }

    #[test]
    fn answers_errors_and_closes() {
        let address = start(ServerConfig::new());
        let text = exchange(address, "GET / HTTP/1.1\r\n\r\n");
        assert!(text.starts_with("HTTP/1.1 400 Bad Request\r\n"), "{}", text);
        let text = exchange(address, "POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999\r\n\r\n");
        assert!(text.starts_with("HTTP/1.1 413 "), "{}", text);
    }

    #[test]
    fn closes_after_the_request_limit() {
        let mut config = ServerConfig::new();
        config.max_requests_per_connection = 2;
        let address = start(config);
        let one = "GET / HTTP/1.1\r\nHost: x\r\n\r\n";
        let text = exchange(address, format!("{}{}{}", one, one, one).as_str());
        assert_eq!(text.matches("HTTP/1.1 200 OK").count(), 2, "{}", text);
        assert!(text.contains("Connection: close\r\n"));
    }

    #[test]
    fn times_out_a_stalled_request() {
        let mut config = ServerConfig::new();
        config.read_timeout = Some(Duration::from_millis(100));
        let address = start(config);
        let mut stream = TcpStream::connect(address).unwrap();
        stream.write_all("GET / HTTP/1.1\r\nHo".as_bytes()).unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        assert!(text.starts_with("HTTP/1.1 408 "), "{}", text);
    }
}
