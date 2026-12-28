use crate::*;

fn cfg() -> GateConfig {
    GateConfig {
        width: 16,
        height: 9,
        min_permille: 20,
        confirm_frames: 2,
    }
}

fn flat(v: u8) -> Vec<u8> {
    vec![v; 144]
}

fn with_block(v: u8, hi: u8) -> Vec<u8> {
    let mut f = flat(v);
    for c in f.iter_mut().take(12) {
        *c = hi;
    }
    f
}

#[test]
fn quiet_scene_stays_quiet() {
    let mut g = Gate::new(cfg(), None).unwrap_or_else(|_| unreachable!());
    for _ in 0..20 {
        assert_eq!(g.observe(&flat(100)), Ok(Verdict::Quiet));
    }
}

#[test]
fn motion_needs_confirmation() {
    let mut g = Gate::new(cfg(), None).unwrap_or_else(|_| unreachable!());
    let _ = g.observe(&flat(100));
    assert_eq!(g.observe(&with_block(100, 200)), Ok(Verdict::Quiet));
    assert!(matches!(
        g.observe(&with_block(100, 200)),
        Ok(Verdict::Motion { .. })
    ));
}

#[test]
fn global_light_change_is_suppressed_and_rebased() {
    let mut g = Gate::new(cfg(), None).unwrap_or_else(|_| unreachable!());
    let _ = g.observe(&flat(60));
    assert_eq!(g.observe(&flat(200)), Ok(Verdict::LightChange));
    assert_eq!(g.observe(&flat(200)), Ok(Verdict::Quiet));
}

#[test]
fn roi_excludes_masked_cells() {
    let mut roi = vec![true; 144];
    for c in roi.iter_mut().take(12) {
        *c = false;
    }
    let mut g = Gate::new(cfg(), Some(roi)).unwrap_or_else(|_| unreachable!());
    let _ = g.observe(&flat(100));
    for _ in 0..4 {
        assert_eq!(g.observe(&with_block(100, 250)), Ok(Verdict::Quiet));
    }
}

#[test]
fn invalid_input_rejected() {
    assert!(Gate::new(GateConfig { width: 0, ..cfg() }, None).is_err());
    assert!(Gate::new(cfg(), Some(vec![true; 3])).is_err());
    assert!(Gate::new(cfg(), Some(vec![false; 144])).is_err());
    let mut g = Gate::new(cfg(), None).unwrap_or_else(|_| unreachable!());
    assert_eq!(g.observe(&[1, 2]), Err(GateError::Frame));
}

#[test]
fn noise_raises_threshold() {
    let mut g = Gate::new(cfg(), None).unwrap_or_else(|_| unreachable!());
    let _ = g.observe(&flat(100));
    for i in 0..30u8 {
        let _ = g.observe(&flat(100u8.saturating_add(i % 5)));
    }
    assert!(g.noise() > 0);
}

#[test]
fn reports_bounding_box_of_change() {
    let mut g = Gate::new(cfg(), None).unwrap_or_else(|_| unreachable!());
    let _ = g.observe(&flat(100));
    let _ = g.observe(&with_block(100, 220));
    let b = g.bbox().unwrap_or_default();
    assert_eq!(b[0], 0);
    assert_eq!(b[1], 0);
    assert_eq!((b[2], b[3]), (750, 111));
}
