#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"

SYSCTL_FILE=/etc/sysctl.d/99-nuxiva-hardening.conf
PORTS_TCP=(22 80 443)
PRIVATE_PORTS=(8080/tcp 53/tcp 53/udp)
PRIVATE_NETS=(10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 169.254.0.0/16 100.64.0.0/10 fc00::/7 fe80::/10)
CLOSED_TCP=(8443)
PORTS_UDP=(51820 50505)

admin_remote() {
    [ "${NUXIVA_ADMIN_REMOTE:-0}" = "1" ]
}

sysctl_conf() {
    printf '%s\n' \
        '# Gestito da Nuxiva OS — non modificare manualmente' \
        'fs.protected_fifos = 2' \
        'fs.protected_regular = 2' \
        'fs.suid_dumpable = 0' \
        'kernel.kptr_restrict = 2' \
        'kernel.sysrq = 0' \
        'kernel.unprivileged_bpf_disabled = 1' \
        'net.ipv4.conf.all.accept_redirects = 0' \
        'net.ipv4.conf.all.log_martians = 1' \
        'net.ipv4.conf.all.rp_filter = 1' \
        'net.ipv4.conf.all.send_redirects = 0' \
        'net.ipv4.conf.default.accept_redirects = 0' \
        'net.ipv4.conf.default.accept_source_route = 0' \
        'net.ipv4.tcp_syncookies = 1' \
        'net.ipv6.conf.all.accept_redirects = 0' \
        'net.ipv6.conf.default.accept_redirects = 0'
}

step_check() {
    sysctl_conf | same_content "$SYSCTL_FILE" || return 1
    command -v ufw >/dev/null 2>&1 || return 1
    local status p
    status=$(ufw status 2>/dev/null)
    echo "$status" | grep -q "Status: active" || return 1
    for p in "${PORTS_TCP[@]}"; do echo "$status" | grep -qE "^${p}/tcp +ALLOW" || return 1; done
    for p in "${PORTS_UDP[@]}"; do echo "$status" | grep -qE "^${p}/udp +ALLOW" || return 1; done
    for p in "${CLOSED_TCP[@]}"; do echo "$status" | grep -qE "^${p}/tcp +ALLOW" && return 1; done
    private_check "$status"
}

private_check() {
    local status="$1" entry p proto net
    for entry in "${PRIVATE_PORTS[@]}"; do
        p=${entry%/*}
        proto=${entry#*/}
        if admin_remote; then
            echo "$status" | grep -qE "^${p}/${proto} +ALLOW +Anywhere" || return 1
            continue
        fi
        echo "$status" | grep -qE "^${p}/${proto}( \(v6\))? +ALLOW +Anywhere" && return 1
        for net in "${PRIVATE_NETS[@]}"; do
            echo "$status" | grep -qE "^${p}/${proto} +ALLOW +${net//./\\.}( |$)" || return 1
        done
    done
    return 0
}

private_apply() {
    local entry p proto net
    for entry in "${PRIVATE_PORTS[@]}"; do
        p=${entry%/*}
        proto=${entry#*/}
        if admin_remote; then
            ufw allow "${p}/${proto}" >/dev/null
            continue
        fi
        ufw --force delete allow "${p}/${proto}" >/dev/null 2>&1 || true
        for net in "${PRIVATE_NETS[@]}"; do
            ufw allow from "$net" to any port "$p" proto "$proto" >/dev/null
        done
    done
}

step_apply() {
    progress 20 "Hardening del kernel"
    sysctl_conf | write_if_changed "$SYSCTL_FILE" || true
    sysctl --system >/dev/null 2>&1 || warn "Alcuni parametri sysctl non sono supportati da questo kernel"

    progress 50 "Configurazione firewall"
    apt_install ufw
    ufw default deny incoming >/dev/null
    ufw default allow outgoing >/dev/null
    local p
    for p in "${PORTS_TCP[@]}"; do ufw allow "${p}/tcp" >/dev/null; done
    for p in "${PORTS_UDP[@]}"; do ufw allow "${p}/udp" >/dev/null; done
    for p in "${CLOSED_TCP[@]}"; do ufw --force delete allow "${p}/tcp" >/dev/null 2>&1 || true; done
    private_apply
    progress 80 "Attivazione firewall"
    ufw --force enable >/dev/null
    info "Porte aperte: TCP ${PORTS_TCP[*]} — UDP ${PORTS_UDP[*]} — solo rete locale e VPN: ${PRIVATE_PORTS[*]}"
    progress 100 "Sistema protetto"
}

step_main "$@"
