use crate::{
    Cadence, PlanRequest, Platform, SocialError, adapt, graphemes, hashtag, hashtags, plan,
    weighted,
};

#[test]
fn counting_follows_each_network() {
    assert_eq!(graphemes("ciao"), 4);
    assert_eq!(graphemes("👨‍👩‍👧"), 1);
    assert_eq!(graphemes("🇮🇹🇫🇷"), 2);
    assert_eq!(graphemes("e\u{301}"), 1);
    assert_eq!(
        weighted(
            "vedi https://example.com/una/pagina/molto/lunga/davvero",
            false
        ),
        5 + 23
    );
    assert_eq!(weighted("日本", true), 4);
    assert_eq!(Platform::X.length("ciao https://example.com/abc"), 5 + 23);
}

#[test]
fn hashtags_are_normalized() {
    assert_eq!(
        hashtag("intelligenza artificiale"),
        Some("#IntelligenzaArtificiale".to_owned())
    );
    assert_eq!(hashtag("#rust"), Some("#Rust".to_owned()));
    assert_eq!(hashtag("2026"), None);
    assert_eq!(hashtag("<script>"), Some("#Script".to_owned()));
    let tags = hashtags(
        &[
            "ai".into(),
            "AI".into(),
            "open source".into(),
            "x".into(),
            "nuxiva".into(),
        ],
        2,
    );
    assert_eq!(tags, ["#Ai", "#OpenSource"]);
}

#[test]
fn short_posts_fit_with_hashtags() {
    let v = adapt(
        "Nuovo rilascio di Nuxiva!",
        Platform::Mastodon,
        &["open source".into()],
    )
    .expect("adapt");
    assert_eq!(v.posts, ["Nuovo rilascio di Nuxiva!\n\n#OpenSource"]);
    assert!(v.warnings.is_empty());
}

#[test]
fn long_posts_become_numbered_threads_within_limits() {
    let text = "Questa è una frase di prova abbastanza lunga per riempire lo spazio. ".repeat(20);
    for platform in [
        Platform::X,
        Platform::Bluesky,
        Platform::Mastodon,
        Platform::Threads,
    ] {
        let v = adapt(&text, platform, &["prova".into()]).expect("adapt");
        assert!(v.posts.len() > 1, "{platform:?}");
        assert!(
            v.lengths.iter().all(|l| *l <= v.limit),
            "{platform:?} {:?}",
            v.lengths
        );
        assert!(v.posts[0].ends_with(&format!("1/{}", v.posts.len())));
        assert!(v.warnings.contains(&"split_into_thread"));
    }
}

#[test]
fn networks_without_threads_are_shortened() {
    let text = "parola ".repeat(500);
    let v = adapt(&text, Platform::Instagram, &[]).expect("adapt");
    assert_eq!(v.posts.len(), 1);
    assert!(v.lengths[0] <= 2200);
    assert!(v.posts[0].ends_with('…'));
    let link = adapt(
        "Leggi https://example.com/articolo",
        Platform::Instagram,
        &[],
    )
    .expect("adapt");
    assert!(link.warnings.contains(&"instagram_links_not_clickable"));
    assert_eq!(
        adapt("  ", Platform::X, &[]),
        Err(SocialError::Invalid("text"))
    );
    assert_eq!(
        adapt("a\u{7}b", Platform::X, &[]),
        Err(SocialError::Invalid("text"))
    );
}

#[test]
fn editorial_plan_spreads_posts() {
    let request = PlanRequest {
        start: "2026-12-14".to_owned(),
        days: 14,
        cadence: vec![
            Cadence {
                platform: Platform::Linkedin,
                per_week: 2,
            },
            Cadence {
                platform: Platform::Bluesky,
                per_week: 5,
            },
        ],
        items: vec![
            "Lancio".to_owned(),
            "Tutorial".to_owned(),
            "Dietro le quinte".to_owned(),
        ],
    };
    let entries = plan(&request).expect("plan");
    assert_eq!(
        entries
            .iter()
            .filter(|e| e.platform == Platform::Linkedin)
            .count(),
        4
    );
    assert_eq!(
        entries
            .iter()
            .filter(|e| e.platform == Platform::Bluesky)
            .count(),
        10
    );
    assert!(entries.windows(2).all(|w| w[0].when <= w[1].when));
    assert_eq!(entries[0].item, "Lancio");
    assert!(
        entries
            .iter()
            .all(|e| e.when.as_str() >= "2026-12-14" && e.when.as_str() < "2026-12-28")
    );
    let mut bad = request;
    bad.days = 0;
    assert_eq!(plan(&bad), Err(SocialError::Invalid("days")));
}
