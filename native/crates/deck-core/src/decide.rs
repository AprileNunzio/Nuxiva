use crate::affinity::{affinity, same_widget};
use crate::config::{BPS, Config, MAX_ENTITIES, MAX_REQUEST_BYTES, MAX_SURFACES};
use crate::error::{DeckError, DeckResult};
use crate::model::{
    Answer, Decision, Incoming, Layout, Outcome, Reason, Request, Surface, Verdict,
};

fn judge(surface: &Surface, incoming: &Incoming, config: &Config) -> Decision {
    let score = affinity(surface, incoming, config);
    let (verdict, reason) = if surface.holds && surface.fullscreen {
        (Verdict::Keep, Reason::HoldsMedia)
    } else if same_widget(surface, incoming) {
        (Verdict::Replace, Reason::SameWidget)
    } else if score >= config.pair_bps {
        (Verdict::Pair, Reason::SameContext)
    } else if surface.essential || surface.pinned {
        (Verdict::Park, Reason::Protected)
    } else if surface.idle_ms < config.engaged_ms {
        (Verdict::Park, Reason::Engaged)
    } else {
        (Verdict::Close, Reason::Unrelated)
    };
    let affinity_bps = if verdict == Verdict::Replace {
        BPS
    } else {
        score
    };
    Decision {
        key: surface.key.clone(),
        verdict,
        reason,
        affinity_bps,
    }
}

fn collect(decisions: &[Decision], wanted: impl Fn(Verdict) -> bool) -> Vec<String> {
    decisions
        .iter()
        .filter(|d| wanted(d.verdict))
        .map(|d| d.key.clone())
        .collect()
}

fn limit_split(surfaces: &[Surface], decisions: &mut [Decision], config: &Config) {
    let slots = config.max_split.saturating_sub(1);
    let mut kept: Vec<usize> = decisions
        .iter()
        .enumerate()
        .filter(|(i, d)| {
            matches!(d.verdict, Verdict::Pair | Verdict::Park)
                && !surfaces.get(*i).is_some_and(|s| s.stage)
        })
        .map(|(i, _)| i)
        .collect();
    if kept.len() <= slots {
        return;
    }
    kept.sort_by_key(|&i| {
        let protected = surfaces.get(i).is_some_and(|s| s.pinned || s.essential);
        let score = decisions.get(i).map_or(0, |d| d.affinity_bps);
        (protected, score)
    });
    let drop = kept.len().saturating_sub(slots);
    for &i in kept.iter().take(drop) {
        let protected = surfaces.get(i).is_some_and(|s| s.pinned || s.essential);
        if protected {
            continue;
        }
        if let Some(d) = decisions.get_mut(i) {
            d.verdict = Verdict::Close;
            d.reason = Reason::Unrelated;
        }
    }
}

pub fn decide(request: &Request, config: &Config) -> DeckResult<Outcome> {
    if request.surfaces.len() > MAX_SURFACES || request.incoming.arrivals.len() > MAX_SURFACES {
        return Err(DeckError::TooManySurfaces);
    }
    let too_many = request
        .surfaces
        .iter()
        .any(|s| s.entities.len() > MAX_ENTITIES)
        || request.incoming.entities.len() > MAX_ENTITIES
        || request
            .incoming
            .arrivals
            .iter()
            .any(|a| a.entities.len() > MAX_ENTITIES);
    if too_many {
        return Err(DeckError::InvalidRequest);
    }
    let mut decisions: Vec<Decision> = request
        .surfaces
        .iter()
        .map(|surface| judge(surface, &request.incoming, config))
        .collect();
    limit_split(&request.surfaces, &mut decisions, config);
    let close = collect(&decisions, |v| v == Verdict::Close);
    let keep = collect(&decisions, |v| v != Verdict::Close && v != Verdict::Replace);
    let holds_full = request
        .surfaces
        .iter()
        .zip(&decisions)
        .any(|(s, d)| s.fullscreen && d.verdict == Verdict::Keep);
    let release: Vec<String> = request
        .surfaces
        .iter()
        .zip(&decisions)
        .filter(|(s, d)| s.fullscreen && matches!(d.verdict, Verdict::Pair | Verdict::Park))
        .map(|(s, _)| s.key.clone())
        .collect();
    let retained = !keep.is_empty();
    let layout = if retained && request.incoming.visual {
        Layout::Split
    } else {
        Layout::Solo
    };
    let answer = if holds_full {
        Answer::Overlay
    } else if request.incoming.visual {
        Answer::Surface
    } else if retained {
        Answer::Overlay
    } else {
        Answer::Caption
    };
    Ok(Outcome {
        decisions,
        layout,
        answer,
        close,
        release,
        keep,
    })
}

pub fn decide_json(raw: &str, config_json: &str) -> DeckResult<String> {
    if raw.len() > MAX_REQUEST_BYTES {
        return Err(DeckError::InputTooLarge);
    }
    let config = Config::from_json(config_json)?;
    let request: Request = serde_json::from_str(raw).map_err(|_| DeckError::InvalidRequest)?;
    let outcome = decide(&request, &config)?;
    serde_json::to_string(&outcome).map_err(|_| DeckError::InvalidRequest)
}
