use std::collections::BTreeMap;

use crate::confirm::{Confirm, Evidence, is_sensitive, satisfied, sensitive_floor};
use crate::voice::{Identity, VoiceTrust};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoleKind {
    Admin,
    Adult,
    Teen,
    Child,
    Guest,
    Service,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    pub resource_prefix: String,
    pub min_confirm: Confirm,
    pub hours: Option<(u8, u8)>,
    pub zone: Option<String>,
    pub needs_adult: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Role {
    pub grants: BTreeMap<String, Vec<Permission>>,
}

#[derive(Debug, Clone)]
pub struct Request<'a> {
    pub action: &'a str,
    pub resource: &'a str,
    pub hour: u8,
    pub zone: Option<&'a str>,
    pub adult_present: bool,
    pub evidence: &'a [Evidence],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denial {
    NoRole,
    NoGrant,
    Hours,
    Zone,
    AdultRequired,
    NeedsConfirmation(Confirm),
    VoiceTooWeak,
    Suspended,
}

impl Denial {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::NoRole => "solar.people.deny.no_role",
            Self::NoGrant => "solar.people.deny.no_grant",
            Self::Hours => "solar.people.deny.hours",
            Self::Zone => "solar.people.deny.zone",
            Self::AdultRequired => "solar.people.deny.adult",
            Self::NeedsConfirmation(_) => "solar.people.deny.confirm",
            Self::VoiceTooWeak => "solar.people.deny.voice",
            Self::Suspended => "solar.people.deny.suspended",
        }
    }
}

#[derive(Debug, Default)]
pub struct PolicySet {
    roles: BTreeMap<RoleKind, Role>,
    people: BTreeMap<String, RoleKind>,
    suspended: Vec<String>,
}

fn in_hours(hours: Option<(u8, u8)>, hour: u8) -> bool {
    hours.is_none_or(|(start, end)| {
        if start <= end {
            hour >= start && hour < end
        } else {
            hour >= start || hour < end
        }
    })
}

impl PolicySet {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn define_role(&mut self, kind: RoleKind, role: Role) {
        self.roles.insert(kind, role);
    }

    pub fn assign(&mut self, person: &str, kind: RoleKind) {
        self.people.insert(person.to_owned(), kind);
    }

    pub fn suspend(&mut self, person: &str) {
        if !self.suspended.iter().any(|p| p == person) {
            self.suspended.push(person.to_owned());
        }
    }

    pub fn resume(&mut self, person: &str) {
        self.suspended.retain(|p| p != person);
    }

    #[must_use]
    pub fn role_of(&self, person: &str) -> Option<RoleKind> {
        self.people.get(person).copied()
    }

    pub fn evaluate(&self, who: &Identity, request: &Request<'_>) -> Result<Confirm, Denial> {
        let (person, trust) = match who {
            Identity::Person { person, trust } => (person.as_str(), Some(*trust)),
            Identity::Guest => ("", None),
        };
        if self.suspended.iter().any(|p| p == person) {
            return Err(Denial::Suspended);
        }
        let kind = if trust.is_some() {
            self.people.get(person).copied().ok_or(Denial::NoRole)?
        } else {
            RoleKind::Guest
        };
        let role = self.roles.get(&kind).ok_or(Denial::NoRole)?;
        let permission = role
            .grants
            .get(request.action)
            .and_then(|list| {
                list.iter()
                    .find(|p| request.resource.starts_with(p.resource_prefix.as_str()))
            })
            .ok_or(Denial::NoGrant)?;
        if !in_hours(permission.hours, request.hour) {
            return Err(Denial::Hours);
        }
        if let Some(zone) = &permission.zone {
            if request.zone != Some(zone.as_str()) {
                return Err(Denial::Zone);
            }
        }
        if permission.needs_adult && !request.adult_present {
            return Err(Denial::AdultRequired);
        }
        let mut required = permission.min_confirm;
        if is_sensitive(request.action) {
            required = required.max(sensitive_floor());
        }
        if trust == Some(VoiceTrust::Medium) {
            required = required.max(Confirm::Voice);
        }
        if trust == Some(VoiceTrust::Low) {
            return Err(Denial::VoiceTooWeak);
        }
        if satisfied(required, request.evidence) {
            Ok(required)
        } else {
            Err(Denial::NeedsConfirmation(required))
        }
    }
}
