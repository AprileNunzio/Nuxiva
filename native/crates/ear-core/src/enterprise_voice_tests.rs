use std::f32::consts::PI;

use crate::enterprise_voice::{
    AttributionFusionInput, CrdtIdiolectRow, MicTelemetry, fuse_attribution, merge_crdt_rows,
    score_enrollment_step,
};

#[allow(clippy::cast_precision_loss)]
fn tone(len: usize, amp: f32) -> Vec<f32> {
    (0..len)
        .map(|i| amp * (2.0 * PI * 380.0 * i as f32 / 16_000.0).sin())
        .collect()
}

#[test]
fn dual_model_ensemble_with_visual_verifies_and_blocks_media() {
    let ok = fuse_attribution(&AttributionFusionInput {
        primary_score: 0.78,
        secondary_score: Some(0.81),
        prosody_match: 0.9,
        doa_match: Some(0.85),
        visual_present: Some(true),
        is_media: false,
    });
    assert_eq!(ok.tier, "verified");
    assert!(ok.dual_agreed);

    let tv = fuse_attribution(&AttributionFusionInput {
        primary_score: 0.65,
        secondary_score: Some(0.60),
        prosody_match: 0.5,
        doa_match: None,
        visual_present: Some(false),
        is_media: true,
    });
    assert_eq!(tv.tier, "media");
}

#[test]
fn enrollment_scorer_passes_clean_match_and_rejects_clipping() {
    let clean = tone(8000, 0.15);
    let pass = score_enrollment_step("accendi la luce", "accendi la luce", &clean, 0.004);
    assert!(pass.passed);
    assert_eq!(pass.reason, "ok");

    let clipped = vec![0.999_f32; 8000];
    let fail = score_enrollment_step("luce", "luce", &clipped, 0.004);
    assert!(!fail.passed);
    assert_eq!(fail.reason, "clipping");
}

#[test]
fn crdt_merge_syncs_household_and_excludes_guests() {
    let local = vec![
        CrdtIdiolectRow {
            slug: "nonno".into(),
            spoken: "appiccia".into(),
            canonical: "accendi".into(),
            confirmations: 2,
            rejections: 0,
            approved: false,
            updated_at: 100.0,
        },
        CrdtIdiolectRow {
            slug: "guest-1".into(),
            spoken: "stuta".into(),
            canonical: "spegni".into(),
            confirmations: 3,
            rejections: 0,
            approved: true,
            updated_at: 100.0,
        },
    ];
    let remote = vec![CrdtIdiolectRow {
        slug: "nonno".into(),
        spoken: "apicia".into(),
        canonical: "accendi".into(),
        confirmations: 5,
        rejections: 0,
        approved: true,
        updated_at: 200.0,
    }];
    let merged = merge_crdt_rows(&local, &remote);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged.first().map(|r| r.confirmations), Some(5));
    assert_eq!(merged.first().map(|r| r.approved), Some(true));
}

#[test]
fn mic_telemetry_raises_drift_alert_on_snr_drop() {
    let mut tel = MicTelemetry::new();
    for _ in 0..8 {
        assert!(!tel.observe("salotto", 24.0, Some(0.95), false));
    }
    let mut alerted = false;
    for _ in 0..12 {
        if tel.observe("salotto", 10.0, Some(0.75), true) {
            alerted = true;
        }
    }
    assert!(alerted);
}
