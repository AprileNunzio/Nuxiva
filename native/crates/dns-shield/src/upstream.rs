use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

use crate::wire::u16_at;

const WAIT: Duration = Duration::from_millis(2500);
const MAX_UDP: usize = 4096;

#[derive(Debug)]
pub struct Upstream {
    servers: Vec<SocketAddr>,
    turn: AtomicUsize,
}

fn same_id(query: &[u8], response: &[u8]) -> bool {
    u16_at(query, 0).is_some()
        && u16_at(query, 0) == u16_at(response, 0)
        && u16_at(response, 2).is_some_and(|flags| flags & 0x8000 != 0)
}

fn truncated(response: &[u8]) -> bool {
    u16_at(response, 2).is_some_and(|flags| flags & 0x0200 != 0)
}

async fn over_udp(server: SocketAddr, query: &[u8]) -> io::Result<Vec<u8>> {
    let bind = if server.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind).await?;
    socket.connect(server).await?;
    socket.send(query).await?;
    let mut buffer = vec![0u8; MAX_UDP];
    let size = timeout(WAIT, socket.recv(&mut buffer))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    buffer.truncate(size);
    Ok(buffer)
}

async fn over_tcp(server: SocketAddr, query: &[u8]) -> io::Result<Vec<u8>> {
    let length = u16::try_from(query.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let work = async {
        let mut stream = TcpStream::connect(server).await?;
        stream.write_all(&length.to_be_bytes()).await?;
        stream.write_all(query).await?;
        let mut prefix = [0u8; 2];
        stream.read_exact(&mut prefix).await?;
        let mut body = vec![0u8; usize::from(u16::from_be_bytes(prefix))];
        stream.read_exact(&mut body).await?;
        Ok::<_, io::Error>(body)
    };
    timeout(WAIT, work)
        .await
        .map_err(|_| io::ErrorKind::TimedOut)?
}

impl Upstream {
    #[must_use]
    pub fn new(entries: &[String]) -> Self {
        let servers = entries
            .iter()
            .filter_map(|entry| {
                entry
                    .parse::<SocketAddr>()
                    .ok()
                    .or_else(|| format!("{entry}:53").parse().ok())
            })
            .collect();
        Self {
            servers,
            turn: AtomicUsize::new(0),
        }
    }

    pub async fn ask(&self, query: &[u8]) -> io::Result<Vec<u8>> {
        let count = self.servers.len();
        if count == 0 {
            return Err(io::ErrorKind::NotFound.into());
        }
        let first = self.turn.fetch_add(1, Ordering::Relaxed);
        for step in 0..count {
            let index = first.wrapping_add(step).checked_rem(count).unwrap_or(0);
            let Some(server) = self.servers.get(index).copied() else {
                continue;
            };
            let Ok(mut response) = over_udp(server, query).await else {
                continue;
            };
            if !same_id(query, &response) {
                continue;
            }
            if truncated(&response) {
                match over_tcp(server, query).await {
                    Ok(full) if same_id(query, &full) => response = full,
                    _ => continue,
                }
            }
            return Ok(response);
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}
