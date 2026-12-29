use core::sync::atomic::{AtomicU8, Ordering};

use solar_domain::{Entropy, SolarResult};

use crate::*;

#[derive(Debug)]
struct Counter(AtomicU8);

impl Entropy for Counter {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()> {
        buf.fill(self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1));
        Ok(())
    }
}

fn entropy() -> Counter {
    Counter(AtomicU8::new(0))
}

#[test]
fn invite_is_single_use_and_expires() {
    let e = entropy();
    let mut a = Accounts::new();
    let (id, token) = a.create_user("Maria", Role::User, &e, 0).expect("create");
    assert_eq!(a.invited(&token, 1).expect("invited").id, id);
    assert!(a.invited("sbagliato", 1).is_err());
    assert_eq!(a.consume_invite(&token, 2).expect("consume"), id);
    assert!(a.consume_invite(&token, 3).is_err());
    let fresh = a.issue_invite(&id, &e, 10).expect("again");
    assert!(a.invited(&fresh, 10 + INVITE_TTL_MS).is_err());
}

#[test]
fn reissuing_replaces_the_previous_invite() {
    let e = entropy();
    let mut a = Accounts::new();
    let (id, first) = a.create_user("Luca", Role::User, &e, 0).expect("create");
    let second = a.issue_invite(&id, &e, 1).expect("again");
    assert!(a.invited(&first, 2).is_err());
    assert!(a.invited(&second, 2).is_ok());
}

#[test]
fn names_are_validated_and_unique() {
    let e = entropy();
    let mut a = Accounts::new();
    a.create_user("Anna", Role::User, &e, 0).expect("create");
    assert!(a.create_user("anna", Role::User, &e, 0).is_err());
    assert!(a.create_user("", Role::User, &e, 0).is_err());
    assert!(a.create_user("<script>", Role::User, &e, 0).is_err());
    assert!(a.create_user(&"x".repeat(49), Role::User, &e, 0).is_err());
}

#[test]
fn last_admin_cannot_be_deleted() {
    let e = entropy();
    let mut a = Accounts::new();
    let admin = a.bootstrap_admin("Root", |_| false, &e, 0).expect("admin");
    let (user, _) = a.create_user("Sara", Role::User, &e, 0).expect("user");
    assert!(a.delete_user(&admin).is_err());
    assert!(a.delete_user(&user).is_ok());
    assert!(a.is_admin(&admin));
}

#[test]
fn bootstrap_reuses_unenrolled_admin_then_closes() {
    let e = entropy();
    let mut a = Accounts::new();
    let first = a.bootstrap_admin("Root", |_| false, &e, 0).expect("first");
    let again = a.bootstrap_admin("Altro", |_| false, &e, 1).expect("again");
    assert_eq!(first, again);
    assert_eq!(a.admins(), 1);
    assert!(a.bootstrap_admin("Altro", |_| true, &e, 2).is_err());
}

#[test]
fn bootstrap_window_is_short_and_lan_only() {
    let b = Bootstrap::opened_at(1000);
    assert!(b.allows("192.168.1.20", 1000));
    assert!(b.allows("127.0.0.1", 2000));
    assert!(!b.allows("8.8.8.8", 2000));
    assert!(!b.allows("non-un-ip", 2000));
    assert!(!b.allows("192.168.1.20", 1000 + 10 * 60 * 1000));
}

#[test]
fn listing_reports_devices_and_pending_invites() {
    let e = entropy();
    let mut a = Accounts::new();
    let (id, token) = a.create_user("Elena", Role::User, &e, 0).expect("create");
    let views = a.list(|u| usize::from(u == id), 1);
    assert_eq!(views[0].devices, 1);
    assert!(views[0].invite_pending);
    a.consume_invite(&token, 2).expect("consume");
    assert!(!a.list(|_| 0, 3)[0].invite_pending);
}

#[test]
fn permissions_are_granular_and_validated() {
    let e = entropy();
    let mut a = Accounts::new();
    let admin = a.bootstrap_admin("Root", |_| false, &e, 0).expect("admin");
    let (user, _) = a.create_user("Sara", Role::User, &e, 0).expect("user");
    assert!(a.can(&admin, "backup.run"));
    assert!(!a.can(&user, "audit.read"));
    assert!(!a.can_control_app(&user, "solar.widgets"));
    let granted = vec![
        "audit.read".to_owned(),
        "apps.control:solar.widgets".to_owned(),
    ];
    a.set_permissions(&user, &granted).expect("grant");
    assert!(a.can(&user, "audit.read"));
    assert!(a.can_control_app(&user, "solar.widgets"));
    assert!(!a.can_control_app(&user, "solar.nodes"));
    assert!(!a.can(&user, "backup.run"));
    assert!(a.set_permissions(&user, &["root.all".to_owned()]).is_err());
    assert!(
        a.set_permissions(&user, &["apps.control:BAD ID".to_owned()])
            .is_err()
    );
    assert!(a.set_permissions("missing", &[]).is_err());
}
