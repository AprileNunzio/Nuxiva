use std::collections::{BTreeMap, BTreeSet};

use solar_domain::{SolarError, SolarResult};
use solar_hub::AuditLog;
use solar_node::{CapabilityId, Catalog, NodeId, NodeManifest, Risk};

use crate::state::{NodeState, StateChange};

const MAX_NODES: usize = 4096;
const MAX_CHANGES: usize = 4096;

#[derive(Debug, Clone)]
pub struct NodeRecord {
    pub manifest: NodeManifest,
    pub state: NodeState,
    pub approved: BTreeSet<CapabilityId>,
    pub last_seen_ms: u64,
    pub accepted: BTreeMap<CapabilityId, Risk>,
}

#[derive(Debug)]
pub struct Registry {
    catalog: Catalog,
    nodes: BTreeMap<NodeId, NodeRecord>,
    audit: AuditLog,
    changes: Vec<StateChange>,
}

impl Registry {
    #[must_use]
    pub fn new(catalog: Catalog) -> Self {
        Self {
            catalog,
            nodes: BTreeMap::new(),
            audit: AuditLog::new(),
            changes: Vec::new(),
        }
    }

    #[must_use]
    pub const fn audit(&self) -> &AuditLog {
        &self.audit
    }

    #[must_use]
    pub fn get(&self, id: &NodeId) -> Option<&NodeRecord> {
        self.nodes.get(id)
    }

    pub fn nodes(&self) -> impl Iterator<Item = (&NodeId, &NodeRecord)> {
        self.nodes.iter()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn take_changes(&mut self) -> Vec<StateChange> {
        std::mem::take(&mut self.changes)
    }

    fn record_change(
        &mut self,
        node: NodeId,
        from: Option<NodeState>,
        to: NodeState,
        at_ms: u64,
    ) -> SolarResult<()> {
        let action = format!("node.{}:{}", to.key(), node.to_hex());
        self.audit.append(at_ms, &action)?;
        if self.changes.len() >= MAX_CHANGES {
            self.changes.remove(0);
        }
        self.changes.push(StateChange {
            node,
            from,
            to,
            at_ms,
        });
        Ok(())
    }

    fn transition(&mut self, id: &NodeId, to: NodeState, at_ms: u64) -> SolarResult<()> {
        let from = self
            .nodes
            .get(id)
            .ok_or_else(|| SolarError::not_found("solar.error.registry.unknown_node"))?
            .state;
        if !from.can_move_to(to) {
            return Err(SolarError::conflict("solar.error.registry.transition"));
        }
        self.record_change(*id, Some(from), to, at_ms)?;
        if let Some(record) = self.nodes.get_mut(id) {
            record.state = to;
        }
        Ok(())
    }

    fn accepted_of(&self, manifest: &NodeManifest) -> SolarResult<BTreeMap<CapabilityId, Risk>> {
        let report = manifest.validate_capabilities(&self.catalog)?;
        Ok(report.accepted.into_iter().collect())
    }

    pub fn discover(&mut self, manifest: NodeManifest, now_ms: u64) -> SolarResult<NodeId> {
        manifest.verify_signature()?;
        let id = manifest.body.node_id;
        let accepted = self.accepted_of(&manifest)?;
        if let Some(existing) = self.nodes.get(&id) {
            if existing.state == NodeState::Revoked {
                return Err(SolarError::denied("solar.error.registry.revoked"));
            }
            return self
                .update_manifest(manifest, accepted, now_ms)
                .map(|()| id);
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(SolarError::limit("solar.error.registry.full"));
        }
        self.nodes.insert(
            id,
            NodeRecord {
                manifest,
                state: NodeState::Pending,
                approved: BTreeSet::new(),
                last_seen_ms: now_ms,
                accepted,
            },
        );
        self.record_change(id, None, NodeState::Pending, now_ms)?;
        Ok(id)
    }

    fn update_manifest(
        &mut self,
        manifest: NodeManifest,
        accepted: BTreeMap<CapabilityId, Risk>,
        now_ms: u64,
    ) -> SolarResult<()> {
        let id = manifest.body.node_id;
        let Some(record) = self.nodes.get_mut(&id) else {
            return Err(SolarError::not_found("solar.error.registry.unknown_node"));
        };
        if record.manifest.body == manifest.body {
            record.last_seen_ms = now_ms;
            return Ok(());
        }
        let widens = accepted
            .iter()
            .any(|(cap, risk)| *risk == Risk::Sensitive && !record.approved.contains(cap));
        record.approved.retain(|cap| accepted.contains_key(cap));
        record.manifest = manifest;
        record.accepted = accepted;
        record.last_seen_ms = now_ms;
        self.audit
            .append(now_ms, &format!("node.manifest:{}", id.to_hex()))?;
        let state = self.nodes.get(&id).map(|r| r.state);
        if widens
            && matches!(state, Some(s) if s != NodeState::Pending && s != NodeState::Quarantined)
        {
            self.transition(&id, NodeState::Pending, now_ms)?;
        }
        Ok(())
    }

    pub fn approve(&mut self, id: &NodeId, grant: &[CapabilityId], now_ms: u64) -> SolarResult<()> {
        let record = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| SolarError::not_found("solar.error.registry.unknown_node"))?;
        if record.state != NodeState::Pending {
            return Err(SolarError::conflict("solar.error.registry.not_pending"));
        }
        if !grant.iter().all(|cap| record.accepted.contains_key(cap)) {
            return Err(SolarError::denied(
                "solar.error.registry.grant_not_declared",
            ));
        }
        record.approved = grant.iter().cloned().collect();
        self.transition(id, NodeState::Known, now_ms)
    }

