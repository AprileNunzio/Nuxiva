#!/usr/bin/env bash
set -euo pipefail

binary="${1:?uso: install-solar-serve.sh percorso/solar-serve}"
here="$(cd "$(dirname "$0")" && pwd)"

if [ "$(id -u)" -ne 0 ]; then
    echo "solar.deploy.root_required" >&2
    exit 1
fi

id -u solar-serve >/dev/null 2>&1 || useradd --system --no-create-home --shell /usr/sbin/nologin solar-serve

install -d -m 0755 -o root -g root /opt/solar-serve/bin
install -m 0755 -o root -g root "$binary" /opt/solar-serve/bin/solar-serve

install -d -m 0750 -o root -g solar-serve /etc/solar-serve
if [ ! -f /etc/solar-serve/solar-serve.env ]; then
    install -m 0600 -o root -g root "$here/solar-serve.env.example" /etc/solar-serve/solar-serve.env
    echo "solar.deploy.edit_env /etc/solar-serve/solar-serve.env" >&2
fi

install -m 0644 -o root -g root "$here/solar-serve.service" /etc/systemd/system/solar-serve.service
systemctl daemon-reload
systemctl enable solar-serve.service
systemctl restart solar-serve.service
