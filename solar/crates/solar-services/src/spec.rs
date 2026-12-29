use std::collections::BTreeSet;

use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServiceId {
    Nuxiva,
    Admin,
    Solar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceSpec {
    pub id: ServiceId,
    pub port: u16,
    pub cookie: &'static str,
    pub key_domain: &'static str,
    pub data_dir: &'static str,
}

pub const COOKIE_PREFIX: &str = "__Host-";

#[must_use]
pub const fn catalog() -> [ServiceSpec; 3] {
    [
        ServiceSpec {
            id: ServiceId::Nuxiva,
            port: 80,
            cookie: "__Host-nuxiva",
            key_domain: "nuxiva.services.nuxiva.v1",
            data_dir: "nuxiva",
        },
        ServiceSpec {
            id: ServiceId::Admin,
            port: 8080,
            cookie: "__Host-nuxiva-admin",
            key_domain: "nuxiva.services.admin.v1",
            data_dir: "admin",
        },
        ServiceSpec {
            id: ServiceId::Solar,
            port: 8081,
            cookie: "__Host-solar",
            key_domain: "nuxiva.services.solar.v1",
            data_dir: "solar",
        },
    ]
}

#[must_use]
pub fn spec_of(id: ServiceId) -> ServiceSpec {
    let [nuxiva, admin, solar] = catalog();
    match id {
        ServiceId::Nuxiva => nuxiva,
        ServiceId::Admin => admin,
        ServiceId::Solar => solar,
    }
}

pub fn verify_independence(specs: &[ServiceSpec]) -> SolarResult<()> {
    let mut ports = BTreeSet::new();
    let mut cookies = BTreeSet::new();
    let mut domains = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    for spec in specs {
        if !spec.cookie.starts_with(COOKIE_PREFIX) {
            return Err(SolarError::invalid("solar.error.services.cookie_prefix"));
        }
        if spec.data_dir.is_empty() || spec.data_dir.contains(['/', '\\', '.']) {
            return Err(SolarError::invalid("solar.error.services.data_dir"));
        }
        let fresh = ports.insert(spec.port)
            && cookies.insert(spec.cookie)
            && domains.insert(spec.key_domain)
            && dirs.insert(spec.data_dir);
        if !fresh {
            return Err(SolarError::conflict("solar.error.services.shared"));
        }
    }
    Ok(())
}
