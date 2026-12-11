use harness_core::{HarnessError, HarnessResult, Lesson, Provenance};
use reason_learn::{
    GitStore, MAX_PROPOSALS, Manifest, Outcome, Proposal, Store, apply, apply_committed, scan,
};

const MAX_DOMAIN_PART: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    pub manifest: Manifest,
    pub skipped: usize,
}

fn domain_part(domain: &str) -> String {
    let trimmed: String = domain
        .trim_start_matches('.')
        .chars()
        .take(MAX_DOMAIN_PART)
        .collect();
    if trimmed.is_empty() {
        "general".to_owned()
    } else {
        trimmed
    }
}

fn fingerprint(lesson: &Lesson) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(lesson.domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(lesson.text.as_bytes());
    hasher.finalize().to_hex().chars().take(12).collect()
}

fn proposal(lesson: &Lesson) -> Proposal {
    let slug = format!("{}-{}", domain_part(&lesson.domain), fingerprint(lesson));
    let (root, provenance, sources) = match lesson.provenance {
        Provenance::SelfClaimed => ("memory", reason_learn::Provenance::SelfClaimed, Vec::new()),
        Provenance::Verified => (
            "skills",
            reason_learn::Provenance::Verified,
            vec![format!("harness:{}", lesson.fingerprint)],
        ),
        Provenance::Human => (
            "skills",
            reason_learn::Provenance::Human,
            vec![format!("harness:{}", lesson.fingerprint)],
        ),
    };
    Proposal {
        path: format!("{root}/harness/{slug}.md"),
        content: format!(
            "# Lesson for {}\n\n{}\n\nMeasured gain: {}\n",
            lesson.domain, lesson.text, lesson.gain
        ),
        provenance,
        sources,
    }
}

pub fn build_manifest(lessons: &[Lesson]) -> HarnessResult<Built> {
    let mut proposals: Vec<Proposal> = Vec::new();
    let mut skipped = 0usize;
    for lesson in lessons {
        let candidate = proposal(lesson);
        let acceptable = candidate.validate().is_ok()
            && scan(&candidate.content).is_ok()
            && !proposals.iter().any(|p| p.path == candidate.path);
        if acceptable && proposals.len() < MAX_PROPOSALS {
            proposals.push(candidate);
        } else {
            skipped = skipped.saturating_add(1);
        }
    }
    if proposals.is_empty() {
        return Err(HarnessError::EmptyContent);
    }
    Ok(Built {
        manifest: Manifest { proposals },
        skipped,
    })
}

pub fn commit<S: Store>(store: &mut S, lessons: &[Lesson]) -> HarnessResult<(Outcome, usize)> {
    let built = build_manifest(lessons)?;
    let outcome = apply(store, &built.manifest).map_err(|e| HarnessError::Store(e.to_string()))?;
    Ok((outcome, built.skipped))
}

pub fn commit_versioned(
    store: &mut GitStore,
    lessons: &[Lesson],
) -> HarnessResult<(Outcome, usize)> {
    let built = build_manifest(lessons)?;
    let outcome =
        apply_committed(store, &built.manifest).map_err(|e| HarnessError::Store(e.to_string()))?;
    Ok((outcome, built.skipped))
}
