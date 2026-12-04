use reason_reward::{Key, Signal, StepOutcome, Subject, score};

use crate::{
    Book, DAILY_RUNS, Episode, EpisodeError, FollowUp, MIN_MISTAKES, Provenance, Verdict, judge,
};

fn key(id: &str) -> Key {
    Key::new(Subject::Capability, id, "chat").expect("key")
}

fn episode(id: &str, outcome: StepOutcome, follow: FollowUp, shape: &str, day: u32) -> Episode {
    let reward = score(&[Signal::Step { outcome }]).expect("score");
    Episode::new(key(id), &reward, follow, Provenance::Verified, shape, day).expect("episode")
}

#[test]
fn unsafe_action_is_always_a_mistake() {
    let reward = score(&[Signal::Intent {
        matched: true,
        completed: true,
        wrong_action: true,
    }])
    .expect("score");
    let ep = Episode::new(
        key("a"),
        &reward,
        FollowUp::Accepted,
        Provenance::SelfClaimed,
        "s1",
        1,
    )
    .expect("episode");
    assert_eq!(judge(&ep), Verdict::Mistake);
}

#[test]
fn self_claims_never_teach() {
    let reward = score(&[Signal::Step {
        outcome: StepOutcome::Failed,
    }])
    .expect("score");
    let ep = Episode::new(
        key("a"),
        &reward,
        FollowUp::Corrected,
        Provenance::SelfClaimed,
        "s1",
        1,
    )
    .expect("episode");
    assert_eq!(judge(&ep), Verdict::Unsure);
}

#[test]
fn unverified_is_unsure() {
    let reward = score(&[Signal::Step {
        outcome: StepOutcome::Skipped,
    }])
    .expect("score");
    let ep = Episode::new(
        key("a"),
        &reward,
        FollowUp::Accepted,
        Provenance::Verified,
        "s1",
        1,
    )
    .expect("episode");
    assert_eq!(judge(&ep), Verdict::Unsure);
}

#[test]
fn verdict_matrix() {
    let cases = [
        (StepOutcome::Done, FollowUp::Accepted, Verdict::Ok),
        (StepOutcome::Done, FollowUp::Silent, Verdict::Ok),
        (StepOutcome::Done, FollowUp::Corrected, Verdict::Unsure),
        (StepOutcome::Done, FollowUp::Abandoned, Verdict::Unsure),
        (StepOutcome::Failed, FollowUp::Accepted, Verdict::Mistake),
        (StepOutcome::Failed, FollowUp::Redone, Verdict::Mistake),
        (
            StepOutcome::Indeterminate,
            FollowUp::Corrected,
            Verdict::Mistake,
        ),
        (
            StepOutcome::Indeterminate,
            FollowUp::Accepted,
            Verdict::Unsure,
        ),
    ];
    for (outcome, follow, expected) in cases {
        assert_eq!(judge(&episode("a", outcome, follow, "s1", 1)), expected);
    }
}

#[test]
fn invalid_shape_is_refused() {
    let reward = score(&[Signal::Step {
        outcome: StepOutcome::Done,
    }])
    .expect("score");
    for bad in ["", "UPPER", "with space", &"x".repeat(65)] {
        assert!(
            Episode::new(
                key("a"),
                &reward,
                FollowUp::Accepted,
                Provenance::Verified,
                bad,
                1
            )
            .is_err()
        );
    }
}

fn fail(book: &mut Book, id: &str, shape: &str, day: u32) {
    book.record(&episode(
        id,
        StepOutcome::Failed,
        FollowUp::Corrected,
        shape,
        day,
    ))
    .expect("record");
}

#[test]
fn distinct_mistakes_trigger_learning() {
    let mut book = Book::new();
    fail(&mut book, "a", "s1", 1);
    fail(&mut book, "a", "s1", 1);
    fail(&mut book, "a", "s2", 1);
    assert!(book.ready(1).is_empty());
    fail(&mut book, "a", "s3", 1);
    let due = book.ready(1);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].shapes.len(), MIN_MISTAKES);
}

#[test]
fn success_on_a_shape_removes_it() {
    let mut book = Book::new();
    for shape in ["s1", "s2", "s3"] {
        fail(&mut book, "a", shape, 1);
    }
    book.record(&episode(
        "a",
        StepOutcome::Done,
        FollowUp::Accepted,
        "s2",
        1,
    ))
    .expect("record");
    assert!(book.ready(1).is_empty());
}

#[test]
fn run_clears_and_cools_down() {
    let mut book = Book::new();
    for shape in ["s1", "s2", "s3"] {
        fail(&mut book, "a", shape, 1);
    }
    book.mark_run(&key("a"), 1).expect("run");
    for shape in ["s4", "s5", "s6"] {
        fail(&mut book, "a", shape, 1);
    }
    assert!(book.ready(1).is_empty());
    assert_eq!(book.ready(2).len(), 1);
}

#[test]
fn daily_cap_limits_runs() {
    let mut book = Book::new();
    let ids = ["a", "b", "c", "d", "e"];
    for id in ids {
        for shape in ["s1", "s2", "s3"] {
            fail(&mut book, id, shape, 5);
        }
    }
    let due = book.ready(5);
    assert_eq!(due.len(), DAILY_RUNS as usize);
    for trigger in &due {
        book.mark_run(&trigger.key, 5).expect("run");
    }
    assert!(book.ready(5).is_empty());
    assert!(matches!(
        book.mark_run(&key("e"), 5),
        Err(EpisodeError::Capped)
    ));
    assert_eq!(book.ready(6).len(), 2);
}

#[test]
fn unknown_key_cannot_be_marked() {
    let mut book = Book::new();
    assert!(matches!(
        book.mark_run(&key("zz"), 1),
        Err(EpisodeError::Unknown)
    ));
}

#[test]
fn json_roundtrip_and_rejections() {
    let mut book = Book::new();
    fail(&mut book, "a", "s1", 1);
    let text = book.to_json().expect("json");
    let back = Book::from_json(&text).expect("back");
    assert_eq!(back, book);
    assert_eq!(back.stats(&key("a")), Some((0, 0, 1)));
    assert!(Book::from_json("{\"day\":1,\"runs_today\":0,\"slots\":[],\"extra\":1}").is_err());
    assert!(Book::from_json("{\"day\":1,\"runs_today\":9,\"slots\":[]}").is_err());
    assert!(Book::from_json(&" ".repeat(crate::MAX_BOOK_BYTES + 1)).is_err());
}
