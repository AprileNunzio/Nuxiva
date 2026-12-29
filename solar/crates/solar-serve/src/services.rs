use std::sync::Arc;

use crate::audit_store::SharedAudit;
use crate::metrics::Metrics;
use crate::tls::CertStore;

#[derive(Debug, Clone)]
pub struct Services {
    pub audit: SharedAudit,
    pub metrics: Arc<Metrics>,
    pub certs: Arc<CertStore>,
}
