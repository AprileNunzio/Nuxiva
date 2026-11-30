use std::collections::BTreeMap;

use crate::{Book, ConsentError, Lookup, MAX_PENDING, TTL_MS, Who};

fn who(principal: &str, device: &str, voice: Option<&str>) -> Who {
    Who {
        principal: principal.into(),
        device: device.into(),
        voice: voice.map(Into::into),
    }
}

fn args() -> BTreeMap<String, String> {
    BTreeMap::from([("to".to_owned(), "mamma".to_owned())])
}

#[test]
fn only_the_same_person_on_the_same_device_unlocks_the_step_once() {
    let mut book = Book::new([7; 32]);
    let nunzio = who("nunzio", "kiosk", Some("nunzio"));
    let id = book
        .issue("k1", "email.send", &args(), &nunzio, 0)
        .expect("issue");
    assert_eq!(id.len(), 64);
    assert_eq!(
        book.issue("k1", "email.send", &args(), &nunzio, 10)
            .expect("again"),
        id
    );
    assert_eq!(
        book.lookup("k1", 20).expect("lookup"),
        Lookup::Pending(id.clone())
    );
    assert_eq!(
        book.decide(&id, &who("ospite", "kiosk", Some("ospite")), true, 30),
        Err(ConsentError::Mismatch)
    );
    assert_eq!(
        book.decide(&id, &who("nunzio", "phone", Some("nunzio")), true, 30),
        Err(ConsentError::Mismatch)
    );
    assert_eq!(
        book.decide(&id, &who("nunzio", "kiosk", None), true, 30),
        Err(ConsentError::Mismatch)
    );
    book.decide(&id, &nunzio, true, 40).expect("decide");
    assert_eq!(
        book.decide(&id, &nunzio, false, 41),
        Err(ConsentError::Decided)
    );
    assert_eq!(book.lookup("k1", 50).expect("lookup"), Lookup::Approved);
    assert_eq!(book.lookup("k1", 60).expect("lookup"), Lookup::Missing);
}

#[test]
fn refusals_and_expiry_never_unlock() {
    let mut book = Book::new([1; 32]);
    let me = who("nunzio", "admin", None);
    let id = book
        .issue("k2", "home.unlock", &args(), &me, 0)
        .expect("issue");
    book.decide(&id, &me, false, 1).expect("deny");
    assert_eq!(book.lookup("k2", 2).expect("lookup"), Lookup::Denied);
    let late = book
        .issue("k3", "home.unlock", &args(), &me, 0)
        .expect("issue");
    assert_eq!(
        book.decide(&late, &me, true, TTL_MS + 1),
        Err(ConsentError::Unknown)
    );
    assert_eq!(
        book.lookup("k3", TTL_MS + 1).expect("lookup"),
        Lookup::Missing
    );
}

#[test]
fn a_forged_id_or_bad_identity_is_refused() {
    let mut book = Book::new([2; 32]);
    let me = who("nunzio", "admin", None);
    assert_eq!(
        book.decide(&"0".repeat(64), &me, true, 0),
        Err(ConsentError::Unknown)
    );
    assert!(matches!(
        book.issue("k", "x", &args(), &who("", "admin", None), 0),
        Err(ConsentError::Invalid("principal"))
    ));
    assert!(matches!(
        book.issue("k", "x", &args(), &who("a b", "admin", None), 0),
        Err(ConsentError::Invalid("principal"))
    ));
    assert!(matches!(
        book.issue("", "x", &args(), &me, 0),
        Err(ConsentError::Invalid("key"))
    ));
}

#[test]
fn the_book_is_bounded_and_lists_only_what_the_asker_may_decide() {
    let mut book = Book::new([3; 32]);
    let me = who("nunzio", "admin", None);
    for i in 0..MAX_PENDING {
        book.issue(&format!("k{i}"), "x", &args(), &me, 0)
            .expect("issue");
    }
    assert_eq!(
        book.issue("over", "x", &args(), &me, 0),
        Err(ConsentError::Full)
    );
    assert_eq!(book.pending(&me, 10).len(), MAX_PENDING);
    assert!(book.pending(&who("altro", "admin", None), 10).is_empty());
    let long = BTreeMap::from([("v".to_owned(), "x".repeat(999))]);
    let mut small = Book::new([4; 32]);
    small.issue("k", "x", &long, &me, 0).expect("issue");
    let view = small.pending(&me, 1000);
    assert_eq!(view[0].args["v"].len(), 200);
    assert_eq!(view[0].expires_in_ms, TTL_MS - 1000);
}

#[test]
fn errors_have_stable_codes() {
    assert_eq!(ConsentError::Mismatch.to_string(), "consent.mismatch");
    assert_eq!(
        ConsentError::Invalid("key").to_string(),
        "consent.invalid.key"
    );
}
