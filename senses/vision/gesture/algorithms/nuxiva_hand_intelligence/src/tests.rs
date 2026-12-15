use nuxiva_gesture_core::{Hand, Handedness, LANDMARKS, Point};

use crate::algo_router::{AlgorithmFeedback, HandAlgoRouter, HandTaskContext};
use crate::fingers::{Finger, analyze_hand};
use crate::movement_learner::MovementLearner;

fn make_hand(handedness: Handedness, extended: [bool; 5], pinch: bool, offset_x: f32) -> Hand {
    let mut pts = [Point::new(0.5 + offset_x, 0.8); LANDMARKS];
    // Wrist at (0.5 + dx, 0.8)
    let set = |pts: &mut [Point; LANDMARKS], idx: usize, x: f32, y: f32| {
        if let Some(p) = pts.get_mut(idx) {
            *p = Point::new(x + offset_x, y);
        }
    };

    // Thumb (1..=4)
    let thumb_ext = extended[0];
    set(&mut pts, 1, 0.44, 0.74);
    set(&mut pts, 2, 0.39, 0.68);
    if thumb_ext {
        set(&mut pts, 3, 0.34, 0.62);
        set(&mut pts, 4, 0.29, 0.56);
    } else {
        set(&mut pts, 3, 0.44, 0.70);
        set(&mut pts, 4, 0.48, 0.74);
    }

    // Index, Middle, Ring, Pinky
    let bases = [(5, 0.44), (9, 0.50), (13, 0.56), (17, 0.62)];
    for (f_idx, (base_j, bx)) in bases.iter().enumerate() {
        let is_ext = extended
            .get(f_idx.saturating_add(1))
            .copied()
            .unwrap_or(false);
        set(&mut pts, *base_j, *bx, 0.62);
        if is_ext {
            set(&mut pts, base_j.saturating_add(1), *bx, 0.52);
            set(&mut pts, base_j.saturating_add(2), *bx, 0.44);
            set(&mut pts, base_j.saturating_add(3), *bx, 0.36);
        } else {
            set(&mut pts, base_j.saturating_add(1), *bx, 0.60);
            set(&mut pts, base_j.saturating_add(2), *bx, 0.68);
            set(&mut pts, base_j.saturating_add(3), *bx, 0.75);
        }
    }

    if pinch {
        // Bring thumb tip and index tip together
        set(&mut pts, 4, 0.42, 0.50);
        set(&mut pts, 8, 0.43, 0.50);
    }

    Hand::new(&pts, handedness, 0.98).unwrap_or_else(|_| {
        let fallback = [Point::new(0.5, 0.5); LANDMARKS];
        Hand::new(&fallback, handedness, 0.0)
            .ok()
            .into_iter()
            .next()
            .unwrap_or_else(|| unreachable!())
    })
}

#[test]
fn analyzes_individual_fingers_for_open_palm_fist_and_pinch() {
    let open = make_hand(
        Handedness::Right,
        [true, true, true, true, true],
        false,
        0.0,
    );
    let kin_open = analyze_hand(&open);
    assert!(kin_open.is_open_palm);
    assert_eq!(kin_open.extended_count, 5);
    assert!(kin_open.finger(Finger::Index).extended);

    let fist = make_hand(
        Handedness::Left,
        [false, false, false, false, false],
        false,
        0.0,
    );
    let kin_fist = analyze_hand(&fist);
    assert!(kin_fist.is_fist);
    assert_eq!(kin_fist.extended_count, 0);

    let pinch = make_hand(
        Handedness::Right,
        [true, true, false, false, false],
        true,
        0.0,
    );
    let kin_pinch = analyze_hand(&pinch);
    assert!(kin_pinch.is_pinching);
    assert!(kin_pinch.finger(Finger::Index).pinch_distance < 0.38);
}

