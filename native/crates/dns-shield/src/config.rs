use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::blocklist::{Category, Filter, parse_list};
use crate::net::{Cidr, private_ranges};
use crate::reply::BlockMode;

const MAX_LIST_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListSource {
    pub path: String,
    pub category: Category,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Config {
    pub enabled: bool,
    pub listen: String,
    pub upstreams: Vec<String>,
    pub mode: BlockMode,
    pub lists: Vec<ListSource>,
    pub allow: Vec<String>,
    pub deny: Vec<String>,
    pub clients: Vec<String>,
    pub local_domains: Vec<String>,
    pub rate_per_sec: u32,
    pub cache_entries: usize,
    pub rebinding_protection: bool,
    pub cname_inspection: bool,
    pub log_queries: bool,
    pub state_dir: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            listen: "0.0.0.0:53".to_owned(),
            upstreams: vec!["1.1.1.1:53".to_owned(), "9.9.9.9:53".to_owned()],
            mode: BlockMode::Nxdomain,
            lists: Vec::new(),
            allow: Vec::new(),
            deny: Vec::new(),
            clients: Vec::new(),
            local_domains: [
                "local",
                "lan",
                "home",
                "home.arpa",
                "internal",
                "localdomain",
            ]
            .iter()
            .map(|d| (*d).to_owned())
            .collect(),
            rate_per_sec: 100,
            cache_entries: 8192,
            rebinding_protection: true,
            cname_inspection: true,
            log_queries: true,
            state_dir: "/var/lib/nuxiva-dns".to_owned(),
        }
    }
}

pub fn load(path: &Path) -> io::Result<Config> {
    let text = fs::read_to_string(path)?;
    serde_json::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[derive(Debug)]
pub struct Runtime {
    pub config: Config,
    pub filter: Filter,
    pub clients: Vec<Cidr>,
    pub loaded: usize,
}

fn read_list(path: &str) -> Vec<String> {
    let Ok(meta) = fs::metadata(path) else {
        return Vec::new();
    };
    if !meta.is_file() || meta.len() > MAX_LIST_BYTES {
        return Vec::new();
    }
    fs::read_to_string(path)
        .map(|text| parse_list(&text))
        .unwrap_or_default()
}

impl Runtime {
    #[must_use]
    pub fn build(config: Config) -> Self {
        let mut filter = Filter::default();
        for source in &config.lists {
            filter.block_all(source.category, read_list(&source.path));
        }
        filter.block_all(
            Category::Custom,
            config
                .deny
                .iter()
                .flat_map(|entry| parse_list(entry))
                .collect::<Vec<_>>(),
        );
        filter.allow_all(config.allow.clone());
        let mut clients: Vec<Cidr> = config
            .clients
            .iter()
            .filter_map(|c| Cidr::parse(c))
            .collect();
        if clients.is_empty() {
            clients = private_ranges();
        }
        let loaded = filter.len();
        Self {
            config,
            filter,
            clients,
            loaded,
        }
    }

    #[must_use]
    pub fn serves(&self, ip: std::net::IpAddr) -> bool {
        self.clients.iter().any(|range| range.contains(ip))
    }

    #[must_use]
    pub fn is_local_name(&self, name: &str) -> bool {
        self.config.local_domains.iter().any(|domain| {
            name == domain
                || name
                    .strip_suffix(domain.as_str())
                    .is_some_and(|head| head.ends_with('.'))
        })
    }
}
