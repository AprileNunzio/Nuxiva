use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    None,
    Scope,
    Session,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub name: &'static str,
    pub risk: Risk,
    pub consent: Consent,
}

pub const TOOLS: [Tool; 14] = [
    Tool {
        name: "nvr.status",
        risk: Risk::Low,
        consent: Consent::None,
    },
    Tool {
        name: "nvr.health",
        risk: Risk::Low,
        consent: Consent::None,
    },
    Tool {
        name: "nvr.cameras.list",
        risk: Risk::Low,
        consent: Consent::None,
    },
    Tool {
        name: "nvr.events.search",
        risk: Risk::Medium,
        consent: Consent::Scope,
    },
    Tool {
        name: "nvr.events.get",
        risk: Risk::Medium,
        consent: Consent::Scope,
    },
    Tool {
        name: "nvr.snapshot",
        risk: Risk::High,
        consent: Consent::Session,
    },
    Tool {
        name: "nvr.live.look",
        risk: Risk::High,
        consent: Consent::Session,
    },
    Tool {
        name: "nvr.clip.export",
        risk: Risk::High,
        consent: Consent::Always,
    },
    Tool {
        name: "nvr.ptz.move",
        risk: Risk::Medium,
        consent: Consent::Session,
    },
    Tool {
        name: "nvr.arming.set",
        risk: Risk::High,
        consent: Consent::Always,
    },
    Tool {
        name: "nvr.rules.set",
        risk: Risk::High,
        consent: Consent::Always,
    },
    Tool {
        name: "nvr.retention.plan",
        risk: Risk::Low,
        consent: Consent::None,
    },
    Tool {
        name: "nvr.retention.apply",
        risk: Risk::Critical,
        consent: Consent::Always,
    },
    Tool {
        name: "nvr.models.activate",
        risk: Risk::Critical,
        consent: Consent::Always,
    },
];

#[derive(Debug, Clone, Default)]
pub struct Grants {
    pub scopes: BTreeSet<String>,
    pub session: BTreeSet<String>,
    pub once: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    NeedConsent(Consent),
    Deny,
}

#[must_use]
pub fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

#[must_use]
pub fn decide(name: &str, private_room: bool, grants: &Grants) -> Decision {
    let Some(t) = tool(name) else {
        return Decision::Deny;
    };
    if private_room && matches!(name, "nvr.live.look" | "nvr.snapshot") {
        return Decision::Deny;
    }
    let granted = match t.consent {
        Consent::None => true,
        Consent::Scope => grants.scopes.contains(name),
        Consent::Session => grants.session.contains(name) || grants.once.contains(name),
        Consent::Always => grants.once.contains(name),
    };
    if granted {
        Decision::Allow
    } else {
        Decision::NeedConsent(t.consent)
    }
}
