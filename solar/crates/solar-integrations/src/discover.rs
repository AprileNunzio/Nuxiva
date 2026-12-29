use solar_node::{CapabilityId, ProbeKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedProbe {
    pub kind: ProbeKind,
    pub capability: CapabilityId,
    pub needs_consent: bool,
}

#[must_use]
pub fn plan(capabilities: &[CapabilityId]) -> Vec<PlannedProbe> {
    let mut probes: Vec<PlannedProbe> = capabilities
        .iter()
        .filter_map(|cap| {
            let kind = match cap.family() {
                "sensor" | "camera" => ProbeKind::SensorSample,
                "audio" => ProbeKind::AudioNoiseFloor,
                "compute" => ProbeKind::CpuBench,
                "display" => ProbeKind::DisplayInfo,
                "actuator" => ProbeKind::ActuatorSelfTest,
                _ => return None,
            };
            Some(PlannedProbe {
                kind,
                capability: cap.clone(),
                needs_consent: kind.needs_consent(),
            })
        })
        .collect();
    probes.sort_by_key(|p| p.needs_consent);
    probes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JointLimits {
    pub max_speed_mm_s: u32,
    pub max_force_dn: u32,
}

#[must_use]
pub const fn conservative_limits(declared: JointLimits) -> JointLimits {
    JointLimits {
        max_speed_mm_s: declared.max_speed_mm_s / 2,
        max_force_dn: declared.max_force_dn / 2,
    }
}

#[must_use]
pub fn calibrate_gain(
    readings: &[(i32, u32)],
    target_noise_decidb: u32,
    min_gain: i32,
    max_gain: i32,
) -> Option<i32> {
    readings
        .iter()
        .filter(|(gain, _)| *gain >= min_gain && *gain <= max_gain)
        .min_by_key(|(_, noise)| noise.abs_diff(target_noise_decidb))
        .map(|(gain, _)| *gain)
}
