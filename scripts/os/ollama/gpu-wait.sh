#!/usr/bin/env bash
set -u

limit="${NUXIVA_OLLAMA_GPU_WAIT:-120}"
case "$limit" in ''|*[!0-9]*) limit=120 ;; esac
[ "$limit" -gt 600 ] && limit=600

nvidia_expected() {
    [ -e /proc/driver/nvidia/version ] && return 0
    command -v lspci >/dev/null 2>&1 && lspci 2>/dev/null | grep -qiE '(vga|3d).*nvidia'
}

gpu_listed() {
    command -v nvidia-smi >/dev/null 2>&1 || return 1
    timeout 10 nvidia-smi -L 2>/dev/null | grep -q '^GPU '
}

nvidia_expected || exit 0

waited=0
until gpu_listed; do
    if [ "$waited" -ge "$limit" ]; then
        echo "nuxiva: GPU NVIDIA non pronta dopo ${limit}s, avvio comunque / NVIDIA GPU not ready after ${limit}s, starting anyway" >&2
        exit 0
    fi
    sleep 2
    waited=$((waited + 2))
done
[ "$waited" -gt 0 ] && echo "nuxiva: GPU NVIDIA pronta dopo ${waited}s / NVIDIA GPU ready after ${waited}s"
exit 0
