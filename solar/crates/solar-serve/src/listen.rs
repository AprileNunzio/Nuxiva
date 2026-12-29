use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use rustls::{ServerConfig, ServerConnection, StreamOwned};
use solar_console::{serve_stream, set_timeouts};
use solar_domain::{Clock, SolarError, SolarResult};
use solar_system::SystemClock;

use crate::shared::Shared;

pub fn serve_tls(
    stream: TcpStream,
    peer: &str,
    handler: &mut Shared,
    tls: &Arc<ServerConfig>,
) -> SolarResult<()> {
    set_timeouts(&stream)?;
    let connection = ServerConnection::new(Arc::clone(tls))
        .map_err(|_| SolarError::crypto("solar.error.serve.tls_session"))?;
    let mut secured = StreamOwned::new(connection, stream);
    serve_stream(&mut secured, peer, handler, SystemClock.now_ms())
}

fn accept_one(listener: &TcpListener, shared: &Shared, tls: &Arc<ServerConfig>) -> bool {
    let (stream, peer) = match listener.accept() {
        Ok(accepted) => accepted,
        Err(e) => {
            eprintln!("{}", SolarError::io("solar.error.console.accept", &e).key());
            return false;
        }
    };
    let mut handler = shared.clone();
    let tls = Arc::clone(tls);
    thread::spawn(move || {
        if let Err(e) = serve_tls(stream, &peer.ip().to_string(), &mut handler, &tls) {
            eprintln!("{}", e.key());
        }
    });
    true
}

pub fn forever(
    listener: &TcpListener,
    shared: &Shared,
    tls: &Arc<ServerConfig>,
) -> SolarResult<()> {
    loop {
        accept_one(listener, shared, tls);
    }
}

#[cfg(test)]
pub fn serve_connections(
    listener: &TcpListener,
    shared: &Shared,
    tls: &Arc<ServerConfig>,
    count: usize,
) {
    let mut served = 0usize;
    while served < count {
        if accept_one(listener, shared, tls) {
            served = served.saturating_add(1);
        }
    }
}
