#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TruthValue {
    True,
    False,
    Unknown,
    Conflict,
}

impl TruthValue {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::True => "true",
            Self::False => "false",
            Self::Unknown => "unknown",
            Self::Conflict => "conflict",
        }
    }

    #[must_use]
    pub fn from_str_code(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Self::True,
            "false" | "-1" | "no" => Self::False,
            "conflict" | "both" => Self::Conflict,
            _ => Self::Unknown,
        }
    }

    #[must_use]
    pub const fn combine_evidence(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, x) | (x, Self::Unknown) => x,
            (Self::True, Self::True) => Self::True,
            (Self::False, Self::False) => Self::False,
            (Self::Conflict, _)
            | (_, Self::Conflict)
            | (Self::True, Self::False)
            | (Self::False, Self::True) => Self::Conflict,
        }
    }

    #[must_use]
    pub const fn logical_and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::True, x) | (x, Self::True) => x,
            (Self::Conflict, _) | (_, Self::Conflict) => Self::Conflict,
            (Self::Unknown, Self::Unknown) => Self::Unknown,
        }
    }

    #[must_use]
    pub const fn logical_or(self, other: Self) -> Self {
        match (self, other) {
            (Self::True, _) | (_, Self::True) => Self::True,
            (Self::False, x) | (x, Self::False) => x,
            (Self::Conflict, _) | (_, Self::Conflict) => Self::Conflict,
            (Self::Unknown, Self::Unknown) => Self::Unknown,
        }
    }

    #[must_use]
    pub const fn logical_not(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Unknown => Self::Unknown,
            Self::Conflict => Self::Conflict,
        }
    }

    #[must_use]
    pub const fn is_resolved(self) -> bool {
        matches!(self, Self::True | Self::False)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hypothesis {
    pub label: String,
    pub probability: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BeliefState {
    pub hypotheses: Vec<Hypothesis>,
}

impl BeliefState {
    #[must_use]
    pub fn from_pairs(pairs: Vec<(String, f32)>) -> Self {
        let mut clean: Vec<Hypothesis> = pairs
            .into_iter()
            .filter(|(k, v)| !k.trim().is_empty() && v.is_finite() && *v > 0.0)
            .map(|(label, probability)| Hypothesis { label, probability })
            .collect();
        let sum: f32 = clean.iter().map(|h| h.probability).sum();
        if sum > 1e-6 {
            for h in &mut clean {
                h.probability = (h.probability / sum).clamp(0.0, 1.0);
            }
        }
        clean.sort_by(|a, b| b.probability.total_cmp(&a.probability));
        clean.truncate(4);
        Self { hypotheses: clean }
    }

    #[must_use]
    pub fn collapsed(&self, threshold: f32) -> Option<&Hypothesis> {
        let top = self.hypotheses.first()?;
        if top.probability >= threshold {
            Some(top)
        } else {
            None
        }
    }

    #[must_use]
    pub fn entropy(&self) -> f32 {
        let mut h = 0.0_f32;
        for item in &self.hypotheses {
            if item.probability > 1e-6 {
                h -= item.probability * item.probability.log2();
            }
        }
        h.max(0.0)
    }

    #[must_use]
    pub fn truth_for(&self, target: &str, hi: f32, lo: f32) -> TruthValue {
        let Some(top) = self.hypotheses.first() else {
            return TruthValue::Unknown;
        };
        let second_prob = self.hypotheses.get(1).map_or(0.0, |h| h.probability);
        if top.probability >= 0.42 && second_prob >= 0.38 && (top.probability - second_prob) <= 0.12
        {
            return TruthValue::Conflict;
        }
        if let Some(found) = self.hypotheses.iter().find(|h| h.label == target) {
            if found.probability >= hi {
                return TruthValue::True;
            }
            if found.probability <= lo {
                return TruthValue::False;
            }
            return TruthValue::Unknown;
        }
        if top.probability >= hi {
            TruthValue::False
        } else {
            TruthValue::Unknown
        }
    }
}
