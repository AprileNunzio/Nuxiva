use nuxiva_cam_proto::StreamRole;

use crate::catalog::Catalog;
use crate::family::expand;

fn catalog() -> Catalog {
    Catalog::load().unwrap_or_else(|_| unreachable!())
}

#[test]
fn every_embedded_family_parses() {
    let catalog = catalog();
    assert_eq!(catalog.families().len(), 12);
    for family in catalog.families() {
        assert!(!family.paths.is_empty(), "{}", family.id);
        assert!(
            family.paths.iter().all(|p| p.path.starts_with('/')),
            "{}",
            family.id
        );
        assert!(
            family.paths.iter().any(|p| p.role == StreamRole::Main),
            "{}",
            family.id
        );
    }
}

#[test]
fn templates_expand_channels() {
    assert_eq!(
        expand("/Streaming/Channels/{ch}01", 2),
        "/Streaming/Channels/201"
    );
    assert_eq!(expand("/h264Preview_{ch2}_main", 3), "/h264Preview_03_main");
}

#[test]
fn vendor_hint_goes_first() {
    let catalog = catalog();
    let ranked = catalog.rank(&["Hikvision"]);
    assert_eq!(ranked.first().map(|f| f.id.as_str()), Some("hikvision"));
    let banner = catalog.rank(&["", "Dahua Rtsp Server"]);
    assert_eq!(banner.first().map(|f| f.id.as_str()), Some("dahua"));
}

#[test]
fn candidates_are_deduplicated_and_bounded() {
    let catalog = catalog();
    let all = catalog.candidates(&[], 1, &[554, 8554], 500);
    let mut seen = std::collections::HashSet::new();
    assert!(all.iter().all(|c| seen.insert((c.path.clone(), c.port))));
    let few = catalog.candidates(&[], 1, &[554], 5);
    assert_eq!(few.len(), 5);
    assert!(catalog.candidates(&[], 1, &[], 50).is_empty());
}
