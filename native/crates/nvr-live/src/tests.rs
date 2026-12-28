use crate::*;

#[test]
fn limiter_enforces_all_limits_and_releases() {
    let mut l = ViewerLimiter::new(2, 1, 1000);
    assert_eq!(l.acquire("a", 400), Ok(()));
    assert_eq!(l.acquire("a", 100), Err(LimitError::TooManyViewers));
    assert_eq!(l.acquire("b", 700), Err(LimitError::BandwidthExceeded));
    assert_eq!(l.acquire("../x", 1), Err(LimitError::InvalidCamera));
    assert_eq!(l.acquire("b", 500), Ok(()));
    assert_eq!(l.acquire("c", 1), Err(LimitError::TooManyViewers));
    l.release("a", 400);
    assert_eq!(l.acquire("c", 400), Ok(()));
}

#[test]
fn quality_prefers_sub_in_grid() {
    let base = TileRequest {
        tiles: 4,
        fullscreen: false,
        available_kbps: 20_000,
        main_kbps: 4_000,
        has_sub: true,
    };
    assert_eq!(choose(&base), Quality::Sub);
    assert_eq!(
        choose(&TileRequest {
            tiles: 1,
            fullscreen: true,
            ..base
        }),
        Quality::Main
    );
    assert_eq!(
        choose(&TileRequest {
            tiles: 1,
            fullscreen: true,
            available_kbps: 1_000,
            ..base
        }),
        Quality::Sub
    );
    assert_eq!(
        choose(&TileRequest {
            has_sub: false,
            ..base
        }),
        Quality::Main
    );
}

#[test]
fn playlist_is_well_formed_and_validates_names() {
    let e = [
        PlaylistEntry {
            id: "s1".to_owned(),
            duration_ms: 2_500,
        },
        PlaylistEntry {
            id: "s2".to_owned(),
            duration_ms: 1_000,
        },
    ];
    let p = playlist(&e, 7).unwrap_or_default();
    assert!(
        p.contains("#EXT-X-TARGETDURATION:3")
            && p.contains("MEDIA-SEQUENCE:7")
            && p.contains("#EXTINF:2.500,\ns1.m4s")
    );
    assert_eq!(playlist(&[], 0), Err(HlsError::Empty));
    let bad = [PlaylistEntry {
        id: "a/../b".to_owned(),
        duration_ms: 1,
    }];
    assert_eq!(playlist(&bad, 0), Err(HlsError::InvalidName));
}
