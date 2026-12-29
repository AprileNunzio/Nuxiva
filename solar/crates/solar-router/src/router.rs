use solar_domain::{SolarError, SolarResult};
use solar_node::{Action, DataClass, NodeId, Power, RoutingPolicy, Task, TaskKind};

use crate::estimator::Estimator;
use crate::levels::{Domain, level_for};
use crate::view::NodeView;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    NotServing,
    MissingCapability,
    Memory,
    Latency,
    Privacy,
    Power,
}

impl Reject {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::NotServing => "solar.route.reject.not_serving",
            Self::MissingCapability => "solar.route.reject.capability",
            Self::Memory => "solar.route.reject.memory",
            Self::Latency => "solar.route.reject.latency",
            Self::Privacy => "solar.route.reject.privacy",
            Self::Power => "solar.route.reject.power",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Factors {
    pub capability: u32,
    pub load: u32,
    pub proximity: u32,
    pub latency: u32,
    pub energy: u32,
    pub reliability: u32,
    pub thermal: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub node: NodeId,
    pub score: u32,
    pub factors: Factors,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    pub key: &'static str,
    pub chosen: NodeId,
    pub top_factors: [&'static str; 2],
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub chosen: Candidate,
    pub fallback: Option<Candidate>,
    pub rejected: Vec<(NodeId, Reject)>,
    pub explanation: Explanation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackEvent {
    pub failed: NodeId,
    pub error_key: &'static str,
}

#[derive(Debug)]
pub struct Router {
    policy: RoutingPolicy,
    estimator: Estimator,
}

const fn domain_of(kind: TaskKind) -> Option<Domain> {
    match kind {
        TaskKind::Transcription | TaskKind::Synthesis => Some(Domain::Audio),
        TaskKind::Vision => Some(Domain::Vision),
        TaskKind::Reasoning | TaskKind::Indexing | TaskKind::Build | TaskKind::Test => {
            Some(Domain::Language)
        }
        TaskKind::DeviceCommand => None,
    }
}

fn pct(numerator: u32, denominator: u32) -> u32 {
    let denominator = denominator.max(1);
    u64::from(numerator)
        .saturating_mul(100)
        .checked_div(u64::from(denominator))
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(100)
        .min(100)
}

impl Router {
    #[must_use]
    pub fn new(policy: RoutingPolicy) -> Self {
        Self {
            policy,
            estimator: Estimator::new(),
        }
    }

    pub fn observe(&mut self, node: NodeId, kind: TaskKind, duration_ms: u32) {
        self.estimator.observe(node, kind, duration_ms);
    }

    #[must_use]
    pub const fn policy(&self) -> &RoutingPolicy {
        &self.policy
    }

    fn reject(task: &Task, actions: &[Action], node: &NodeView) -> Option<Reject> {
        if !node.serving {
            return Some(Reject::NotServing);
        }
        if !task.requires.iter().all(|cap| node.approved.contains(cap)) {
            return Some(Reject::MissingCapability);
        }
        if node.free_mem_mib() < task.min_memory_mib {
            return Some(Reject::Memory);
        }
        if node.latency_ms() > task.max_latency_ms {
            return Some(Reject::Latency);
        }
        let local_only = task.prefer.local_only
            || matches!(task.data, DataClass::Minor | DataClass::Confidential)
            || actions
                .iter()
                .any(|a| matches!(a, Action::LocalOnly | Action::DenyRemote));
        if local_only && node.remote {
            return Some(Reject::Privacy);
        }
        let low_battery = node.battery_pct().is_some_and(|b| b < 20);
        if low_battery && node.power == Power::Battery && task.kind != TaskKind::DeviceCommand {
            return Some(Reject::Power);
        }
        None
    }

    fn factors(&self, task: &Task, node: &NodeView) -> Factors {
        let capability = domain_of(task.kind).map_or(50, |domain| {
            level_for(&node.report, domain).rank().saturating_mul(25)
        });
        let net = 100u32.saturating_sub(pct(node.latency_ms(), task.max_latency_ms));
        let latency = match self.estimator.expected_ms(node.id, task.kind) {
            Some(expected) => {
                let run = 100u32.saturating_sub(pct(expected, task.budget.time_ms));
                net.saturating_add(run) / 2
            }
            None => net,
        };
        let proximity = if node.remote {
            0
        } else {
            match (&task.near_zone, &node.zone) {
                (Some(want), Some(have)) if want == have => 100,
                (Some(_), Some(_)) => 30,
                _ => 50,
            }
        };
        let energy = match node.power {
            Power::Mains => 100,
            Power::Poe => 90,
            Power::Battery => 30,
        };
        Factors {
            capability: capability.min(100),
            load: 100u32.saturating_sub(node.load_permille() / 10),
            proximity,
            latency,
            energy,
            reliability: u32::from(node.reliability).min(100),
            thermal: 100u32.saturating_sub(node.temp_c().saturating_sub(50).saturating_mul(4)),
        }
    }

    fn weights(&self, actions: &[Action]) -> [(&'static str, u32); 7] {
        let w = &self.policy.weights;
        let mains = if actions.contains(&Action::PreferMains) {
            3
        } else {
            1
        };
        let near = if actions.contains(&Action::PreferNearest) {
            3
        } else {
            1
        };
        [
            ("solar.route.factor.capability", w.capability),
            ("solar.route.factor.load", w.load),
            (
                "solar.route.factor.proximity",
                w.proximity.saturating_mul(near),
            ),
            ("solar.route.factor.latency", w.latency),
            ("solar.route.factor.energy", w.energy.saturating_mul(mains)),
            ("solar.route.factor.reliability", w.reliability),
            ("solar.route.factor.thermal", w.thermal),
        ]
    }

    fn score(&self, actions: &[Action], factors: &Factors) -> (u32, [u64; 7]) {
        let values = [
            factors.capability,
            factors.load,
            factors.proximity,
            factors.latency,
            factors.energy,
            factors.reliability,
            factors.thermal,
        ];
        let weights = self.weights(actions);
        let mut contributions = [0u64; 7];
        let mut total_weight = 0u64;
        let mut total = 0u64;
        for (index, ((_, weight), value)) in weights.iter().zip(values).enumerate() {
            let part = u64::from(*weight).saturating_mul(u64::from(value));
            if let Some(slot) = contributions.get_mut(index) {
                *slot = part;
            }
            total = total.saturating_add(part);
            total_weight = total_weight.saturating_add(u64::from(*weight));
        }
        let score = total
            .saturating_mul(10)
            .checked_div(total_weight)
            .unwrap_or(0);
        (u32::try_from(score).unwrap_or(u32::MAX), contributions)
    }

    pub fn route(&self, task: &Task, nodes: &[NodeView]) -> SolarResult<Plan> {
        let actions = self.policy.actions_for(task.data, task.kind);
        let mut rejected = Vec::new();
        let mut ranked: Vec<(Candidate, [u64; 7])> = Vec::new();
        for node in nodes {
            if let Some(reason) = Self::reject(task, &actions, node) {
                rejected.push((node.id, reason));
                continue;
            }
            let factors = self.factors(task, node);
            let (score, contributions) = self.score(&actions, &factors);
            ranked.push((
                Candidate {
                    node: node.id,
                    score,
                    factors,
                },
                contributions,
            ));
        }
        ranked.sort_by(|a, b| b.0.score.cmp(&a.0.score).then(a.0.node.cmp(&b.0.node)));
        let mut iter = ranked.into_iter();
        let Some((chosen, contributions)) = iter.next() else {
            return Err(SolarError::not_found("solar.error.router.no_candidate"));
        };
        let fallback = iter.next().map(|(c, _)| c);
        let explanation = self.explain(&actions, task, chosen.node, &contributions);
        Ok(Plan {
            chosen,
            fallback,
            rejected,
            explanation,
        })
    }

    fn explain(
        &self,
        actions: &[Action],
        task: &Task,
        chosen: NodeId,
        contributions: &[u64; 7],
    ) -> Explanation {
        let names = self.weights(actions);
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_by(|a, b| {
            let left = contributions.get(*a).copied().unwrap_or(0);
            let right = contributions.get(*b).copied().unwrap_or(0);
            right.cmp(&left).then(a.cmp(b))
        });
        let name_at = |slot: usize| {
            order
                .get(slot)
                .and_then(|i| names.get(*i))
                .map_or("solar.route.factor.capability", |(name, _)| *name)
        };
        let rules = self
            .policy
            .rules
            .iter()
            .filter(|r| {
                r.data.is_none_or(|d| d == task.data) && r.kind.is_none_or(|k| k == task.kind)
            })
            .map(|r| r.name_key.clone())
            .collect();
        Explanation {
            key: "solar.route.explain",
            chosen,
            top_factors: [name_at(0), name_at(1)],
            rules,
        }
    }
}

pub fn run_plan<T>(
    plan: &Plan,
    mut run: impl FnMut(NodeId) -> SolarResult<T>,
) -> SolarResult<(NodeId, T, Vec<FallbackEvent>)> {
    let mut events = Vec::new();
    match run(plan.chosen.node) {
        Ok(value) => return Ok((plan.chosen.node, value, events)),
        Err(error) => events.push(FallbackEvent {
            failed: plan.chosen.node,
            error_key: error.key(),
        }),
    }
    let Some(fallback) = plan.fallback else {
        return Err(SolarError::not_found("solar.error.router.exhausted"));
    };
    match run(fallback.node) {
        Ok(value) => Ok((fallback.node, value, events)),
        Err(_) => Err(SolarError::not_found("solar.error.router.exhausted")),
    }
}
