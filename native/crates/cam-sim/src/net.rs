use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;

use crate::config::SimConfig;
use crate::http::{Shared, serve as serve_http};
use crate::rtsp::serve as serve_rtsp;

#[derive(Debug)]
pub struct Sim {
    pub http_port: u16,
    pub rtsp_port: u16,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    handles: Vec<JoinHandle<()>>,
}

fn spawn(
    listener: TcpListener,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    rtsp: bool,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        for incoming in listener.incoming() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = incoming else { continue };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(3)));
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                if rtsp {
                    serve_rtsp(&shared, stream);
                } else {
                    serve_http(&shared, stream);
                }
            });
        }
    })
}

impl Sim {
    pub fn start(config: SimConfig) -> std::io::Result<Self> {
        let http = TcpListener::bind("127.0.0.1:0")?;
        let rtsp = TcpListener::bind("127.0.0.1:0")?;
        let http_port = http.local_addr()?.port();
        let rtsp_port = rtsp.local_addr()?.port();
        let shared = Arc::new(Shared {
            config,
            http_port,
            rtsp_port,
            rejections: AtomicUsize::new(0),
            applied: std::sync::Mutex::new(Vec::new()),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let handles = vec![
            spawn(http, Arc::clone(&shared), Arc::clone(&stop), false),
            spawn(rtsp, Arc::clone(&shared), Arc::clone(&stop), true),
        ];
        Ok(Self {
            http_port,
            rtsp_port,
            shared,
            stop,
            handles,
        })
    }

    #[must_use]
    pub fn applied(&self) -> Vec<String> {
        self.shared
            .applied
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn rejections(&self) -> usize {
        self.shared.rejections.load(Ordering::SeqCst)
    }
}

impl Drop for Sim {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for port in [self.http_port, self.rtsp_port] {
            let _ = std::net::TcpStream::connect(("127.0.0.1", port));
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}
