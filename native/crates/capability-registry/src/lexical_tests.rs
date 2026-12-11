use crate::{Lexicon, MAX_LEXICAL_QUERY_BYTES, RegistryError, words};

fn catalog() -> Lexicon {
    let entries = vec![
        (
            "weather_forecast".to_owned(),
            "Previsioni meteo per una città: pioggia, temperatura, vento".to_owned(),
        ),
        (
            "send_email".to_owned(),
            "Invia una email con allegati a un contatto".to_owned(),
        ),
        (
            "create_site".to_owned(),
            "Crea un sito web statico nella cartella condivisa".to_owned(),
        ),
        (
            "find_contact".to_owned(),
            "Cerca un contatto in rubrica per nome".to_owned(),
        ),
    ];
    Lexicon::build(&entries).expect("catalog")
}

#[test]
fn ranks_italian_queries_with_accents_and_inflections() {
    let hits = catalog()
        .rank("che tempo fa? previsione della pioggia a Roma", 3)
        .expect("rank");
    assert_eq!(hits[0].id, "weather_forecast");
}

#[test]
fn exact_tool_name_wins() {
    let hits = catalog()
        .rank("select send_email contatto", 2)
        .expect("rank");
    assert_eq!(hits[0].id, "send_email");
    assert!(hits[0].score > hits[1].score);
}

#[test]
fn limit_is_capped_and_unknown_terms_return_nothing() {
    assert!(catalog().rank("zzzz qqqq", 5).expect("rank").is_empty());
    assert!(
        catalog()
            .rank("contatto email sito meteo", 100)
            .expect("rank")
            .len()
            <= 4
    );
}

#[test]
fn rejects_oversized_queries_and_bad_entries() {
    let long = "a".repeat(MAX_LEXICAL_QUERY_BYTES + 1);
    assert!(matches!(
        catalog().rank(&long, 3),
        Err(RegistryError::TooLarge)
    ));
    let bad = vec![("rm -rf /".to_owned(), "x".to_owned())];
    assert!(Lexicon::build(&bad).is_err());
    let twice = vec![
        ("a_tool".to_owned(), "x".to_owned()),
        ("a_tool".to_owned(), "y".to_owned()),
    ];
    assert!(matches!(
        Lexicon::build(&twice),
        Err(RegistryError::Duplicate(_))
    ));
}

#[test]
fn words_are_unicode_aware_and_stemmed() {
    assert_eq!(words("Città CREAZIONE siti"), vec!["città", "crea", "siti"]);
}

#[test]
fn matches_the_python_fallback_scores() {
    let entries = vec![
        (
            "weather_forecast".to_owned(),
            "previsioni meteo pioggia temperatura vento".to_owned(),
        ),
        (
            "send_email".to_owned(),
            "invia una email con allegati a un contatto".to_owned(),
        ),
        (
            "create_site".to_owned(),
            "crea un sito web statico".to_owned(),
        ),
    ];
    let lexicon = Lexicon::build(&entries).expect("lexicon");
    for (query, id, score) in [
        ("meteo pioggia", "weather_forecast", 2.034),
        ("email contatto", "send_email", 2.2014),
        ("send_email", "send_email", 10.2014),
        ("creazione siti", "create_site", 1.017),
    ] {
        let hits = lexicon.rank(query, 3).expect("rank");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, id);
        assert!((hits[0].score - score).abs() < 1e-3, "{query}");
    }
    assert!(lexicon.rank("Città è già", 3).expect("rank").is_empty());
}
