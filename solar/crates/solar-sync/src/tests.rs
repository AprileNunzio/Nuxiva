use super::*;

fn dev(s: &str) -> DeviceId {
    DeviceId::parse(s).expect("id")
}

fn trusted(ids: &[&str]) -> DeviceRegistry {
    let mut r = DeviceRegistry::new();
    for id in ids {
        r.enroll(dev(id)).expect("e");
        r.approve(&dev(id)).expect("a");
    }
    r
}

fn op(d: &str, seq: u64, at: u64, key: &str, v: Option<&str>) -> Op {
    Op {
        device: dev(d),
        seq,
        at_ms: at,
        key: key.to_owned(),
        value: v.map(str::to_owned),
    }
}

#[test]
fn device_lifecycle() {
    let mut r = DeviceRegistry::new();
    r.enroll(dev("pc-casa")).expect("e");
    assert!(!r.is_trusted(&dev("pc-casa")));
    assert!(r.enroll(dev("pc-casa")).is_err());
    r.approve(&dev("pc-casa")).expect("a");
    assert!(r.is_trusted(&dev("pc-casa")));
    r.revoke(&dev("pc-casa")).expect("r");
    assert!(!r.is_trusted(&dev("pc-casa")));
    assert!(r.approve(&dev("pc-casa")).is_err());
    assert!(DeviceId::parse("A b").is_err());
}

#[test]
fn merge_converges_in_any_order() {
    let reg = trusted(&["pc-uno", "pc-due"]);
    let a = vec![
        op("pc-uno", 1, 10, "tema", Some("scuro")),
        op("pc-uno", 2, 30, "lingua", Some("it")),
    ];
    let b = vec![op("pc-due", 1, 20, "tema", Some("chiaro"))];
    let mut x = OpLog::new();
    x.merge(a.clone(), &reg).expect("m");
    x.merge(b.clone(), &reg).expect("m");
    let mut y = OpLog::new();
    y.merge(b, &reg).expect("m");
    y.merge(a.clone(), &reg).expect("m");
    assert_eq!(x.get("tema"), Some("chiaro"));
    assert_eq!(y.get("tema"), x.get("tema"));
    assert_eq!(y.get("lingua"), Some("it"));
    assert_eq!(y.merge(a, &reg).expect("m"), 0);
}

#[test]
fn offline_catch_up_sends_only_missing() {
    let reg = trusted(&["pc-uno"]);
    let mut server = OpLog::new();
    server
        .merge(
            vec![
                op("pc-uno", 1, 1, "a", Some("1")),
                op("pc-uno", 2, 2, "b", Some("2")),
            ],
            &reg,
        )
        .expect("m");
    let mut remote = VersionVector::new();
    remote.insert(dev("pc-uno"), 1);
    let missing = server.missing_for(&remote);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].seq, 2);
    assert_eq!(server.vector().get(&dev("pc-uno")), Some(&2));
}

#[test]
fn untrusted_or_revoked_devices_cannot_write() {
    let mut reg = trusted(&["pc-uno"]);
    let mut log = OpLog::new();
    assert!(log.apply(op("pc-ignoto", 1, 1, "k", None), &reg).is_err());
    reg.revoke(&dev("pc-uno")).expect("r");
    assert!(log.apply(op("pc-uno", 1, 1, "k", None), &reg).is_err());
    let reg2 = trusted(&["pc-uno"]);
    assert!(log.apply(op("pc-uno", 1, 1, "", None), &reg2).is_err());
}

#[test]
fn file_conflicts_never_overwrite() {
    let (a, b, c) = ([1u8; 32], [2u8; 32], [3u8; 32]);
    let same = FileState { hash: a, base: a };
    assert_eq!(resolve_file(&same, &same), Resolution::Unchanged);
    assert_eq!(
        resolve_file(
            &FileState { hash: b, base: a },
            &FileState { hash: c, base: a }
        ),
        Resolution::ConflictCopy
    );
    assert_eq!(
        resolve_file(&FileState { hash: b, base: a }, &same),
        Resolution::TakeLocal
    );
    assert_eq!(
        resolve_file(&same, &FileState { hash: c, base: a }),
        Resolution::TakeRemote
    );
}

#[test]
fn retention_keeps_7_4_6() {
    let day = 86_400_000u64;
    let backups: Vec<u64> = (0..400).map(|i| (1000 + i) * day).collect();
    let keep = select_keep(&backups, Retention::standard());
    assert!(keep.contains(&(1399 * day)));
    assert!(keep.len() >= 7 && keep.len() <= 17);
    assert!(select_keep(&[], Retention::standard()).is_empty());
}

#[test]
fn storage_advice_and_map() {
    let ok = DiskStatus {
        total_mb: 1000,
        free_mb: 500,
        is_system_disk: true,
        healthy: true,
    };
    assert_eq!(advise(ok, false), StorageAdvice::ConfirmSystemDisk);
    assert_eq!(advise(ok, true), StorageAdvice::Ok);
    assert_eq!(
        advise(DiskStatus { free_mb: 50, ..ok }, true),
        StorageAdvice::LowSpace
    );
    assert_eq!(
        advise(
            DiskStatus {
                healthy: false,
                ..ok
            },
            true
        ),
        StorageAdvice::DiskErrors
    );
    let mut map = StorageMap::new();
    map.assign(DataKind::Backups, "D:\\Backup").expect("a");
    assert_eq!(map.target(DataKind::Backups), Some("D:\\Backup"));
    assert!(map.assign(DataKind::Cache, "a/../b").is_err());
    assert!(map.target(DataKind::Models).is_none());
}
