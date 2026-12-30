use ed25519_dalek::SigningKey;
use solar_node::{CapabilityId, SemVer};

use super::*;

const DAY: u64 = 24 * 60 * 60 * 1000;

fn draft(profile: &str, model: &str, fw: u16, pass: bool, latency: u32) -> ReportDraft {
    ReportDraft {
        profile_id: profile.to_owned(),
        profile_revision: 1,
        vendor: "acme".to_owned(),
        model: model.to_owned(),
        firmware: SemVer::new(1, fw, 0),
        nuxiva: SemVer::new(5, 8, 36),
        adapter: SemVer::new(1, 0, 0),
        suite_passed: pass,
        aggregates: Aggregates {
            latency_ms: latency,
            snr_decidb: 250,
            temp_c: 41,
            power_mw: 900,
        },
        problems: Vec::new(),
        comment: None,
        rating: Some(4),
    }
}

fn consent() -> Consent {
    Consent {
        opted_in: true,
        minor_profile: false,
    }
}

fn signer(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

fn report(n: u8, d: ReportDraft) -> Report {
    Report::build(d, consent(), &signer(n)).expect("report")
}

#[test]
fn reports_require_consent_and_exclude_minors() {
    let d = draft("p", "m1", 1, true, 20);
    assert!(
        Report::build(
            d.clone(),
            Consent {
                opted_in: false,
                minor_profile: false
            },
            &signer(1)
        )
        .is_err()
    );
    assert!(
        Report::build(
            d.clone(),
            Consent {
                opted_in: true,
                minor_profile: true
            },
            &signer(1)
        )
        .is_err()
    );
    let mut bad = d.clone();
    bad.problems = vec!["free text".to_owned()];
    assert!(Report::build(bad, consent(), &signer(1)).is_err());
    let mut rating = d;
    rating.rating = Some(9);
    assert!(Report::build(rating, consent(), &signer(1)).is_err());
}

#[test]
fn comments_are_scrubbed_of_personal_data() {
    let mut d = draft("p", "m1", 1, true, 20);
    d.comment = Some("scrivi a mario.rossi@example.com, ip 192.168.1.20, mac aa:bb:cc:dd:ee:ff, seriale SN12345678, vedi /home/mario/file e http://casa.local/x ok funziona bene".to_owned());
    let r = report(1, d);
    let comment = r.draft.comment.clone().expect("commento");
    assert!(!contains_personal(&comment), "{comment}");
    assert!(comment.contains("funziona bene"));
    assert!(contains_personal("contattami a x@y.it"));
    assert!(!contains_personal("il microfono funziona bene a due metri"));
}

#[test]
fn signed_reports_detect_tampering() {
    let mut r = report(1, draft("p", "m1", 1, true, 20));
    assert!(r.verify().is_ok());
    r.draft.suite_passed = false;
    assert!(r.verify().is_err());
}

#[test]
fn maturity_climbs_with_independent_confirmations() {
    let t = Thresholds::standard();
    let mut agg = Aggregator::new();
    assert_eq!(agg.maturity("p", 0, t), Maturity::Draft);
    agg.submit(report(1, draft("p", "m1", 1, true, 20)), 0, t)
        .expect("1");
    assert_eq!(agg.maturity("p", 1, t), Maturity::Verified);
    agg.submit(report(2, draft("p", "m2", 2, true, 25)), DAY, t)
        .expect("2");
    agg.submit(report(3, draft("p", "m1", 3, true, 30)), 2 * DAY, t)
        .expect("3");
    assert_eq!(agg.maturity("p", 3 * DAY, t), Maturity::Confirmed);
    assert_eq!(agg.maturity("p", 40 * DAY, t), Maturity::Stable);
}

#[test]
fn flooding_from_one_install_does_not_raise_maturity() {
    let t = Thresholds::standard();
    let mut agg = Aggregator::new();
    let mut accepted = 0;
    for i in 0..100u64 {
        if agg
            .submit(
                report(
                    1,
                    draft("p", "m1", 1, true, 20 + u32::try_from(i).expect("n")),
                ),
                i * 1000,
                t,
            )
            .is_ok()
        {
            accepted += 1;
        }
    }
    assert_eq!(accepted, 1);
    assert_eq!(agg.maturity("p", 10 * DAY, t), Maturity::Verified);
}

#[test]
fn coordinated_identical_campaign_counts_once() {
    let t = Thresholds::standard();
    let mut agg = Aggregator::new();
    for n in 1..=10u8 {
        agg.submit(
            report(n, draft("p", "m1", 1, true, 20)),
            u64::from(n) * DAY,
            t,
        )
        .expect("invio");
    }
    assert_eq!(agg.maturity("p", 20 * DAY, t), Maturity::Verified);
}

#[test]
fn security_problem_blocks_promotion_and_failures_deprecate() {
    let t = Thresholds::standard();
    let mut agg = Aggregator::new();
    agg.submit(report(1, draft("p", "m1", 1, true, 20)), 0, t)
        .expect("1");
    agg.submit(report(2, draft("p", "m2", 2, true, 25)), DAY, t)
        .expect("2");
    let mut sec = draft("p", "m3", 3, true, 30);
    sec.problems = vec!["SEC01".to_owned()];
    agg.submit(report(3, sec), 2 * DAY, t).expect("3");
    agg.submit(report(4, draft("p", "m1", 4, true, 31)), 3 * DAY, t)
        .expect("4");
    assert_eq!(agg.maturity("p", 4 * DAY, t), Maturity::Verified);
    let mut bad = Aggregator::new();
    bad.submit(report(1, draft("q", "m1", 1, true, 20)), 0, t)
        .expect("1");
    for n in 2..5u8 {
        bad.submit(
            report(n, draft("q", "m1", 1, false, 20 + u32::from(n))),
            DAY,
            t,
        )
        .expect("fallito");
    }
    assert_eq!(bad.maturity("q", 2 * DAY, t), Maturity::Deprecated);
}

#[test]
fn unsigned_or_forged_reports_are_rejected() {
    let t = Thresholds::standard();
    let mut agg = Aggregator::new();
    let mut forged = report(1, draft("p", "m1", 1, true, 20));
    forged.draft.firmware = SemVer::new(9, 9, 9);
    assert!(agg.submit(forged, 0, t).is_err());
}

fn profile(rev: u32, gain: i64) -> DeviceProfile {
    let mut p = ProfileStore::draft_from_manifest(
        "Acme",
        "Mic One",
        vec![CapabilityId::parse("audio.capture").expect("id")],
        SemVer::new(1, 0, 0),
    );
    p.revision = rev;
    p.calibration.insert("mic_gain_db".to_owned(), gain);
    p
}

#[test]
fn profile_catalog_is_signed_monotonic_and_revocable() {
    let authority = signer(9);
    let mut store = ProfileStore::new(authority.verifying_key());
    let v1 = SignedProfile::sign(profile(1, 10), &authority).expect("firma");
    store.install(v1.clone()).expect("v1");
    assert!(store.install(v1).is_err());
    let v2 = SignedProfile::sign(profile(2, 12), &authority).expect("firma");
    store.install(v2).expect("v2");
    assert_eq!(store.find("Acme", "Mic One").map(|p| p.revision), Some(2));
    let rogue = SignedProfile::sign(profile(3, 12), &signer(1)).expect("firma");
    assert!(store.install(rogue).is_err());
    store.revoke("acme-mic-one-fw1", 2);
    assert!(store.find("Acme", "Mic One").is_none());
    assert!(
        store
            .install(SignedProfile::sign(profile(2, 12), &authority).expect("firma"))
            .is_err()
    );
    assert!(
        store
            .install(SignedProfile::sign(profile(3, 12), &authority).expect("firma"))
            .is_ok()
    );
}

#[test]
fn profiles_cannot_carry_permissions_or_wild_calibration() {
    let authority = signer(9);
    assert!(SignedProfile::sign(profile(1, 500), &authority).is_err());
    let mut unknown = profile(1, 10);
    unknown.calibration.insert("grant_microphone".to_owned(), 1);
    assert!(SignedProfile::sign(unknown, &authority).is_err());
    let json = String::from_utf8(profile(1, 10).to_bytes().expect("json")).expect("utf8");
    let with_permission = json.replacen('{', "{\"permissions\":[\"actuator.lock\"],", 1);
    assert!(DeviceProfile::parse(with_permission.as_bytes()).is_err());
    assert!(DeviceProfile::parse(json.as_bytes()).is_ok());
}

const MODULES: &str = r#"{"modules":[
{"name":"core","ram_kib":40,"flash_kib":300,"requires":[]},
{"name":"coap","ram_kib":20,"flash_kib":120,"requires":["core"]},
{"name":"mic","ram_kib":60,"flash_kib":150,"requires":["core"]},
{"name":"wake","ram_kib":90,"flash_kib":400,"requires":["mic"]},
{"name":"co2","ram_kib":4,"flash_kib":20,"requires":["core"]}
]}"#;