    pub fn scan_accepted(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        self.transition(id, NodeState::Online, now_ms)?;
        self.touch(id, now_ms);
        Ok(())
    }

    fn touch(&mut self, id: &NodeId, now_ms: u64) {
        if let Some(record) = self.nodes.get_mut(id) {
            record.last_seen_ms = now_ms;
        }
    }

    pub fn heartbeat(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        let state = self
            .nodes
            .get(id)
            .ok_or_else(|| SolarError::not_found("solar.error.registry.unknown_node"))?
            .state;
        self.touch(id, now_ms);
        if state == NodeState::Offline {
            self.transition(id, NodeState::Online, now_ms)?;
        }
        Ok(())
    }

    pub fn degrade(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        self.transition(id, NodeState::Degraded, now_ms)
    }

    pub fn recover(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        self.transition(id, NodeState::Online, now_ms)
    }

    pub fn expire(&mut self, now_ms: u64, timeout_ms: u64) -> SolarResult<Vec<NodeId>> {
        let stale: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, r)| {
                r.state.serves_tasks() && now_ms.saturating_sub(r.last_seen_ms) > timeout_ms
            })
            .map(|(id, _)| *id)
            .collect();
        for id in &stale {
            self.transition(id, NodeState::Offline, now_ms)?;
        }
        Ok(stale)
    }

    pub fn quarantine(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        self.transition(id, NodeState::Quarantined, now_ms)
    }

    pub fn release(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        if let Some(record) = self.nodes.get_mut(id) {
            record.approved.clear();
        }
        self.transition(id, NodeState::Pending, now_ms)
    }

    pub fn revoke(&mut self, id: &NodeId, now_ms: u64) -> SolarResult<()> {
        if let Some(record) = self.nodes.get_mut(id) {
            record.approved.clear();
        }
        self.transition(id, NodeState::Revoked, now_ms)
    }

    #[must_use]
    pub fn permits(&self, id: &NodeId, capability: &CapabilityId) -> bool {
        self.nodes
            .get(id)
            .is_some_and(|r| r.state.serves_tasks() && r.approved.contains(capability))
    }

    #[must_use]
    pub fn serving(&self) -> Vec<&NodeRecord> {
        self.nodes
            .values()
            .filter(|r| r.state.serves_tasks())
            .collect()
    }

    #[must_use]
    pub fn summary_json(&self) -> String {
        let nodes: Vec<serde_json::Value> = self
            .nodes
            .iter()
            .map(|(id, record)| {
                serde_json::json!({
                    "id": id.to_hex(),
                    "state": record.state.key(),
                    "device_class": record.manifest.body.device_class,
                    "approved": record.approved.iter().map(solar_node::CapabilityId::as_str).collect::<Vec<_>>(),
                    "last_seen_ms": record.last_seen_ms,
                })
            })
            .collect();
        serde_json::json!({ "nodes": nodes }).to_string()
    }
}
