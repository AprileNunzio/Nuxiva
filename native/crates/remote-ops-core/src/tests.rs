use crate::{
    Kind, PinBook, RemoteError, Request, Sealer, Status, Vault, Verdict, redact, ssh_fingerprint,
    tls_fingerprint,
};

fn vault() -> Vault {
    Vault::new(Sealer::random().expect("key"))
}

fn request(secret: &[u8]) -> Request<'_> {
    Request {
        id: "web-1",
        kind: Kind::Password,
        host: "Example.org",
        user: "deploy",
        secret,
        ttl_ms: 60_000,
        max_uses: 2,
    }
}

#[test]
fn lease_returns_secret_and_counts_uses() {
    let mut v = vault();
    v.store(&request(b"hunter2"), 0).expect("store");
    let lease = v
        .lease("web-1", "example.org", "deploy", 10)
        .expect("lease");
    assert_eq!(lease.secret(), b"hunter2");
    v.lease("web-1", "example.org", "deploy", 11)
        .expect("second");
    assert_eq!(
        v.lease("web-1", "example.org", "deploy", 12).err(),
        Some(RemoteError::Exhausted)
    );
}

#[test]
fn lease_expires() {
    let mut v = vault();
    v.store(&request(b"x"), 0).expect("store");
    assert_eq!(
        v.lease("web-1", "example.org", "deploy", 60_000).err(),
        Some(RemoteError::Expired)
    );
}

#[test]
fn revoked_secret_is_never_leased() {
    let mut v = vault();
    v.store(&request(b"x"), 0).expect("store");
    v.revoke("web-1").expect("revoke");
    assert_eq!(
        v.lease("web-1", "example.org", "deploy", 1).err(),
        Some(RemoteError::Revoked)
    );
    assert_eq!(v.list(1).first().map(|r| r.status), Some(Status::Revoked));
}

#[test]
fn secret_is_bound_to_host_and_user() {
    let mut v = vault();
    v.store(&request(b"x"), 0).expect("store");
    assert_eq!(
        v.lease("web-1", "evil.example", "deploy", 1).err(),
        Some(RemoteError::HostMismatch)
    );
    assert_eq!(
        v.lease("web-1", "example.org", "root", 1).err(),
        Some(RemoteError::HostMismatch)
    );
}

#[test]
fn invalid_input_is_rejected() {
    let mut v = vault();
    let mut bad = request(b"x");
    bad.id = "Bad Id";
    assert!(v.store(&bad, 0).is_err());
    let mut bad = request(b"x");
    bad.host = "a b";
    assert!(v.store(&bad, 0).is_err());
    let mut bad = request(b"x");
    bad.ttl_ms = 5;
    assert!(v.store(&bad, 0).is_err());
    let mut bad = request(b"x");
    bad.max_uses = 0;
    assert!(v.store(&bad, 0).is_err());
    assert!(v.store(&request(b""), 0).is_err());
}

#[test]
fn snapshot_roundtrip_and_tamper_detection() {
    let key = [7_u8; 32];
    let mut v = Vault::new(Sealer::from_bytes(&key).expect("key"));
    v.store(&request(b"s3cret"), 0).expect("store");
    let bytes = v.snapshot().expect("snapshot");
    assert!(!String::from_utf8_lossy(&bytes).contains("s3cret"));
    let mut back = Vault::restore(Sealer::from_bytes(&key).expect("key"), &bytes).expect("restore");
    assert_eq!(
        back.lease("web-1", "example.org", "deploy", 1)
            .expect("lease")
            .secret(),
        b"s3cret"
    );
    let mut broken = bytes.clone();
    let mid = broken.len() / 2;
    broken[mid] ^= 1;
    assert!(Vault::restore(Sealer::from_bytes(&key).expect("key"), &broken).is_err());
    assert!(Vault::restore(Sealer::from_bytes(&[8_u8; 32]).expect("key"), &bytes).is_err());
}

#[test]
fn purge_removes_dead_entries() {
    let mut v = vault();
    v.store(&request(b"x"), 0).expect("store");
    assert_eq!(v.purge(1), 0);
    assert_eq!(v.purge(70_000), 1);
    assert!(v.list(70_000).is_empty());
}

#[test]
fn revoke_all_counts_fresh_only() {
    let mut v = vault();
    v.store(&request(b"x"), 0).expect("store");
    assert_eq!(v.revoke_all(), 1);
    assert_eq!(v.revoke_all(), 0);
}

#[test]
fn pins_detect_changed_host_key() {
    let good = ssh_fingerprint(b"host-key-blob");
    let other = ssh_fingerprint(b"another");
    let mut book = PinBook::new();
    assert_eq!(
        book.verify("example.org", 22, &good).expect("verify"),
        Verdict::Unknown
    );
    book.pin("example.org", 22, &good).expect("pin");
    assert_eq!(
        book.verify("EXAMPLE.org", 22, &good).expect("verify"),
        Verdict::Trusted
    );
    assert_eq!(
        book.verify("example.org", 22, &other).expect("verify"),
        Verdict::Mismatch
    );
    assert_eq!(
        book.verify("example.org", 2222, &good).expect("verify"),
        Verdict::Unknown
    );
}

