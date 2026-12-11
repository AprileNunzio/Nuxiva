#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"

UNIT_SRC="$NUXIVA_DIR/scripts/os/systemd/nuxiva-dns.service"
UNIT_DST=/etc/systemd/system/nuxiva-dns.service
BIN="${NUXIVA_NATIVE_HOME:-/opt/nuxiva-native}/bin/nuxiva-dns"
CONFIG=/etc/nuxiva/dns.json
SERVICE_USER=nuxiva-dns

step_check() {
    [ -x "$BIN" ] || return 0
    id -u "$SERVICE_USER" >/dev/null 2>&1 || return 1
    [ -f "$CONFIG" ] || return 1
    cmp -s "$UNIT_SRC" "$UNIT_DST" || return 1
    code_current dns "$UNIT_SRC" "$BIN"
}

step_apply() {
    if [ ! -x "$BIN" ]; then
        progress 100 "Motore nativo non ancora compilato: il filtro DNS sarà pronto al prossimo controllo"
        return 0
    fi
    progress 20 "Utente di servizio isolato"
    id -u "$SERVICE_USER" >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin "$SERVICE_USER"
    progress 50 "Impostazioni iniziali"
    install -d -m 0755 /etc/nuxiva
    [ -f "$CONFIG" ] || printf '%s\n' '{"enabled": true, "mode": "nxdomain"}' > "$CONFIG"
    chmod 0644 "$CONFIG"
    progress 75 "Servizio del filtro DNS"
    install -m 0644 "$UNIT_SRC" "$UNIT_DST"
    systemctl daemon-reload
    if systemctl is-enabled --quiet nuxiva-dns 2>/dev/null; then
        systemctl restart nuxiva-dns
    fi
    code_mark dns "$UNIT_SRC" "$BIN"
    progress 100 "Filtro DNS pronto: si attiva dalla sezione Firewall"
}

step_main "$@"
