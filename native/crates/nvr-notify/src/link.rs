use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::mqtt;

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_BATCH: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    Config,
    Io,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub topic: String,
    pub payload: Vec<u8>,
    pub retain: bool,
}

#[derive(Debug, Clone)]
pub struct Broker {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
}

fn host_allowed(host: &str, allowed: &[String]) -> bool {
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && allowed.iter().any(|h| h.eq_ignore_ascii_case(host))
}

fn tls_config() -> Result<Arc<ClientConfig>, LinkError> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| LinkError::Config)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

pub fn send(
    broker: &Broker,
    allowed: &[String],
    messages: &[Outgoing],
) -> Result<usize, LinkError> {
    if !host_allowed(&broker.host, allowed) {
        return Err(LinkError::Config);
    }
    let addr = (broker.host.as_str(), broker.port)
        .to_socket_addrs()
        .map_err(|_| LinkError::Io)?
        .next()
        .ok_or(LinkError::Io)?;
    let tcp = TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|_| LinkError::Io)?;
    tcp.set_read_timeout(Some(TIMEOUT))
        .map_err(|_| LinkError::Io)?;
    tcp.set_write_timeout(Some(TIMEOUT))
        .map_err(|_| LinkError::Io)?;
    let name = ServerName::try_from(broker.host.clone()).map_err(|_| LinkError::Config)?;
    let conn = ClientConnection::new(tls_config()?, name).map_err(|_| LinkError::Io)?;
    let mut stream = StreamOwned::new(conn, tcp);
    let hello = mqtt::connect(
        "nuxiva-argo",
        broker.user.as_deref(),
        broker.pass.as_deref(),
        30,
    )
    .map_err(|_| LinkError::Config)?;
    stream.write_all(&hello).map_err(|_| LinkError::Io)?;
    let mut ack = [0u8; 4];
    stream.read_exact(&mut ack).map_err(|_| LinkError::Io)?;
    mqtt::check_connack(&ack).map_err(|_| LinkError::Io)?;
    let mut sent = 0usize;
    for m in messages.iter().take(MAX_BATCH) {
        let packet =
            mqtt::publish(&m.topic, &m.payload, m.retain).map_err(|_| LinkError::Config)?;
        stream.write_all(&packet).map_err(|_| LinkError::Io)?;
        sent = sent.saturating_add(1);
    }
    stream
        .write_all(&mqtt::disconnect())
        .map_err(|_| LinkError::Io)?;
    stream.flush().map_err(|_| LinkError::Io)?;
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlisted_or_malformed_hosts_are_refused() {
        let allowed = vec!["broker.example.org".to_owned()];
        assert!(host_allowed("BROKER.example.org", &allowed));
        assert!(!host_allowed("evil.example.org", &allowed));
        assert!(!host_allowed("broker.example.org@x", &allowed));
        assert!(!host_allowed("", &allowed));
        let b = Broker {
            host: "evil.example.org".to_owned(),
            port: 8883,
            user: None,
            pass: None,
        };
        assert!(send(&b, &allowed, &[]).is_err());
    }
}