#[test]
fn firmware_planner_respects_budget_and_adds_sensor_by_data_only() {
    let catalog = ModuleCatalog::parse(MODULES.as_bytes()).expect("moduli");
    let budget = Budget {
        ram_kib: 320,
        flash_kib: 4096,
    };
    let plan = catalog.plan(&budget, &["coap", "wake"]).expect("piano");
    assert_eq!(plan.modules, vec!["core", "coap", "mic", "wake"]);
    assert_eq!(plan.ram_kib, 210);
    assert!(plan.dual_partition);
    let with_sensor = catalog.plan(&budget, &["coap", "co2"]).expect("piano");
    assert!(with_sensor.modules.contains(&"co2".to_owned()));
    let tiny = Budget {
        ram_kib: 128,
        flash_kib: 4096,
    };
    assert!(catalog.plan(&tiny, &["wake"]).is_err());
    let small_flash = Budget {
        ram_kib: 320,
        flash_kib: 1000,
    };
    assert!(catalog.plan(&small_flash, &["wake"]).is_err());
    assert!(catalog.plan(&budget, &["ghost"]).is_err());
}

#[test]
fn signed_revocation_lists_apply_once_and_cannot_roll_back() {
    let authority = signer(9);
    let mut store = ProfileStore::new(authority.verifying_key());
    store
        .install(SignedProfile::sign(profile(1, 10), &authority).expect("firma"))
        .expect("v1");
    let list = RevocationList::sign(5, vec![("acme-mic-one-fw1".to_owned(), 1)], &authority)
        .expect("lista");
    assert_eq!(store.apply_revocations(&list).expect("applica"), 1);
    assert!(store.find("Acme", "Mic One").is_none());
    assert!(store.apply_revocations(&list).is_err());
    let old = RevocationList::sign(4, vec![], &authority).expect("vecchia");
    assert!(store.apply_revocations(&old).is_err());
    let forged = RevocationList::sign(9, vec![("x".to_owned(), 1)], &signer(1)).expect("falsa");
    assert!(store.apply_revocations(&forged).is_err());
    let mut tampered = RevocationList::sign(10, vec![], &authority).expect("ok");
    tampered.entries.push(("acme-mic-one-fw1".to_owned(), 0));
    assert!(store.apply_revocations(&tampered).is_err());
}
