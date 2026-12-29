use solar_node::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WakeScore {
    pub node: NodeId,
    pub snr_decidb: u32,
    pub energy_decidb: u32,
    pub at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Winner(NodeId),
    Tie { chosen: NodeId, others: Vec<NodeId> },
    Nobody,
}

impl Outcome {
    #[must_use]
    pub const fn winner(&self) -> Option<NodeId> {
        match self {
            Self::Winner(node) | Self::Tie { chosen: node, .. } => Some(*node),
            Self::Nobody => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ArbiterConfig {
    pub window_ms: u64,
    pub margin_decidb: u32,
    pub stickiness_decidb: u32,
    pub min_snr_decidb: u32,
}

impl ArbiterConfig {
    #[must_use]
    pub const fn standard() -> Self {
        Self {
            window_ms: 250,
            margin_decidb: 30,
            stickiness_decidb: 40,
            min_snr_decidb: 60,
        }
    }
}

#[derive(Debug)]
pub struct Arbiter {
    config: ArbiterConfig,
    active: Option<(NodeId, u64)>,
    session_ms: u64,
}

impl Arbiter {
    #[must_use]
    pub const fn new(config: ArbiterConfig, session_ms: u64) -> Self {
        Self {
            config,
            active: None,
            session_ms,
        }
    }

    #[must_use]
    pub fn active(&self, now_ms: u64) -> Option<NodeId> {
        self.active
            .filter(|(_, until)| now_ms < *until)
            .map(|(node, _)| node)
    }

    pub fn decide(&mut self, scores: &[WakeScore], now_ms: u64) -> Outcome {
        let Some(first) = scores.iter().map(|s| s.at_ms).min() else {
            return Outcome::Nobody;
        };
        let current = self.active(now_ms);
        let mut ranked: Vec<(u32, NodeId)> = scores
            .iter()
            .filter(|s| s.at_ms.saturating_sub(first) <= self.config.window_ms)
            .filter(|s| s.snr_decidb >= self.config.min_snr_decidb)
            .map(|s| {
                let bonus = if Some(s.node) == current {
                    self.config.stickiness_decidb
                } else {
                    0
                };
                (s.snr_decidb.saturating_add(bonus), s.node)
            })
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let Some(&(top, chosen)) = ranked.first() else {
            return Outcome::Nobody;
        };
        let near: Vec<NodeId> = ranked
            .iter()
            .skip(1)
            .filter(|(score, _)| top.saturating_sub(*score) < self.config.margin_decidb)
            .map(|(_, node)| *node)
            .collect();
        self.active = Some((chosen, now_ms.saturating_add(self.session_ms)));
        if near.is_empty() {
            Outcome::Winner(chosen)
        } else {
            let sticky = current.filter(|c| *c == chosen || near.contains(c));
            match sticky {
                Some(node) if node != chosen => {
                    let mut others = near.clone();
                    others.retain(|n| *n != node);
                    others.push(chosen);
                    self.active = Some((node, now_ms.saturating_add(self.session_ms)));
                    Outcome::Tie {
                        chosen: node,
                        others,
                    }
                }
                _ => Outcome::Tie {
                    chosen,
                    others: near,
                },
            }
        }
    }

    pub fn end_session(&mut self) {
        self.active = None;
    }
}