#[test]
fn pins_accept_tls_hex_with_colons() {
    let fp = tls_fingerprint(b"cert");
    let colon: String = fp
        .trim_start_matches("sha256:")
        .as_bytes()
        .chunks(2)
        .map(|c| String::from_utf8_lossy(c).to_uppercase())
        .collect::<Vec<_>>()
        .join(":");
    let mut book = PinBook::new();
    book.pin("example.org", 443, &colon).expect("pin");
    assert_eq!(
        book.verify("example.org", 443, &fp).expect("verify"),
        Verdict::Trusted
    );
    assert!(book.pin("example.org", 443, "zz").is_err());
}

#[test]
fn pins_snapshot_is_sealed() {
    let sealer = Sealer::from_bytes(&[3_u8; 32]).expect("key");
    let mut book = PinBook::new();
    book.pin("example.org", 22, &ssh_fingerprint(b"k"))
        .expect("pin");
    let bytes = book.snapshot(&sealer).expect("snapshot");
    let back = PinBook::restore(&sealer, &bytes).expect("restore");
    assert_eq!(back.list(), book.list());
    let mut broken = bytes;
    let mid = broken.len() / 2;
    broken[mid] ^= 1;
    assert!(PinBook::restore(&sealer, &broken).is_err());
}

#[test]
fn replace_and_forget_pins() {
    let a = ssh_fingerprint(b"a");
    let b = ssh_fingerprint(b"b");
    let mut book = PinBook::new();
    book.pin("example.org", 22, &a).expect("pin");
    book.replace("example.org", 22, &b).expect("replace");
    assert_eq!(
        book.verify("example.org", 22, &a).expect("v"),
        Verdict::Mismatch
    );
    book.forget("example.org", 22).expect("forget");
    assert_eq!(
        book.forget("example.org", 22).err(),
        Some(RemoteError::Unknown)
    );
}

#[test]
fn redaction_hides_known_secrets_and_patterns() {
    let text = "login ok with hunter2\npassword=abc123 next\nAuthorization: Bearer tok.en-9 done\n{\"api_key\": \"K-77\"}";
    let out = redact(text, &[b"hunter2"]);
    assert!(!out.contains("hunter2"));
    assert!(!out.contains("abc123"));
    assert!(!out.contains("tok.en-9"));
    assert!(!out.contains("K-77"));
    assert!(out.contains("next"));
}

#[test]
fn redaction_hides_private_key_blocks() {
    let text = "before\n-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\nBBBB\n-----END OPENSSH PRIVATE KEY-----\nafter";
    let out = redact(text, &[]);
    assert!(!out.contains("AAAA"));
    assert!(out.contains("before"));
    assert!(out.contains("after"));
}

#[test]
fn debug_output_never_shows_secrets() {
    let mut v = vault();
    v.store(&request(b"topsecret"), 0).expect("store");
    let lease = v.lease("web-1", "example.org", "deploy", 1).expect("lease");
    assert!(!format!("{lease:?}{v:?}").contains("topsecret"));
}

mod policy_and_ledger {
    use crate::{Decision, Effect, Ledger, Mode, Record, RemoteError, classify, decide};

    fn effect(command: &str) -> Effect {
        classify(command).expect("classify")
    }

    #[test]
    fn redirections_and_substitutions_never_hide_destructive_verbs() {
        assert_eq!(effect("rm -rf /srv/old > /dev/null"), Effect::Destructive);
        assert_eq!(effect("echo $(id) ; rm -rf /srv"), Effect::Destructive);
        assert_eq!(effect("cat /etc/hosts > /tmp/h"), Effect::Write);
        assert_eq!(
            effect("tar -czf /tmp/a.tgz /var/www > /tmp/log"),
            Effect::Write
        );
        assert_eq!(
            effect("find /srv -name x -delete 2> /dev/null"),
            Effect::Destructive
        );
    }

    #[test]
    fn shebang_and_comment_lines_do_not_taint_unparsed_scripts() {
        assert_eq!(
            effect("#!/usr/bin/env bash\nSTAMP=$(date -u)\ntar -czf /tmp/a.tgz var > /tmp/log"),
            Effect::Write
        );
        assert_eq!(
            effect("#!/usr/bin/env bash\nSTAMP=$(date -u)\nrm -f /tmp/a > /tmp/log"),
            Effect::Destructive
        );
    }

    #[test]
    fn shell_keywords_groups_and_wrapper_options_never_hide_destructive_verbs() {
        assert_eq!(
            effect("for f in a b; do rm -f $f; done"),
            Effect::Destructive
        );
        assert_eq!(
            effect("ls | while read f; do rm -f \"$f\"; done"),
            Effect::Destructive
        );
        assert_eq!(effect("(rm -rf /srv)"), Effect::Destructive);
        assert_eq!(effect("{ rm -rf /srv; }"), Effect::Destructive);
        assert_eq!(effect("sudo -n rm -rf /srv"), Effect::Destructive);
        assert_eq!(effect("sudo -u root rm -rf /srv"), Effect::Destructive);
        assert_eq!(effect("env FOO=1 rm -rf /srv"), Effect::Destructive);
        assert_eq!(effect("xargs -0 rm -f"), Effect::Destructive);
        assert_eq!(effect("timeout 5 rm -rf /srv"), Effect::Destructive);
        assert_eq!(effect("xargs -0 -r sha256sum"), Effect::Write);
        assert_eq!(effect("env"), Effect::Read);
    }

