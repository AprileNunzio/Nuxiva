use std::sync::Arc;

use ed25519_dalek::SigningKey;
use solar_domain::testing::CounterEntropy;
use solar_fleet::Target;
use solar_hub::{Connection, Level};
use solar_memory::{MemoryKey, MemoryLevel, MemoryText, export_sealed};
use solar_standby::{Primary, Snapshot, Standby};
use solar_sync::DeviceId;
use solar_vault::{StaticKeySource, Vault};

use super::*;

fn vault() -> Vault {
    Vault::from_source(
        &StaticKeySource::new([4; 32]),
        Arc::new(CounterEntropy::default()),
    )
    .expect("vault")
}

#[test]
fn empty_workspace_reports_zero_everywhere() {
    let view = Workspace::empty().overview();
    assert_eq!(view.memory_total, 0);
    assert!(view.hub.is_empty() && view.fleet.is_empty() && view.devices.is_empty());
    assert_eq!(view.memory.len(), 4);
    assert!(view.memory.iter().all(|r| r.count == 0));
    assert_eq!(view.standby.role_key, "solar.role.none");
    assert!(view.audit_intact);
}

#[test]
fn overview_joins_memory_hub_fleet_and_standby() {
    let mut w = Workspace::empty();
    w.memory
        .put(
            MemoryLevel::User,
            &MemoryKey::parse("lingua").expect("k"),
            MemoryText::parse("it").expect("t"),
            1,
        )
        .expect("put");
    w.hub
        .connect(
            Connection {
                service: "calendario".to_owned(),
                account: "anna".to_owned(),
                granted: Level::Write,
            },
            2,
        )
        .expect("connect");
    let id = DeviceId::parse("pc-salotto").expect("id");
    w.devices.enroll(id.clone()).expect("enroll");
    w.devices.approve(&id).expect("approve");
    w.fleet
        .register(Target {
            device: id,
            tags: vec!["gpu".to_owned()],
            online: true,
            load: 30,
        })
        .expect("register");
    let key = SigningKey::from_bytes(&[3; 32]);
    let mut standby = Standby::new(key.verifying_key(), 100, 0);
    let mut primary = Primary::new(key, 0);
    let snap: Snapshot = primary
        .publish(&solar_standby::CoordinatorState::default())
        .expect("snap");
    standby.apply(snap, 1).expect("apply");
    standby.evaluate(1_000);
    w.standby = Some(standby);
    let view = w.overview();
    assert_eq!(view.memory_total, 1);
    assert_eq!(
        view.memory
            .iter()
            .find(|r| r.level_key == "solar.memory.user")
            .map(|r| r.count),
        Some(1)
    );
    assert_eq!(view.hub[0].level_key, "solar.level.write");
    assert_eq!(view.audit_entries, 1);
    assert!(view.fleet[0].trusted && view.fleet[0].online);
    assert_eq!(view.devices[0].state_key, "solar.device.trusted");
    assert_eq!(view.standby.role_key, "solar.role.standby");
    assert!(view.standby.proposal_pending);
}

#[test]
fn open_loads_sealed_memory_and_refuses_tampering() {
    let dir = tempfile_dir("memory");
    let mut store = solar_memory::MemoryStore::new();
    store
        .put(
            MemoryLevel::Project,
            &MemoryKey::parse("nota").expect("k"),
            MemoryText::parse("ciao").expect("t"),
            1,
        )
        .expect("put");
    let v = vault();
    let blob = export_sealed(&store, &v).expect("seal");
    std::fs::write(dir.join("memory.sealed"), &blob).expect("write");
    assert_eq!(Workspace::open(&dir, &v, 0).expect("open").memory.len(), 1);
    let mut broken = blob;
    broken[20] ^= 0xFF;
    std::fs::write(dir.join("memory.sealed"), &broken).expect("write");
    assert!(Workspace::open(&dir, &v, 0).is_err());
    std::fs::remove_file(dir.join("memory.sealed")).expect("rm");
    assert_eq!(Workspace::open(&dir, &v, 0).expect("vuoto").memory.len(), 0);
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

fn tempfile_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("solar-overview-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

#[test]
fn roster_roundtrips_sealed_and_rejects_forgery() {
    let dir = tempfile_dir("roster");
    let v = vault();
    let mut w = Workspace::empty();
    let id = DeviceId::parse("tv-camera").expect("id");
    w.devices.enroll(id.clone()).expect("enroll");
    w.devices.approve(&id).expect("approve");
    w.fleet
        .register(Target {
            device: id,
            tags: vec!["video".to_owned()],
            online: true,
            load: 12,
        })
        .expect("register");
    w.hub
        .connect(
            Connection {
                service: "mail".to_owned(),
                account: "anna".to_owned(),
                granted: Level::Write,
            },
            7,
        )
        .expect("hub");
    w.save_roster(&dir, &v).expect("save");
    let loaded = Workspace::open(&dir, &v, 0).expect("open");
    assert_eq!(loaded.overview().fleet, w.overview().fleet);
    assert!(loaded.overview().fleet[0].trusted);
    assert_eq!(loaded.overview().hub, w.overview().hub);
    assert_eq!(loaded.overview().audit_entries, 1);
    assert!(loaded.overview().audit_intact);
    let other = Vault::from_source(
        &StaticKeySource::new([5; 32]),
        Arc::new(CounterEntropy::default()),
    )
    .expect("vault");
    assert!(Workspace::open(&dir, &other, 0).is_err());
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn hostile_roster_is_rejected() {
    let bad_state = Roster {
        nodes: vec![NodeRecord {
            id: "nodo-uno".to_owned(),
            state: "root".to_owned(),
            online: true,
            load: 1,
            tags: vec![],
        }],
        standby: None,
        ..Roster::default()
    };
    assert!(bad_state.restore(0).is_err());
    let bad_tag = Roster {
        nodes: vec![NodeRecord {
            id: "nodo-uno".to_owned(),
            state: "pending".to_owned(),
            online: true,
            load: 1,
            tags: vec!["../x".to_owned()],
        }],
        standby: None,
        ..Roster::default()
    };
    assert!(bad_tag.restore(0).is_err());
    let bad_key = Roster {
        nodes: vec![],
        standby: Some(StandbyRecord {
            primary_key: vec![1, 2, 3],
            timeout_ms: 10,
        }),
        ..Roster::default()
    };
    assert!(bad_key.restore(0).is_err());
    let forged = Roster {
        audit: vec![AuditRecord {
            at_ms: 1,
            action: "allow:x".to_owned(),
            prev: vec![0; 32],
            hash: vec![1; 32],
        }],
        ..Roster::default()
    };
    assert!(forged.restore(0).is_err());
}
