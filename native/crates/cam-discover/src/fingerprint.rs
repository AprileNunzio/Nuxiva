use std::net::IpAddr;
use std::time::Duration;

use nuxiva_cam_net::Target;

fn reachable(ip: IpAddr, port: u16, timeout: Duration) -> bool {
    let target = Target { ip, port };
    std::net::TcpStream::connect_timeout(&target.addr(), timeout).is_ok()
}

#[must_use]
pub fn open_ports(ip: IpAddr, ports: &[u16], timeout: Duration) -> Vec<u16> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = ports
            .iter()
            .map(|port| (*port, scope.spawn(move || reachable(ip, *port, timeout))))
            .collect();
        handles
            .into_iter()
            .filter_map(|(port, handle)| handle.join().ok().filter(|open| *open).map(|_| port))
            .collect()
    })
}
