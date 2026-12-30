use crate::config::NodeConfig;
use crate::error::LinuxResult;

pub const REQUIRED: &[&str] = &[
    "NoNewPrivileges=true",
    "ProtectSystem=strict",
    "ProtectHome=true",
    "PrivateTmp=true",
    "PrivateDevices=",
    "ProtectKernelTunables=true",
    "ProtectKernelModules=true",
    "ProtectControlGroups=true",
    "RestrictSUIDSGID=true",
    "RestrictNamespaces=true",
    "LockPersonality=true",
    "MemoryDenyWriteExecute=true",
    "SystemCallArchitectures=native",
    "SystemCallFilter=@system-service",
    "RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX",
    "CapabilityBoundingSet=",
    "ReadWritePaths=",
    "User=",
];

pub fn render(config: &NodeConfig) -> LinuxResult<String> {
    config.validate()?;
    let caps = config.capabilities.join(" ");
    let devices = if config.audio {
        "PrivateDevices=false\nSupplementaryGroups=audio\nDeviceAllow=char-alsa rw"
    } else {
        "PrivateDevices=true"
    };
    Ok(format!(
        "[Unit]\nDescription=Nuxiva node\nAfter=network-online.target\nWants=network-online.target\n\n\
[Service]\nType=simple\nUser={user}\nExecStart={binary} --hub {hub} --state {state}\nRestart=on-failure\nRestartSec=5\n\
NoNewPrivileges=true\nProtectSystem=strict\nProtectHome=true\nPrivateTmp=true\n{devices}\n\
ProtectKernelTunables=true\nProtectKernelModules=true\nProtectControlGroups=true\nRestrictSUIDSGID=true\n\
RestrictNamespaces=true\nLockPersonality=true\nMemoryDenyWriteExecute=true\nSystemCallArchitectures=native\n\
SystemCallFilter=@system-service\nRestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX\n\
CapabilityBoundingSet={caps}\nAmbientCapabilities={caps}\nReadWritePaths={state}\nUMask=0077\n\n\
[Install]\nWantedBy=multi-user.target\n",
        user = config.user,
        binary = config.binary,
        hub = config.hub,
        state = config.state_dir,
    ))
}

#[must_use]
pub fn missing_hardening(unit: &str) -> Vec<&'static str> {
    REQUIRED
        .iter()
        .copied()
        .filter(|needle| !unit.lines().any(|line| line.starts_with(needle)))
        .collect()
}