#[test]
fn learns_movements_recognizes_with_dtw_and_self_improves_online() {
    let mut learner = MovementLearner::new();

    // Movement A: open palm closing into fist (grasp)
    let grasp_demo = vec![
        make_hand(
            Handedness::Right,
            [true, true, true, true, true],
            false,
            0.0,
        ),
        make_hand(
            Handedness::Right,
            [true, true, true, false, false],
            false,
            0.0,
        ),
        make_hand(
            Handedness::Right,
            [false, false, false, false, false],
            false,
            0.0,
        ),
    ];
    // Movement B: fist opening into pointing index
    let point_demo = vec![
        make_hand(
            Handedness::Right,
            [false, false, false, false, false],
            false,
            0.0,
        ),
        make_hand(
            Handedness::Right,
            [false, true, false, false, false],
            false,
            0.0,
        ),
        make_hand(
            Handedness::Right,
            [false, true, false, false, false],
            false,
            0.0,
        ),
    ];

    assert!(
        learner
            .learn_demonstration("grasp", "Afferrare", &grasp_demo)
            .is_some()
    );
    assert!(
        learner
            .learn_demonstration("point", "Indicare", &point_demo)
            .is_some()
    );

    // Execute grasp shifted horizontally and at a different speed (4 frames instead of 3)
    let shifted_grasp = vec![
        make_hand(
            Handedness::Right,
            [true, true, true, true, true],
            false,
            0.15,
        ),
        make_hand(
            Handedness::Right,
            [true, true, true, true, true],
            false,
            0.15,
        ),
        make_hand(
            Handedness::Right,
            [true, true, true, false, false],
            false,
            0.15,
        ),
        make_hand(
            Handedness::Right,
            [false, false, false, false, false],
            false,
            0.15,
        ),
    ];

    let matched = learner.recognize(&shifted_grasp);
    assert!(matched.is_some());
    if let Some(m) = matched {
        assert_eq!(m.movement_id, "grasp");
        assert!(m.confidence > 0.7);
    }

    // Online self-improvement: confirm & export
    assert!(learner.record_feedback("grasp", &shifted_grasp, true));
    let before_thresh = learner
        .prototypes()
        .get("point")
        .map_or(0.0, |p| p.max_distance);
    assert!(learner.record_feedback("point", &shifted_grasp, false));
    let after_thresh = learner
        .prototypes()
        .get("point")
        .map_or(0.0, |p| p.max_distance);
    assert!(after_thresh < before_thresh);

    let exported = learner.export_demonstration("grasp");
    assert!(exported.is_some());
}

#[test]
fn router_learns_best_algorithm_per_hand_and_honors_user_pins() {
    let mut router = HandAlgoRouter::new("nuxiva_gesture_core");
    router.register_candidate(HandTaskContext::PrecisionPinch, "nuxiva_gesture_core");
    router.register_candidate(HandTaskContext::PrecisionPinch, "algoritmo_mani_mario");
    router.register_candidate(HandTaskContext::PrecisionPinch, "algoritmo_mani_luca");

    // Mario's algorithm gets repeated successes with low latency; default gets corrections
    for _ in 0..8 {
        router.record_feedback(&AlgorithmFeedback {
            context: HandTaskContext::PrecisionPinch,
            algorithm_id: "algoritmo_mani_mario".to_owned(),
            success: true,
            latency_ms: 4.0,
        });
    }
    for _ in 0..3 {
        router.record_feedback(&AlgorithmFeedback {
            context: HandTaskContext::PrecisionPinch,
            algorithm_id: "nuxiva_gesture_core".to_owned(),
            success: false,
            latency_ms: 12.0,
        });
    }

    let pinch = make_hand(
        Handedness::Right,
        [true, true, false, false, false],
        true,
        0.0,
    );
    let kin = analyze_hand(&pinch);
    let decision = router.route(&kin, 1);
    assert_eq!(decision.context, HandTaskContext::PrecisionPinch);
    assert_eq!(decision.algorithm_id, "algoritmo_mani_mario");
    assert!(!decision.pinned_by_user);

    // User explicitly pins Luca's algorithm for the Right hand on port 8080
    router.pin_algorithm(
        Handedness::Right,
        HandTaskContext::PrecisionPinch,
        "algoritmo_mani_luca",
    );
    let pinned = router.route(&kin, 1);
    assert_eq!(pinned.algorithm_id, "algoritmo_mani_luca");
    assert!(pinned.pinned_by_user);
}
