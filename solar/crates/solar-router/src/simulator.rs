use solar_node::{NodeId, RoutingPolicy, Task};

use crate::router::Router;
use crate::view::NodeView;

#[derive(Debug, Clone)]
pub struct LoggedDecision {
    pub task: Task,
    pub nodes: Vec<NodeView>,
    pub chosen: Option<NodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    pub index: usize,
    pub recorded: Option<NodeId>,
    pub replayed: Option<NodeId>,
}

#[must_use]
pub fn replay(policy: &RoutingPolicy, log: &[LoggedDecision]) -> Vec<Divergence> {
    let router = Router::new(policy.clone());
    log.iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let replayed = router
                .route(&entry.task, &entry.nodes)
                .ok()
                .map(|p| p.chosen.node);
            (replayed != entry.chosen).then_some(Divergence {
                index,
                recorded: entry.chosen,
                replayed,
            })
        })
        .collect()
}
