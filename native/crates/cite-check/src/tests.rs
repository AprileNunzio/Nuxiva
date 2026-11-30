use crate::{MAX_CITATIONS, Verdict, check};

const PAGE: &str = "Il Comune di Roma ha annunciato che la metropolitana C aprirà la stazione Colosseo il 16 dicembre 2025, con treni ogni quattro minuti.";
const OTHER: &str =
    "Secondo l’Istat l’inflazione di ottobre è scesa all’1,2 per cento su base annua.";

#[test]
fn an_exact_quote_is_found_in_the_right_source() {
    let report = check(
        "La linea C «aprirà la stazione Colosseo il 16 dicembre 2025» [1].",
        &[PAGE, OTHER],
    );
    assert_eq!(report.citations.len(), 1);
    assert_eq!(report.citations[0].verdict, Verdict::Exact);
    assert_eq!(report.citations[0].source, Some(1));
    assert!(report.confirmed());
}

#[test]
fn typography_case_and_accents_do_not_matter() {
    let report = check(
        "L'Istat scrive: “L'INFLAZIONE DI OTTOBRE E' SCESA all'1,2 per cento”.",
        &[PAGE, OTHER],
    );
    assert_eq!(report.citations[0].verdict, Verdict::Exact);
    assert_eq!(report.citations[0].source, Some(2));
}

#[test]
fn an_invented_quote_is_not_found() {
    let report = check(
        "Il sindaco ha detto «la stazione aprirà a gennaio 2027 senza ritardi».",
        &[PAGE, OTHER],
    );
    assert_eq!(report.citations[0].verdict, Verdict::NotFound);
    assert!(!report.confirmed());
    assert_eq!(report.failing().len(), 1);
}

#[test]
fn a_quote_pinned_to_the_wrong_source_is_not_found() {
    let report = check("«l'inflazione di ottobre è scesa» [1]", &[PAGE, OTHER]);
    assert_eq!(report.citations[0].verdict, Verdict::NotFound);
}

#[test]
fn a_close_paraphrase_passes_and_a_loose_one_does_not() {
    let near = check(
        "«la metropolitana C aprirà la stazione Colosseo il 16 dicembre 2025 con treni ogni quattro minuti e»",
        &[PAGE],
    );
    assert_eq!(near.citations[0].verdict, Verdict::Close);
    let far = check(
        "«la metropolitana D chiuderà la fermata Termini a marzo con bus sostitutivi»",
        &[PAGE],
    );
    assert_eq!(far.citations[0].verdict, Verdict::NotFound);
}

#[test]
fn citing_a_source_that_does_not_exist_is_a_bad_index() {
    let report = check("Lo dice la fonte [3] e anche [1].", &[PAGE, OTHER]);
    assert_eq!(report.citations.len(), 1);
    assert_eq!(report.citations[0].verdict, Verdict::BadIndex);
    assert_eq!(report.citations[0].index, Some(3));
    let pinned = check("«treni ogni quattro minuti» [0]", &[PAGE]);
    assert_eq!(pinned.citations[0].verdict, Verdict::BadIndex);
}

#[test]
fn short_quotes_and_unclosed_marks_are_ignored() {
    let report = check("Si chiama «Colosseo» e poi «senza chiusura", &[PAGE]);
    assert!(report.citations.is_empty());
    assert!(check("[12345] [abc] []", &[PAGE]).citations.is_empty());
}

#[test]
fn the_number_of_citations_is_bounded() {
    let answer = "«uno due tre quattro» ".repeat(MAX_CITATIONS + 10);
    let report = check(&answer, &[PAGE]);
    assert_eq!(report.citations.len(), MAX_CITATIONS);
    assert!(report.truncated);
}

#[test]
fn oversized_inputs_are_cut_on_char_boundaries() {
    let source = "è".repeat(400_000);
    let answer = "à".repeat(10_000);
    let report = check(&answer, &[source.as_str()]);
    assert!(report.citations.is_empty());
}
