use solar_node::NodeId;

use super::*;

fn id(n: u8) -> NodeId {
    NodeId::from_public_key(&[n; 32])
}

fn score(n: u8, snr: u32, at: u64) -> WakeScore {
    WakeScore {
        node: id(n),
        snr_decidb: snr,
        energy_decidb: snr,
        at_ms: at,
    }
}

#[test]
fn clear_winner_is_selected() {
    let mut arbiter = Arbiter::new(ArbiterConfig::standard(), 5_000);
    let out = arbiter.decide(&[score(1, 300, 0), score(2, 150, 5), score(3, 90, 8)], 10);
    assert_eq!(out, Outcome::Winner(id(1)));
}

#[test]
fn late_and_weak_scores_are_ignored() {
    let mut arbiter = Arbiter::new(ArbiterConfig::standard(), 5_000);
    let out = arbiter.decide(&[score(1, 200, 0), score(2, 400, 1_000)], 10);
    assert_eq!(out, Outcome::Winner(id(1)));
    assert_eq!(arbiter.decide(&[score(1, 10, 0)], 20), Outcome::Nobody);
    assert_eq!(arbiter.decide(&[], 30), Outcome::Nobody);
}

#[test]
fn hysteresis_prevents_bouncing_between_close_nodes() {
    let mut arbiter = Arbiter::new(ArbiterConfig::standard(), 5_000);
    assert_eq!(
        arbiter
            .decide(&[score(1, 200, 0), score(2, 150, 0)], 0)
            .winner(),
        Some(id(1))
    );
    let out = arbiter.decide(&[score(1, 200, 100), score(2, 215, 100)], 100);
    assert_eq!(out.winner(), Some(id(1)));
    let far = arbiter.decide(&[score(1, 100, 200), score(2, 400, 200)], 200);
    assert_eq!(far.winner(), Some(id(2)));
}

#[test]
fn ties_are_flagged_and_deterministic() {
    let mut arbiter = Arbiter::new(ArbiterConfig::standard(), 5_000);
    let out = arbiter.decide(&[score(2, 200, 0), score(1, 200, 0)], 0);
    match out {
        Outcome::Tie { chosen, others } => {
            assert_eq!(others.len(), 1);
            assert_ne!(chosen, others[0]);
        }
        other => panic!("atteso pareggio: {other:?}"),
    }
}

#[test]
fn three_rooms_pick_the_nearest_node_in_at_least_95_percent() {
    let mut seed = 0x1234_5678_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        u32::try_from((seed >> 33) % 40).unwrap_or(0)
    };
    let mut correct = 0u32;
    let trials = 1_000u32;
    for trial in 0..trials {
        let speaker_room = u8::try_from(trial % 3).expect("stanza");
        let mut arbiter = Arbiter::new(ArbiterConfig::standard(), 5_000);
        let scores: Vec<WakeScore> = (0..3u8)
            .map(|room| {
                let base = if room == speaker_room { 320 } else { 170 };
                score(room + 1, base + next(), 0)
            })
            .collect();
        if arbiter.decide(&scores, 0).winner() == Some(id(speaker_room + 1)) {
            correct += 1;
        }
    }
    assert!(correct * 100 >= trials * 95, "corretti {correct}/{trials}");
}

#[test]
fn no_audio_flows_before_wake_or_when_muted() {
    let mut gate = AudioGate::new(id(1));
    assert!(gate.push_frame().is_err());
    assert!(!gate.indicator());
    assert!(gate.open(id(2)).is_err());
    gate.open(id(1)).expect("apertura");
    assert!(gate.indicator());
    assert_eq!(gate.push_frame().expect("frame"), 1);
    gate.set_muted(true);
    assert!(gate.push_frame().is_err());
    assert!(gate.open(id(1)).is_err());
    gate.set_muted(false);
    assert_eq!(gate.state(), GateState::Idle);
    gate.open(id(1)).expect("apertura");
    gate.close();
    assert!(gate.push_frame().is_err());
}

fn frames(range: std::ops::Range<u64>, step: u64) -> Vec<Frame> {
    range
        .map(|i| Frame {
            t_ms: i * step,
            seq: i,
        })
        .collect()
}

#[test]
fn handoff_keeps_the_stream_continuous() {
    let old = frames(0..30, 20);
    let mut roll = PreRoll::new(10);
    for frame in frames(20..40, 20) {
        roll.push(frame);
    }
    let merged = merge(&old, &roll.snapshot()).expect("fusione");
    assert!(merged.windows(2).all(|p| p[1].t_ms > p[0].t_ms));
    assert_eq!(merged.last().map(|f| f.seq), Some(39));
    let gappy = frames(30..40, 20)
        .into_iter()
        .map(|f| Frame {
            t_ms: f.t_ms + 100,
            ..f
        })
        .collect::<Vec<_>>();
    assert!(merge(&old, &gappy).is_err());
    assert_eq!(merge(&old, &[]).expect("vuoto").len(), old.len());
}

#[test]
fn output_follows_person_and_privacy() {
    let speakers = vec![
        Speaker {
            node: id(1),
            zone: "cucina".to_owned(),
            private: false,
        },
        Speaker {
            node: id(2),
            zone: "camera".to_owned(),
            private: false,
        },
        Speaker {
            node: id(3),
            zone: "cuffie".to_owned(),
            private: true,
        },
    ];
    assert_eq!(
        choose_output(&speakers, id(1), Some("camera"), false).map(|s| s.node),
        Some(id(2))
    );
    assert_eq!(
        choose_output(&speakers, id(1), None, false).map(|s| s.node),
        Some(id(1))
    );
    assert_eq!(
        choose_output(&speakers, id(1), Some("camera"), true).map(|s| s.node),
        Some(id(3))
    );
    assert!(choose_output(&[], id(1), None, false).is_none());
}

#[test]
fn ducking_and_do_not_disturb() {
    let levels = duck_levels(&[Priority::Music, Priority::Response, Priority::Alarm]);
    assert_eq!(
        levels,
        vec![
            (Priority::Music, 0),
            (Priority::Response, 0),
            (Priority::Alarm, 100)
        ]
    );
    let response = duck_levels(&[Priority::Music, Priority::Response]);
    assert_eq!(
        response,
        vec![(Priority::Music, 30), (Priority::Response, 100)]
    );
    let dnd = DoNotDisturb {
        from_hour: 22,
        to_hour: 7,
    };
    assert!(!dnd.allows(23, Priority::Response));
    assert!(!dnd.allows(3, Priority::Music));
    assert!(dnd.allows(23, Priority::Alarm));
    assert!(dnd.allows(12, Priority::Music));
}
