#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"

AUTO_UPGRADES=/etc/apt/apt.conf.d/20auto-upgrades
JOURNAL_CONF=/etc/systemd/journald.conf.d/nuxiva.conf
LOGROTATE=/etc/logrotate.d/nuxiva
CTL=/usr/local/bin/nuxivactl
PIP_CACHE="${NUXIVA_PIP_CACHE:-/root/.cache/pip}"
NATIVE_TARGET="${NUXIVA_NATIVE_HOME:-/opt/nuxiva-native}/target"
PIP_CACHE_MAX_MB="${NUXIVA_PIP_CACHE_MAX_MB:-1024}"
DISK_TIGHT_PERCENT="${NUXIVA_DISK_TIGHT_PERCENT:-80}"

auto_upgrades() {
    printf '%s\n' \
        '// Gestito da Nuxiva OS: aggiornamenti di sicurezza automatici' \
        'APT::Periodic::Update-Package-Lists "1";' \
        'APT::Periodic::Unattended-Upgrade "1";' \
        'APT::Periodic::AutocleanInterval "7";'
}

journal_conf() {
    printf '%s\n' '# Gestito da Nuxiva OS' '[Journal]' 'SystemMaxUse=500M' 'MaxRetentionSec=1month'
}

logrotate_conf() {
    printf '%s\n' \
        '/var/log/nuxiva/*.log {' \
        '    weekly' \
        '    rotate 8' \
        '    maxsize 50M' \
        '    compress' \
        '    missingok' \
        '    notifempty' \
        '    copytruncate' \
        '}'
}

dir_mb() { local mb; mb=$(du -sm "$1" 2>/dev/null | cut -f1); echo "${mb:-0}"; }

pip_cache_big() { [ -d "$PIP_CACHE" ] && [ "$(dir_mb "$PIP_CACHE")" -ge "$PIP_CACHE_MAX_MB" ]; }

disk_tight() {
    local used
    used=$(df -P / 2>/dev/null | awk 'NR == 2 {gsub("%", "", $5); print $5}')
    [ -n "$used" ] && [ "$used" -ge "$DISK_TIGHT_PERCENT" ]
}

building() { pgrep -x cargo >/dev/null 2>&1 || pgrep -f maturin >/dev/null 2>&1; }

caches_lean() {
    pip_cache_big && return 1
    ! disk_tight || [ ! -d "$NATIVE_TARGET" ] || building
}

trim_caches() {
    local before
    if pip_cache_big; then
        before=$(dir_mb "$PIP_CACHE")
        rm -rf "${PIP_CACHE:?}"
        info "Cache dei pacchetti Python svuotata (${before} MB liberati)"
    fi
    if disk_tight && [ -d "$NATIVE_TARGET" ] && ! building; then
        before=$(dir_mb "$NATIVE_TARGET")
        rm -rf "${NATIVE_TARGET:?}"
        info "Disco quasi pieno: rimossi i file intermedi della compilazione nativa (${before} MB liberati)"
    fi
}

step_check() {
    auto_upgrades | same_content "$AUTO_UPGRADES" \
        && journal_conf | same_content "$JOURNAL_CONF" \
        && logrotate_conf | same_content "$LOGROTATE" \
        && [ "$(readlink -f "$CTL")" = "$NUXIVA_DIR/scripts/os/nuxivactl" ] && [ -x "$CTL" ] \
        && caches_lean
}

step_apply() {
    progress 30 "Aggiornamenti di sicurezza automatici"
    apt_install unattended-upgrades
    auto_upgrades | write_if_changed "$AUTO_UPGRADES" || true
    progress 60 "Limiti del journal di sistema"
    if journal_conf | write_if_changed "$JOURNAL_CONF"; then
        systemctl restart systemd-journald || true
    fi
    progress 85 "Rotazione dei log Nuxiva"
    logrotate_conf | write_if_changed "$LOGROTATE" || true
    chmod +x "$NUXIVA_DIR/scripts/os/nuxivactl" "$NUXIVA_DIR/scripts/os/force-upgrade.sh"
    ln -sfn "$NUXIVA_DIR/scripts/os/nuxivactl" "$CTL"
    ln -sfn "$NUXIVA_DIR/scripts/os/force-upgrade.sh" /usr/local/bin/nuxiva-upgrade
    progress 95 "Pulizia delle cache di installazione"
    trim_caches
    progress 100 "Manutenzione autonoma attiva (comandi nuxivactl e nuxiva-upgrade disponibili)"
}

step_main "$@"
