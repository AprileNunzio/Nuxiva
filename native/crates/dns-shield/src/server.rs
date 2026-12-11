use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::Semaphore;
use tokio::time::{interval, timeout};

use crate::config::{self, Runtime};
use crate::resolver::{Engine, Transport};

const IN_FLIGHT: usize = 1024;
const TCP_IDLE: Duration = Duration::from_secs(5);
const TCP_QUERIES: usize = 16;
const TICK: Duration = Duration::from_secs(5);

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

async fn udp_loop(socket: Arc<UdpSocket>, engine: Arc<Engine>, gate: Arc<Semaphore>) {
    let mut buffer = vec![0u8; 4096];
    loop {
        let Ok((size, peer)) = socket.recv_from(&mut buffer).await else {
            continue;
        };
        let Ok(permit) = gate.clone().try_acquire_owned() else {
            continue;
        };
        let packet = buffer.get(..size).map(<[u8]>::to_vec).unwrap_or_default();
        let (socket, engine) = (socket.clone(), engine.clone());
        tokio::spawn(async move {
            if let Some(response) = engine.handle(peer.ip(), &packet, Transport::Udp).await {
                let _ = socket.send_to(&response, peer).await;
            }
            drop(permit);
        });
    }
}

async fn read_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut prefix = [0u8; 2];
    timeout(TCP_IDLE, stream.read_exact(&mut prefix))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    let mut body = vec![0u8; usize::from(u16::from_be_bytes(prefix))];
    timeout(TCP_IDLE, stream.read_exact(&mut body))
        .await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    Ok(body)
}

async fn serve_stream(mut stream: TcpStream, peer: SocketAddr, engine: Arc<Engine>) {
    for _ in 0..TCP_QUERIES {
        let Ok(frame) = read_frame(&mut stream).await else {
            return;
        };
        let Some(response) = engine.handle(peer.ip(), &frame, Transport::Tcp).await else {
            return;
        };
        let Ok(length) = u16::try_from(response.len()) else {
            return;
        };
        if stream.write_all(&length.to_be_bytes()).await.is_err()
            || stream.write_all(&response).await.is_err()
        {
            return;
        }
    }
}

async fn tcp_loop(listener: TcpListener, engine: Arc<Engine>, gate: Arc<Semaphore>) {
    loop {
        let Ok((stream, peer)) = listener.accept().await else {
            continue;
        };
        let Ok(permit) = gate.clone().try_acquire_owned() else {
            continue;
        };
        let engine = engine.clone();
        tokio::spawn(async move {
            serve_stream(stream, peer, engine).await;
            drop(permit);
        });
    }
}

async fn maintain(engine: Arc<Engine>, path: PathBuf) {
    let mut seen = modified(&path);
    let mut ticker = interval(TICK);
    loop {
        ticker.tick().await;
        let rt = engine.runtime();
        let dir = PathBuf::from(&rt.config.state_dir);
        let _ = engine.stats.write(&dir, rt.loaded, engine.cache.len());
        let now = modified(&path);
        if now != seen {
            seen = now;
            if let Ok(fresh) = config::load(&path) {
                let built = tokio::task::spawn_blocking(move || Runtime::build(fresh)).await;
                if let Ok(built) = built {
                    engine.replace(built);
                }
            }
        }
    }
}

async fn stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

pub async fn run(path: &Path) -> io::Result<()> {
    let config = config::load(path).or_else(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            Ok(config::Config::default())
        } else {
            Err(e)
        }
    })?;
    let listen: SocketAddr = config
        .listen
        .parse()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let udp = Arc::new(UdpSocket::bind(listen).await?);
    let tcp = TcpListener::bind(listen).await?;
    let runtime = tokio::task::spawn_blocking(move || Runtime::build(config))
        .await
        .map_err(|e| io::Error::other(e.to_string()))?;
    let engine = Arc::new(Engine::new(runtime));
    let gate = Arc::new(Semaphore::new(IN_FLIGHT));
    let tasks = [
        tokio::spawn(udp_loop(udp, engine.clone(), gate.clone())),
        tokio::spawn(tcp_loop(tcp, engine.clone(), gate)),
        tokio::spawn(maintain(engine.clone(), path.to_path_buf())),
    ];
    stop().await;
    for task in &tasks {
        task.abort();
    }
    let rt = engine.runtime();
    let _ = engine.stats.write(
        Path::new(&rt.config.state_dir),
        rt.loaded,
        engine.cache.len(),
    );
    Ok(())
}
