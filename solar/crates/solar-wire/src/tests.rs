use super::*;

fn frame(class: Class, id: u64, size: usize) -> Frame {
    Frame {
        class,
        id,
        payload: vec![7; size],
    }
}

#[test]
fn frames_roundtrip_even_when_split_byte_by_byte() {
    let wire: Vec<u8> = [frame(Class::Voice, 1, 300), frame(Class::Alarm, 2, 0)]
        .iter()
        .flat_map(|f| f.encode().expect("codifica"))
        .collect();
    let mut decoder = Decoder::new();
    let mut out = Vec::new();
    for byte in &wire {
        out.extend(
            decoder
                .feed(std::slice::from_ref(byte))
                .expect("decodifica"),
        );
    }
    assert_eq!(out.len(), 2);
    assert_eq!(out[0], frame(Class::Voice, 1, 300));
    assert_eq!(out[1].class, Class::Alarm);
}

#[test]
fn hostile_input_is_rejected_and_decoder_recovers() {
    let mut decoder = Decoder::new();
    assert!(decoder.feed(&[0u8; 32]).is_err());
    let mut oversize = frame(Class::Bulk, 1, 10).encode().expect("codifica");
    oversize[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(decoder.feed(&oversize).is_err());
    let mut corrupt = frame(Class::Bulk, 1, 10).encode().expect("codifica");
    corrupt[20] ^= 0xff;
    assert!(decoder.feed(&corrupt).is_err());
    let mut bad_class = frame(Class::Bulk, 1, 1).encode().expect("codifica");
    bad_class[3] = 9;
    assert!(decoder.feed(&bad_class).is_err());
    assert_eq!(
        decoder
            .feed(&frame(Class::Control, 5, 4).encode().expect("codifica"))
            .expect("ok")
            .len(),
        1
    );
    assert!(frame(Class::Bulk, 1, MAX_PAYLOAD + 1).encode().is_err());
    assert!(decoder.feed(&vec![1u8; MAX_PAYLOAD * 2 + 1]).is_err());
}

#[test]
fn queue_serves_alarms_first_and_bounds_lanes() {
    let mut queue = SendQueue::new();
    queue.push(frame(Class::Bulk, 1, 1)).expect("push");
    queue.push(frame(Class::Control, 2, 1)).expect("push");
    queue.push(frame(Class::Alarm, 3, 1)).expect("push");
    queue.push(frame(Class::Voice, 4, 1)).expect("push");
    queue.push(frame(Class::Alarm, 5, 1)).expect("push");
    let order: Vec<u64> = std::iter::from_fn(|| queue.pop()).map(|f| f.id).collect();
    assert_eq!(order, vec![3, 5, 4, 2, 1]);
    assert!(queue.is_empty());
    for i in 0..256 {
        queue.push(frame(Class::Bulk, i, 1)).expect("push");
    }
    assert!(queue.push(frame(Class::Bulk, 999, 1)).is_err());
    for i in 0..300 {
        queue.push(frame(Class::Alarm, i, 1)).expect("allarme");
    }
    assert_eq!(queue.len(), 256 + 256);
}

#[test]
fn delivery_retries_with_backoff_then_gives_up() {
    let mut out = Outbound::new(Backoff {
        base_ms: 100,
        cap_ms: 1_000,
        max_attempts: 4,
    });
    out.track(1, 0, 0).expect("track");
    assert!(out.due(50, 0).0.is_empty());
    assert_eq!(out.due(100, 0).0, vec![1]);
    assert!(out.due(250, 0).0.is_empty());
    assert_eq!(out.due(300, 0).0, vec![1]);
    assert_eq!(out.due(700, 0).0, vec![1]);
    let (resend, failed) = out.due(2_000, 0);
    assert!(resend.is_empty());
    assert_eq!(failed, vec![1]);
    assert_eq!(out.in_flight(), 0);
}

#[test]
fn ack_stops_retries_and_dedup_makes_delivery_idempotent() {
    let mut out = Outbound::new(Backoff {
        base_ms: 100,
        cap_ms: 1_000,
        max_attempts: 4,
    });
    out.track(7, 0, 0).expect("track");
    assert!(out.ack(7));
    assert!(!out.ack(7));
    assert!(out.due(10_000, 0).0.is_empty());
    let mut dedup = Dedup::new();
    assert!(dedup.first_time(1));
    assert!(!dedup.first_time(1));
    for id in 10..5_000 {
        dedup.first_time(id);
    }
    assert!(dedup.first_time(1));
}

#[test]
fn jitter_spreads_retries() {
    let mut a = Outbound::new(Backoff {
        base_ms: 1_000,
        cap_ms: 10_000,
        max_attempts: 5,
    });
    let mut b = Outbound::new(Backoff {
        base_ms: 1_000,
        cap_ms: 10_000,
        max_attempts: 5,
    });
    a.track(1, 0, 10).expect("track");
    b.track(1, 0, 200).expect("track");
    assert_eq!(a.due(1_100, 0).0.len(), 1);
    assert!(b.due(1_100, 0).0.is_empty());
    assert_eq!(b.due(1_300, 0).0.len(), 1);
}

#[test]
fn heartbeat_adapts_and_detects_loss() {
    let mut mains = Heartbeat::new(Power::Mains);
    let mut battery = Heartbeat::new(Power::Battery);
    assert!(battery.interval_ms() > mains.interval_ms());
    let before = mains.interval_ms();
    for _ in 0..10 {
        mains.on_quiet_round();
    }
    assert_eq!(mains.interval_ms(), before * 16);
    mains.on_activity();
    assert_eq!(mains.interval_ms(), before);
    assert!(!battery.on_missed());
    assert!(!battery.on_missed());
    assert!(battery.on_missed());
}

#[test]
fn token_bucket_limits_bandwidth() {
    let mut bucket = Bucket::new(1_000, 1_000, 0);
    assert!(bucket.take(800, 0));
    assert!(!bucket.take(800, 0));
    assert!(bucket.take(800, 600));
    assert!(!bucket.take(5_000, 10_000));
}