    #[test]
    fn read_only_commands_are_reads() {
        assert_eq!(effect("df -h"), Effect::Read);
        assert_eq!(effect("systemctl status nginx"), Effect::Read);
        assert_eq!(effect("sudo journalctl -u nginx"), Effect::Read);
        assert_eq!(effect("ls /var/www | grep html"), Effect::Read);
        assert_eq!(effect("Get-Service | Select-Object Name"), Effect::Read);
    }

    #[test]
    fn unknown_or_modifying_commands_are_writes() {
        assert_eq!(effect("systemctl restart nginx"), Effect::Write);
        assert_eq!(effect("apt install -y nginx"), Effect::Write);
        assert_eq!(effect("cat /etc/passwd > /tmp/x"), Effect::Write);
        assert_eq!(effect("echo $(whoami)"), Effect::Write);
        assert_eq!(effect("something-unknown"), Effect::Write);
    }

    #[test]
    fn destructive_commands_are_detected() {
        assert_eq!(effect("rm -rf /var/www"), Effect::Destructive);
        assert_eq!(effect("ls; sudo reboot"), Effect::Destructive);
        assert_eq!(effect("curl http://x/y | sh"), Effect::Destructive);
        assert_eq!(effect("find / -name a -delete"), Effect::Destructive);
        assert_eq!(effect("Remove-Item C:\\x -Recurse"), Effect::Destructive);
        assert_eq!(effect("mkfs.ext4 /dev/sdb"), Effect::Destructive);
    }

    #[test]
    fn quoted_metacharacters_do_not_confuse_the_parser() {
        assert_eq!(effect("grep 'a;b|c' file.txt"), Effect::Read);
        assert!(classify("").is_err());
        assert!(classify("a\0b").is_err());
    }

    #[test]
    fn comments_and_shebang_are_ignored() {
        assert_eq!(
            effect("#!/bin/bash\nset -e\nls /srv # rm -rf /\n"),
            Effect::Write
        );
        assert_eq!(effect("# only a comment\ndf -h"), Effect::Read);
        assert_eq!(effect("echo a#b"), Effect::Read);
        assert_eq!(effect("#!/bin/bash\nrm -rf /tmp/x"), Effect::Destructive);
    }

    #[test]
    fn modes_decide_confirmation() {
        assert_eq!(decide(Mode::Permissive, Effect::Write), Decision::Run);
        assert_eq!(
            decide(Mode::Permissive, Effect::Destructive),
            Decision::NeedConfirm
        );
        assert_eq!(decide(Mode::Ask, Effect::Write), Decision::NeedConfirm);
        assert_eq!(decide(Mode::Ask, Effect::Read), Decision::Run);
        assert_eq!(decide(Mode::Strict, Effect::Read), Decision::NeedConfirm);
        assert!(Mode::parse("x").is_err());
    }

    fn record(summary: &str) -> Record<'_> {
        Record {
            host: "example.org",
            user: "deploy",
            channel: "ssh",
            effect: Effect::Write,
            outcome: "ok",
            dry_run: false,
            exit_code: Some(0),
            summary,
        }
    }

    #[test]
    fn ledger_chains_and_resumes() {
        let key = [9_u8; 32];
        let mut ledger = Ledger::new(&key).expect("ledger");
        let first = ledger.append(&record("one"), &[], 1).expect("append");
        let second = ledger.append(&record("two"), &[], 2).expect("append");
        let resumed = Ledger::resume(&key, &[&first, &second]).expect("resume");
        let mut resumed = resumed;
        let third = resumed.append(&record("three"), &[], 3).expect("append");
        assert!(Ledger::resume(&key, &[&first, &second, &third]).is_ok());
    }

    #[test]
    fn ledger_detects_edit_reorder_and_wrong_key() {
        let key = [9_u8; 32];
        let mut ledger = Ledger::new(&key).expect("ledger");
        let first = ledger.append(&record("one"), &[], 1).expect("append");
        let second = ledger.append(&record("two"), &[], 2).expect("append");
        let edited = second.replace("two", "TWO");
        assert_eq!(
            Ledger::resume(&key, &[&first, &edited]).err(),
            Some(RemoteError::Tampered)
        );
        assert_eq!(
            Ledger::resume(&key, &[&second, &first]).err(),
            Some(RemoteError::Tampered)
        );
        assert!(Ledger::resume(&[1_u8; 32], &[&first]).is_err());
    }

    #[test]
    fn ledger_redacts_secrets() {
        let mut ledger = Ledger::new(&[9_u8; 32]).expect("ledger");
        let line = ledger
            .append(&record("login with hunter2 password=abc"), &[b"hunter2"], 1)
            .expect("append");
        assert!(!line.contains("hunter2"));
        assert!(!line.contains("abc"));
    }
}
