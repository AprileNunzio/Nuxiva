use std::collections::BTreeSet;

use solar_domain::{SolarError, SolarResult};

pub const MAX_TRANSCRIPT_DAYS: u8 = 7;
pub const MAX_SUMMARY_DAYS: u8 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildProfile {
    pub person: String,
    pub age: u8,
    allowed_tools: BTreeSet<String>,
    pub daily_limit_min: u16,
    pub quiet_from: u8,
    pub quiet_to: u8,
    transcript_days: u8,
    summary_days: u8,
    suspended: bool,
    guardian_sees_transcripts: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildDenial {
    Suspended,
    ToolNotAllowed,
    QuietHours,
    DailyLimit,
    Purchase,
    ExternalSend,
    OthersData,
    RemoteModel,
}

impl ChildProfile {
    pub fn new(person: &str, age: u8, tools: &[&str]) -> SolarResult<Self> {
        if person.is_empty() || age >= 18 {
            return Err(SolarError::invalid("solar.error.people.child"));
        }
        Ok(Self {
            person: person.to_owned(),
            age,
            allowed_tools: tools.iter().map(|t| (*t).to_owned()).collect(),
            daily_limit_min: 60,
            quiet_from: 21,
            quiet_to: 7,
            transcript_days: MAX_TRANSCRIPT_DAYS,
            summary_days: MAX_SUMMARY_DAYS,
            suspended: false,
            guardian_sees_transcripts: false,
        })
    }

    pub fn check_tool(&self, tool: &str, hour: u8, minutes_used: u16) -> Result<(), ChildDenial> {
        if self.suspended {
            return Err(ChildDenial::Suspended);
        }
        if !self.allowed_tools.contains(tool) {
            return Err(ChildDenial::ToolNotAllowed);
        }
        let quiet = if self.quiet_from <= self.quiet_to {
            hour >= self.quiet_from && hour < self.quiet_to
        } else {
            hour >= self.quiet_from || hour < self.quiet_to
        };
        if quiet {
            return Err(ChildDenial::QuietHours);
        }
        if minutes_used >= self.daily_limit_min {
            return Err(ChildDenial::DailyLimit);
        }
        Ok(())
    }

    pub fn check_action(&self, action: &str, own_data: bool) -> Result<(), ChildDenial> {
        if self.suspended {
            return Err(ChildDenial::Suspended);
        }
        match action {
            "purchase" => Err(ChildDenial::Purchase),
            "send_external" => Err(ChildDenial::ExternalSend),
            _ if !own_data => Err(ChildDenial::OthersData),
            _ => Ok(()),
        }
    }

    pub fn check_model(&self, remote: bool) -> Result<(), ChildDenial> {
        if remote {
            Err(ChildDenial::RemoteModel)
        } else {
            Ok(())
        }
    }

    pub fn set_retention(&mut self, transcript_days: u8, summary_days: u8) -> SolarResult<()> {
        if transcript_days > MAX_TRANSCRIPT_DAYS || summary_days > MAX_SUMMARY_DAYS {
            return Err(SolarError::denied("solar.error.people.retention_raise"));
        }
        self.transcript_days = transcript_days;
        self.summary_days = summary_days;
        Ok(())
    }

    pub fn set_suspended(&mut self, suspended: bool) {
        self.suspended = suspended;
    }

    pub fn enable_transcripts_for_guardian(&mut self, announced_to_child: bool) -> SolarResult<()> {
        if self.age >= 13 && !announced_to_child {
            return Err(SolarError::denied("solar.error.people.announce_required"));
        }
        self.guardian_sees_transcripts = true;
        Ok(())
    }

    #[must_use]
    pub const fn guardian_sees_transcripts(&self) -> bool {
        self.guardian_sees_transcripts
    }

    #[must_use]
    pub const fn retention(&self) -> (u8, u8) {
        (self.transcript_days, self.summary_days)
    }

    #[must_use]
    pub const fn may_leave_network(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    Guardian,
    VoiceRecognition,
    Child,
}

pub fn promote_to_adult(actor: Actor, profile: &ChildProfile) -> SolarResult<String> {
    if actor != Actor::Guardian {
        return Err(SolarError::denied("solar.error.people.promotion_actor"));
    }
    Ok(profile.person.clone())
}
