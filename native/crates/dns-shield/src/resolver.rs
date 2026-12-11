use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use crate::blocklist::Verdict;
use crate::cache::{Cache, Key};
use crate::config::Runtime;
use crate::limiter::Limiter;
use crate::net::is_private;
use crate::reply::{self, NOERROR, NXDOMAIN, REFUSED, SERVFAIL};
use crate::stats::{Outcome, Stats};
use crate::upstream::Upstream;
use crate::wire::{
    Query, Record, TYPE_A, TYPE_AAAA, TYPE_ANY, TYPE_CNAME, parse_query, read_name, records,
};

const NEGATIVE_TTL: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Udp,
    Tcp,
}

#[derive(Debug)]
pub struct Engine {
    runtime: RwLock<Arc<Runtime>>,
    pub cache: Cache,
    pub stats: Stats,
    limiter: Limiter,
    upstream: Upstream,
}

fn address_of(packet: &[u8], record: &Record) -> Option<IpAddr> {
    let end = record.data_at.checked_add(record.data_len)?;
    let data = packet.get(record.data_at..end)?;
    match record.rtype {
        TYPE_A => {
            let octets: [u8; 4] = data.try_into().ok()?;
            Some(IpAddr::V4(Ipv4Addr::from(octets)))
        }
        TYPE_AAAA => {
            let octets: [u8; 16] = data.try_into().ok()?;
            Some(IpAddr::V6(Ipv6Addr::from(octets)))
        }
        _ => None,
    }
}

fn formerr(packet: &[u8]) -> Option<Vec<u8>> {
    let first = *packet.first()?;
    let second = *packet.get(1)?;
    let mut out = vec![first, second, 0x81, 0x81];
    out.extend_from_slice(&[0; 8]);
    Some(out)
}

impl Engine {
    #[must_use]
    pub fn new(runtime: Runtime) -> Self {
        let upstream = Upstream::new(&runtime.config.upstreams);
        Self {
            cache: Cache::new(runtime.config.cache_entries),
            limiter: Limiter::new(runtime.config.rate_per_sec),
            stats: Stats::default(),
            upstream,
            runtime: RwLock::new(Arc::new(runtime)),
        }
    }

    #[must_use]
    pub fn runtime(&self) -> Arc<Runtime> {
        match self.runtime.read() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn replace(&self, runtime: Runtime) {
        let fresh = Arc::new(runtime);
        match self.runtime.write() {
            Ok(mut guard) => *guard = fresh,
            Err(poisoned) => *poisoned.into_inner() = fresh,
        }
        self.cache.clear();
    }

    fn done(&self, rt: &Runtime, client: IpAddr, query: &Query, outcome: Outcome) {
        self.stats.record(
            client,
            &query.name,
            query.qtype,
            outcome,
            rt.config.log_queries,
        );
    }

    pub async fn handle(
        &self,
        client: IpAddr,
        packet: &[u8],
        transport: Transport,
    ) -> Option<Vec<u8>> {
        let rt = self.runtime();
        if !rt.serves(client) {
            self.stats.record(client, "", 0, Outcome::Dropped, false);
            return None;
        }
        let query = match parse_query(packet) {
            Ok(query) => query,
            Err(crate::wire::Malformed::Short) => return None,
            Err(_) => return formerr(packet),
        };
        let limit = match transport {
            Transport::Udp => reply::limit_for(&query),
            Transport::Tcp => usize::from(u16::MAX),
        };
        let response = self.decide(&rt, client, packet, &query).await;
        Some(reply::fit(response, packet, &query, limit))
    }

    async fn decide(&self, rt: &Runtime, client: IpAddr, packet: &[u8], query: &Query) -> Vec<u8> {
        let now = Instant::now();
        if !self.limiter.allow(client, now) {
            self.done(rt, client, query, Outcome::Limited);
            return reply::error(packet, query, REFUSED);
        }
        if query.qclass != 1 || query.qtype == TYPE_ANY {
            self.done(rt, client, query, Outcome::Dropped);
            return reply::error(packet, query, REFUSED);
        }
        if rt.config.enabled {
            if let Verdict::Block(category) = rt.filter.check(&query.name) {
                self.done(rt, client, query, Outcome::Blocked(category.label()));
                return reply::blocked(packet, query, rt.config.mode);
            }
        }
        let key = Key {
            name: query.name.clone(),
            qtype: query.qtype,
            qclass: query.qclass,
            edns: query.edns.is_some(),
        };
        if let Some(mut hit) = self.cache.get(&key, now) {
            reply::set_id(&mut hit, query.id);
            self.done(rt, client, query, Outcome::Cached);
            return hit;
        }
        let Ok(response) = self.upstream.ask(packet).await else {
            self.done(rt, client, query, Outcome::Failed);
            return reply::error(packet, query, SERVFAIL);
        };
        self.inspect(rt, client, packet, query, key, response, now)
    }

    #[allow(clippy::too_many_arguments)]
    fn inspect(
        &self,
        rt: &Runtime,
        client: IpAddr,
        packet: &[u8],
        query: &Query,
        key: Key,
        response: Vec<u8>,
        now: Instant,
    ) -> Vec<u8> {
        let Some(found) = records(&response, query.question_end) else {
            self.done(rt, client, query, Outcome::Failed);
            return reply::error(packet, query, SERVFAIL);
        };
        if rt.config.enabled && rt.config.cname_inspection {
            for record in found.iter().filter(|r| r.rtype == TYPE_CNAME) {
                let target = read_name(&response, record.data_at).map(|(name, _)| name);
                if let Some(Verdict::Block(category)) = target.map(|n| rt.filter.check(&n)) {
                    self.done(rt, client, query, Outcome::CnameBlocked(category.label()));
                    return reply::blocked(packet, query, rt.config.mode);
                }
            }
        }
        if rt.config.rebinding_protection && !rt.is_local_name(&query.name) {
            let hostile = found
                .iter()
                .filter_map(|r| address_of(&response, r))
                .any(is_private);
            if hostile {
                self.done(rt, client, query, Outcome::Rebinding);
                return reply::error(packet, query, NXDOMAIN);
            }
        }
        self.done(rt, client, query, Outcome::Forwarded);
        let rcode = reply::rcode_of(&response);
        if matches!(rcode, Some(NOERROR | NXDOMAIN)) {
            let timed: Vec<&Record> = found
                .iter()
                .filter(|r| r.rtype != crate::wire::TYPE_OPT)
                .collect();
            let ttl = timed.iter().map(|r| r.ttl).min().unwrap_or(NEGATIVE_TTL);
            let offsets = timed.iter().map(|r| r.ttl_at).collect();
            self.cache.put(key, response.clone(), offsets, ttl, now);
        }
        response
    }
}
