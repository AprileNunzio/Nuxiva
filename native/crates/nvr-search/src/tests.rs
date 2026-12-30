use crate::*;

const NOW: u64 = 1_800_000_000_000;

#[test]
fn parses_labels_time_and_words() {
    let q = parse("persona ieri in giardino", NOW, 60);
    assert_eq!(q.labels, vec!["person".to_owned()]);
    assert!(q.from_ms.is_some() && q.to_ms.is_some());
    assert_eq!(q.words, vec!["giardino".to_owned()]);
    let q2 = parse("auto oggi", NOW, 60);
    assert_eq!(q2.labels, vec!["vehicle".to_owned()]);
    assert_eq!(q2.to_ms, Some(NOW));
}

#[test]
fn yesterday_window_is_one_day() {
    let q = parse("ieri", NOW, 0);
    assert_eq!(
        q.to_ms.zip(q.from_ms).map(|(t, f)| t.saturating_sub(f)),
        Some(86_400_000)
    );
}

#[test]
fn long_input_is_truncated() {
    let q = parse(&"a".repeat(10_000), NOW, 0);
    assert!(q.words.iter().all(|w| w.len() <= 256));
}

fn item(id: &str, label: &str, start: u64, text: &str, emb: Option<Vec<i8>>) -> Indexed {
    Indexed {
        id: id.to_owned(),
        label: label.to_owned(),
        start_ms: start,
        text: text.to_owned(),
        embedding: emb,
    }
}

#[test]
fn filters_by_label_time_and_text() {
    let items = [
        item("a", "person", 100, "giardino", None),
        item("b", "person", 100, "garage", None),
        item("c", "vehicle", 100, "giardino", None),
        item("d", "person", 9_999_999, "giardino", None),
    ];
    let q = Query {
        labels: vec!["person".to_owned()],
        from_ms: Some(0),
        to_ms: Some(1_000),
        words: vec!["giardino".to_owned()],
    };
    let r = search(&items, &q, None, 0, 10);
    assert_eq!(
        r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        vec!["a"]
    );
}

#[test]
fn semantic_ranks_similar_first() {
    let items = [
        item("near", "person", 1, "", Some(vec![100, 0, 0])),
        item("far", "person", 2, "", Some(vec![0, 100, 0])),
    ];
    let r = search(&items, &Query::default(), Some(&[90, 10, 0]), 500, 10);
    assert_eq!(r.first().map(|x| x.0.as_str()), Some("near"));
    assert_eq!(r.len(), 1);
    assert_eq!(cosine_permille(&[1, 2], &[1]), 0);
}

#[test]
fn embedding_ranks_similar_text_above_unrelated() {
    let a = embed("persona al cancello");
    let b = embed("persona al cancello principale");
    let c = embed("zzzz qqqq xxxx");
    assert_eq!(a.len(), DIM);
    assert!(cosine_permille(&a, &b) > cosine_permille(&a, &c));
    assert_eq!(embed(""), vec![0; DIM]);
}
