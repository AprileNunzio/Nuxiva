#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"

AV_PKGS=(clamav clamav-daemon)

av_enabled() { [ "${NUXIVA_ANTIVIRUS:-1}" != "0" ]; }

step_check() {
    av_enabled || return 0
    dpkg -s clamav-daemon >/dev/null 2>&1 && systemctl is-enabled --quiet clamav-daemon 2>/dev/null
}

step_apply() {
    if ! av_enabled; then
        progress 100 "Antivirus esterno disattivato: resta attiva l'analisi nativa dei contenuti"
        return 0
    fi
    progress 20 "Installazione del motore antivirus"
    apt_install "${AV_PKGS[@]}"
    progress 60 "Aggiornamento delle firme"
    systemctl stop clamav-freshclam 2>/dev/null || true
    timeout 600 freshclam --quiet 2>/dev/null || true
    systemctl enable --now clamav-freshclam 2>/dev/null || true
    progress 85 "Avvio del servizio"
    systemctl enable --now clamav-daemon 2>/dev/null || true
    progress 100 "Antivirus pronto: affianca l'analisi nativa dei contenuti"
}

step_main "$@"
