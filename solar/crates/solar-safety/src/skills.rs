use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillState {
    Candidate,
    SimulationPassed,
    Approved,
    Active,
    Suspended,
}

#[derive(Debug, Clone)]
struct Skill {
    state: SkillState,
    sim_passes: u32,
    sim_failures: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Autonomy {
    Observe,
    Supervised,
    Limited,
}

#[derive(Debug)]
pub struct SkillRegistry {
    skills: BTreeMap<String, Skill>,
    required_passes: u32,
    autonomy: Autonomy,
}

impl SkillRegistry {
    #[must_use]
    pub const fn new(required_passes: u32) -> Self {
        Self {
            skills: BTreeMap::new(),
            required_passes,
            autonomy: Autonomy::Supervised,
        }
    }

    pub const fn set_autonomy(&mut self, autonomy: Autonomy) {
        self.autonomy = autonomy;
    }

    pub fn propose(&mut self, name: &str) -> SolarResult<()> {
        if name.is_empty() || name.len() > 64 {
            return Err(SolarError::invalid("solar.error.safety.skill_name"));
        }
        if self.skills.contains_key(name) {
            return Err(SolarError::conflict("solar.error.safety.skill_exists"));
        }
        self.skills.insert(
            name.to_owned(),
            Skill {
                state: SkillState::Candidate,
                sim_passes: 0,
                sim_failures: 0,
            },
        );
        Ok(())
    }

    fn skill(&mut self, name: &str) -> SolarResult<&mut Skill> {
        self.skills
            .get_mut(name)
            .ok_or_else(|| SolarError::not_found("solar.error.safety.skill_unknown"))
    }

    pub fn record_simulation(&mut self, name: &str, passed: bool) -> SolarResult<()> {
        let required = self.required_passes;
        let skill = self.skill(name)?;
        if passed {
            skill.sim_passes = skill.sim_passes.saturating_add(1);
            if skill.state == SkillState::Candidate
                && skill.sim_passes >= required
                && skill.sim_failures == 0
            {
                skill.state = SkillState::SimulationPassed;
            }
        } else {
            skill.sim_failures = skill.sim_failures.saturating_add(1);
            skill.sim_passes = 0;
            skill.state = SkillState::Candidate;
        }
        Ok(())
    }

    pub fn approve(&mut self, name: &str, person: &str) -> SolarResult<()> {
        if person.is_empty() {
            return Err(SolarError::denied("solar.error.safety.approver"));
        }
        let skill = self.skill(name)?;
        if skill.state != SkillState::SimulationPassed {
            return Err(SolarError::denied("solar.error.safety.not_simulated"));
        }
        skill.state = SkillState::Approved;
        Ok(())
    }

    pub fn activate(&mut self, name: &str) -> SolarResult<()> {
        let skill = self.skill(name)?;
        if skill.state != SkillState::Approved {
            return Err(SolarError::denied("solar.error.safety.not_approved"));
        }
        skill.state = SkillState::Active;
        Ok(())
    }

    pub fn suspend(&mut self, name: &str) -> SolarResult<()> {
        self.skill(name)?.state = SkillState::Suspended;
        Ok(())
    }

    pub fn authorize_real_run(&self, name: &str, human_present: bool) -> SolarResult<()> {
        let skill = self
            .skills
            .get(name)
            .ok_or_else(|| SolarError::not_found("solar.error.safety.skill_unknown"))?;
        if skill.state != SkillState::Active {
            return Err(SolarError::denied("solar.error.safety.not_active"));
        }
        match self.autonomy {
            Autonomy::Observe => Err(SolarError::denied("solar.error.safety.observe_only")),
            Autonomy::Supervised if !human_present => {
                Err(SolarError::denied("solar.error.safety.supervision"))
            }
            Autonomy::Supervised | Autonomy::Limited => Ok(()),
        }
    }

    #[must_use]
    pub fn state(&self, name: &str) -> Option<SkillState> {
        self.skills.get(name).map(|s| s.state)
    }
}
