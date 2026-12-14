use std::f32::consts::PI;

use crate::isolator_dsp::{
    IsolatorConfig, IsolatorFrontend, ProbeMode, WB_BINS, WB_HOP, WB_N_FFT, WB_PAD_LEFT,
    energy_drop_guard, exact_ola_inv_env_640, rms_f32, snr_probe_mode,
};

#[allow(clippy::cast_precision_loss)]
fn sine_wave(len: usize, freq_hz: f32, amp: f32) -> Vec<f32> {
    (0..len)
        .map(|i| amp * (2.0 * PI * freq_hz * i as f32 / 16_000.0).sin())
        .collect()
}

#[test]
fn ola_envelope_is_finite_and_positive() {
    let inv = exact_ola_inv_env_640();
    assert_eq!(inv.len(), WB_HOP);
    assert!(inv.iter().all(|v| v.is_finite() && *v > 0.0));
}

#[test]
fn zero_delta_identity_preserves_delayed_signal() {
    let cfg = IsolatorConfig {
        suppression_level: 100.0,
        attenuation_limit_db: None,
        input_gain_guard: false,
        lookahead_frames: 2,
    };
    let mut frontend = IsolatorFrontend::new(cfg);
    let delay = frontend.algorithmic_delay_samples();
    assert_eq!(delay, WB_PAD_LEFT + 2 * WB_HOP);

    let signal = sine_wave(3200, 440.0, 0.35);
    let zero_delta = vec![0.0_f32; WB_BINS * 2];
    let mut output = Vec::with_capacity(signal.len());
    for chunk in signal.chunks_exact(WB_HOP) {
        let frame = frontend.analyze_hop(chunk);
        let out = frontend.synthesize_hop(&zero_delta, frame.emit);
        output.extend_from_slice(&out);
    }

    let check_start = delay + WB_N_FFT;
    let check_end = signal.len();
    let max_err = (check_start..check_end)
        .map(|i| {
            let expected = signal.get(i.saturating_sub(delay)).copied().unwrap_or(0.0);
            let actual = output.get(i).copied().unwrap_or(0.0);
            (expected - actual).abs()
        })
        .fold(0.0_f32, f32::max);
    assert!(max_err < 1e-5, "max_err={max_err}");
}

#[test]
fn input_gain_guard_preserves_quiet_far_field_amplitude_on_identity() {
    let cfg = IsolatorConfig {
        suppression_level: 100.0,
        attenuation_limit_db: Some(18.0),
        input_gain_guard: true,
        lookahead_frames: 2,
    };
    let mut frontend = IsolatorFrontend::new(cfg);
    let delay = frontend.algorithmic_delay_samples();
    let quiet = sine_wave(4800, 320.0, 0.008);
    let zero_delta = vec![0.0_f32; WB_BINS * 2];
    let mut output = Vec::with_capacity(quiet.len());
    for chunk in quiet.chunks_exact(WB_HOP) {
        let frame = frontend.analyze_hop(chunk);
        let out = frontend.synthesize_hop(&zero_delta, frame.emit);
        output.extend_from_slice(&out);
    }

    let check_start = delay + WB_N_FFT;
    let max_err = (check_start..quiet.len())
        .map(|i| {
            let expected = quiet.get(i.saturating_sub(delay)).copied().unwrap_or(0.0);
            let actual = output.get(i).copied().unwrap_or(0.0);
            (expected - actual).abs()
        })
        .fold(0.0_f32, f32::max);
    assert!(max_err < 1e-4, "max_err={max_err}");
}

#[test]
fn attenuation_limit_caps_wet_mix() {
    let cfg = IsolatorConfig {
        suppression_level: 100.0,
        attenuation_limit_db: Some(12.0),
        input_gain_guard: true,
        lookahead_frames: 2,
    }
    .sanitized();
    assert!(cfg.wet_mix() > 0.7 && cfg.wet_mix() < 0.76);
}

#[test]
fn energy_drop_guard_rescues_over_suppressed_far_field_speech() {
    let fallback = sine_wave(1600, 500.0, 0.05);
    let over_suppressed = sine_wave(1600, 500.0, 0.001);
    let (rescued, triggered) = energy_drop_guard(&over_suppressed, &fallback, 0.2);
    assert!(triggered);
    assert!(rms_f32(&rescued) > rms_f32(&over_suppressed) * 5.0);
}

#[test]
fn energy_drop_guard_passes_through_healthy_isolation() {
    let fallback = sine_wave(1600, 500.0, 0.05);
    let healthy = sine_wave(1600, 500.0, 0.04);
    let (out, triggered) = energy_drop_guard(&healthy, &fallback, 0.2);
    assert!(!triggered);
    assert_eq!(out.len(), healthy.len());
}

#[test]
fn snr_probe_mode_selects_expected_tiers() {
    let loud = sine_wave(1600, 400.0, 0.2);
    let (mode_dry, snr_high) = snr_probe_mode(&loud, 0.005);
    assert_eq!(mode_dry, ProbeMode::Dry);
    assert!(snr_high > 18.0);

    let mid = sine_wave(1600, 400.0, 0.04);
    let (mode_hybrid, _) = snr_probe_mode(&mid, 0.008);
    assert_eq!(mode_hybrid, ProbeMode::Hybrid);

    let noisy = sine_wave(1600, 400.0, 0.015);
    let (mode_iso, _) = snr_probe_mode(&noisy, 0.01);
    assert_eq!(mode_iso, ProbeMode::Isolated);
}

#[test]
fn sanitizes_non_finite_samples_without_panicking() {
    let mut frontend = IsolatorFrontend::new(IsolatorConfig::default());
    let bad = vec![f32::NAN; WB_HOP];
    let frame = frontend.analyze_hop(&bad);
    assert!(frame.x_in_ri.iter().all(|v| v.is_finite()));
    let bad_delta = vec![f32::INFINITY; WB_BINS * 2];
    let out = frontend.synthesize_hop(&bad_delta, true);
    assert!(out.iter().all(|v| v.is_finite()));
}
