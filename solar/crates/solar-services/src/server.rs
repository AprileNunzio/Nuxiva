use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rustls::{ServerConfig, ServerConnection, StreamOwned};
use solar_domain::{SolarError, SolarResult};

use crate::app::WebApp;
use crate::http::{MAX_HEAD_BYTES, Response};

const IO_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_CONNECTIONS: usize = 64;

fn split_head(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .and_then(|at| at.checked_add(4))
}

fn read_request<S: Read>(stream: &mut S) -> SolarResult<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let end = loop {
        if let Some(end) = split_head(&buf) {
            break end;
        }
        if buf.len() > MAX_HEAD_BYTES {
            return Err(SolarError::limit("solar.error.services.head_size"));
        }
        let n = stream
            .read(&mut chunk)
            .map_err(|e| SolarError::io("solar.error.services.read", &e))?;
        if n == 0 {
            return Err(SolarError::invalid("solar.error.services.truncated"));
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
    };
    let (head, rest) = buf.split_at(end);
    let length = WebApp::body_length(head)
        .ok_or(SolarError::invalid("solar.error.services.request_line"))?;
    let mut body = rest.to_vec();
    while body.len() < length {
        let n = stream
            .read(&mut chunk)
            .map_err(|e| SolarError::io("solar.error.services.read", &e))?;
        if n == 0 {
            return Err(SolarError::invalid("solar.error.services.truncated"));
        }
        body.extend_from_slice(chunk.get(..n).unwrap_or_default());
    }
    body.truncate(length);
    Ok((head.to_vec(), body))
}

fn handle_connection(
    tcp: TcpStream,
    config: Arc<ServerConfig>,
    app: &Mutex<WebApp>,
) -> SolarResult<()> {
    for set in [
        tcp.set_read_timeout(Some(IO_TIMEOUT)),
        tcp.set_write_timeout(Some(IO_TIMEOUT)),
    ] {
        set.map_err(|e| SolarError::io("solar.error.services.timeout", &e))?;
    }
    let peer = tcp
        .peer_addr()
        .map_err(|e| SolarError::io("solar.error.services.peer", &e))?
        .ip()
        .to_string();
    let connection = ServerConnection::new(config)
        .map_err(|_| SolarError::crypto("solar.error.services.tls_session"))?;
    let mut stream = StreamOwned::new(connection, tcp);
    let reply = match read_request(&mut stream) {
        Ok((head, body)) => app
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle(&peer, &head, &body)
            .render(),
        Err(error) => Response::error(400, "Bad Request", error.key()).render(),
    };
    stream
        .write_all(&reply)
        .map_err(|e| SolarError::io("solar.error.services.write", &e))?;
    stream.conn.send_close_notify();
    stream
        .flush()
        .map_err(|e| SolarError::io("solar.error.services.write", &e))
}

pub fn serve(
    listener: &TcpListener,
    config: &Arc<ServerConfig>,
    app: &Arc<Mutex<WebApp>>,
    on_error: &Arc<dyn Fn(&SolarError) + Send + Sync>,
) -> SolarResult<()> {
    let active = Arc::new(AtomicUsize::new(0));
    loop {
        let (tcp, _) = listener
            .accept()
            .map_err(|e| SolarError::io("solar.error.services.accept", &e))?;
        if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            active.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let (config, app, active, on_error) = (
            Arc::clone(config),
            Arc::clone(app),
            Arc::clone(&active),
            Arc::clone(on_error),
        );
        std::thread::spawn(move || {
            if let Err(error) = handle_connection(tcp, config, &app) {
                on_error(&error);
            }
            active.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

pub fn serve_one(
    listener: &TcpListener,
    config: &Arc<ServerConfig>,
    app: &Mutex<WebApp>,
) -> SolarResult<()> {
    let (tcp, _) = listener
        .accept()
        .map_err(|e| SolarError::io("solar.error.services.accept", &e))?;
    handle_connection(tcp, Arc::clone(config), app)
}
