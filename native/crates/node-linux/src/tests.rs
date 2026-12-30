use crate::*;

fn config() -> NodeConfig {
    NodeConfig {
        hub: "https://nuxiva.local:8080".to_owned(),
        user: "nuxiva-node".to_owned(),
        binary: "/usr/local/bin/nuxiva-node".to_owned(),
        state_dir: "/var/lib/nuxiva-node".to_owned(),
        capabilities: Vec::new(),
        audio: false,
    }
}

#[test]
fn unit_is_fully_hardened() {
    let text = render(&config()).expect("unit");
    assert!(missing_hardening(&text).is_empty());
    assert!(text.contains("PrivateDevices=true"));
    assert!(text.contains("User=nuxiva-node"));
}

#[test]
fn audio_opens_only_sound_devices() {
    let mut cfg = config();
    cfg.audio = true;
    let text = render(&cfg).expect("unit");
    assert!(text.contains("DeviceAllow=char-alsa rw"));
    assert!(missing_hardening(&text).is_empty());
}

#[test]
fn rejects_unsafe_values() {
    let mut cfg = config();
    cfg.hub = "http://nuxiva.local".to_owned();
    assert_eq!(cfg.validate(), Err(LinuxError::Hub));
    let mut cfg = config();
    cfg.user = "root".to_owned();
    assert_eq!(cfg.validate(), Err(LinuxError::User));
    let mut cfg = config();
    cfg.binary = "/usr/bin/../bin/x".to_owned();
    assert_eq!(cfg.validate(), Err(LinuxError::Path));
    let mut cfg = config();
    cfg.state_dir = "/var/lib/x\nExecStartPre=/bin/sh".to_owned();
    assert_eq!(cfg.validate(), Err(LinuxError::Path));
    let mut cfg = config();
    cfg.capabilities = vec!["CAP_SYS_ADMIN".to_owned()];
    assert_eq!(cfg.validate(), Err(LinuxError::Capability));
}

#[test]
fn audit_detects_weakened_unit() {
    let text = render(&config())
        .expect("unit")
        .replace("NoNewPrivileges=true", "");
    assert_eq!(missing_hardening(&text), vec!["NoNewPrivileges=true"]);
}
