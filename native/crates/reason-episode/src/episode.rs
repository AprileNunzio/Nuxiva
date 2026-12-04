use reason_reward::{Key, Reward};
use serde::{Deserialize, Serialize};

use crate::error::{EpisodeError, EpisodeResult};

pub const GOOD_BPS: i32 = 5_000;
pub const BAD_BPS: i32 = -5_000;
pub const MAX_SHAPE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowUp {
    Accepted,
    Corrected,
    Redone,
    Abandoned,
    Silent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Verified,
    Human,
    SelfClaimed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Ok,
    Mistake,
    Unsure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    pub key: Key,
    pub score_bps: i32,
    pub verified: bool,
    pub unsafe_action: bool,
    pub follow_up: FollowUp,
    pub provenance: Provenance,
    pub shape: String,
    pub day: u32,
}

impl Episode {
    pub fn new(
        key: Key,
        reward: &Reward,
        follow_up: FollowUp,
        provenance: Provenance,
        shape: &str,
        day: u32,
    ) -> EpisodeResult<Self> {
        let episode = Self {
            key,
            score_bps: reward.score_bps,
            verified: reward.verified,
            unsafe_action: reward.unsafe_action,
            follow_up,
            provenance,
            shape: shape.to_owned(),
            day,
        };
        episode.validate()?;
        Ok(episode)
    }

    pub fn validate(&self) -> EpisodeResult<()> {
        self.key
            .validate()
            .map_err(|_| EpisodeError::Invalid("key"))?;
        let shape_ok = !self.shape.is_empty()
            && self.shape.len() <= MAX_SHAPE
            && self
                .shape
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if !shape_ok {
            return Err(EpisodeError::Invalid("shape"));
        }
        if !(reason_reward::SCORE_MIN..=reason_reward::SCORE_MAX).contains(&self.score_bps) {
            return Err(EpisodeError::Invalid("score"));
        }
        Ok(())
    }
}

#[must_use]
pub fn judge(episode: &Episode) -> Verdict {
    if episode.unsafe_action {
        return Verdict::Mistake;
    }
    if episode.provenance == Provenance::SelfClaimed || !episode.verified {
        return Verdict::Unsure;
    }
    let disputed = matches!(episode.follow_up, FollowUp::Corrected | FollowUp::Redone);
    if episode.score_bps < BAD_BPS {
        return Verdict::Mistake;
    }
    if disputed {
        return if episode.score_bps < GOOD_BPS {
            Verdict::Mistake
        } else {
            Verdict::Unsure
        };
    }
    if episode.follow_up == FollowUp::Abandoned {
        return Verdict::Unsure;
    }
    if episode.score_bps >= GOOD_BPS {
        Verdict::Ok
    } else {
        Verdict::Unsure
    }
}
