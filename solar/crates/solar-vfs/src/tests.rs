use super::*;

fn p(raw: &str) -> VfsPath {
    VfsPath::parse(raw).expect("path")
}

fn user(id: &str, admin: bool, groups: &[&str]) -> Principal {
    Principal::User {
        id: id.to_owned(),
        admin,
        groups: groups.iter().map(|g| (*g).to_owned()).collect(),
    }
}

#[test]
fn parses_canonical_paths() {
    assert_eq!(p("/").depth(), 0);
    let path = p("/utenti/anna/Documenti/a.txt");
    assert_eq!(path.to_string(), "/utenti/anna/Documenti/a.txt");
    assert_eq!(path.name(), Some("a.txt"));
    assert_eq!(
        path.parent().map(|x| x.to_string()).as_deref(),
        Some("/utenti/anna/Documenti")
    );
}

#[test]
fn rejects_traversal_and_tricks() {
    for raw in [
        "",
        "relativo",
        "/a/../b",
        "/a/./b",
        "/a//b",
        "/a/b/",
        "/a\\b",
        "/a/b\u{0}",
        "/a/\u{202e}txt.exe",
        "/a/b.",
        "/a/ b",
        "/a/c:d",
        "/a/\u{200b}x",
    ] {
        assert!(VfsPath::parse(raw).is_err(), "{raw:?}");
    }
}

#[test]
fn enforces_length_and_depth() {
    let long = format!("/{}", "a".repeat(256));
    assert!(VfsPath::parse(&long).is_err());
    let deep = format!("/{}", vec!["d"; 33].join("/"));
    assert!(VfsPath::parse(&deep).is_err());
    let ok = format!("/{}", vec!["d"; 32].join("/"));
    let path = VfsPath::parse(&ok).expect("depth");
    assert!(path.join("x").is_err());
}

#[test]
fn serde_validates() {
    let good: VfsPath = serde_json_like("/utenti/a");
    assert_eq!(good.depth(), 2);
}

fn serde_json_like(raw: &str) -> VfsPath {
    VfsPath::try_from(raw.to_owned()).expect("valid")
}

#[test]
fn owner_reads_and_writes_own_files_only() {
    let anna = user("anna", false, &[]);
    assert!(decide(&anna, &p("/utenti/anna/x"), Access::Write).is_ok());
    assert!(decide(&anna, &p("/utenti/marco/x"), Access::Read).is_err());
    assert!(decide(&anna, &p("/cestino/anna/x"), Access::Read).is_ok());
    assert!(decide(&anna, &p("/cestino/marco/x"), Access::Read).is_err());
}

#[test]
fn admin_cannot_read_private_files() {
    let admin = user("root", true, &[]);
    assert!(decide(&admin, &p("/utenti/anna/x"), Access::Read).is_err());
    assert!(decide(&admin, &p("/sistema/log"), Access::Read).is_ok());
    assert!(decide(&admin, &p("/sistema/log"), Access::Write).is_err());
    assert!(decide(&admin, &p("/montaggi/nas"), Access::Write).is_ok());
}

#[test]
fn shared_follows_groups() {
    let member = user("anna", false, &["famiglia"]);
    let outsider = user("ospite", false, &[]);
    assert!(decide(&member, &p("/condivisi/famiglia/f"), Access::Write).is_ok());
    assert!(decide(&outsider, &p("/condivisi/famiglia/f"), Access::Read).is_err());
}

#[test]
fn system_and_apps_are_read_only_for_users() {
    let anna = user("anna", false, &[]);
    assert!(decide(&anna, &p("/applicazioni/solar"), Access::Read).is_ok());
    assert!(decide(&anna, &p("/applicazioni/solar"), Access::Write).is_err());
    assert!(decide(&anna, &p("/sistema/log"), Access::Read).is_err());
    assert!(decide(&anna, &p("/dati/solar"), Access::Read).is_err());
    assert!(decide(&anna, &p("/altro"), Access::Read).is_err());
}

#[test]
fn apps_only_reach_data_and_grants() {
    let app = Principal::App {
        id: "solar".to_owned(),
        on_behalf_of: "anna".to_owned(),
        grants: vec![Grant {
            folder: p("/utenti/anna/Progetti"),
            access: Access::Read,
        }],
    };
    assert!(decide(&app, &p("/dati/solar/db"), Access::Write).is_ok());
    assert!(decide(&app, &p("/dati/altra/db"), Access::Read).is_err());
    assert!(decide(&app, &p("/utenti/anna/Progetti/p1"), Access::Read).is_ok());
    assert!(decide(&app, &p("/utenti/anna/Progetti/p1"), Access::Write).is_err());
    assert!(decide(&app, &p("/utenti/anna/Documenti"), Access::Read).is_err());
}

#[test]
fn grant_cannot_cross_into_other_user() {
    let app = Principal::App {
        id: "solar".to_owned(),
        on_behalf_of: "anna".to_owned(),
        grants: vec![Grant {
            folder: p("/utenti/marco"),
            access: Access::Write,
        }],
    };
    assert!(decide(&app, &p("/utenti/marco/x"), Access::Read).is_err());
}

#[test]
fn quota_reserves_and_releases() {
    let mut q = Quota::new(100);
    assert!(q.reserve(60).is_ok());
    assert!(q.reserve(41).is_err());
    assert_eq!(q.free(), 40);
    assert!(!q.warning());
    assert!(q.reserve(30).is_ok());
    assert!(q.warning());
    q.release(500);
    assert_eq!(q.used(), 0);
    assert!(q.reserve(u64::MAX).is_err());
}

#[test]
fn trash_targets_and_expiry() {
    let entry = trash_target("anna", &p("/utenti/anna/a.txt"), 1000, 1).expect("trash");
    assert_eq!(entry.stored.to_string(), "/cestino/anna/1000-1-a.txt");
    assert!(trash_target("anna", &p("/cestino/anna/x"), 1, 1).is_err());
    assert!(trash_target("anna", &p("/"), 1, 1).is_err());
    let list = vec![entry];
    assert!(expired(&list, 1500, 1000).is_empty());
    assert_eq!(expired(&list, 2000, 1000).len(), 1);
}
