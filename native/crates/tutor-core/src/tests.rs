use crate::{
    Deck, Fsrs, MAX_INTERVAL_DAYS, Memory, NewCard, Rating, TutorError, grade, interval, normalize,
    retrievability,
};

fn card(topic: &str, front: &str, back: &str) -> NewCard {
    NewCard {
        topic: topic.to_owned(),
        front: front.to_owned(),
        back: back.to_owned(),
    }
}

#[test]
fn retrievability_matches_the_forgetting_curve() {
    assert!((retrievability(0.0, 5.0) - 1.0).abs() < 1e-12);
    assert!((retrievability(5.0, 5.0) - 0.9).abs() < 1e-9);
    assert!(retrievability(50.0, 5.0) < retrievability(10.0, 5.0));
    assert_eq!(retrievability(3.0, 0.0), 0.0);
}

#[test]
fn interval_equals_stability_at_ninety_percent() {
    assert_eq!(interval(10.0, 0.9), 10);
    assert!(interval(10.0, 0.95) < 10);
    assert!(interval(10.0, 0.8) > 10);
    assert_eq!(interval(0.01, 0.9), 1);
    assert_eq!(interval(1e9, 0.9), MAX_INTERVAL_DAYS);
}

#[test]
fn first_review_uses_the_default_weights() {
    let fsrs = Fsrs::default();
    let good = fsrs.first(Rating::Good);
    assert!((good.stability - 3.173).abs() < 1e-9);
    assert!(fsrs.first(Rating::Easy).difficulty < good.difficulty);
    assert!(fsrs.first(Rating::Again).difficulty > good.difficulty);
}

#[test]
fn success_grows_and_lapse_shrinks_stability() {
    let fsrs = Fsrs::default();
    let start = Memory {
        stability: 10.0,
        difficulty: 5.0,
    };
    let good = fsrs.next(start, 10.0, Rating::Good);
    let easy = fsrs.next(start, 10.0, Rating::Easy);
    let hard = fsrs.next(start, 10.0, Rating::Hard);
    let again = fsrs.next(start, 10.0, Rating::Again);
    assert!(
        easy.stability > good.stability
            && good.stability > hard.stability
            && hard.stability > start.stability
    );
    assert!(again.stability < start.stability);
    assert!(again.difficulty > start.difficulty && easy.difficulty < start.difficulty);
}

#[test]
fn deck_schedules_new_and_reviewed_cards() {
    let fsrs = Fsrs::default();
    let mut deck = Deck::default();
    let ids = deck
        .add(
            &[
                card("Storia", "Anno della scoperta dell'America", "1492"),
                card("Storia", "Capitale dell'Impero romano", "Roma"),
            ],
            100,
        )
        .expect("add");
    assert_eq!(ids, [0, 1]);
    assert_eq!(
        deck.add(
            &[card("Storia", "Anno della scoperta dell'America", "1492")],
            100
        )
        .expect("dup"),
        Vec::<u64>::new()
    );
    assert_eq!(deck.due(100, None, 10).len(), 2);
    let review = deck.review(0, Rating::Good, 100, &fsrs).expect("review");
    assert_eq!(review.interval_days, 3);
    assert_eq!(deck.due(100, None, 10).len(), 1);
    assert_eq!(deck.due(103, Some("Storia"), 10).len(), 2);
    let later = deck.review(0, Rating::Good, 103, &fsrs).expect("again");
    assert!(later.interval_days > 3);
    assert_eq!(
        deck.review(9, Rating::Good, 103, &fsrs),
        Err(TutorError::UnknownCard)
    );
    let progress = deck.progress(103);
    assert_eq!(progress.len(), 1);
    assert_eq!(progress[0].cards, 2);
    assert_eq!(progress[0].learned, 1);
    deck.validate().expect("valid");
}

#[test]
fn lapses_are_counted_and_due_tomorrow() {
    let fsrs = Fsrs::default();
    let mut deck = Deck::default();
    deck.add(&[card("Chimica", "Simbolo del sodio", "Na")], 0)
        .expect("add");
    deck.review(0, Rating::Good, 0, &fsrs).expect("first");
    let lapse = deck.review(0, Rating::Again, 3, &fsrs).expect("lapse");
    assert_eq!(lapse.interval_days, 1);
    assert_eq!(deck.cards[0].lapses, 1);
}

#[test]
fn tampered_decks_are_refused() {
    let mut deck = Deck::default();
    deck.add(&[card("A", "b", "c")], 0).expect("add");
    let mut forged = deck.clone();
    forged.cards[0].id = 7;
    assert_eq!(forged.validate(), Err(TutorError::Invalid("card_id")));
    let mut forged = deck.clone();
    forged.retention = 0.5;
    assert_eq!(forged.validate(), Err(TutorError::Invalid("retention")));
    let mut forged = deck;
    forged.cards[0].memory = Some(Memory {
        stability: f64::NAN,
        difficulty: 5.0,
    });
    assert_eq!(forged.validate(), Err(TutorError::Invalid("memory")));
    assert_eq!(
        Deck::default().add(&[card("", "b", "c")], 0),
        Err(TutorError::Invalid("topic"))
    );
}

#[test]
fn answers_are_graded_with_tolerance() {
    assert_eq!(normalize("  L'Èra   Glaciale! "), "l era glaciale");
    assert_eq!(grade("Roma", "roma").rating, Rating::Good);
    assert_eq!(grade("Fotosintesi", "fotosintsi").rating, Rating::Hard);
    assert_eq!(grade("Fotosintesi", "respirazione").rating, Rating::Again);
    assert_eq!(grade("3,14", "3.14").rating, Rating::Good);
    assert_eq!(grade("1492", "1493").rating, Rating::Again);
    assert_eq!(grade("Na", "").rating, Rating::Again);
}
